#[cfg(feature = "gui")]
mod wx_app;

/// Run the wxDragon wizard. Wraps the internal `wx_app::run` so the merged
/// `frabbit` binary can spawn the GUI without needing to know the module's
/// internals.
#[cfg(feature = "gui")]
pub fn run_gui() {
    wx_app::run();
}

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

use frabbit_core::arch_probe::probe_executable_architecture;
use frabbit_core::artifact::{default_cache_dir, expected_artifact_kind};
use frabbit_core::detection::{
    DiscoveryOptions, default_standard_installation, detect_components, discover_installations,
};
use frabbit_core::latest::fetch_latest_versions;
use frabbit_core::localization::{DEFAULT_LOCALE, Localizer, embedded_locales};
use frabbit_core::metadata::file_version;
use frabbit_core::model::{Architecture, Confidence, Installation, InstallationKind, Platform};
use frabbit_core::operation::{
    PackageAutomationSupport, PackageOperationStatus, PlannedExecutionKind,
    package_automation_support, preview_manual_instruction,
};
use frabbit_core::package::{
    HostCapabilities, PACKAGE_JAWS_SCRIPTS, PACKAGE_OSARA, PACKAGE_SURGE_XT, PACKAGE_SYNTHERCEPTOR,
    PackageSpec, builtin_package_specs, detect_host_capabilities, host_supports_package,
};
use frabbit_core::plan::{
    AvailablePackage, InstallPlan, PlanAction, PlanActionKind, build_install_plan,
};
use frabbit_core::report::{default_report_path, save_json_and_text_reports};
use frabbit_core::resource::{
    ResourceInitActionKind, ResourceInitOptions, initialize_resource_path,
};
use frabbit_core::self_update::{
    DEFAULT_SELF_UPDATE_MANIFEST_URL, SelfUpdateAssetKind, SelfUpdateCheckReport,
    check_self_update_for,
};
use frabbit_core::setup::{SetupOptions, SetupReport, setup_requires_extension_support};
use frabbit_core::version::Version;
use frabbit_core::{FrabbitError, Result};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiBootstrapOptions {
    pub locale: String,
    pub locales_dir: Option<PathBuf>,
    pub portable_roots: Vec<PathBuf>,
    pub online_versions: bool,
}

impl Default for UiBootstrapOptions {
    fn default() -> Self {
        Self {
            locale: DEFAULT_LOCALE.to_string(),
            locales_dir: None,
            portable_roots: Vec::new(),
            online_versions: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WizardModel {
    pub window_title: String,
    pub platform: Platform,
    pub architecture: Architecture,
    pub text: WizardText,
    pub bootstrap_options: UiBootstrapOptions,
    pub current_step: WizardStep,
    pub steps: Vec<WizardStepLabel>,
    pub target_rows: Vec<TargetRow>,
    pub selected_target_index: Option<usize>,
    pub package_rows: Vec<PackageRow>,
    pub configuration_rows: Vec<ConfigurationRow>,
    pub available_packages: Vec<AvailablePackage>,
    pub review_lines: Vec<String>,
    pub notes: Vec<String>,
    pub controls: WizardControls,
    pub language_options: Vec<LanguageOption>,
    pub current_language: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageOption {
    pub locale: String,
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WizardText {
    pub common_yes: String,
    pub common_no: String,
    pub target_heading: String,
    pub target_language_label: String,
    pub target_language_restart_note: String,
    pub target_choice_label: String,
    pub target_details_label: String,
    pub target_empty: String,
    pub target_portable_choice: String,
    pub target_portable_folder_label: String,
    pub target_portable_folder_message: String,
    pub target_portable_folder_browse_label: String,
    pub target_portable_pending_details: String,
    pub target_custom_portable_label: String,
    pub target_custom_portable_app_path_label: String,
    pub target_custom_portable_path_label: String,
    pub target_custom_portable_version_label: String,
    pub target_custom_portable_writable_label: String,
    pub target_custom_portable_note: String,
    pub packages_heading: String,
    pub packages_list_label: String,
    pub packages_tree_group_label: String,
    pub configuration_tree_group_label: String,
    pub version_check_heading: String,
    pub version_check_status_pending: String,
    pub version_check_progress_label: String,
    pub version_check_error_heading: String,
    pub package_details_label: String,
    pub packages_keymap_heading: String,
    pub packages_keymap_replace_label: String,
    pub packages_keymap_unavailable_note: String,
    pub packages_keymap_preserve_note: String,
    pub packages_keymap_replace_note: String,
    pub package_details_handling_prefix: String,
    pub package_handling_automatic: String,
    pub package_handling_unattended: String,
    pub package_handling_planned: String,
    pub package_handling_manual: String,
    pub package_handling_unavailable: String,
    pub review_heading: String,
    pub review_target_prefix: String,
    pub review_package_heading: String,
    pub review_keymap_heading: String,
    pub review_keymap_preserve: String,
    pub review_keymap_replace: String,
    /// Fluent template with `{ $name }` placeholder for the keymap name.
    /// Substituted via `keymap_replace_message_named` at the call site.
    pub review_keymap_replace_named: String,
    pub review_notes_heading: String,
    pub review_preflight_prefix: String,
    pub review_no_target: String,
    pub review_no_package: String,
    pub review_keymap_only: String,
    pub progress_heading: String,
    pub progress_status: String,
    pub progress_status_running: String,
    pub progress_details_label: String,
    pub progress_details_idle: String,
    pub progress_details_starting: String,
    pub progress_details_cache_prefix: String,
    pub done_heading: String,
    pub done_status: String,
    pub done_status_success: String,
    pub done_status_error: String,
    pub done_status_no_packages: String,
    pub done_show_details_label: String,
    pub done_launch_reaper_label: String,
    pub done_open_resource_label: String,
    pub done_no_reaper_app: String,
    pub done_launch_reaper_error_prefix: String,
    pub done_open_resource_error_prefix: String,
    pub done_self_update_error_prefix: String,
    pub self_update_status_checking: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WizardStep {
    Target,
    VersionCheck,
    Packages,
    Review,
    Progress,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WizardStepLabel {
    pub step: WizardStep,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetRow {
    pub label: String,
    pub details: String,
    pub app_path: Option<PathBuf>,
    pub planned_app_path: PathBuf,
    pub path: PathBuf,
    pub version: Option<Version>,
    pub portable: bool,
    pub selected: bool,
    pub writable: bool,
    /// Architecture of the REAPER binary at this target. Populated by the
    /// detection layer's binary-header probe rather than the host arch, so
    /// e.g. an Intel REAPER on an Apple Silicon Mac, or an x86_64 REAPER on
    /// Windows-on-ARM, gets the arch-correct extension binaries (ReaPack,
    /// SWS, OSARA) instead of host-matching ones REAPER would refuse to
    /// load. Falls back to `Architecture::current()` when the binary can't
    /// be probed (synthetic / portable targets without a binary on disk yet).
    pub architecture: Architecture,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageRow {
    pub package_id: String,
    pub display_name: String,
    pub description: String,
    pub selected: bool,
    pub summary: String,
    pub details: String,
    pub installed_version: String,
    pub available_version: String,
    pub action: PlanActionKind,
    pub action_label: String,
    /// Plan-time action, captured before any user toggle of the package
    /// checkbox. Used by the wizard's checklist handler to decide whether
    /// re-checking a row means "Install" (originally not installed) or
    /// "Update" (already installed) — the displayed `action` mutates as
    /// the user clicks, but `original_action` is the authoritative anchor.
    pub original_action: PlanActionKind,
    pub reason: String,
    pub handling_summary: String,
    pub manual_attention_expected: bool,
    /// `false` when this package can't be installed against the currently
    /// selected target — the row is shown but its checkbox is disabled and
    /// the row label carries a localized indicator. Today only true → false
    /// flip is "JAWS-for-REAPER scripts on a portable REAPER target", since
    /// the NSIS installer hard-codes `%APPDATA%\REAPER\UserPlugins\` and
    /// can't honor the portable destination.
    pub available_for_target: bool,
    /// Localized reason matching `available_for_target == false`. `None`
    /// when the row is available.
    pub unavailability_reason: Option<String>,
}

/// Wizard-side row for a single [`crate::configuration::ConfigurationStep`]
/// (re-exported from `frabbit-core` as `frabbit_core::configuration::*`).
/// Mirrors the `PackageRow` shape just enough that the tree UI can render
/// it as a sibling leaf under the "Configuration" group, but configuration
/// steps don't have versions / actions / artifacts, so most package
/// fields don't apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigurationRow {
    /// Stable id of the underlying `ConfigurationStep`.
    pub step_id: String,
    /// Localized step name (the row's primary label).
    pub display_name: String,
    /// Localized free-form description shown in the package-details
    /// pane when the row is selected.
    pub description: String,
    /// Whether the row's checkbox is currently ticked. Initialised from
    /// the step's `recommended` flag intersected with the row's
    /// `available_for_target`.
    pub selected: bool,
    /// Row label as rendered in the tree. For configuration rows the
    /// summary is just `display_name` today; kept as a separate field
    /// so the wizard's tree-refresh helpers can stay symmetric with
    /// PackageRow.
    pub summary: String,
    /// Free-form details shown alongside `description` (status hints,
    /// dependency reasons). Today carries the localized
    /// "(unavailable: …)" sentence when the dependency package isn't
    /// queued for install.
    pub details: String,
    /// `true` iff the step's dependency package (if any) is either
    /// already installed on the selected target or queued for install
    /// in the current package plan. The wizard greys out the row's
    /// checkbox when this is `false`.
    pub available_for_target: bool,
    /// `true` iff the step's effect is already in place on disk under
    /// the selected target (e.g. the ReaPack remote URL is already
    /// listed in `reapack.ini`). The wizard treats this like
    /// `available_for_target == false` for interactivity (the checkbox
    /// is disabled) but uses a different reason string so the user
    /// understands the row isn't unsupported, just done.
    pub already_applied: bool,
    /// Localized reason matching `available_for_target == false` OR
    /// `already_applied == true`. `None` when the row is interactive.
    pub unavailability_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WizardControls {
    pub back_label: String,
    pub next_label: String,
    pub install_label: String,
    pub close_label: String,
    pub can_go_back: bool,
    pub can_go_next: bool,
    pub can_install: bool,
}

pub use frabbit_core::operation::KeymapChoice;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WizardInstallOptions {
    pub dry_run: bool,
    pub allow_reaper_running: bool,
    pub stage_unsupported: bool,
    pub keymap_choice: KeymapChoice,
    pub cache_dir: Option<PathBuf>,
}

impl Default for WizardInstallOptions {
    fn default() -> Self {
        Self {
            dry_run: false,
            allow_reaper_running: false,
            stage_unsupported: true,
            keymap_choice: KeymapChoice::Osara,
            cache_dir: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WizardInstallRequest {
    pub resource_path: PathBuf,
    pub package_ids: Vec<String>,
    pub platform: Platform,
    pub architecture: Architecture,
    pub portable: bool,
    pub target_app_path: Option<PathBuf>,
    pub dry_run: bool,
    pub allow_reaper_running: bool,
    pub stage_unsupported: bool,
    pub keymap_choice: KeymapChoice,
    pub cache_dir: PathBuf,
    /// Packages whose plan-time decision was `Keep` (already current) but
    /// the user explicitly checked the box anyway, opting in to a
    /// re-install. The setup pipeline promotes these from Keep to Update
    /// so the install step actually runs instead of being silently
    /// skipped.
    pub force_reinstall_packages: Vec<String>,
    /// Configuration step ids the user opted in to. Forwarded straight
    /// through to [`SetupOptions::configuration_step_ids`].
    pub configuration_step_ids: Vec<String>,
    /// Active locale, used to select the correct ReaPack repository.
    pub active_locale: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WizardInstallSummary {
    pub status_line: String,
    pub detail_lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WizardPackagePlan {
    pub package_rows: Vec<PackageRow>,
    pub notes: Vec<String>,
    pub can_install: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WizardReviewPreview {
    pub lines: Vec<String>,
    pub can_install: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum WizardOutcomeStatus {
    Success,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WizardOutcomeReport {
    pub status: WizardOutcomeStatus,
    pub resource_path: PathBuf,
    pub target_app_path: Option<PathBuf>,
    pub package_ids: Vec<String>,
    pub platform: Platform,
    pub architecture: Architecture,
    pub portable: bool,
    pub dry_run: bool,
    pub allow_reaper_running: bool,
    pub stage_unsupported: bool,
    pub cache_dir: PathBuf,
    pub keymap_choice: KeymapChoice,
    pub status_line: String,
    pub detail_lines: Vec<String>,
    pub error_message: Option<String>,
    pub setup_report: Option<SetupReport>,
}

pub fn load_wizard_model(options: UiBootstrapOptions) -> Result<WizardModel> {
    let platform = Platform::current().ok_or(FrabbitError::UnsupportedPlatform)?;
    let localizer = localizer_from_options(&options)?;
    let discovered_installations = discover_installations(&DiscoveryOptions {
        include_standard: true,
        portable_roots: options.portable_roots.clone(),
    })?;
    let installations = selectable_installations(platform, discovered_installations);
    let selected_target_index = installations
        .iter()
        .position(|installation| installation.writable);
    let target = selected_target_index.and_then(|index| installations.get(index).cloned());
    // Default the model's architecture to the initially-selected target's
    // probed binary arch — that's what the artifact resolver actually
    // wants. Falls back to the host arch when no writable target was
    // discovered (the user will pick one manually before any artifact
    // work runs anyway).
    let architecture = target
        .as_ref()
        .and_then(|installation| installation.architecture)
        .unwrap_or_else(Architecture::current);
    let detections = match target.as_ref() {
        Some(target) => detect_components(&target.resource_path, platform)?,
        None => Vec::new(),
    };
    let available = if options.online_versions {
        fetch_latest_versions()?
    } else {
        Vec::new()
    };
    let desired = wizard_desired_package_ids(platform);
    let plan = build_install_plan(target, &detections, &desired, &available);

    Ok(model_from_plan_with_options(
        &localizer,
        options,
        platform,
        architecture,
        installations,
        selected_target_index,
        available,
        plan,
    ))
}

fn selectable_installations(
    platform: Platform,
    mut installations: Vec<Installation>,
) -> Vec<Installation> {
    if !installations
        .iter()
        .any(|installation| installation.kind == InstallationKind::Standard)
        && let Some(standard) = default_standard_installation(platform)
    {
        installations.push(standard);
    }
    installations
}

pub fn localizer_from_options(options: &UiBootstrapOptions) -> Result<Localizer> {
    match &options.locales_dir {
        Some(locales_dir) => Localizer::from_locale_dir(locales_dir, &options.locale),
        None => Localizer::embedded(&options.locale),
    }
}

pub fn model_from_plan(
    localizer: &Localizer,
    platform: Platform,
    architecture: Architecture,
    installations: Vec<Installation>,
    selected_target_index: Option<usize>,
    plan: InstallPlan,
) -> WizardModel {
    let options = UiBootstrapOptions {
        locale: localizer.active_locale().to_string(),
        ..Default::default()
    };
    model_from_plan_with_options(
        localizer,
        options,
        platform,
        architecture,
        installations,
        selected_target_index,
        Vec::new(),
        plan,
    )
}

fn model_from_plan_with_options(
    localizer: &Localizer,
    bootstrap_options: UiBootstrapOptions,
    platform: Platform,
    architecture: Architecture,
    installations: Vec<Installation>,
    selected_target_index: Option<usize>,
    available_packages: Vec<AvailablePackage>,
    plan: InstallPlan,
) -> WizardModel {
    let package_specs = builtin_package_specs(platform);
    let text = wizard_text(localizer);
    let target_rows = target_rows(localizer, &installations, selected_target_index);
    let host = detect_host_capabilities();
    let package_rows = package_rows(
        localizer,
        &text,
        platform,
        architecture,
        &package_specs,
        &plan.actions,
        &host,
    );
    let target_resource_path = selected_target_index
        .and_then(|idx| target_rows.get(idx))
        .map(|row| row.path.clone());
    let configuration_rows =
        configuration_rows(localizer, &package_rows, target_resource_path.as_deref());
    let review_lines = review_lines(localizer, &target_rows, &package_rows, &plan.notes);
    let can_install = package_rows
        .iter()
        .any(|row| matches!(row.action, PlanActionKind::Install | PlanActionKind::Update));

    WizardModel {
        window_title: format!(
            "{} v{}",
            localizer.text("app-title").value,
            env!("CARGO_PKG_VERSION")
        ),
        platform,
        architecture,
        bootstrap_options,
        current_step: WizardStep::Target,
        steps: wizard_steps(localizer),
        selected_target_index,
        target_rows,
        package_rows,
        configuration_rows,
        available_packages,
        review_lines,
        notes: plan.notes,
        text,
        controls: WizardControls {
            back_label: localized_wx_mnemonic_label(
                localizer,
                "wizard-button-back",
                "wizard-button-back-mnemonic",
            ),
            next_label: localized_wx_mnemonic_label(
                localizer,
                "wizard-button-next",
                "wizard-button-next-mnemonic",
            ),
            install_label: localized_wx_mnemonic_label(
                localizer,
                "wizard-button-install",
                "wizard-button-install-mnemonic",
            ),
            close_label: localized_wx_mnemonic_label(
                localizer,
                "wizard-button-close",
                "wizard-button-close-mnemonic",
            ),
            can_go_back: false,
            can_go_next: selected_target_index.is_some(),
            can_install,
        },
        language_options: language_options(localizer),
        current_language: localizer.active_locale().to_string(),
    }
}

fn language_options(localizer: &Localizer) -> Vec<LanguageOption> {
    let mut options: Vec<LanguageOption> = embedded_locales()
        .iter()
        .map(|locale| {
            let key = format!("wizard-locale-name-{locale}");
            let text = localizer.text(&key);
            let display_name = if text.missing {
                (*locale).to_string()
            } else {
                text.value
            };
            LanguageOption {
                locale: (*locale).to_string(),
                display_name,
            }
        })
        .collect();
    options.sort_by(|a, b| a.display_name.cmp(&b.display_name));
    options
}

fn wizard_text(localizer: &Localizer) -> WizardText {
    WizardText {
        common_yes: localizer.text("common-yes").value,
        common_no: localizer.text("common-no").value,
        target_heading: localizer.text("wizard-target-heading").value,
        target_language_label: localizer.text("wizard-target-language-label").value,
        target_language_restart_note: localizer.text("wizard-target-language-restart-note").value,
        target_choice_label: localizer.text("wizard-target-choice-label").value,
        target_details_label: localizer.text("wizard-target-details-label").value,
        target_empty: localizer.text("wizard-target-empty").value,
        target_portable_choice: localizer.text("wizard-target-portable-choice").value,
        target_portable_folder_label: localizer.text("wizard-target-portable-folder-label").value,
        target_portable_folder_message: localizer
            .text("wizard-target-portable-folder-message")
            .value,
        target_portable_folder_browse_label: localizer
            .text("wizard-target-portable-folder-browse-label")
            .value,
        target_portable_pending_details: localizer
            .text("wizard-target-portable-pending-details")
            .value,
        target_custom_portable_label: localizer.text("wizard-target-custom-portable-label").value,
        target_custom_portable_app_path_label: localizer
            .text("wizard-target-custom-portable-app-path-label")
            .value,
        target_custom_portable_path_label: localizer
            .text("wizard-target-custom-portable-path-label")
            .value,
        target_custom_portable_version_label: localizer
            .text("wizard-target-custom-portable-version-label")
            .value,
        target_custom_portable_writable_label: localizer
            .text("wizard-target-custom-portable-writable-label")
            .value,
        target_custom_portable_note: localizer.text("wizard-target-custom-portable-note").value,
        packages_heading: localizer.text("wizard-packages-heading").value,
        packages_list_label: localizer.text("wizard-packages-list-label").value,
        packages_tree_group_label: localizer.text("wizard-packages-tree-group-label").value,
        configuration_tree_group_label: localizer
            .text("wizard-configuration-tree-group-label")
            .value,
        version_check_heading: localizer.text("wizard-version-check-heading").value,
        version_check_status_pending: localizer.text("wizard-version-check-status-pending").value,
        version_check_progress_label: localizer.text("wizard-version-check-progress-label").value,
        version_check_error_heading: localizer.text("wizard-version-check-error-heading").value,
        package_details_label: localizer.text("wizard-package-details-label").value,
        packages_keymap_heading: localizer.text("wizard-packages-keymap-heading").value,
        packages_keymap_replace_label: localizer.text("wizard-packages-keymap-replace-label").value,
        packages_keymap_unavailable_note: localizer
            .text("wizard-packages-keymap-unavailable-note")
            .value,
        packages_keymap_preserve_note: localizer.text("wizard-packages-keymap-preserve-note").value,
        packages_keymap_replace_note: localizer.text("wizard-packages-keymap-replace-note").value,
        package_details_handling_prefix: localizer
            .text("wizard-package-details-handling-prefix")
            .value,
        package_handling_automatic: localizer.text("wizard-package-handling-automatic").value,
        package_handling_unattended: localizer.text("wizard-package-handling-unattended").value,
        package_handling_planned: localizer.text("wizard-package-handling-planned").value,
        package_handling_manual: localizer.text("wizard-package-handling-manual").value,
        package_handling_unavailable: localizer.text("wizard-package-handling-unavailable").value,
        review_heading: localizer.text("wizard-review-heading").value,
        review_target_prefix: localizer.text("wizard-review-target-prefix").value,
        review_package_heading: localizer.text("wizard-review-package-heading").value,
        review_keymap_heading: localizer.text("wizard-review-keymap-heading").value,
        review_keymap_preserve: localizer.text("wizard-review-keymap-preserve").value,
        review_keymap_replace: localizer.text("wizard-review-keymap-replace").value,
        review_keymap_replace_named: localizer.text("wizard-review-keymap-replace-named").value,
        review_notes_heading: localizer.text("wizard-review-notes-heading").value,
        review_preflight_prefix: localizer.text("wizard-review-preflight-prefix").value,
        review_no_target: localizer.text("wizard-review-no-target").value,
        review_no_package: localizer.text("wizard-review-no-package").value,
        review_keymap_only: localizer.text("wizard-review-keymap-only").value,
        progress_heading: localizer.text("wizard-progress-heading").value,
        progress_status: localizer.text("wizard-progress-status-idle").value,
        done_heading: localizer.text("wizard-done-heading").value,
        done_status: localizer.text("wizard-done-status-idle").value,
        progress_status_running: localizer.text("wizard-progress-status-running").value,
        progress_details_label: localizer.text("wizard-progress-details-label").value,
        progress_details_idle: localizer.text("wizard-progress-details-idle").value,
        progress_details_starting: localizer.text("wizard-progress-details-starting").value,
        progress_details_cache_prefix: localizer.text("wizard-progress-details-cache-prefix").value,
        done_status_success: localizer.text("wizard-done-status-success").value,
        done_status_error: localizer.text("wizard-done-status-error").value,
        done_status_no_packages: localizer.text("wizard-done-status-no-packages").value,
        done_show_details_label: localizer.text("wizard-done-show-details").value,
        done_launch_reaper_label: localized_wx_mnemonic_label(
            localizer,
            "wizard-done-launch-reaper",
            "wizard-done-launch-reaper-mnemonic",
        ),
        done_open_resource_label: localized_wx_mnemonic_label(
            localizer,
            "wizard-done-open-resource",
            "wizard-done-open-resource-mnemonic",
        ),
        done_no_reaper_app: localizer.text("wizard-done-no-reaper-app").value,
        done_launch_reaper_error_prefix: localizer
            .text("wizard-done-launch-reaper-error-prefix")
            .value,
        done_open_resource_error_prefix: localizer
            .text("wizard-done-open-resource-error-prefix")
            .value,
        done_self_update_error_prefix: localizer.text("wizard-done-self-update-error-prefix").value,
        self_update_status_checking: localizer.text("wizard-self-update-status-checking").value,
    }
}

fn localized_wx_mnemonic_label(localizer: &Localizer, label_id: &str, mnemonic_id: &str) -> String {
    let label = localizer.text(label_id).value;
    // wxWidgets' OSX backend binds button-label `&` mnemonics as Cmd+letter
    // accelerators, which collides with macOS system shortcuts (Cmd+C
    // copy, Cmd+S save, Cmd+I info, …) and would, e.g., trigger the
    // Close button when the user just wanted to copy. Apple's HIG also
    // doesn't use mnemonics on buttons, so dropping them on macOS is the
    // platform-appropriate behavior in addition to fixing the collision.
    // Other platforms keep the underlined mnemonic + Alt/Option key.
    if cfg!(target_os = "macos") {
        return escape_wx_label(&label);
    }
    wx_mnemonic_label(&label, &localizer.text(mnemonic_id).value)
}

fn wx_mnemonic_label(label: &str, mnemonic: &str) -> String {
    let Some(key) = mnemonic.trim().chars().next() else {
        return escape_wx_label(label);
    };

    let mut output = String::new();
    let mut inserted = false;
    for label_char in label.chars() {
        if !inserted && mnemonic_matches(label_char, key) {
            output.push('&');
            inserted = true;
        }
        push_escaped_wx_label_char(&mut output, label_char);
    }

    if !inserted {
        if !output.is_empty() {
            output.push(' ');
        }
        output.push('(');
        output.push('&');
        push_escaped_wx_label_char(&mut output, key);
        output.push(')');
    }

    output
}

fn escape_wx_label(label: &str) -> String {
    let mut output = String::new();
    for label_char in label.chars() {
        push_escaped_wx_label_char(&mut output, label_char);
    }
    output
}

fn push_escaped_wx_label_char(output: &mut String, label_char: char) {
    if label_char == '&' {
        output.push_str("&&");
    } else {
        output.push(label_char);
    }
}

fn mnemonic_matches(label_char: char, mnemonic: char) -> bool {
    label_char == mnemonic
        || label_char.eq_ignore_ascii_case(&mnemonic)
        || label_char.to_lowercase().to_string() == mnemonic.to_lowercase().to_string()
}

fn wizard_steps(localizer: &Localizer) -> Vec<WizardStepLabel> {
    [
        (WizardStep::Target, "wizard-step-target"),
        (WizardStep::VersionCheck, "wizard-step-version-check"),
        (WizardStep::Packages, "wizard-step-packages"),
        (WizardStep::Review, "wizard-step-review"),
        (WizardStep::Progress, "wizard-step-progress"),
        (WizardStep::Done, "wizard-step-done"),
    ]
    .into_iter()
    .map(|(step, key)| WizardStepLabel {
        step,
        label: localizer.text(key).value,
    })
    .collect()
}

fn target_rows(
    localizer: &Localizer,
    installations: &[Installation],
    selected_target_index: Option<usize>,
) -> Vec<TargetRow> {
    installations
        .iter()
        .enumerate()
        .map(|(index, installation)| {
            target_row(
                localizer,
                installation,
                Some(index) == selected_target_index,
            )
        })
        .collect()
}

fn target_row(localizer: &Localizer, installation: &Installation, selected: bool) -> TargetRow {
    // Dropdown label shows the *install directory* (where reaper.exe
    // lives), not the resource folder. For a standard install that's
    // typically `C:\Program Files\REAPER (x64)`; for portable it's the
    // portable folder itself. The resource folder still appears in the
    // expanded "Target details" pane via `wizard-target-details`.
    let install_dir = installation
        .app_path
        .parent()
        .map(|parent| parent.display().to_string())
        .unwrap_or_else(|| installation.app_path.display().to_string());
    // "Installed" means reaper.exe actually exists at this target. Without
    // that distinction the row showed "REAPER Version inconnue dans <path>"
    // for a target where REAPER isn't installed at all — which reads as "we
    // can't tell what's there" instead of the truthful "nothing is there
    // yet; this is where it will go".
    let installed = installation.app_path.is_file();
    // Version shown in the details pane: say "Not installed" up front rather
    // than a bare "unknown" when there's nothing on disk; only a present-but-
    // unreadable binary falls back to the version-unknown wording.
    let version_display = if !installed {
        localizer.text("detect-not-installed").value
    } else {
        installation
            .version
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_else(|| localizer.text("detect-version-unknown").value)
    };
    let label = if !installed {
        localizer
            .format(
                "wizard-target-row-not-installed",
                &[("path", install_dir.as_str())],
            )
            .value
    } else if let Some(version) = installation.version.as_ref() {
        let version = version.to_string();
        localizer
            .format(
                "wizard-target-row",
                &[
                    ("version", version.as_str()),
                    ("path", install_dir.as_str()),
                ],
            )
            .value
    } else {
        localizer
            .format(
                "wizard-target-row-unknown-version",
                &[("path", install_dir.as_str())],
            )
            .value
    };
    TargetRow {
        label,
        details: localizer
            .format(
                "wizard-target-details",
                &[
                    ("app_path", &installation.app_path.display().to_string()),
                    ("version", version_display.as_str()),
                    ("path", &installation.resource_path.display().to_string()),
                    (
                        "writable",
                        yes_no(localizer, installation.writable).as_str(),
                    ),
                ],
            )
            .value,
        app_path: installation
            .app_path
            .exists()
            .then(|| installation.app_path.clone()),
        planned_app_path: installation.app_path.clone(),
        path: installation.resource_path.clone(),
        version: installation.version.clone(),
        portable: installation.kind == InstallationKind::Portable,
        selected,
        writable: installation.writable,
        architecture: installation
            .architecture
            .unwrap_or_else(Architecture::current),
    }
}

pub fn install_request_from_model(
    model: &WizardModel,
    selected_target_index: Option<usize>,
    selected_package_indices: &[usize],
    options: WizardInstallOptions,
) -> Result<WizardInstallRequest> {
    let target = selected_target_index
        .and_then(|index| model.target_rows.get(index))
        .ok_or_else(|| FrabbitError::PreflightFailed {
            message: "No REAPER installation target was selected.".to_string(),
        })?;

    install_request_from_target(model, target, selected_package_indices, options)
}

pub fn install_request_from_target(
    model: &WizardModel,
    target: &TargetRow,
    selected_package_indices: &[usize],
    options: WizardInstallOptions,
) -> Result<WizardInstallRequest> {
    let configuration_step_ids = selected_configuration_step_ids(&model.configuration_rows);
    install_request_from_target_and_rows(
        model,
        target,
        &model.package_rows,
        selected_package_indices,
        configuration_step_ids,
        options,
    )
}

pub fn install_request_from_target_and_rows(
    model: &WizardModel,
    target: &TargetRow,
    package_rows: &[PackageRow],
    selected_package_indices: &[usize],
    configuration_step_ids: Vec<String>,
    options: WizardInstallOptions,
) -> Result<WizardInstallRequest> {
    if !target.writable {
        return Err(FrabbitError::PreflightFailed {
            message: format!(
                "Target resource path is not writable: {}",
                target.path.display()
            ),
        });
    }

    let package_ids = package_ids_for_rows(package_rows, selected_package_indices);
    // A keymap-only install (no package, no configuration step, but a
    // replacement KeymapChoice picked in the dropdown) is a valid run:
    // `execute_setup_operation_with_progress` will skip the empty package
    // pipeline and apply the embedded keymap bytes after backing up the
    // user's reaper-kb.ini. Don't reject it here.
    if package_ids.is_empty()
        && configuration_step_ids.is_empty()
        && matches!(options.keymap_choice, KeymapChoice::PreserveCurrent)
    {
        return Err(FrabbitError::PreflightFailed {
            message:
                "No package, configuration step or KeyMap was selected for installation or update."
                    .to_string(),
        });
    }
    let _osara_selected = package_ids.iter().any(|id| id == PACKAGE_OSARA);
    // A row is "force reinstall" when the user has the box checked but
    // the original detection said the package was already current — i.e.
    // the plan would normally Keep it, but the user explicitly opted in
    // to a re-run. Detected via `original_action == Keep` on a checked
    // row (the toggle helper promotes the displayed `action` to Update
    // in that case, but `original_action` keeps the plan-time decision
    // for exactly this disambiguation).
    let force_reinstall_packages = selected_package_indices
        .iter()
        .filter_map(|index| {
            let row = package_rows.get(*index)?;
            if row.original_action == PlanActionKind::Keep {
                Some(row.package_id.clone())
            } else {
                None
            }
        })
        .collect();

    Ok(WizardInstallRequest {
        resource_path: target.path.clone(),
        package_ids,
        platform: model.platform,
        architecture: target.architecture,
        portable: target.portable,
        target_app_path: Some(target.planned_app_path.clone()),
        dry_run: options.dry_run,
        allow_reaper_running: options.allow_reaper_running,
        stage_unsupported: options.stage_unsupported,
        keymap_choice: options.keymap_choice,
        cache_dir: options.cache_dir.unwrap_or_else(default_cache_dir),
        force_reinstall_packages,
        configuration_step_ids,
        active_locale: model.current_language.clone(),
    })
}

pub fn package_ids_for_indices(model: &WizardModel, indices: &[usize]) -> Vec<String> {
    package_ids_for_rows(&model.package_rows, indices)
}

pub fn package_ids_for_rows(package_rows: &[PackageRow], indices: &[usize]) -> Vec<String> {
    let mut package_ids = Vec::new();
    for index in indices {
        let Some(row) = package_rows.get(*index) else {
            continue;
        };
        if !package_ids.contains(&row.package_id) {
            package_ids.push(row.package_id.clone());
        }
    }
    package_ids
}

pub fn osara_selected_for_rows(package_rows: &[PackageRow], indices: &[usize]) -> bool {
    indices
        .iter()
        .filter_map(|index| package_rows.get(*index))
        .any(|row| row.package_id == PACKAGE_OSARA)
}

pub fn keymap_note(model: &WizardModel, osara_selected: bool, choice: KeymapChoice) -> String {
    if !osara_selected {
        return model.text.packages_keymap_unavailable_note.clone();
    }

    match choice {
        KeymapChoice::PreserveCurrent => model.text.packages_keymap_preserve_note.clone(),
        KeymapChoice::Osara => model.text.packages_keymap_replace_note.clone(),
        _ => model.text.packages_keymap_replace_note.clone(),
    }
}

pub fn review_lines_for_indices(
    model: &WizardModel,
    selected_target_index: Option<usize>,
    selected_package_indices: &[usize],
) -> Vec<String> {
    let target = selected_target_index.and_then(|index| model.target_rows.get(index));
    review_lines_for_target(model, target, selected_package_indices)
}

pub fn review_lines_for_target(
    model: &WizardModel,
    target: Option<&TargetRow>,
    selected_package_indices: &[usize],
) -> Vec<String> {
    review_lines_for_package_rows(
        model,
        target,
        selected_package_indices,
        &model.package_rows,
        &model.notes,
    )
}

pub fn review_lines_for_package_rows(
    model: &WizardModel,
    target: Option<&TargetRow>,
    selected_package_indices: &[usize],
    package_rows: &[PackageRow],
    notes: &[String],
) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(target) = target {
        lines.push(format!(
            "{}: {}",
            model.text.review_target_prefix,
            target.path.display()
        ));
    } else {
        lines.push(model.text.review_no_target.clone());
    }

    let package_ids = package_ids_for_rows(package_rows, selected_package_indices);
    if package_ids.is_empty() {
        lines.push(model.text.review_no_package.clone());
    } else {
        for package_id in package_ids {
            if let Some(package) = package_rows
                .iter()
                .find(|package| package.package_id == package_id)
            {
                lines.push(format!(
                    "{}: {}",
                    package.display_name, package.action_label
                ));
            }
        }
    }

    lines.extend(notes.iter().cloned());
    lines
}

/// Localized display name for a [`KeymapChoice`]. `None` means the choice
/// preserves the user's current keymap (no replacement happens), so there
/// is no replacement name to show.
fn keymap_choice_display_name(choice: KeymapChoice) -> Option<&'static str> {
    match choice {
        KeymapChoice::PreserveCurrent => None,
        KeymapChoice::Osara => Some("OSARA"),
        KeymapChoice::ReaperAccessibleWinUsa | KeymapChoice::ReaperAccessibleMacUsa => {
            Some("ReaperAccessible (USA)")
        }
        KeymapChoice::ReaperAccessibleWinFrf | KeymapChoice::ReaperAccessibleMacFrf => {
            Some("ReaperAccessible (Français France)")
        }
        KeymapChoice::ReaperAccessibleWinFrc | KeymapChoice::ReaperAccessibleMacFrc => {
            Some("ReaperAccessible (Français Canada)")
        }
    }
}

/// Substitute the `{ $name }` placeholder in the template loaded from
/// `wizard-review-keymap-replace-named`. We can't re-invoke Fluent here
/// because the template is pre-resolved into [`WizardText`] at model
/// construction time — and at that point Fluent collapses the placeholder
/// to `{$name}` (no surrounding spaces) when no arg is bound. We accept
/// both forms so the substitution works regardless of which Fluent version
/// resolved the template.
fn keymap_replace_message_named(template: &str, name: &str) -> String {
    template.replace("{ $name }", name).replace("{$name}", name)
}

pub fn build_review_preview_for_package_rows(
    model: &WizardModel,
    target: Option<&TargetRow>,
    selected_package_indices: &[usize],
    package_rows: &[PackageRow],
    notes: &[String],
    keymap_choice: KeymapChoice,
) -> WizardReviewPreview {
    let Some(target) = target else {
        return WizardReviewPreview {
            lines: vec![model.text.review_no_target.clone()],
            can_install: false,
        };
    };

    let mut lines = vec![format!(
        "{}: {}",
        model.text.review_target_prefix,
        target.path.display()
    )];

    // A "keymap-only" install means the user unchecked every package but
    // still picked a replacement KeyMap in the dropdown — that is a valid
    // operation: the embedded keymap bytes will be applied and the
    // pre-existing reaper-kb.ini will be backed up. Without this branch
    // the GUI used to refuse installation with "No package selected".
    let keymap_only = selected_package_indices.is_empty()
        && !matches!(keymap_choice, KeymapChoice::PreserveCurrent);

    let mut can_install = !selected_package_indices.is_empty() || keymap_only;

    // Run the resource-path preflight to surface fatal blockers (read-only
    // target, REAPER currently running, etc.) — those still need to land in
    // the GUI summary so the user knows install is blocked. Successful
    // resource-init details (the long "Create directory…" / "Create file…"
    // list) are now report-only; the GUI just notes that backups will be
    // taken if needed.
    match initialize_resource_path(
        &target.path,
        &ResourceInitOptions {
            dry_run: true,
            portable: target.portable,
            include_extension_support_dirs: target.portable
                || setup_requires_extension_support(
                    &selected_package_indices
                        .iter()
                        .filter_map(|index| package_rows.get(*index))
                        .map(|package| package.package_id.clone())
                        .collect::<Vec<_>>(),
                ),
            allow_reaper_running: false,
            target_app_path: Some(target.planned_app_path.clone()),
        },
    ) {
        Ok(_) => {}
        Err(error) => {
            can_install = false;
            lines.push(format!("{}: {}", model.text.review_preflight_prefix, error));
        }
    }

    lines.push(String::new());
    lines.push(model.text.review_package_heading.clone());
    if selected_package_indices.is_empty() {
        if keymap_only {
            lines.push(model.text.review_keymap_only.clone());
        } else {
            lines.push(model.text.review_no_package.clone());
        }
    } else {
        for index in selected_package_indices {
            if let Some(package) = package_rows.get(*index) {
                lines.push(package.summary.clone());
            }
        }
    }

    // Show the KeyMap block in the review whenever a non-Preserve choice
    // is selected, OR when OSARA is being installed (the OSARA package
    // alone reaches into reaper-kb.ini, so the user must see what will
    // happen to the keymap even when they picked "Preserve"). This covers
    // every case: package + keymap, package alone with OSARA, keymap
    // alone, and OSARA + Preserve.
    let show_keymap_block = keymap_choice_display_name(keymap_choice).is_some()
        || osara_selected_for_rows(package_rows, selected_package_indices);
    if show_keymap_block {
        lines.push(String::new());
        lines.push(model.text.review_keymap_heading.clone());
        lines.push(match keymap_choice_display_name(keymap_choice) {
            None => model.text.review_keymap_preserve.clone(),
            Some(name) => {
                keymap_replace_message_named(&model.text.review_keymap_replace_named, name)
            }
        });
    }

    if !notes.is_empty() {
        lines.push(String::new());
        lines.push(model.text.review_notes_heading.clone());
        lines.extend(notes.iter().cloned());
    }

    WizardReviewPreview { lines, can_install }
}

pub fn package_requires_manual_attention(
    _model: &WizardModel,
    package: &PackageRow,
    _keymap_choice: KeymapChoice,
) -> bool {
    matches!(
        package.action,
        PlanActionKind::Install | PlanActionKind::Update
    ) && package.manual_attention_expected
}

pub fn manual_attention_handling_summary(
    _model: &WizardModel,
    package: &PackageRow,
    _keymap_choice: KeymapChoice,
) -> String {
    package.handling_summary.clone()
}

pub fn preview_manual_instruction_lines(
    model: &WizardModel,
    target: &TargetRow,
    package: &PackageRow,
    keymap_choice: KeymapChoice,
) -> Vec<String> {
    let Ok(kind) = expected_artifact_kind(&package.package_id, model.platform, model.architecture)
    else {
        return Vec::new();
    };
    let instruction = preview_manual_instruction(
        &package.package_id,
        kind,
        &target.path,
        Some(&target.planned_app_path),
        keymap_choice,
    );
    let mut lines = instruction
        .steps
        .into_iter()
        .map(|step| format!("  {step}"))
        .collect::<Vec<_>>();
    lines.extend(
        instruction
            .notes
            .into_iter()
            .map(|note| format!("  Note: {note}")),
    );
    lines
}

pub fn wizard_package_plan_for_target(
    model: &WizardModel,
    target: Option<&TargetRow>,
) -> Result<WizardPackagePlan> {
    wizard_package_plan_for_target_with_available(model, target, &model.available_packages)
}

/// Like `wizard_package_plan_for_target`, but uses an explicit
/// `available_packages` list instead of the one stored in the model. This is
/// what the wizard calls after the GUI's background latest-version fetch
/// completes so the package list can be re-rendered with fresh upstream data
/// without rebuilding the whole model.
pub fn wizard_package_plan_for_target_with_available(
    model: &WizardModel,
    target: Option<&TargetRow>,
    available_packages: &[AvailablePackage],
) -> Result<WizardPackagePlan> {
    let localizer = localizer_from_options(&model.bootstrap_options)?;
    let detections = match target {
        Some(target) => detect_components(&target.path, model.platform)?,
        None => Vec::new(),
    };
    let desired = wizard_desired_package_ids(model.platform);
    let plan = build_install_plan(
        target.map(|target| installation_from_target_row(model, target)),
        &detections,
        &desired,
        available_packages,
    );
    let package_specs = builtin_package_specs(model.platform);
    let host = detect_host_capabilities();
    let mut package_rows = package_rows(
        &localizer,
        &model.text,
        model.platform,
        model.architecture,
        &package_specs,
        &plan.actions,
        &host,
    );

    // Portable + JAWS-for-REAPER scripts: the NSIS package's
    // `RequestExecutionLevel admin` path hard-codes
    // `%APPDATA%\REAPER\UserPlugins\` for the COM bridge DLL, so the
    // REAPER-side helper always lands in the *standard* REAPER folder
    // regardless of the portable target the user picked. Surge XT has
    // the same constraint for a different reason: its vendor installer
    // writes the VST3 bundle to the system VST3 root and the factory
    // data to ProgramData / /Library/Application Support, none of which
    // live inside a portable REAPER folder. Syntherceptor is a third
    // case with the same outcome: it is a system-wide SAPI 5 voice, so
    // its installer writes to Program Files and registers the voice
    // token in HKLM — nothing about it is scoped to a REAPER folder.
    // Mark these rows as unavailable so the checklist disables their
    // checkboxes and each row label carries a localized "(requires
    // standard installation)" indicator — more discoverable than a
    // separate wizard-notes paragraph.
    if target.is_some_and(|target| target.portable) {
        for row in &mut package_rows {
            if row.package_id == PACKAGE_JAWS_SCRIPTS
                || row.package_id == PACKAGE_SURGE_XT
                || row.package_id == PACKAGE_SYNTHERCEPTOR
            {
                mark_row_unavailable(&localizer, row, "wizard-package-row-unavailable-portable");
            }
        }
    }

    let can_install = package_rows.iter().any(|row| {
        row.available_for_target
            && matches!(row.action, PlanActionKind::Install | PlanActionKind::Update)
    });

    Ok(WizardPackagePlan {
        package_rows,
        notes: plan.notes,
        can_install,
    })
}

/// Mark `row` as unavailable: force-uncheck it, record the localized reason,
/// and append a localized "(not available: <reason>)" indicator to the row
/// summary so the indicator shows up in the package CheckListBox label.
///
/// Also flips the row's displayed action to `Keep` (mirroring what the
/// auto-untick path in [`package_rows`] does for non-recommended Install/
/// Update rows). Without this, an Install/Update row that becomes unavailable
/// — e.g. JAWS-for-REAPER scripts on a portable target — would still read
/// "Will be installed" / "Update available" while sitting unticked and disabled.
/// `original_action` is preserved so the row can revert to its plan-time
/// intent if the unavailability is later lifted.
fn mark_row_unavailable(localizer: &Localizer, row: &mut PackageRow, reason_key: &str) {
    let reason = localizer.text(reason_key).value;
    row.available_for_target = false;
    row.selected = false;
    row.action = PlanActionKind::Keep;
    row.action_label = action_label_for_row(localizer, PlanActionKind::Keep, row.original_action);
    let summary = localizer
        .format(
            "wizard-package-row",
            &[
                ("package", row.display_name.as_str()),
                ("action", row.action_label.as_str()),
                ("installed", row.installed_version.as_str()),
                ("available", row.available_version.as_str()),
            ],
        )
        .value;
    let indicator = localizer
        .format(
            "wizard-package-row-unavailable-suffix",
            &[("reason", reason.as_str())],
        )
        .value;
    row.summary = format!("{summary} {indicator}");
    row.unavailability_reason = Some(reason);
}

/// Recompute a `PackageRow`'s `action`, `action_label`, `summary`, and
/// `selected` fields to match a new checkbox state. Used by the wizard's
/// CheckListBox toggle handler so the visible "Install/Update/Keep" label
/// follows what the user just clicked. Returns the freshly-formatted
/// summary so the caller can also push it into the CheckListBox label.
pub fn apply_checkbox_state_to_package_row(
    model: &WizardModel,
    row: &mut PackageRow,
    checked: bool,
) -> Result<String> {
    let localizer = localizer_from_options(&model.bootstrap_options)?;
    let new_action = if checked {
        // Originally-not-installed packages stay "Install" when re-checked;
        // anything else means the package is on disk, so re-checking it
        // means "Update" (re-stage the latest known upstream version).
        match row.original_action {
            PlanActionKind::Install => PlanActionKind::Install,
            _ => PlanActionKind::Update,
        }
    } else {
        PlanActionKind::Keep
    };
    let same_version =
        !row.installed_version.is_empty() && row.installed_version == row.available_version;
    let (action_label, summary) = if matches!(new_action, PlanActionKind::Update) && same_version {
        // The user checked a package that is already at the latest version:
        // that's a reinstall of the same version, not an update. Say
        // "Reinstall" and drop the redundant "you have X, latest is X".
        let label = localizer.text("action-reinstall").value;
        let summary = localizer
            .format(
                "wizard-package-row-reinstall",
                &[
                    ("package", row.display_name.as_str()),
                    ("action", label.as_str()),
                    ("version", row.installed_version.as_str()),
                ],
            )
            .value;
        (label, summary)
    } else {
        let label = action_label_for_row(&localizer, new_action, row.original_action);
        let summary = localizer
            .format(
                "wizard-package-row",
                &[
                    ("package", row.display_name.as_str()),
                    ("action", label.as_str()),
                    ("installed", row.installed_version.as_str()),
                    ("available", row.available_version.as_str()),
                ],
            )
            .value;
        (label, summary)
    };
    row.action = new_action;
    row.action_label = action_label;
    row.summary = summary.clone();
    row.selected = checked;
    Ok(summary)
}

/// Localized package display name for `package_id`, falling back to the raw id
/// when no Fluent key is available. Used by the version-check progress log.
pub fn localized_package_display_name(localizer: &Localizer, package_id: &str) -> String {
    let key = format!("package-{package_id}");
    let text = localizer.text(&key);
    if text.missing {
        package_id.to_string()
    } else {
        text.value
    }
}

/// List of package ids the wizard cares about for a given platform — exposed
/// so the GUI can iterate them without duplicating builtin_package_specs.
/// Host-conditional packages (e.g. JAWS-for-REAPER scripts) are filtered out
/// when the corresponding host facility isn't available.
pub fn wizard_desired_package_ids(platform: Platform) -> Vec<String> {
    wizard_desired_package_ids_for_host(platform, &detect_host_capabilities())
}

/// Same as [`wizard_desired_package_ids`] but with an explicit host snapshot,
/// so tests can pin "JAWS detected"/"JAWS missing" without touching the real
/// filesystem.
pub fn wizard_desired_package_ids_for_host(
    platform: Platform,
    host: &HostCapabilities,
) -> Vec<String> {
    builtin_package_specs(platform)
        .into_iter()
        .filter(|spec| host_supports_package(spec, host))
        .map(|spec| spec.id)
        .collect()
}

pub fn custom_portable_target_row(model: &WizardModel, path: PathBuf, selected: bool) -> TargetRow {
    let writable = is_probably_writable(&path);
    let writable_text = if writable {
        model.text.common_yes.clone()
    } else {
        model.text.common_no.clone()
    };
    let app_path = portable_reaper_app_path(model.platform, &path);
    let version = app_path
        .as_ref()
        .and_then(|path| file_version(path).ok().flatten());
    let version_text = version
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_else(|| unknown_version_text(model));
    TargetRow {
        label: format!(
            "{}: {}",
            model.text.target_custom_portable_label,
            path.display()
        ),
        details: format!(
            "{}: {}\n{}: {}\n{}: {}\n{}: {}\n{}",
            model.text.target_custom_portable_app_path_label,
            app_path
                .as_ref()
                .unwrap_or(&default_portable_reaper_app_path(model.platform, &path))
                .display(),
            model.text.target_custom_portable_path_label,
            path.display(),
            model.text.target_custom_portable_version_label,
            version_text,
            model.text.target_custom_portable_writable_label,
            writable_text,
            model.text.target_custom_portable_note
        ),
        app_path: app_path.clone(),
        planned_app_path: app_path
            .clone()
            .unwrap_or_else(|| default_portable_reaper_app_path(model.platform, &path)),
        path,
        version,
        portable: true,
        selected,
        writable,
        // Probe the portable target's REAPER binary if it exists on disk;
        // otherwise inherit the host arch (the user is staging a fresh
        // portable, so the upcoming install will land a host-arch REAPER).
        architecture: app_path
            .as_deref()
            .map(probe_executable_architecture)
            .unwrap_or_else(Architecture::current),
    }
}

pub fn refreshed_target_row(model: &WizardModel, target: &TargetRow) -> TargetRow {
    if target.portable {
        return custom_portable_target_row(model, target.path.clone(), target.selected);
    }

    // Re-probe the target binary's architecture instead of inheriting the
    // host arch — `target.architecture` may be stale if the user swapped
    // REAPER builds (Intel ↔ Apple Silicon, x64 ↔ ARM) under the same
    // install path between wizard launches.
    let probed_architecture = probe_executable_architecture(&target.planned_app_path);
    let installation = Installation {
        kind: InstallationKind::Standard,
        platform: model.platform,
        app_path: target.planned_app_path.clone(),
        resource_path: target.path.clone(),
        version: file_version(&target.planned_app_path).ok().flatten(),
        architecture: Some(probed_architecture),
        writable: is_probably_writable(&target.path),
        confidence: Confidence::Medium,
        evidence: Vec::new(),
    };

    match localizer_from_options(&model.bootstrap_options) {
        Ok(localizer) => target_row(&localizer, &installation, target.selected),
        Err(_) => TargetRow {
            label: target.label.clone(),
            details: target.details.clone(),
            app_path: installation
                .app_path
                .exists()
                .then(|| installation.app_path.clone()),
            planned_app_path: installation.app_path.clone(),
            path: installation.resource_path.clone(),
            version: installation.version.clone(),
            portable: false,
            selected: target.selected,
            writable: installation.writable,
            architecture: probed_architecture,
        },
    }
}

fn installation_from_target_row(model: &WizardModel, target: &TargetRow) -> Installation {
    Installation {
        kind: if target.portable {
            InstallationKind::Portable
        } else {
            InstallationKind::Standard
        },
        platform: model.platform,
        app_path: target.planned_app_path.clone(),
        resource_path: target.path.clone(),
        version: target.version.clone(),
        architecture: Some(target.architecture),
        writable: target.writable,
        confidence: Confidence::Medium,
        evidence: Vec::new(),
    }
}

fn portable_reaper_app_path(platform: Platform, resource_path: &Path) -> Option<PathBuf> {
    match platform {
        Platform::Windows => {
            let app_path = resource_path.join("reaper.exe");
            app_path.is_file().then_some(app_path)
        }
        Platform::MacOs => fs::read_dir(resource_path)
            .ok()?
            .filter_map(std::result::Result::ok)
            .map(|entry| entry.path())
            .find(|path| {
                path.extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
                    && path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name.to_ascii_lowercase().contains("reaper"))
            }),
    }
}

fn default_portable_reaper_app_path(platform: Platform, resource_path: &Path) -> PathBuf {
    match platform {
        Platform::Windows => resource_path.join("reaper.exe"),
        Platform::MacOs => resource_path.join("REAPER.app"),
    }
}

pub fn execute_wizard_install(request: WizardInstallRequest) -> Result<SetupReport> {
    execute_wizard_install_with_progress(request, &frabbit_core::progress::ProgressReporter::noop())
}

/// Like [`execute_wizard_install`] but threads a [`ProgressReporter`]
/// through to the core setup pipeline so the wizard's progress page can
/// render a live status bar. The plain [`execute_wizard_install`]
/// delegates here with a [`ProgressReporter::noop`].
///
/// [`ProgressReporter`]: frabbit_core::progress::ProgressReporter
/// [`ProgressReporter::noop`]: frabbit_core::progress::ProgressReporter::noop
pub fn execute_wizard_install_with_progress(
    request: WizardInstallRequest,
    progress: &frabbit_core::progress::ProgressReporter,
) -> Result<SetupReport> {
    frabbit_core::setup::execute_setup_operation_with_progress(
        &request.resource_path,
        &request.package_ids,
        request.platform,
        request.architecture,
        &request.cache_dir,
        &SetupOptions {
            dry_run: request.dry_run,
            portable: request.portable,
            allow_reaper_running: request.allow_reaper_running,
            stage_unsupported: request.stage_unsupported,
            keymap_choice: request.keymap_choice,
            target_app_path: request.target_app_path.clone(),
            lock_path: None,
            force_reinstall_packages: request.force_reinstall_packages.clone(),
            configuration_step_ids: request.configuration_step_ids.clone(),
            active_locale: request.active_locale.clone(),
        },
        progress,
    )
}

pub fn run_wizard_self_update_check() -> Result<SelfUpdateCheckReport> {
    let platform = Platform::current().ok_or(FrabbitError::UnsupportedPlatform)?;
    // Ask for whichever asset this install can actually apply: the zipped
    // `.app` when macOS launched us from `Frabbit.app`, the bare executable
    // otherwise (Windows, and a macOS binary run outside a bundle).
    let preferred_kind = if frabbit_platform::current_app_bundle().is_some() {
        SelfUpdateAssetKind::AppBundle
    } else {
        SelfUpdateAssetKind::Executable
    };
    check_self_update_for(platform, DEFAULT_SELF_UPDATE_MANIFEST_URL, preferred_kind)
}

pub fn format_self_update_check_summary(
    localizer: &Localizer,
    report: &SelfUpdateCheckReport,
) -> String {
    let current = report.current_version.to_string();
    let latest = report.latest_version.to_string();
    if report.update_available {
        localizer
            .format(
                "self-update-status-update-available",
                &[
                    ("current", current.as_str()),
                    ("latest", latest.as_str()),
                    ("channel", report.channel.as_str()),
                ],
            )
            .value
    } else {
        localizer
            .format(
                "self-update-status-up-to-date",
                &[
                    ("current", current.as_str()),
                    ("channel", report.channel.as_str()),
                ],
            )
            .value
    }
}

pub fn wizard_outcome_report_from_success(
    model: &WizardModel,
    request: &WizardInstallRequest,
    report: &SetupReport,
) -> WizardOutcomeReport {
    let summary = summarize_setup_report(model, report, request.keymap_choice);
    WizardOutcomeReport {
        status: WizardOutcomeStatus::Success,
        resource_path: report.resource_path.clone(),
        target_app_path: request.target_app_path.clone(),
        package_ids: request.package_ids.clone(),
        platform: request.platform,
        architecture: request.architecture,
        portable: request.portable,
        dry_run: request.dry_run,
        allow_reaper_running: request.allow_reaper_running,
        stage_unsupported: request.stage_unsupported,
        cache_dir: request.cache_dir.clone(),
        keymap_choice: request.keymap_choice,
        status_line: summary.status_line,
        detail_lines: summary.detail_lines,
        error_message: None,
        setup_report: Some(report.clone()),
    }
}

pub fn summarize_wizard_error(
    model: &WizardModel,
    request: &WizardInstallRequest,
    error: &FrabbitError,
) -> WizardInstallSummary {
    let localizer = localizer_from_options(&model.bootstrap_options).ok();
    let selected_packages = if request.package_ids.is_empty() {
        model.text.review_no_package.clone()
    } else {
        request
            .package_ids
            .iter()
            .map(|package_id| package_display_name(model, package_id))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut detail_lines = vec![
        format_localized_message(
            localizer.as_ref(),
            "wizard-summary-target",
            &[("path", request.resource_path.display().to_string())],
            format!("Target: {}", request.resource_path.display()),
        ),
        format_localized_message(
            localizer.as_ref(),
            "wizard-summary-portable",
            &[(
                "value",
                if request.portable {
                    model.text.common_yes.clone()
                } else {
                    model.text.common_no.clone()
                },
            )],
            format!(
                "Portable target: {}",
                if request.portable {
                    &model.text.common_yes
                } else {
                    &model.text.common_no
                }
            ),
        ),
        format_localized_message(
            localizer.as_ref(),
            "wizard-summary-dry-run",
            &[(
                "value",
                if request.dry_run {
                    model.text.common_yes.clone()
                } else {
                    model.text.common_no.clone()
                },
            )],
            format!(
                "Dry run: {}",
                if request.dry_run {
                    &model.text.common_yes
                } else {
                    &model.text.common_no
                }
            ),
        ),
        format_localized_message(
            localizer.as_ref(),
            "wizard-summary-packages-selected",
            &[("packages", selected_packages.clone())],
            format!("Packages selected: {selected_packages}"),
        ),
        format_localized_message(
            localizer.as_ref(),
            "wizard-summary-cache",
            &[("path", request.cache_dir.display().to_string())],
            format!("Cache: {}", request.cache_dir.display()),
        ),
    ];

    if let Some(target_app_path) = &request.target_app_path {
        detail_lines.push(format_localized_message(
            localizer.as_ref(),
            "wizard-summary-planned-app",
            &[("path", target_app_path.display().to_string())],
            format!("Planned app path: {}", target_app_path.display()),
        ));
    }

    if request
        .package_ids
        .iter()
        .any(|package_id| package_id == PACKAGE_OSARA)
    {
        detail_lines.push(model.text.review_keymap_heading.clone());
        detail_lines.push(match keymap_choice_display_name(request.keymap_choice) {
            None => model.text.review_keymap_preserve.clone(),
            Some(name) => {
                keymap_replace_message_named(&model.text.review_keymap_replace_named, name)
            }
        });
    }

    // Failures FRABBIT can name get a localized, actionable sentence;
    // everything else keeps falling back to the error's technical text,
    // exactly as before.
    let error_text = localized_install_error_message(localizer.as_ref(), error)
        .unwrap_or_else(|| error.to_string());
    detail_lines.push(format_localized_message(
        localizer.as_ref(),
        "wizard-summary-error",
        &[("message", error_text.clone())],
        format!("Error: {error_text}"),
    ));

    WizardInstallSummary {
        status_line: model.text.done_status_error.clone(),
        detail_lines,
    }
}

pub fn wizard_outcome_report_from_error(
    model: &WizardModel,
    request: &WizardInstallRequest,
    error: &FrabbitError,
) -> WizardOutcomeReport {
    let summary = summarize_wizard_error(model, request, error);
    WizardOutcomeReport {
        status: WizardOutcomeStatus::Error,
        resource_path: request.resource_path.clone(),
        target_app_path: request.target_app_path.clone(),
        package_ids: request.package_ids.clone(),
        platform: request.platform,
        architecture: request.architecture,
        portable: request.portable,
        dry_run: request.dry_run,
        allow_reaper_running: request.allow_reaper_running,
        stage_unsupported: request.stage_unsupported,
        cache_dir: request.cache_dir.clone(),
        keymap_choice: request.keymap_choice,
        status_line: summary.status_line,
        detail_lines: summary.detail_lines,
        error_message: Some(error.to_string()),
        setup_report: None,
    }
}

pub fn save_wizard_outcome_report(report: &WizardOutcomeReport) -> Result<PathBuf> {
    let json_path = default_report_path(&report.resource_path, "setup");
    let saved = save_json_and_text_reports(&json_path, report)?;
    Ok(saved.text_path)
}

pub fn save_wizard_setup_report(report: &SetupReport) -> Result<PathBuf> {
    let json_path = default_report_path(&report.resource_path, "setup");
    let saved = save_json_and_text_reports(&json_path, report)?;
    Ok(saved.text_path)
}

pub fn summarize_setup_report(
    model: &WizardModel,
    report: &SetupReport,
    keymap_choice: KeymapChoice,
) -> WizardInstallSummary {
    let localizer = localizer_from_options(&model.bootstrap_options).ok();
    let created_resources = report
        .resource_init
        .actions
        .iter()
        .filter(|action| action.action == ResourceInitActionKind::Created)
        .count();
    let installed_or_checked = report
        .package_operation
        .items
        .iter()
        .filter(|item| item.status == PackageOperationStatus::InstalledOrChecked)
        .count();
    let skipped_current = report
        .package_operation
        .items
        .iter()
        .filter(|item| item.status == PackageOperationStatus::SkippedCurrent)
        .count();
    let manual_items = report
        .package_operation
        .items
        .iter()
        .filter(|item| matches!(item.status, PackageOperationStatus::DeferredUnattended))
        .count();
    let failed_items = report
        .package_operation
        .items
        .iter()
        .filter(|item| matches!(item.status, PackageOperationStatus::Failed))
        .count();

    let architecture_label = architecture_label_for_summary(model.architecture);
    let mut detail_lines = vec![
        format_localized_message(
            localizer.as_ref(),
            "wizard-summary-target",
            &[("path", report.resource_path.display().to_string())],
            format!("Target: {}", report.resource_path.display()),
        ),
        format_localized_message(
            localizer.as_ref(),
            "wizard-summary-architecture",
            &[("architecture", architecture_label.clone())],
            format!("Architecture: {architecture_label}"),
        ),
        format_localized_message(
            localizer.as_ref(),
            "wizard-summary-dry-run",
            &[(
                "value",
                if report.dry_run {
                    model.text.common_yes.clone()
                } else {
                    model.text.common_no.clone()
                },
            )],
            format!(
                "Dry run: {}",
                if report.dry_run {
                    &model.text.common_yes
                } else {
                    &model.text.common_no
                }
            ),
        ),
        format_localized_message(
            localizer.as_ref(),
            "wizard-summary-resource-items-created",
            &[("count", created_resources.to_string())],
            format!("Resource items created: {created_resources}"),
        ),
        format_localized_message(
            localizer.as_ref(),
            "wizard-summary-packages-installed-or-checked",
            &[("count", installed_or_checked.to_string())],
            format!("Packages installed or checked: {installed_or_checked}"),
        ),
        format_localized_message(
            localizer.as_ref(),
            "wizard-summary-packages-current",
            &[("count", skipped_current.to_string())],
            format!("Packages already current: {skipped_current}"),
        ),
        format_localized_message(
            localizer.as_ref(),
            "wizard-summary-packages-manual",
            &[("count", manual_items.to_string())],
            format!("Packages requiring manual attention: {manual_items}"),
        ),
    ];

    // Only surface the failure count when there is one, so a clean run's
    // summary isn't cluttered with a "0 failed" line.
    if failed_items > 0 {
        detail_lines.push(format_localized_message(
            localizer.as_ref(),
            "wizard-summary-packages-failed",
            &[("count", failed_items.to_string())],
            format!("Packages that failed to install: {failed_items}"),
        ));
    }

    if let Some(install_report) = &report.package_operation.install_report {
        let backup_paths = install_report
            .actions
            .iter()
            .filter_map(|action| action.backup_path.as_ref())
            .collect::<Vec<_>>();
        if !backup_paths.is_empty()
            || install_report.receipt_backup_path.is_some()
            || install_report.backup_manifest_path.is_some()
        {
            detail_lines.push(format_localized_message(
                localizer.as_ref(),
                "wizard-summary-backup-files-created",
                &[("count", backup_paths.len().to_string())],
                format!("Backup files created: {}", backup_paths.len()),
            ));
            for path in backup_paths {
                detail_lines.push(format_localized_message(
                    localizer.as_ref(),
                    "wizard-summary-backup-file",
                    &[("path", path.display().to_string())],
                    format!("Backup file: {}", path.display()),
                ));
            }
            if let Some(path) = &install_report.receipt_backup_path {
                detail_lines.push(format_localized_message(
                    localizer.as_ref(),
                    "wizard-summary-receipt-backup",
                    &[("path", path.display().to_string())],
                    format!("Receipt backup: {}", path.display()),
                ));
            }
            if let Some(path) = &install_report.backup_manifest_path {
                detail_lines.push(format_localized_message(
                    localizer.as_ref(),
                    "wizard-summary-backup-manifest",
                    &[("path", path.display().to_string())],
                    format!("Backup manifest: {}", path.display()),
                ));
            }
        }
    }

    let item_backup_paths = report
        .package_operation
        .items
        .iter()
        .flat_map(|item| item.backup_paths.iter())
        .collect::<Vec<_>>();
    let item_backup_manifest_paths = report
        .package_operation
        .items
        .iter()
        .filter_map(|item| item.backup_manifest_path.as_ref())
        .collect::<Vec<_>>();
    let package_receipt_backup_path = report.package_operation.receipt_backup_path.as_ref();
    let package_receipt_backup_manifest_path = report
        .package_operation
        .receipt_backup_manifest_path
        .as_ref();
    if report.package_operation.install_report.is_none()
        && (!item_backup_paths.is_empty()
            || !item_backup_manifest_paths.is_empty()
            || package_receipt_backup_path.is_some()
            || package_receipt_backup_manifest_path.is_some())
    {
        detail_lines.push(format_localized_message(
            localizer.as_ref(),
            "wizard-summary-backup-files-created",
            &[(
                "count",
                (item_backup_paths.len() + usize::from(package_receipt_backup_path.is_some()))
                    .to_string(),
            )],
            format!(
                "Backup files created: {}",
                item_backup_paths.len() + usize::from(package_receipt_backup_path.is_some())
            ),
        ));
    }
    for path in item_backup_paths {
        detail_lines.push(format_localized_message(
            localizer.as_ref(),
            "wizard-summary-backup-file",
            &[("path", path.display().to_string())],
            format!("Backup file: {}", path.display()),
        ));
    }
    for path in item_backup_manifest_paths {
        detail_lines.push(format_localized_message(
            localizer.as_ref(),
            "wizard-summary-backup-manifest",
            &[("path", path.display().to_string())],
            format!("Backup manifest: {}", path.display()),
        ));
    }
    if let Some(path) = package_receipt_backup_path {
        detail_lines.push(format_localized_message(
            localizer.as_ref(),
            "wizard-summary-receipt-backup",
            &[("path", path.display().to_string())],
            format!("Receipt backup: {}", path.display()),
        ));
    }
    if let Some(path) = package_receipt_backup_manifest_path {
        detail_lines.push(format_localized_message(
            localizer.as_ref(),
            "wizard-summary-backup-manifest",
            &[("path", path.display().to_string())],
            format!("Backup manifest: {}", path.display()),
        ));
    }

    for item in &report.package_operation.items {
        let package_name = package_display_name(model, &item.package_id);
        let localized_message = localizer
            .as_ref()
            .map(|localizer| {
                localized_package_operation_message(localizer, &item.message_code, &item.message)
            })
            .unwrap_or_else(|| item.message.clone());
        detail_lines.push(format_localized_message(
            localizer.as_ref(),
            "wizard-summary-package-message",
            &[
                ("package", package_name.clone()),
                ("message", localized_message.clone()),
            ],
            format!("{package_name}: {localized_message}"),
        ));
        let plan_action_label = action_label_for_summary(localizer.as_ref(), item.plan_action);
        detail_lines.push(format_localized_message(
            localizer.as_ref(),
            "wizard-summary-package-plan-action",
            &[("action", plan_action_label.clone())],
            format!("  Plan action: {plan_action_label}"),
        ));
        let status_label = status_label_for_summary(localizer.as_ref(), item.status);
        detail_lines.push(format_localized_message(
            localizer.as_ref(),
            "wizard-summary-package-status",
            &[("status", status_label.clone())],
            format!("  Status: {status_label}"),
        ));
        // Surface the installed version so users can confirm the install
        // landed without having to scroll through the install report. The
        // artifact descriptor's version is what FRABBIT chose to install (and,
        // for an InstalledOrChecked status, what now lives on disk per the
        // receipt the operation pipeline just wrote).
        if matches!(
            item.status,
            PackageOperationStatus::InstalledOrChecked | PackageOperationStatus::SkippedCurrent
        ) {
            let installed_version = item.artifact.version.to_string();
            detail_lines.push(format_localized_message(
                localizer.as_ref(),
                "wizard-summary-package-installed-version",
                &[("version", installed_version.clone())],
                format!("  Installed version: {installed_version}"),
            ));
        }
        if let Some(plan) = &item.planned_execution {
            detail_lines.push(format_localized_message(
                localizer.as_ref(),
                "wizard-summary-planned-execution-title",
                &[],
                "Planned unattended execution:".to_string(),
            ));
            let runner = planned_execution_runner_label(localizer.as_ref(), plan.kind);
            detail_lines.push(format_localized_message(
                localizer.as_ref(),
                "wizard-summary-planned-execution-runner",
                &[("runner", runner.clone())],
                format!("  Runner: {runner}"),
            ));
            detail_lines.push(format_localized_message(
                localizer.as_ref(),
                "wizard-summary-planned-execution-artifact",
                &[("artifact", plan.artifact_location.clone())],
                format!("  Artifact: {}", plan.artifact_location),
            ));
            if let Some(program) = &plan.program {
                detail_lines.push(format_localized_message(
                    localizer.as_ref(),
                    "wizard-summary-planned-execution-program",
                    &[("program", program.clone())],
                    format!("  Program: {program}"),
                ));
            }
            if !plan.arguments.is_empty() {
                let arguments = plan.arguments.join(" ");
                detail_lines.push(format_localized_message(
                    localizer.as_ref(),
                    "wizard-summary-planned-execution-arguments",
                    &[("arguments", arguments.clone())],
                    format!("  Arguments: {arguments}"),
                ));
            }
            if let Some(path) = &plan.working_directory {
                detail_lines.push(format_localized_message(
                    localizer.as_ref(),
                    "wizard-summary-planned-execution-working-directory",
                    &[("path", path.display().to_string())],
                    format!("  Working directory: {}", path.display()),
                ));
            }
            detail_lines.extend(plan.verification_paths.iter().map(|path| {
                format_localized_message(
                    localizer.as_ref(),
                    "wizard-summary-planned-execution-verify",
                    &[("path", path.display().to_string())],
                    format!("  Verify: {}", path.display()),
                )
            }));
        }
        if let Some(manual) = &item.manual_instruction {
            detail_lines.push(format_localized_message(
                localizer.as_ref(),
                "wizard-summary-manual-title",
                &[("title", manual.title.clone())],
                format!("{}:", manual.title),
            ));
            detail_lines.extend(manual.steps.iter().map(|step| {
                format_localized_message(
                    localizer.as_ref(),
                    "wizard-summary-manual-step",
                    &[("step", step.clone())],
                    format!("  {step}"),
                )
            }));
            detail_lines.extend(manual.notes.iter().map(|note| {
                format_localized_message(
                    localizer.as_ref(),
                    "wizard-summary-manual-note",
                    &[("note", note.clone())],
                    format!("  Note: {note}"),
                )
            }));
        }
    }

    for step_report in &report.configuration_steps {
        let step_name = localized_configuration_step_name(localizer.as_ref(), &step_report.step_id);
        let localized_message = localizer
            .as_ref()
            .map(|localizer| {
                localized_configuration_message(
                    localizer,
                    &step_report.message_code,
                    &step_report.message,
                )
            })
            .unwrap_or_else(|| step_report.message.clone());
        detail_lines.push(format_localized_message(
            localizer.as_ref(),
            "wizard-summary-configuration-message",
            &[
                ("step", step_name.clone()),
                ("message", localized_message.clone()),
            ],
            format!("{step_name}: {localized_message}"),
        ));
        let status_label =
            configuration_status_label_for_summary(localizer.as_ref(), step_report.status);
        detail_lines.push(format_localized_message(
            localizer.as_ref(),
            "wizard-summary-configuration-status",
            &[("status", status_label.clone())],
            format!("  Status: {status_label}"),
        ));
    }

    // If a replacement KeyMap was applied, mention it in the Done summary
    // so the user sees the keymap-only install actually did something.
    if let Some(name) = keymap_choice_display_name(keymap_choice) {
        detail_lines.push(format_localized_message(
            localizer.as_ref(),
            "wizard-summary-keymap-installed",
            &[("name", name.to_string())],
            format!("KeyMap installed: {name}"),
        ));
    }

    // Build the always-visible status line. When one or more packages
    // failed, lead with that — it's the critical thing a screen-reader
    // user needs to hear first, and it must never be masked by a cheery
    // "Finished" headline.
    let keymap_name = keymap_choice_display_name(keymap_choice);
    if failed_items > 0 {
        let status_line = format_localized_message(
            localizer.as_ref(),
            "wizard-summary-status-finished-with-failures",
            &[
                ("failed", failed_items.to_string()),
                ("installed", installed_or_checked.to_string()),
            ],
            format!(
                "Finished with errors: {failed_items} package(s) were NOT installed, {installed_or_checked} installed or checked. See the per-package details below."
            ),
        );
        return WizardInstallSummary {
            status_line,
            detail_lines,
        };
    }
    let status_line = match (installed_or_checked, keymap_name) {
        // Keymap-only install (no packages touched).
        (0, Some(name)) => format_localized_message(
            localizer.as_ref(),
            "wizard-summary-status-finished-keymap-only",
            &[("name", name.to_string())],
            format!("Finished. KeyMap {name} applied."),
        ),
        // Packages installed AND a keymap applied.
        (_, Some(name)) => format_localized_message(
            localizer.as_ref(),
            "wizard-summary-status-finished-with-keymap",
            &[
                ("installed", installed_or_checked.to_string()),
                ("manual", manual_items.to_string()),
                ("name", name.to_string()),
            ],
            format!(
                "Finished. {installed_or_checked} package item(s) installed or checked and KeyMap {name} applied; {manual_items} require manual attention."
            ),
        ),
        // Packages only (no keymap change). Existing message unchanged.
        (_, None) => format_localized_message(
            localizer.as_ref(),
            "wizard-summary-status-finished",
            &[
                ("installed", installed_or_checked.to_string()),
                ("manual", manual_items.to_string()),
            ],
            format!(
                "Finished. {installed_or_checked} package item(s) installed or checked; {manual_items} require manual attention."
            ),
        ),
    };

    WizardInstallSummary {
        status_line,
        detail_lines,
    }
}

fn format_localized_message(
    localizer: Option<&Localizer>,
    id: &str,
    args: &[(&str, String)],
    fallback: String,
) -> String {
    let Some(localizer) = localizer else {
        return fallback;
    };
    let borrowed_args = args
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect::<Vec<_>>();
    localizer.format(id, &borrowed_args).value
}

/// Map the install failures FRABBIT can name onto a localized, actionable
/// sentence for the wizard's error summary. Returns `None` for every other
/// error, which then keeps surfacing its technical text unchanged.
///
/// The cancelled-elevation wording differs per platform: macOS asks for an
/// administrator password, while Windows raises a consent prompt and can
/// avoid elevation altogether with a portable REAPER target.
fn localized_install_error_message(
    localizer: Option<&Localizer>,
    error: &FrabbitError,
) -> Option<String> {
    match error {
        FrabbitError::UserCancelledElevation { .. } => {
            let (id, fallback) = if cfg!(target_os = "macos") {
                (
                    "error-elevation-cancelled-macos",
                    "Administrator authorization was declined or cancelled, so the packages that need administrator rights were not installed. Re-run the installation and enter your administrator password when macOS asks for it. See the per-package details for exactly what was and wasn't installed.",
                )
            } else {
                (
                    "error-elevation-cancelled-windows",
                    "The administrator approval prompt was declined or cancelled, so the packages that need administrator rights were not installed. Re-run and approve the prompt, or pick a portable REAPER target, which needs no elevation. See the per-package details for exactly what was and wasn't installed.",
                )
            };
            Some(format_localized_message(
                localizer,
                id,
                &[],
                fallback.to_string(),
            ))
        }
        FrabbitError::PkgInstallerFailed { exit_code, .. } => {
            let code = match exit_code {
                Some(exit_code) => exit_code.to_string(),
                None => format_localized_message(
                    localizer,
                    "error-exit-code-unknown",
                    &[],
                    "unknown".to_string(),
                ),
            };
            Some(format_localized_message(
                localizer,
                "error-pkg-installer-failed",
                &[("code", code.clone())],
                format!(
                    "The macOS installer stopped on an error (code {code}). The installation may be incomplete. The report saved under the FRABBIT/logs folder has the details."
                ),
            ))
        }
        FrabbitError::AppBundleInstallFailed { destination, .. } => {
            let destination = destination.display().to_string();
            Some(format_localized_message(
                localizer,
                "error-app-bundle-install-failed",
                &[("destination", destination.clone())],
                format!(
                    "The application could not be installed into {destination}. Check that you can write to that folder and that no existing copy is locked, then re-run the installation."
                ),
            ))
        }
        _ => None,
    }
}

fn planned_execution_runner_label(
    localizer: Option<&Localizer>,
    kind: PlannedExecutionKind,
) -> String {
    let (id, fallback) = match kind {
        PlannedExecutionKind::LaunchInstallerExecutable => (
            "wizard-planned-runner-launch-installer",
            "Launch installer executable",
        ),
        PlannedExecutionKind::ExtractArchiveAndRunInstaller => (
            "wizard-planned-runner-extract-archive",
            "Extract archive and run contained installer",
        ),
        PlannedExecutionKind::ExtractArchiveAndCopyOsaraAssets => (
            "wizard-planned-runner-extract-archive-copy-osara",
            "Extract archive and copy OSARA installer assets",
        ),
        PlannedExecutionKind::MountDiskImageAndRunInstaller => (
            "wizard-planned-runner-mount-disk-image",
            "Mount disk image and run contained installer",
        ),
        PlannedExecutionKind::MountDiskImageAndCopyAppBundle => (
            "wizard-planned-runner-mount-disk-image-copy-app",
            "Mount disk image and copy contained app bundle",
        ),
        PlannedExecutionKind::MountDiskImageAndRunPkgInstaller => (
            "wizard-planned-runner-mount-disk-image-run-pkg",
            "Mount disk image and run contained pkg installer",
        ),
    };
    localizer
        .map(|localizer| localizer.text(id).value)
        .unwrap_or_else(|| fallback.to_string())
}

/// Localized "Install / Update / Keep" label resolver scoped to the saved
/// summary report. Mirrors the wizard's `action_label` but works against an
/// `Option<&Localizer>` so the summarizer can degrade gracefully when no
/// localizer is available.
fn action_label_for_summary(localizer: Option<&Localizer>, action: PlanActionKind) -> String {
    let (id, fallback) = match action {
        PlanActionKind::Install => ("action-install", "Install"),
        PlanActionKind::Update => ("action-update", "Update"),
        PlanActionKind::Keep => ("action-keep", "Keep"),
    };
    localizer
        .map(|localizer| localizer.text(id).value)
        .unwrap_or_else(|| fallback.to_string())
}

/// Localized status-label resolver for `PackageOperationStatus` values
/// surfaced by the saved summary report.
fn status_label_for_summary(
    localizer: Option<&Localizer>,
    status: PackageOperationStatus,
) -> String {
    let (id, fallback) = match status {
        PackageOperationStatus::InstalledOrChecked => {
            ("status-installed-or-checked", "Installed or checked")
        }
        PackageOperationStatus::PlannedUnattended => {
            ("status-planned-unattended", "Planned unattended")
        }
        PackageOperationStatus::DeferredUnattended => {
            ("status-deferred-unattended", "Deferred unattended")
        }
        PackageOperationStatus::SkippedCurrent => {
            ("status-skipped-current", "Skipped (already current)")
        }
        PackageOperationStatus::Failed => ("status-failed", "Failed — not installed"),
    };
    localizer
        .map(|localizer| localizer.text(id).value)
        .unwrap_or_else(|| fallback.to_string())
}

/// Translate a [`frabbit_core::operation::PackageOperationMessage`] into a
/// localized sentence using Fluent. Falls back to the message's English
/// form (`fallback_english`) when the locale doesn't have the key the
/// variant maps to — that's the same English string frabbit-core stamps
/// into the JSON report, so the saved report remains stable while the
/// wizard renders the user's locale.
fn localized_package_operation_message(
    localizer: &Localizer,
    code: &frabbit_core::operation::PackageOperationMessage,
    fallback_english: &str,
) -> String {
    use frabbit_core::operation::PackageOperationMessage as Msg;
    let message = match code {
        Msg::ExtensionBinaryInstalled => {
            localizer.text("package-status-extension-binary-installed")
        }
        Msg::SkippedCurrent {
            installed_version,
            available_version,
        } => localizer.format(
            "package-status-skipped-current",
            &[
                ("installed", installed_version.as_str()),
                ("available", available_version.as_str()),
            ],
        ),
        Msg::DryRunWouldRunUnattended { artifact_kind } => localizer.format(
            "package-status-dry-run-would-run-unattended",
            &[(
                "automation",
                localized_automation_description(localizer, *artifact_kind).as_str(),
            )],
        ),
        Msg::DeferredUnattendedStaged { artifact_kind } => localizer.format(
            "package-status-deferred-unattended-staged",
            &[(
                "automation",
                localized_automation_description(localizer, *artifact_kind).as_str(),
            )],
        ),
        Msg::DeferredUnattendedNotStaged { artifact_kind } => localizer.format(
            "package-status-deferred-unattended-not-staged",
            &[(
                "automation",
                localized_automation_description(localizer, *artifact_kind).as_str(),
            )],
        ),
        Msg::UnattendedInstalled => localizer.text("package-status-unattended-installed"),
        Msg::OsaraUnattendedInstalledKeymapBackedUp => {
            localizer.text("package-status-osara-unattended-keymap-backed-up")
        }
        Msg::OsaraUnattendedInstalledKeymapReplaced => {
            localizer.text("package-status-osara-unattended-keymap-replaced")
        }
        Msg::ElevationDeclined => localizer.text("package-status-elevation-declined"),
        Msg::InstallFailed { detail } => localizer.format(
            "package-status-install-failed",
            &[("detail", detail.as_str())],
        ),
    };
    if message.missing {
        fallback_english.to_string()
    } else {
        message.value
    }
}

/// Localize the short "vendor installer" / "archive extraction" /
/// "disk image install" / "direct file install" automation-kind label
/// used inside the dry-run / deferred-unattended status messages.
fn localized_automation_description(
    localizer: &Localizer,
    kind: frabbit_core::artifact::ArtifactKind,
) -> String {
    use frabbit_core::artifact::ArtifactKind;
    let key = match kind {
        ArtifactKind::Installer => "package-automation-installer",
        // `.zip` and `.7z` end up extracted into UserPlugins by the same
        // user-facing operation; the extractor differs but the
        // user-facing description doesn't.
        ArtifactKind::Archive | ArtifactKind::SevenZipArchive => "package-automation-archive",
        ArtifactKind::DiskImage => "package-automation-disk-image",
        ArtifactKind::ExtensionBinary => "package-automation-extension-binary",
    };
    let text = localizer.text(key);
    if text.missing {
        match kind {
            ArtifactKind::Installer => "vendor installer".to_string(),
            ArtifactKind::Archive | ArtifactKind::SevenZipArchive => {
                "archive extraction".to_string()
            }
            ArtifactKind::DiskImage => "disk image install".to_string(),
            ArtifactKind::ExtensionBinary => "direct file install".to_string(),
        }
    } else {
        text.value
    }
}

/// Translate a [`frabbit_core::configuration::ConfigurationMessage`] into a
/// localized sentence using Fluent, with the same English-fallback shape
/// as [`localized_package_operation_message`].
fn localized_configuration_message(
    localizer: &Localizer,
    code: &frabbit_core::configuration::ConfigurationMessage,
    fallback_english: &str,
) -> String {
    use frabbit_core::configuration::ConfigurationMessage as Msg;
    let message = match code {
        Msg::ReapackRemoteAlreadyPresent { name, url } => localizer.format(
            "config-message-reapack-remote-already-present",
            &[("name", name.as_str()), ("url", url.as_str())],
        ),
        Msg::ReapackRemoteAdded { name, url } => localizer.format(
            "config-message-reapack-remote-added",
            &[("name", name.as_str()), ("url", url.as_str())],
        ),
        Msg::ReapackRemoteCreatedFile { name, url } => localizer.format(
            "config-message-reapack-remote-created-file",
            &[("name", name.as_str()), ("url", url.as_str())],
        ),
        Msg::ReapackRemoteRenamed { name, url } => localizer.format(
            "config-message-reapack-remote-renamed",
            &[("name", name.as_str()), ("url", url.as_str())],
        ),
        Msg::ReapackRemoteDryRun { name, url } => localizer.format(
            "config-message-reapack-remote-dry-run",
            &[("name", name.as_str()), ("url", url.as_str())],
        ),
        Msg::ReapackDefaultsCurated => localizer.text("config-message-reapack-defaults-curated"),
        Msg::ReapackDefaultsLeftExisting => {
            localizer.text("config-message-reapack-defaults-left-existing")
        }
        Msg::ReapackDefaultsCuratedDryRun => {
            localizer.text("config-message-reapack-defaults-dry-run")
        }
        Msg::Skipped { step_id } => {
            localizer.format("config-message-skipped", &[("step", step_id.as_str())])
        }
        Msg::SkippedDependencyMissing { step_id, dep_id } => localizer.format(
            "config-message-skipped-dependency-missing",
            &[("step", step_id.as_str()), ("dependency", dep_id.as_str())],
        ),
        Msg::AppliedNoOp => localizer.text("config-message-applied-no-op"),
    };
    if message.missing {
        fallback_english.to_string()
    } else {
        message.value
    }
}

/// Look up a configuration step's localized display name from the
/// builtin manifest. Falls back to the raw step id when the step
/// isn't in the manifest (forward-compat for unknown ids loaded from
/// an older receipt).
fn localized_configuration_step_name(localizer: Option<&Localizer>, step_id: &str) -> String {
    // The always-on curated-defaults action isn't in the builtin manifest
    // (it's never a selectable row), so give it a friendly name directly.
    if step_id == frabbit_core::configuration::CONFIG_REAPACK_CURATED_DEFAULTS {
        if let Some(localizer) = localizer {
            let text = localizer.text("config-reapack-curated-defaults-name");
            if !text.missing {
                return text.value;
            }
        }
        return step_id.to_string();
    }

    let locale = localizer.map(|l| l.active_locale()).unwrap_or("fr-FR");
    let steps = frabbit_core::configuration::builtin_configuration_steps(locale);
    let display_key = steps
        .iter()
        .find(|step| step.id == step_id)
        .map(|step| step.display_name_key.clone());
    match (localizer, display_key) {
        (Some(localizer), Some(key)) => {
            let text = localizer.text(&key);
            if text.missing {
                step_id.to_string()
            } else {
                text.value
            }
        }
        _ => step_id.to_string(),
    }
}

/// Localize a [`frabbit_core::configuration::ConfigurationStatus`] for
/// the summary's "  Status: …" sub-line. Mirrors
/// [`status_label_for_summary`] for `PackageOperationStatus`.
fn configuration_status_label_for_summary(
    localizer: Option<&Localizer>,
    status: frabbit_core::configuration::ConfigurationStatus,
) -> String {
    use frabbit_core::configuration::ConfigurationStatus;
    let (id, fallback) = match status {
        ConfigurationStatus::Applied => ("config-status-applied", "Applied"),
        ConfigurationStatus::Skipped => ("config-status-skipped", "Skipped"),
        ConfigurationStatus::SkippedDependencyMissing => (
            "config-status-skipped-dependency-missing",
            "Skipped (dependency missing)",
        ),
        ConfigurationStatus::DryRun => ("config-status-dry-run", "Dry run"),
    };
    localizer
        .map(|localizer| localizer.text(id).value)
        .unwrap_or_else(|| fallback.to_string())
}

/// Format the wizard's detected architecture as a stable short token used in
/// the summary report. Not localized — these are the same identifiers the
/// CLI's `frabbit detect` output uses, so external tooling can grep for them.
fn architecture_label_for_summary(architecture: Architecture) -> String {
    match architecture {
        Architecture::X86 => "x86".to_string(),
        Architecture::X64 => "x64".to_string(),
        Architecture::Arm64 => "arm64".to_string(),
        Architecture::Arm64Ec => "arm64ec".to_string(),
        Architecture::Universal => "universal".to_string(),
        Architecture::Unknown => "unknown".to_string(),
    }
}

fn package_rows(
    localizer: &Localizer,
    text: &WizardText,
    platform: Platform,
    architecture: Architecture,
    package_specs: &[PackageSpec],
    actions: &[PlanAction],
    _host: &HostCapabilities,
) -> Vec<PackageRow> {
    let specs_by_id: BTreeMap<_, _> = package_specs
        .iter()
        .map(|spec| (spec.id.as_str(), spec))
        .collect();
    actions
        .iter()
        .map(|action| {
            let spec = specs_by_id.get(action.package_id.as_str()).copied();
            let display_name = spec
                .map(|spec| localizer.text(&spec.display_name_key).value)
                .unwrap_or_else(|| action.package_id.clone());
            let description = spec
                .map(|spec| localizer.text(&spec.display_description_key))
                .filter(|text| !text.missing)
                .map(|text| text.value)
                .unwrap_or_default();
            let installed_version = version_text(localizer, action.installed_version.as_ref());
            let available_version = version_text(localizer, action.available_version.as_ref());
            // No product is ever auto-ticked. Regardless of the plan action
            // (Install / Update / Keep) or the manifest's recommended flag,
            // every product row starts UNCHECKED — the user checks exactly
            // what they want themselves.
            let initially_selected = false;
            // When the auto-tick rule leaves an Install/Update row unticked,
            // mirror what `apply_checkbox_state_to_package_row(checked=false)`
            // does on a manual untick: flip the *displayed* action to Keep so
            // the row label / summary match the checkbox state. `original_action`
            // still records the plan's decision so re-ticking restores Install/
            // Update without losing the underlying intent.
            let initial_action = if initially_selected {
                action.action
            } else {
                PlanActionKind::Keep
            };
            let action_label = action_label_for_row(localizer, initial_action, action.action);
            let summary = localizer
                .format(
                    "wizard-package-row",
                    &[
                        ("package", display_name.as_str()),
                        ("action", action_label.as_str()),
                        ("installed", installed_version.as_str()),
                        ("available", available_version.as_str()),
                    ],
                )
                .value;
            let (handling_summary, manual_attention_expected) =
                package_handling_summary(text, &action.package_id, platform, architecture);
            // Compose the details text shown in the wizard's package
            // details pane. The localized description follows the summary
            // line so users can see what a package is before deciding
            // what to do with it. The plan-reason string ("Installed
            // version is current or newer…") and the handling-summary /
            // automation-kind detail are not localized for end users —
            // both stay on PackageRow as structured fields for the saved
            // report and stay out of the wizard pane.
            let details = if description.is_empty() {
                summary.clone()
            } else {
                format!("{summary}\n\n{description}")
            };
            PackageRow {
                package_id: action.package_id.clone(),
                summary: summary.clone(),
                details,
                display_name: display_name.clone(),
                description,
                selected: initially_selected,
                installed_version,
                available_version,
                action: initial_action,
                action_label,
                original_action: action.action,
                reason: action.reason.clone(),
                handling_summary,
                manual_attention_expected,
                available_for_target: true,
                unavailability_reason: None,
            }
        })
        .collect()
}

/// Will this package be on disk after the current wizard run completes?
///
/// Two ways the answer is yes:
///
/// 1. The package was already on disk before the wizard opened. We read
///    that from `original_action` — the plan only emits `Install` for
///    packages that aren't installed, so anything else (`Update`, `Keep`)
///    means the package was on disk when the wizard built its rows.
/// 2. The user has the row ticked and its current action stages it to
///    disk (`Install` or `Update`). `Keep` doesn't move bytes.
///
/// Driving the configuration-row dependency check off this predicate
/// keeps gating coherent when a row's `selected` and `action` disagree —
/// e.g. a non-recommended `Install` row arrives unticked-by-default
/// (so `selected=false` but `action=Install`), and a user-unticked row
/// is flipped to `Keep` (so `selected=false` but `action=Keep`). Both
/// must read as "won't be on disk", which the simpler action-only check
/// got wrong for the latter and our new default broke for the former.
fn package_row_will_land_on_disk(row: &PackageRow) -> bool {
    if !row.available_for_target {
        return false;
    }
    let was_installed = !matches!(row.original_action, PlanActionKind::Install);
    let installing_now =
        matches!(row.action, PlanActionKind::Install | PlanActionKind::Update) && row.selected;
    was_installed || installing_now
}

/// Build [`ConfigurationRow`]s from `frabbit-core`'s builtin step
/// catalogue, gating each row on whether its dependency package is
/// either already installed (action `Keep`) or queued for install /
/// update in the current package plan. Re-checked whenever the
/// package plan is rebuilt (target switch, post-install rescan, etc.).
pub fn configuration_rows(
    localizer: &Localizer,
    package_rows: &[PackageRow],
    target_resource_path: Option<&Path>,
) -> Vec<ConfigurationRow> {
    let installed_or_pending: BTreeMap<&str, bool> = package_rows
        .iter()
        .map(|row| (row.package_id.as_str(), package_row_will_land_on_disk(row)))
        .collect();

    frabbit_core::configuration::builtin_configuration_steps(localizer.active_locale())
        .into_iter()
        .map(|step| {
            let display_name = localizer.text(&step.display_name_key).value;
            let description = {
                let text = localizer.text(&step.display_description_key);
                if text.missing {
                    String::new()
                } else {
                    text.value
                }
            };
            let dependency_satisfied = step
                .requires_package_id
                .as_deref()
                .map(|pkg| installed_or_pending.get(pkg).copied().unwrap_or(false))
                .unwrap_or(true);
            let already_applied = target_resource_path
                .and_then(|path| {
                    frabbit_core::configuration::is_configuration_step_applied(path, &step).ok()
                })
                .unwrap_or(false);

            let unavailability_reason = build_configuration_unavailability_reason(
                localizer,
                &step,
                dependency_satisfied,
                already_applied,
            );

            let summary = configuration_row_summary(
                localizer,
                &step,
                &display_name,
                dependency_satisfied,
                already_applied,
            );
            let details = if description.is_empty() {
                summary.clone()
            } else {
                format!("{summary}\n\n{description}")
            };

            ConfigurationRow {
                step_id: step.id.clone(),
                display_name,
                description,
                selected: dependency_satisfied && !already_applied && step.recommended,
                summary,
                details,
                available_for_target: dependency_satisfied,
                already_applied,
                unavailability_reason,
            }
        })
        .collect()
}

/// Build the tree-row label for a configuration step: the localized
/// display name on its own when the row is actionable, otherwise the
/// display name plus a short parenthesised status tag (`(requires
/// ReaPack)`, `(already applied)`) so the indicator is visible without
/// the user having to focus the row to read its details.
fn configuration_row_summary(
    localizer: &Localizer,
    step: &frabbit_core::configuration::ConfigurationStep,
    display_name: &str,
    dependency_satisfied: bool,
    already_applied: bool,
) -> String {
    let status = if !dependency_satisfied {
        let dep_id = step.requires_package_id.clone().unwrap_or_default();
        let dep_name = localizer.text(&format!("package-{dep_id}"));
        let dep_label = if dep_name.missing {
            dep_id
        } else {
            dep_name.value
        };
        Some(
            localizer
                .format(
                    "wizard-configuration-row-status-requires",
                    &[("package", dep_label.as_str())],
                )
                .value,
        )
    } else if already_applied {
        Some(
            localizer
                .text("wizard-configuration-row-status-already-applied")
                .value,
        )
    } else {
        None
    };
    match status {
        Some(reason) => {
            let suffix = localizer
                .format(
                    "wizard-configuration-row-summary-suffix",
                    &[("reason", reason.as_str())],
                )
                .value;
            format!("{display_name} {suffix}")
        }
        None => display_name.to_string(),
    }
}

/// Build the localized "(unavailable: …)" / "(already configured)"
/// sentence shown on a configuration row that isn't actionable.
/// `dependency_satisfied == false` takes precedence over
/// `already_applied`: if the dep is missing and the row is also already
/// applied, we surface the dep error so the user knows the row is
/// gated rather than complete.
fn build_configuration_unavailability_reason(
    localizer: &Localizer,
    step: &frabbit_core::configuration::ConfigurationStep,
    dependency_satisfied: bool,
    already_applied: bool,
) -> Option<String> {
    if !dependency_satisfied {
        let dep_id = step.requires_package_id.clone().unwrap_or_default();
        let dep_name = localizer.text(&format!("package-{dep_id}"));
        let dep_label = if dep_name.missing {
            dep_id
        } else {
            dep_name.value
        };
        return Some(
            localizer
                .format(
                    "wizard-configuration-row-unavailable",
                    &[("package", dep_label.as_str())],
                )
                .value,
        );
    }
    if already_applied {
        return Some(
            localizer
                .text("wizard-configuration-row-already-applied")
                .value,
        );
    }
    None
}

/// Re-evaluate each [`ConfigurationRow`]'s `available_for_target` /
/// `selected` / `unavailability_reason` against the current package
/// rows. Called by the wizard whenever the user toggles a package row
/// — e.g. unticking ReaPack should immediately disable the
/// "configure REAPER Accessibility ReaPack remote" row, and re-ticking
/// it should re-enable + re-recommend the row.
///
/// Selection is preserved across the recompute *unless* the row goes
/// from available → unavailable, in which case it's force-unticked
/// (we never want to ship the install with a configuration step
/// queued whose dependency isn't available).
pub fn recompute_configuration_row_availability(
    localizer: &Localizer,
    package_rows: &[PackageRow],
    target_resource_path: Option<&Path>,
    configuration_rows: &mut [ConfigurationRow],
) {
    let installed_or_pending: BTreeMap<&str, bool> = package_rows
        .iter()
        .map(|row| (row.package_id.as_str(), package_row_will_land_on_disk(row)))
        .collect();
    let steps = frabbit_core::configuration::builtin_configuration_steps(localizer.active_locale());
    for row in configuration_rows.iter_mut() {
        let Some(step) = steps.iter().find(|step| step.id == row.step_id) else {
            continue;
        };
        let dependency_satisfied = step
            .requires_package_id
            .as_deref()
            .map(|pkg| installed_or_pending.get(pkg).copied().unwrap_or(false))
            .unwrap_or(true);
        let already_applied = target_resource_path
            .and_then(|path| {
                frabbit_core::configuration::is_configuration_step_applied(path, step).ok()
            })
            .unwrap_or(row.already_applied);
        let was_actionable = row.available_for_target && !row.already_applied;
        row.available_for_target = dependency_satisfied;
        row.already_applied = already_applied;
        row.unavailability_reason = build_configuration_unavailability_reason(
            localizer,
            step,
            dependency_satisfied,
            already_applied,
        );
        // Refresh the row's tree-label so the inline status tag matches
        // the new state (e.g. unticking ReaPack while the row is
        // visible adds "(requires ReaPack)"; re-ticking it removes the
        // tag).
        row.summary = configuration_row_summary(
            localizer,
            step,
            &row.display_name,
            dependency_satisfied,
            already_applied,
        );
        row.details = if row.description.is_empty() {
            row.summary.clone()
        } else {
            format!("{}\n\n{}", row.summary, row.description)
        };
        let actionable_now = dependency_satisfied && !already_applied;
        if !actionable_now {
            row.selected = false;
        } else if !was_actionable {
            // Re-becoming actionable (dep just got satisfied, or the
            // user reverted an external apply): restore the
            // recommended-default tick so they don't have to manually
            // re-check. If the row was actionable before and the user
            // explicitly unticked it, that decision is preserved
            // because `was_actionable` was already true.
            row.selected = step.recommended;
        }
    }
}

/// Return the step ids of configuration rows that are both actionable
/// (available + not already applied) and currently selected. Mirrors
/// `package_ids_for_rows` but for configuration rows.
pub fn selected_configuration_step_ids(configuration_rows: &[ConfigurationRow]) -> Vec<String> {
    configuration_rows
        .iter()
        .filter(|row| row.available_for_target && !row.already_applied && row.selected)
        .map(|row| row.step_id.clone())
        .collect()
}

fn package_handling_summary(
    text: &WizardText,
    package_id: &str,
    platform: Platform,
    architecture: Architecture,
) -> (String, bool) {
    match package_automation_support(package_id, platform, architecture) {
        PackageAutomationSupport::Direct => (text.package_handling_automatic.clone(), false),
        PackageAutomationSupport::AvailableUnattended(_) => {
            (text.package_handling_unattended.clone(), false)
        }
        PackageAutomationSupport::PlannedUnattended(_) => {
            (text.package_handling_planned.clone(), true)
        }
        PackageAutomationSupport::Unavailable => (text.package_handling_unavailable.clone(), true),
    }
}

fn package_display_name(model: &WizardModel, package_id: &str) -> String {
    if let Ok(localizer) = localizer_from_options(&model.bootstrap_options)
        && let Some(spec) = builtin_package_specs(model.platform)
            .into_iter()
            .find(|spec| spec.id == package_id)
    {
        return localizer.text(&spec.display_name_key).value;
    }

    builtin_package_specs(model.platform)
        .into_iter()
        .find(|spec| spec.id == package_id)
        .map(|spec| spec.display_name)
        .unwrap_or_else(|| package_id.to_string())
}

fn review_lines(
    localizer: &Localizer,
    target_rows: &[TargetRow],
    package_rows: &[PackageRow],
    notes: &[String],
) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(target) = target_rows.iter().find(|target| target.selected) {
        lines.push(
            localizer
                .format(
                    "wizard-review-target",
                    &[("path", &target.path.display().to_string())],
                )
                .value,
        );
    } else {
        lines.push(localizer.text("wizard-review-no-target").value);
    }

    for package in package_rows {
        lines.push(
            localizer
                .format(
                    "wizard-review-package",
                    &[
                        ("package", package.display_name.as_str()),
                        ("action", package.action_label.as_str()),
                    ],
                )
                .value,
        );
    }

    lines.extend(notes.iter().cloned());
    lines
}

fn version_text(localizer: &Localizer, version: Option<&frabbit_core::version::Version>) -> String {
    version
        .map(ToString::to_string)
        .unwrap_or_else(|| localizer.text("detect-version-unknown").value)
}

fn unknown_version_text(model: &WizardModel) -> String {
    localizer_from_options(&model.bootstrap_options)
        .map(|localizer| localizer.text("detect-version-unknown").value)
        .unwrap_or_else(|_| "Version unknown".to_string())
}

fn action_label(localizer: &Localizer, action: PlanActionKind) -> String {
    let key = match action {
        PlanActionKind::Install => "action-install",
        PlanActionKind::Update => "action-update",
        PlanActionKind::Keep => "action-keep",
    };
    localizer.text(key).value
}

/// Row-aware variant of `action_label`. The default `action-keep` label
/// ("No update available") makes sense when the package is already on
/// disk and the plan has nothing to do. It is misleading, however, when
/// the row is *uninstalled* (`original_action == Install`) and currently
/// unticked (`action == Keep`): nothing is installed, so "no update
/// available" reads as if the package were already current. In that case
/// fall back to the dedicated `action-available` key
/// ("Available to install") so the label matches the row's true state.
fn action_label_for_row(
    localizer: &Localizer,
    action: PlanActionKind,
    original_action: PlanActionKind,
) -> String {
    // A row shown as Keep because it starts unchecked should still tell the
    // user what it *could* do, based on the plan's original decision:
    //  - Install → "Available to install"
    //  - Update  → "Update available" (an update exists; the user just hasn't
    //    ticked it — never claim "No update available" on such a row).
    if matches!(action, PlanActionKind::Keep) {
        match original_action {
            PlanActionKind::Install => return localizer.text("action-available").value,
            PlanActionKind::Update => return localizer.text("action-update").value,
            _ => {}
        }
    }
    action_label(localizer, action)
}

fn yes_no(localizer: &Localizer, value: bool) -> String {
    if value {
        localizer.text("common-yes").value
    } else {
        localizer.text("common-no").value
    }
}

fn is_probably_writable(path: &Path) -> bool {
    let existing_path = if path.exists() {
        path
    } else {
        path.parent().unwrap_or(path)
    };

    fs::metadata(existing_path)
        .map(|metadata| !metadata.permissions().readonly())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use frabbit_core::artifact::{ArtifactDescriptor, ArtifactKind};
    use frabbit_core::install::{InstallFileAction, InstallFileReport, InstallReport};
    use frabbit_core::localization::{DEFAULT_LOCALE, Localizer};
    use frabbit_core::model::{Architecture, Confidence, Installation, InstallationKind, Platform};
    use frabbit_core::operation::{
        ManualInstallInstruction, PackageOperationItem, PackageOperationReport,
        PackageOperationStatus, PlannedExecutionKind, PlannedExecutionPlan,
    };
    use frabbit_core::package::{
        PACKAGE_FFMPEG, PACKAGE_OSARA, PACKAGE_REAKONTROL, PACKAGE_REAPACK, PACKAGE_REAPER,
        PACKAGE_SWS, builtin_package_specs,
    };
    use frabbit_core::plan::{InstallPlan, PlanAction, PlanActionKind};
    use frabbit_core::preflight::PreflightReport;
    use frabbit_core::resource::ResourceInitReport;
    use frabbit_core::setup::SetupReport;
    use frabbit_core::version::Version;
    use tempfile::tempdir;

    use super::{
        HostCapabilities, KeymapChoice, UiBootstrapOptions, WizardInstallRequest, WizardModel,
        custom_portable_target_row, localizer_from_options, model_from_plan, refreshed_target_row,
        wizard_desired_package_ids_for_host,
    };

    #[test]
    fn jaws_scripts_only_appear_when_jaws_is_detected() {
        let with_jaws = wizard_desired_package_ids_for_host(
            Platform::Windows,
            &HostCapabilities {
                jaws_installed: true,
                ..HostCapabilities::default()
            },
        );
        assert!(with_jaws.iter().any(|id| id == "jaws-scripts"));

        let without_jaws = wizard_desired_package_ids_for_host(
            Platform::Windows,
            &HostCapabilities {
                jaws_installed: false,
                ..HostCapabilities::default()
            },
        );
        assert!(!without_jaws.iter().any(|id| id == "jaws-scripts"));

        // macOS never sees the JAWS row regardless of the host flag — the
        // package itself is platform-gated to Windows.
        let macos_with_jaws = wizard_desired_package_ids_for_host(
            Platform::MacOs,
            &HostCapabilities {
                jaws_installed: true,
                ..HostCapabilities::default()
            },
        );
        assert!(!macos_with_jaws.iter().any(|id| id == "jaws-scripts"));
    }

    #[test]
    fn default_options_use_embedded_localization() {
        let options = UiBootstrapOptions::default();
        let localizer = localizer_from_options(&options).unwrap();

        assert_eq!(localizer.active_locale(), DEFAULT_LOCALE);
        assert!(localizer.source_path().is_none());
        assert_eq!(
            localizer.text("app-title").value,
            "Outil d'installation et de mise \u{e0} jour de REAPER accessible"
        );
    }

    #[test]
    fn package_operation_messages_localize_into_english() {
        use frabbit_core::operation::PackageOperationMessage as Msg;
        let en = Localizer::embedded("en-US").unwrap();
        let extension = super::localized_package_operation_message(
            &en,
            &Msg::ExtensionBinaryInstalled,
            "Single extension binary handled by FRABBIT installer.",
        );
        assert!(
            extension.starts_with("Single extension"),
            "expected English extension-binary status, got: {extension:?}"
        );
        let skipped = super::localized_package_operation_message(
            &en,
            &Msg::SkippedCurrent {
                installed_version: "8.1.1".to_string(),
                available_version: "8.0".to_string(),
            },
            "Installed version 8.1.1 is current or newer than available version 8.0.",
        );
        assert!(
            skipped.contains("Installed version") && skipped.contains("8.1.1"),
            "expected English skipped-current with version interpolation, got: {skipped:?}"
        );
        let dry_run = super::localized_package_operation_message(
            &en,
            &Msg::DryRunWouldRunUnattended {
                artifact_kind: frabbit_core::artifact::ArtifactKind::Installer,
            },
            "Dry run: FRABBIT would download and run this vendor installer unattended.",
        );
        assert!(
            dry_run.starts_with("Dry run") && dry_run.contains("vendor installer"),
            "expected English dry-run with translated automation kind, got: {dry_run:?}"
        );
        let elevation = super::localized_package_operation_message(
            &en,
            &Msg::ElevationDeclined,
            "elevation declined",
        );
        assert!(
            elevation.to_lowercase().contains("this package")
                && !elevation.to_lowercase().contains("nothing"),
            "elevation-declined must be per-package, got: {elevation:?}"
        );
        let install_failed = super::localized_package_operation_message(
            &en,
            &Msg::InstallFailed {
                detail: "process failed for osara.exe with exit code Some(1)".to_string(),
            },
            "Installation failed: ...",
        );
        assert!(
            install_failed.contains("osara.exe") && install_failed.contains("Installation failed"),
            "install-failed must interpolate the technical detail, got: {install_failed:?}"
        );
    }

    #[test]
    fn configuration_step_messages_localize_into_english() {
        use frabbit_core::configuration::{ConfigurationMessage as Msg, ConfigurationStatus};
        let en = Localizer::embedded("en-US").unwrap();
        let added = super::localized_configuration_message(
            &en,
            &Msg::ReapackRemoteAdded {
                name: "ReaperAccessible scripts US".to_string(),
                url: "https://example.test/index.xml".to_string(),
            },
            "Added ReaPack remote ...",
        );
        assert!(
            added.contains("ReaperAccessible scripts US")
                && added.contains("Added")
                && added.contains("https://example.test/index.xml"),
            "expected English added-remote message with name + URL interpolation, got: {added:?}"
        );
        let dep_missing = super::localized_configuration_message(
            &en,
            &Msg::SkippedDependencyMissing {
                step_id: "reapack-add-reaper-accessibility-remote".to_string(),
                dep_id: "reapack".to_string(),
            },
            "Configuration step skipped because dependency missing.",
        );
        assert!(
            dep_missing.contains("skipped") && dep_missing.contains("reapack"),
            "expected English dependency-missing message, got: {dep_missing:?}"
        );
        let status = super::configuration_status_label_for_summary(
            Some(&en),
            ConfigurationStatus::SkippedDependencyMissing,
        );
        assert!(
            status.starts_with("Skipped") && status.contains("dependency"),
            "expected English skipped-dep-missing status, got: {status:?}"
        );
        let step_name = super::localized_configuration_step_name(
            Some(&en),
            "reapack-add-reaper-accessibility-remote",
        );
        assert!(
            step_name.contains("ReaPack") && step_name.contains("ReaperAccessible"),
            "expected English display name for the ReaperAccessible ReaPack repo step, got: {step_name:?}"
        );
    }

    #[test]
    fn wizard_command_labels_include_native_mnemonics() {
        let localizer = Localizer::embedded("en-US").unwrap();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            Vec::new(),
            None,
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );

        // `localized_wx_mnemonic_label` strips `&` mnemonics on macOS to
        // avoid colliding with Cmd+letter system shortcuts (Cmd+C copying
        // would close the wizard via the `&Close` mnemonic). Other
        // platforms keep the underlined Alt-key access. Test both shapes
        // explicitly so a regression in either direction is caught.
        if cfg!(target_os = "macos") {
            assert_eq!(model.controls.back_label, "Back");
            assert_eq!(model.controls.next_label, "Next");
            assert_eq!(model.controls.install_label, "Install");
            assert_eq!(model.controls.close_label, "Close");
            assert_eq!(
                model.text.done_launch_reaper_label,
                "Open REAPER and close FRABBIT"
            );
            assert_eq!(
                model.text.done_open_resource_label,
                "Open resource folder (only for advanced manual maintenance)"
            );
        } else {
            assert_eq!(model.controls.back_label, "&Back");
            assert_eq!(model.controls.next_label, "&Next");
            assert_eq!(model.controls.install_label, "&Install");
            assert_eq!(model.controls.close_label, "&Close");
            assert_eq!(
                model.text.done_launch_reaper_label,
                "&Open REAPER and close FRABBIT"
            );
            assert_eq!(
                model.text.done_open_resource_label,
                "Open &resource folder (only for advanced manual maintenance)"
            );
        }
        assert_eq!(
            model.text.package_handling_unattended,
            "FRABBIT can install this package unattended, including launching its installer when required."
        );
        assert_eq!(
            model.text.package_handling_planned,
            "FRABBIT is designed to run this package's installer or setup routine itself and finish the installation unattended, but this build still reports the steps instead of executing them."
        );
        assert_eq!(model.text.packages_keymap_replace_label, "KeyMaps");
    }

    #[test]
    fn wx_mnemonic_labels_support_translated_access_keys() {
        assert_eq!(super::wx_mnemonic_label("Weiter", "W"), "&Weiter");
        assert_eq!(super::wx_mnemonic_label("Schliessen", "S"), "&Schliessen");
        assert_eq!(
            super::wx_mnemonic_label("Bericht speichern", "S"),
            "Bericht &speichern"
        );
        assert_eq!(super::wx_mnemonic_label("Weiter", "X"), "Weiter (&X)");
        assert_eq!(
            super::wx_mnemonic_label("Save & report", "S"),
            "&Save && report"
        );
    }

    #[test]
    fn locale_directory_override_remains_available_for_development() {
        let dir = tempdir().unwrap();
        let locale_dir = dir.path().join("de-DE");
        std::fs::create_dir_all(&locale_dir).unwrap();
        std::fs::write(locale_dir.join("frabbit.ftl"), "app-title = FRABBIT Test\n").unwrap();
        let options = UiBootstrapOptions {
            locale: "de-DE".to_string(),
            locales_dir: Some(dir.path().to_path_buf()),
            portable_roots: Vec::new(),
            online_versions: false,
        };

        let localizer = localizer_from_options(&options).unwrap();

        assert_eq!(localizer.active_locale(), "de-DE");
        assert!(localizer.source_path().is_some());
        assert_eq!(localizer.text("app-title").value, "FRABBIT Test");
    }

    #[test]
    fn builds_initial_wizard_model_from_plan() {
        let localizer = Localizer::embedded("en-US").unwrap();
        let installation = fake_installation();
        let plan = InstallPlan {
            target: Some(installation.clone()),
            actions: vec![
                PlanAction {
                    package_id: PACKAGE_OSARA.to_string(),
                    action: PlanActionKind::Install,
                    installed_version: None,
                    available_version: Some(Version::parse("2026.1").unwrap()),
                    reason: "Missing".to_string(),
                },
                PlanAction {
                    package_id: PACKAGE_REAPACK.to_string(),
                    action: PlanActionKind::Keep,
                    installed_version: Some(Version::parse("1.2.6").unwrap()),
                    available_version: Some(Version::parse("1.2.6").unwrap()),
                    reason: "Current".to_string(),
                },
            ],
            notes: vec!["Review note".to_string()],
        };

        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            vec![installation],
            Some(0),
            plan,
        );

        assert_eq!(
            model.window_title,
            format!(
                "REAPER Accessible Installation & Update Tool v{}",
                env!("CARGO_PKG_VERSION")
            )
        );
        assert_eq!(model.steps.len(), 6);
        assert_eq!(model.target_rows.len(), 1);
        assert!(model.target_rows[0].selected);
        assert!(model.target_rows[0].portable);
        assert!(
            model.target_rows[0]
                .details
                .contains("REAPER installation path")
        );
        assert!(model.target_rows[0].details.contains("Version:"));
        assert!(!model.target_rows[0].details.contains("Architecture"));
        assert!(
            !model.target_rows[0]
                .details
                .contains("Detection confidence")
        );
        assert!(model.target_rows[0].details.contains("Writable"));
        assert_eq!(model.package_rows.len(), 2);
        assert_eq!(model.package_rows[0].display_name, "OSARA");
        assert!(model.package_rows[0].summary.contains("OSARA"));
        // The wizard package details pane no longer surfaces the internal
        // handling-kind line; it stays in the saved report instead.
        assert!(!model.package_rows[0].details.contains("Handling:"));
        // The localized package description from the embedded en-US locale
        // should land in `description` and inside `details` so the wizard's
        // package details pane explains what the package is for.
        assert!(
            model.package_rows[0].description.contains("screen readers"),
            "expected OSARA description in row, got {:?}",
            model.package_rows[0].description
        );
        assert!(
            model.package_rows[0]
                .details
                .contains(&model.package_rows[0].description),
            "expected OSARA description embedded in details"
        );
        // No product auto-ticks now: OSARA (an Install) starts unchecked and
        // shows "Available to install" until the user ticks it.
        assert_eq!(model.package_rows[0].action_label, "Available to install");
        assert!(!model.package_rows[0].manual_attention_expected);
        assert_eq!(
            model.package_rows[0].handling_summary,
            model.text.package_handling_unattended
        );
        assert!(!model.package_rows[0].selected);
        assert_eq!(model.package_rows[1].action_label, "No update available");
        assert!(!model.package_rows[1].manual_attention_expected);
        assert!(!model.package_rows[1].selected);
        // Nothing is ticked by default, so there's nothing to install until the
        // user makes a selection.
        assert!(!model.controls.can_install);
        assert!(model.review_lines.iter().any(|line| line.contains("OSARA")));
    }

    #[test]
    fn toggling_a_package_row_updates_its_action_label_and_summary() {
        // The package list row label must follow the user's checkbox state:
        // unchecking should switch the visible action to "Keep", and
        // re-checking it should restore the install/update action that the
        // plan originally chose for this package.
        let localizer = Localizer::embedded("en-US").unwrap();
        let installation = fake_installation();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            vec![installation.clone()],
            Some(0),
            InstallPlan {
                target: Some(installation),
                actions: vec![PlanAction {
                    package_id: PACKAGE_OSARA.to_string(),
                    action: PlanActionKind::Install,
                    installed_version: None,
                    available_version: Some(Version::parse("2026.1").unwrap()),
                    reason: "Missing".to_string(),
                }],
                notes: Vec::new(),
            },
        );
        // Starts unchecked (no product auto-ticks): shown as Keep /
        // "Available to install".
        let mut row = model.package_rows[0].clone();
        assert_eq!(row.action, PlanActionKind::Keep);
        assert_eq!(row.action_label, "Available to install");
        assert!(!row.selected);

        let summary = super::apply_checkbox_state_to_package_row(&model, &mut row, false).unwrap();
        assert_eq!(row.action, PlanActionKind::Keep);
        // Unchecking an uninstalled-and-recommended Install row leaves the
        // package not on disk. The row-aware label must reflect that
        // ("Available to install") instead of the generic Keep label
        // ("No update available") which only makes sense when something
        // is already installed.
        assert_eq!(row.action_label, "Available to install");
        assert!(!row.selected);
        assert!(summary.contains("Available to install"));
        assert!(row.summary.contains("Available to install"));

        // Re-checking restores the original install action because the
        // package was originally not installed.
        let summary = super::apply_checkbox_state_to_package_row(&model, &mut row, true).unwrap();
        assert_eq!(row.action, PlanActionKind::Install);
        assert_eq!(row.action_label, "Will be installed");
        assert!(row.selected);
        assert!(summary.contains("Will be installed"));
    }

    #[test]
    fn toggling_a_keep_row_to_checked_promotes_it_to_update() {
        // For a package that was already installed and current, the plan's
        // original action is Keep. If the user explicitly checks the row,
        // they're asking FRABBIT to re-stage the package — that translates to
        // Update so the install pipeline runs.
        let localizer = Localizer::embedded("en-US").unwrap();
        let installation = fake_installation();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            vec![installation.clone()],
            Some(0),
            InstallPlan {
                target: Some(installation),
                actions: vec![PlanAction {
                    package_id: PACKAGE_REAPACK.to_string(),
                    action: PlanActionKind::Keep,
                    installed_version: Some(Version::parse("1.2.6").unwrap()),
                    available_version: Some(Version::parse("1.2.6").unwrap()),
                    reason: "Current".to_string(),
                }],
                notes: Vec::new(),
            },
        );
        let mut row = model.package_rows[0].clone();
        assert_eq!(row.action, PlanActionKind::Keep);
        assert!(!row.selected);

        let _ = super::apply_checkbox_state_to_package_row(&model, &mut row, true).unwrap();
        // The package is already at the latest version (1.2.6 == 1.2.6), so
        // checking it is a REINSTALL, not an update: the action is still Update
        // (the pipeline re-stages it) but the label says "Reinstall" and the
        // summary drops the nonsensical "you have 1.2.6, latest is 1.2.6".
        assert_eq!(row.action, PlanActionKind::Update);
        assert_eq!(row.action_label, "Reinstall");
        assert!(row.selected);
        assert!(row.summary.contains("Reinstall"));
        assert!(!row.summary.contains("Latest is"));
    }

    #[test]
    fn non_recommended_package_install_row_starts_unticked() {
        // FFmpeg is `recommended: false` in builtin-packages.json. Even when
        // the plan's action for it is Install, the wizard must NOT auto-tick
        // the row — non-recommended packages should be opt-in.
        let localizer = Localizer::embedded("en-US").unwrap();
        let installation = fake_installation();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            vec![installation.clone()],
            Some(0),
            InstallPlan {
                target: Some(installation),
                actions: vec![PlanAction {
                    package_id: PACKAGE_FFMPEG.to_string(),
                    action: PlanActionKind::Install,
                    installed_version: None,
                    available_version: Some(Version::parse("8.1.1").unwrap()),
                    reason: "Missing".to_string(),
                }],
                notes: Vec::new(),
            },
        );
        let row = &model.package_rows[0];
        // The plan's action stays available on `original_action`; the row's
        // current `action` mirrors the auto-untick (Keep) so the row label
        // reads "Available to install" (via `action_label_for_row`) while
        // unselected, instead of "Will be installed".
        assert_eq!(row.original_action, PlanActionKind::Install);
        assert_eq!(row.action, PlanActionKind::Keep);
        assert!(!row.selected);
    }

    #[test]
    fn configuration_row_unticks_when_dep_package_is_unticked_install() {
        // ReaPack is `recommended: false`. With a fresh target it lands as an
        // Install action that arrives unticked-by-default, so the
        // "add ReaPack remote" configuration step's dependency is NOT
        // satisfied — the configuration row must start unticked too,
        // otherwise the wizard would queue a config step that points at a
        // package the user hasn't asked for.
        let localizer = Localizer::embedded("en-US").unwrap();
        let installation = fake_installation();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            vec![installation.clone()],
            Some(0),
            InstallPlan {
                target: Some(installation),
                actions: vec![PlanAction {
                    package_id: PACKAGE_REAPACK.to_string(),
                    action: PlanActionKind::Install,
                    installed_version: None,
                    available_version: Some(Version::parse("1.2.6").unwrap()),
                    reason: "Missing".to_string(),
                }],
                notes: Vec::new(),
            },
        );

        let reapack = &model.package_rows[0];
        // Plan's action lives on `original_action`; the unticked row's
        // current `action` is Keep so the visible row label says
        // "Available to install" (via `action_label_for_row`).
        assert_eq!(reapack.original_action, PlanActionKind::Install);
        assert_eq!(reapack.action, PlanActionKind::Keep);
        assert!(!reapack.selected, "ReaPack row should start unticked");

        let reapack_remote = model
            .configuration_rows
            .iter()
            .find(|row| row.step_id == "reapack-add-reaper-accessibility-remote")
            .expect("reapack-add-reaper-accessibility-remote row should exist");
        assert!(
            !reapack_remote.available_for_target,
            "config row's dependency package isn't going to land on disk; \
             row must be marked unavailable"
        );
        assert!(
            !reapack_remote.selected,
            "config row must not auto-tick when its dep package is an unticked Install"
        );
    }

    #[test]
    fn reakontrol_install_row_never_auto_ticks() {
        // No product auto-ticks anymore, not even a recommended one. Even on a
        // host with Komplete Kontrol installed (which used to escalate
        // ReaKontrol to recommended-by-default), the row starts UNCHECKED — the
        // user ticks what they want.
        let localizer = Localizer::embedded("en-US").unwrap();
        let text = super::wizard_text(&localizer);
        let specs = builtin_package_specs(Platform::Windows);
        let host = HostCapabilities {
            komplete_kontrol_installed: true,
            ..HostCapabilities::default()
        };

        let rows = super::package_rows(
            &localizer,
            &text,
            Platform::Windows,
            Architecture::X64,
            &specs,
            &[PlanAction {
                package_id: PACKAGE_REAKONTROL.to_string(),
                action: PlanActionKind::Install,
                installed_version: None,
                available_version: Some(Version::parse("2026.2").unwrap()),
                reason: "Missing".to_string(),
            }],
            &host,
        );
        assert!(
            !rows[0].selected,
            "ReaKontrol Install row must start unticked even when Komplete \
             Kontrol is detected — no product auto-ticks"
        );

        // Same plan, KK absent → still unticked.
        let rows = super::package_rows(
            &localizer,
            &text,
            Platform::Windows,
            Architecture::X64,
            &specs,
            &[PlanAction {
                package_id: PACKAGE_REAKONTROL.to_string(),
                action: PlanActionKind::Install,
                installed_version: None,
                available_version: Some(Version::parse("2026.2").unwrap()),
                reason: "Missing".to_string(),
            }],
            &HostCapabilities::default(),
        );
        assert!(
            !rows[0].selected,
            "ReaKontrol Install row must stay unticked on a host without \
             Komplete Kontrol"
        );
    }

    #[test]
    fn update_row_starts_unticked_but_advertises_the_update() {
        // No product auto-ticks — not even an Update for a package already on
        // disk. The row starts UNCHECKED (shown as Keep), but its label still
        // advertises that an update is available so the user knows they can
        // tick it. It must never claim "No update available".
        let localizer = Localizer::embedded("en-US").unwrap();
        let installation = fake_installation();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            vec![installation.clone()],
            Some(0),
            InstallPlan {
                target: Some(installation),
                actions: vec![PlanAction {
                    package_id: PACKAGE_FFMPEG.to_string(),
                    action: PlanActionKind::Update,
                    installed_version: Some(Version::parse("8.0.0").unwrap()),
                    available_version: Some(Version::parse("8.1.1").unwrap()),
                    reason: "Older version on disk".to_string(),
                }],
                notes: Vec::new(),
            },
        );
        let row = &model.package_rows[0];
        assert_eq!(row.action, PlanActionKind::Keep);
        assert!(!row.selected);
        assert_eq!(row.action_label, "Update available");
    }

    #[test]
    fn disables_next_when_no_target_is_selected() {
        let localizer = Localizer::embedded("en-US").unwrap();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            Vec::new(),
            None,
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );

        assert!(!model.controls.can_go_next);
        assert!(!model.controls.can_install);
        assert_eq!(model.review_lines[0], "No target selected.");
    }

    #[test]
    fn builds_install_request_from_selected_rows() {
        let localizer = Localizer::embedded("en-US").unwrap();
        let installation = fake_installation();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            vec![installation],
            Some(0),
            InstallPlan {
                target: None,
                actions: vec![
                    PlanAction {
                        package_id: PACKAGE_OSARA.to_string(),
                        action: PlanActionKind::Install,
                        installed_version: None,
                        available_version: None,
                        reason: "Missing".to_string(),
                    },
                    PlanAction {
                        package_id: PACKAGE_REAPACK.to_string(),
                        action: PlanActionKind::Keep,
                        installed_version: None,
                        available_version: None,
                        reason: "Current".to_string(),
                    },
                ],
                notes: Vec::new(),
            },
        );

        let request = super::install_request_from_model(
            &model,
            Some(0),
            &[0],
            super::WizardInstallOptions {
                dry_run: true,
                allow_reaper_running: true,
                stage_unsupported: false,
                keymap_choice: KeymapChoice::Osara,
                cache_dir: Some(PathBuf::from("C:/cache")),
            },
        )
        .unwrap();

        assert_eq!(request.resource_path, PathBuf::from("C:/REAPER"));
        assert_eq!(request.package_ids, vec![PACKAGE_OSARA.to_string()]);
        assert!(request.portable);
        assert_eq!(
            request.target_app_path,
            Some(PathBuf::from("C:/REAPER/reaper.exe"))
        );
        assert!(request.dry_run);
        assert_eq!(request.keymap_choice, KeymapChoice::Osara);
        assert_eq!(request.cache_dir, PathBuf::from("C:/cache"));
    }

    #[test]
    fn install_request_requires_selected_package() {
        let localizer = Localizer::embedded("en-US").unwrap();
        let installation = fake_installation();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            vec![installation],
            Some(0),
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );

        // With no packages, no configuration steps AND a "preserve current
        // keymap" choice there is nothing to do — installation must be
        // rejected. (When the user picks a replacement keymap instead, the
        // run is valid; that path is covered by
        // `keymap_only_install_is_valid_with_no_packages`.)
        let error = super::install_request_from_model(
            &model,
            Some(0),
            &[],
            super::WizardInstallOptions {
                keymap_choice: KeymapChoice::PreserveCurrent,
                ..super::WizardInstallOptions::default()
            },
        )
        .unwrap_err();

        assert!(error.to_string().contains("No package"));
    }

    #[test]
    fn builds_custom_portable_target_row() {
        let dir = tempdir().unwrap();
        let localizer = Localizer::embedded("en-US").unwrap();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            Vec::new(),
            None,
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );

        let row = custom_portable_target_row(&model, dir.path().join("PortableREAPER"), true);

        assert!(row.selected);
        assert!(row.portable);
        assert!(row.writable);
        assert!(row.app_path.is_none());
        assert_eq!(
            row.planned_app_path,
            dir.path().join("PortableREAPER").join("reaper.exe")
        );
        assert!(row.label.contains("Portable REAPER folder"));
        assert!(row.details.contains("REAPER application path"));
        assert!(row.details.contains("REAPER version: Unknown version"));
        assert!(!row.details.contains("Architecture"));
        assert!(row.details.contains("Portable resource path"));
    }

    #[test]
    fn custom_portable_target_uses_reaper_exe_when_present() {
        let dir = tempdir().unwrap();
        let resource_path = dir.path().join("PortableREAPER");
        std::fs::create_dir_all(&resource_path).unwrap();
        std::fs::write(resource_path.join("reaper.exe"), b"").unwrap();
        let localizer = Localizer::embedded("en-US").unwrap();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            Vec::new(),
            None,
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );

        let row = custom_portable_target_row(&model, resource_path.clone(), true);

        assert_eq!(row.app_path, Some(resource_path.join("reaper.exe")));
        assert_eq!(row.planned_app_path, resource_path.join("reaper.exe"));
    }

    #[test]
    fn refreshed_standard_target_row_detects_app_that_appeared_after_startup() {
        let dir = tempdir().unwrap();
        let resource_path = dir.path().join("REAPER");
        let app_path = dir
            .path()
            .join("Program Files")
            .join("REAPER")
            .join("reaper.exe");
        std::fs::create_dir_all(&resource_path).unwrap();
        std::fs::create_dir_all(app_path.parent().unwrap()).unwrap();

        let localizer = Localizer::embedded("en-US").unwrap();
        let installation = Installation {
            kind: InstallationKind::Standard,
            platform: Platform::Windows,
            app_path: app_path.clone(),
            resource_path: resource_path.clone(),
            version: None,
            architecture: Some(Architecture::X64),
            writable: true,
            confidence: Confidence::Low,
            evidence: Vec::new(),
        };
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            vec![installation],
            Some(0),
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );

        assert!(model.target_rows[0].app_path.is_none());

        std::fs::write(&app_path, b"").unwrap();

        let refreshed = refreshed_target_row(&model, &model.target_rows[0]);

        assert_eq!(refreshed.app_path, Some(app_path.clone()));
        assert_eq!(refreshed.planned_app_path, app_path);
        assert!(
            refreshed
                .details
                .contains(&resource_path.display().to_string())
        );
    }

    #[test]
    fn not_installed_target_row_reads_as_not_installed_not_unknown() {
        let dir = tempdir().unwrap();
        let resource_path = dir.path().join("REAPER");
        std::fs::create_dir_all(&resource_path).unwrap();
        // A fresh-install target: reaper.exe does NOT exist at this path.
        let app_path = dir
            .path()
            .join("Program Files")
            .join("REAPER (x64)")
            .join("reaper.exe");
        let localizer = Localizer::embedded("en-US").unwrap();
        let installation = Installation {
            kind: InstallationKind::Standard,
            platform: Platform::Windows,
            app_path: app_path.clone(),
            resource_path: resource_path.clone(),
            version: None,
            architecture: Some(Architecture::X64),
            writable: true,
            confidence: Confidence::Low,
            evidence: Vec::new(),
        };

        let row = super::target_row(&localizer, &installation, true);

        // The label must state "not installed" — never a bare "unknown",
        // which reads as "we can't tell what's on the machine".
        assert!(
            row.label.to_lowercase().contains("not installed"),
            "label was: {}",
            row.label
        );
        assert!(
            !row.label.to_lowercase().contains("unknown"),
            "label must not say 'unknown' when nothing is installed: {}",
            row.label
        );
        // It should still point at where REAPER will be installed.
        assert!(
            row.label.contains("REAPER (x64)"),
            "label should name the install dir: {}",
            row.label
        );
        assert!(
            row.details.to_lowercase().contains("not installed"),
            "details should say not installed: {}",
            row.details
        );
    }

    #[test]
    fn builds_package_plan_for_custom_target_path() {
        let dir = tempdir().unwrap();
        let plugins = dir.path().join("PortableREAPER").join("UserPlugins");
        std::fs::create_dir_all(&plugins).unwrap();
        std::fs::write(plugins.join("reaper_reapack-x64.dll"), b"installed").unwrap();
        let localizer = Localizer::embedded("en-US").unwrap();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            Vec::new(),
            None,
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );
        let target = custom_portable_target_row(&model, dir.path().join("PortableREAPER"), true);

        let plan = super::wizard_package_plan_for_target(&model, Some(&target)).unwrap();
        let reapack = plan
            .package_rows
            .iter()
            .find(|row| row.package_id == PACKAGE_REAPACK)
            .unwrap();

        assert_eq!(reapack.action, PlanActionKind::Keep);
        assert!(!reapack.selected);
        // No product auto-ticks: every row in a freshly-built plan is unchecked.
        assert!(!plan.package_rows.iter().any(|row| row.selected));
    }

    #[test]
    fn package_plan_includes_reaper_for_empty_custom_target() {
        let dir = tempdir().unwrap();
        let localizer = Localizer::embedded("en-US").unwrap();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            Vec::new(),
            None,
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );
        let target = custom_portable_target_row(&model, dir.path().join("PortableREAPER"), true);

        let plan = super::wizard_package_plan_for_target(&model, Some(&target)).unwrap();
        let reaper = plan
            .package_rows
            .iter()
            .find(|row| row.package_id == PACKAGE_REAPER)
            .unwrap();

        assert_eq!(reaper.display_name, "REAPER");
        // REAPER is present in the plan but, like every product, starts
        // unchecked (shown as Keep / "Available to install").
        assert_eq!(reaper.action, PlanActionKind::Keep);
        assert_eq!(reaper.action_label, "Available to install");
        assert!(!reaper.manual_attention_expected);
        // Handling-kind no longer surfaces in the wizard details pane; it
        // remains as a structured field on PackageRow for the saved report.
        assert_eq!(
            reaper.handling_summary,
            model.text.package_handling_unattended
        );
        assert!(!reaper.selected);
    }

    #[test]
    fn portable_target_marks_surge_xt_as_unavailable() {
        let dir = tempdir().unwrap();
        let localizer = Localizer::embedded("en-US").unwrap();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            Vec::new(),
            None,
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );
        let target = custom_portable_target_row(&model, dir.path().join("PortableREAPER"), true);

        let plan = super::wizard_package_plan_for_target(&model, Some(&target)).unwrap();
        let surge = plan
            .package_rows
            .iter()
            .find(|row| row.package_id == frabbit_core::package::PACKAGE_SURGE_XT)
            .expect("Surge XT row should appear in the package list");

        assert!(
            !surge.available_for_target,
            "Surge XT must be marked unavailable on a portable REAPER target"
        );
        assert!(!surge.selected);
        assert_eq!(surge.action, PlanActionKind::Keep);
        assert!(
            surge.unavailability_reason.is_some(),
            "the gate should attach a localized reason so screen readers announce why"
        );

        // Syntherceptor is a system-wide SAPI 5 voice: its installer
        // writes to Program Files and HKLM, so nothing about it is scoped
        // to a portable REAPER folder either.
        let syntherceptor = plan
            .package_rows
            .iter()
            .find(|row| row.package_id == frabbit_core::package::PACKAGE_SYNTHERCEPTOR)
            .expect("Syntherceptor row should appear in the package list");
        assert!(
            !syntherceptor.available_for_target,
            "Syntherceptor must be marked unavailable on a portable REAPER target"
        );
        assert!(!syntherceptor.selected);
        assert!(syntherceptor.unavailability_reason.is_some());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn selectable_installations_appends_standard_target_when_missing() {
        let installations =
            super::selectable_installations(Platform::Windows, vec![fake_installation()]);

        assert_eq!(installations[0].kind, InstallationKind::Portable);
        assert_eq!(
            installations
                .iter()
                .filter(|installation| installation.kind == InstallationKind::Standard)
                .count(),
            1
        );
    }

    #[test]
    fn selectable_installations_does_not_duplicate_detected_standard_target() {
        let installations = super::selectable_installations(
            Platform::Windows,
            vec![fake_standard_installation(), fake_installation()],
        );

        assert_eq!(
            installations
                .iter()
                .filter(|installation| installation.kind == InstallationKind::Standard)
                .count(),
            1
        );
    }

    #[test]
    fn reaper_windows_row_uses_unattended_handling() {
        let dir = tempdir().unwrap();
        let localizer = Localizer::embedded("en-US").unwrap();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            Vec::new(),
            None,
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );
        let target = custom_portable_target_row(&model, dir.path().join("PortableREAPER"), true);
        let plan = super::wizard_package_plan_for_target(&model, Some(&target)).unwrap();
        let reaper_row = plan
            .package_rows
            .iter()
            .find(|row| row.package_id == PACKAGE_REAPER)
            .unwrap();

        assert!(!reaper_row.manual_attention_expected);
        assert_eq!(
            reaper_row.handling_summary,
            model.text.package_handling_unattended
        );
    }

    #[test]
    fn sws_windows_uses_unattended_handling_summary() {
        let localizer = Localizer::embedded("en-US").unwrap();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            Vec::new(),
            None,
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );

        let (handling_summary, manual_attention_expected) = super::package_handling_summary(
            &model.text,
            PACKAGE_SWS,
            Platform::Windows,
            Architecture::X64,
        );

        assert_eq!(handling_summary, model.text.package_handling_unattended);
        assert!(!manual_attention_expected);
    }

    #[test]
    fn review_preview_includes_keymap_choice() {
        let localizer = Localizer::embedded("en-US").unwrap();
        let installation = fake_installation();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            vec![installation.clone()],
            Some(0),
            InstallPlan {
                target: Some(installation),
                actions: vec![PlanAction {
                    package_id: PACKAGE_OSARA.to_string(),
                    action: PlanActionKind::Install,
                    installed_version: None,
                    available_version: Some(Version::parse("2026.1").unwrap()),
                    reason: "Missing".to_string(),
                }],
                notes: Vec::new(),
            },
        );

        let preview = super::build_review_preview_for_package_rows(
            &model,
            model.target_rows.first(),
            &[0],
            &model.package_rows,
            &model.notes,
            KeymapChoice::Osara,
        );

        assert!(preview.lines.iter().any(|line| line == "KeyMaps"));
        assert!(
            preview
                .lines
                .iter()
                .any(|line| { line.contains("KeyMap will be installed") })
        );
        assert!(
            !preview
                .lines
                .iter()
                .any(|line| line == "Manual attention expected")
        );
    }

    #[test]
    fn review_preview_includes_keymap_name_when_osara_is_selected() {
        let localizer = Localizer::embedded("en-US").unwrap();
        let installation = fake_installation();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            vec![installation.clone()],
            Some(0),
            InstallPlan {
                target: Some(installation),
                actions: vec![PlanAction {
                    package_id: PACKAGE_OSARA.to_string(),
                    action: PlanActionKind::Install,
                    installed_version: None,
                    available_version: Some(Version::parse("2026.1").unwrap()),
                    reason: "Missing".to_string(),
                }],
                notes: Vec::new(),
            },
        );

        let preview = super::build_review_preview_for_package_rows(
            &model,
            model.target_rows.first(),
            &[0],
            &model.package_rows,
            &model.notes,
            KeymapChoice::Osara,
        );

        let joined = preview.lines.join("\n");
        assert!(
            joined.contains("OSARA"),
            "expected keymap name 'OSARA' in review preview, got:\n{joined}"
        );
    }

    #[test]
    fn keymap_only_install_is_valid_with_no_packages() {
        // Regression: v1.16.1 refused to install when the user unchecked
        // every package but still picked a KeyMap in the dropdown. The
        // review preview showed "No package selected" and disabled the
        // Install button. v1.16.2 treats keymap-only as a valid run.
        let localizer = Localizer::embedded("en-US").unwrap();
        // Use a real tempdir so the preflight resource-path check passes
        // on macOS too (C:/REAPER has no existing ancestor there).
        let dir = tempdir().unwrap();
        let mut installation = fake_installation();
        installation.resource_path = dir.path().to_path_buf();
        installation.app_path = dir.path().join("reaper.exe");
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            vec![installation.clone()],
            Some(0),
            InstallPlan {
                target: Some(installation),
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );

        let preview = super::build_review_preview_for_package_rows(
            &model,
            model.target_rows.first(),
            &[],
            &model.package_rows,
            &model.notes,
            KeymapChoice::Osara,
        );

        assert!(
            preview.can_install,
            "keymap-only must be installable, got lines:\n{}",
            preview.lines.join("\n")
        );
        let joined = preview.lines.join("\n");
        assert!(
            preview.lines.iter().any(|line| line == "KeyMaps"),
            "KeyMaps heading must appear in review for keymap-only, got:\n{joined}"
        );
        assert!(
            joined.contains("KeyMap will be installed"),
            "keymap-replacement line must appear in review for keymap-only, got:\n{joined}"
        );
        assert!(
            joined.contains("Only the KeyMap will be applied"),
            "keymap-only notice must appear in review, got:\n{joined}"
        );
    }

    #[test]
    fn keymap_preserve_with_no_packages_is_not_installable() {
        // The complement of the keymap-only case: when the user
        // unchecks every package AND picks "preserve current keymap",
        // there is nothing to do and Install must stay disabled.
        let localizer = Localizer::embedded("en-US").unwrap();
        // Use a real tempdir so the preflight passes on macOS — that
        // forces the test to exercise the install-validity logic, not
        // accidentally pass because the resource path is invalid.
        let dir = tempdir().unwrap();
        let mut installation = fake_installation();
        installation.resource_path = dir.path().to_path_buf();
        installation.app_path = dir.path().join("reaper.exe");
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            vec![installation.clone()],
            Some(0),
            InstallPlan {
                target: Some(installation),
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );

        let preview = super::build_review_preview_for_package_rows(
            &model,
            model.target_rows.first(),
            &[],
            &model.package_rows,
            &model.notes,
            KeymapChoice::PreserveCurrent,
        );

        assert!(
            !preview.can_install,
            "no package + PreserveCurrent must not be installable, got lines:\n{}",
            preview.lines.join("\n")
        );
    }

    #[test]
    fn osara_keymap_note_defaults_to_unavailable_when_osara_is_not_selected() {
        let localizer = Localizer::embedded("en-US").unwrap();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            Vec::new(),
            None,
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );

        let note = super::keymap_note(&model, false, KeymapChoice::PreserveCurrent);

        assert!(note.contains("Select OSARA"));
    }

    #[test]
    fn default_install_options_replace_osara_keymap() {
        assert_eq!(
            super::WizardInstallOptions::default().keymap_choice,
            KeymapChoice::Osara
        );
    }

    #[test]
    fn setup_summary_includes_manual_instruction_notes() {
        let localizer = Localizer::embedded("en-US").unwrap();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            Vec::new(),
            None,
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );
        let report = SetupReport {
            resource_path: PathBuf::from("C:/PortableREAPER"),
            dry_run: true,
            resource_init: ResourceInitReport {
                resource_path: PathBuf::from("C:/PortableREAPER"),
                dry_run: true,
                portable: true,
                preflight: PreflightReport {
                    passed: true,
                    checks: Vec::new(),
                },
                actions: Vec::new(),
            },
            package_operation: PackageOperationReport {
                resource_path: PathBuf::from("C:/PortableREAPER"),
                dry_run: true,
                install_report: None,
                receipt_backup_path: None,
                receipt_backup_manifest_path: None,
                items: vec![PackageOperationItem {
                    package_id: PACKAGE_OSARA.to_string(),
                    plan_action: PlanActionKind::Install,
                    status: PackageOperationStatus::DeferredUnattended,
                    artifact: ArtifactDescriptor {
                        package_id: PACKAGE_OSARA.to_string(),
                        version: Version::parse("2026.1").unwrap(),
                        platform: Platform::Windows,
                        architecture: Architecture::X64,
                        kind: ArtifactKind::Installer,
                        url: "https://example.test/osara.exe".to_string(),
                        file_name: "osara.exe".to_string(),
                    },
                    cached_artifact: None,
                    install_action: None,
                    backup_paths: Vec::new(),
                    backup_manifest_path: None,
                    planned_execution: Some(PlannedExecutionPlan {
                        kind: PlannedExecutionKind::LaunchInstallerExecutable,
                        artifact_location: "https://example.test/osara.exe".to_string(),
                        program: Some("https://example.test/osara.exe".to_string()),
                        arguments: Vec::new(),
                        working_directory: None,
                        verification_paths: vec![
                            PathBuf::from("C:/PortableREAPER/UserPlugins"),
                            PathBuf::from("C:/PortableREAPER/osara"),
                        ],
                        requires_elevation: false,
                        freshness_paths: Vec::new(),
                    }),
                    manual_instruction: Some(ManualInstallInstruction {
                        title: "Manual install required for osara".to_string(),
                        steps: vec!["Use this artifact: https://example.test/osara.exe".to_string()],
                        notes: vec![
                            "The selected workflow preserves the current key map. Leave reaper-kb.ini unchanged.".to_string(),
                        ],
                    }),
                    message: "This build has not implemented the planned unattended vendor installer execution path yet. FRABBIT did not download or run the artifact.".to_string(),
                    message_code: frabbit_core::operation::PackageOperationMessage::DeferredUnattendedNotStaged {
                        artifact_kind: ArtifactKind::Installer,
                    },
                }],
            },
            configuration_steps: Vec::new(),
        };

        let summary =
            super::summarize_setup_report(&model, &report, super::KeymapChoice::PreserveCurrent);

        assert!(
            summary
                .detail_lines
                .iter()
                .any(|line| line.contains("Planned unattended execution"))
        );
        assert!(
            summary.detail_lines.iter().any(
                |line| line.contains("Runner:") && line.contains("Launch installer executable")
            )
        );
        assert!(summary.detail_lines.iter().any(|line| {
            line.contains("Note:") && line.contains("Leave reaper-kb.ini unchanged")
        }));
        // Architecture line + per-package plan action / status are now part
        // of the saved report so power users have everything the wizard hides.
        assert!(
            summary
                .detail_lines
                .iter()
                .any(|line| line.contains("Architecture:") && line.contains("x64"))
        );
        assert!(
            summary
                .detail_lines
                .iter()
                .any(|line| line.contains("Plan action:") && line.contains("Will be installed"))
        );
        assert!(
            summary
                .detail_lines
                .iter()
                .any(|line| line.contains("Status:") && line.contains("Deferred unattended"))
        );
    }

    #[test]
    fn setup_summary_includes_backup_paths_when_present() {
        let localizer = Localizer::embedded("en-US").unwrap();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            Vec::new(),
            None,
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );
        let report = SetupReport {
            resource_path: PathBuf::from("C:/PortableREAPER"),
            dry_run: false,
            resource_init: ResourceInitReport {
                resource_path: PathBuf::from("C:/PortableREAPER"),
                dry_run: false,
                portable: true,
                preflight: PreflightReport {
                    passed: true,
                    checks: Vec::new(),
                },
                actions: Vec::new(),
            },
            package_operation: PackageOperationReport {
                resource_path: PathBuf::from("C:/PortableREAPER"),
                dry_run: false,
                install_report: Some(InstallReport {
                    resource_path: PathBuf::from("C:/PortableREAPER"),
                    dry_run: false,
                    preflight: PreflightReport {
                        passed: true,
                        checks: Vec::new(),
                    },
                    receipt_written: true,
                    receipt_backup_path: Some(PathBuf::from(
                        "C:/PortableREAPER/FRABBIT/backups/unix-1/FRABBIT/install-state.json",
                    )),
                    backup_manifest_path: Some(PathBuf::from(
                        "C:/PortableREAPER/FRABBIT/backups/unix-1/backup-manifest.json",
                    )),
                    actions: vec![InstallFileReport {
                        package_id: PACKAGE_REAPACK.to_string(),
                        source_path: PathBuf::from("C:/cache/reaper_reapack-x64.dll"),
                        target_path: PathBuf::from(
                            "C:/PortableREAPER/UserPlugins/reaper_reapack-x64.dll",
                        ),
                        backup_path: Some(PathBuf::from(
                            "C:/PortableREAPER/FRABBIT/backups/unix-1/UserPlugins/reaper_reapack-x64.dll",
                        )),
                        action: InstallFileAction::Replaced,
                        size: 7,
                        sha256: "hash".to_string(),
                    }],
                }),
                receipt_backup_path: None,
                receipt_backup_manifest_path: None,
                items: vec![PackageOperationItem {
                    package_id: PACKAGE_REAPACK.to_string(),
                    plan_action: PlanActionKind::Update,
                    status: PackageOperationStatus::InstalledOrChecked,
                    artifact: ArtifactDescriptor {
                        package_id: PACKAGE_REAPACK.to_string(),
                        version: Version::parse("1.2.6").unwrap(),
                        platform: Platform::Windows,
                        architecture: Architecture::X64,
                        kind: ArtifactKind::ExtensionBinary,
                        url: "https://example.test/reaper_reapack-x64.dll".to_string(),
                        file_name: "reaper_reapack-x64.dll".to_string(),
                    },
                    cached_artifact: None,
                    install_action: None,
                    backup_paths: Vec::new(),
                    backup_manifest_path: None,
                    planned_execution: None,
                    manual_instruction: None,
                    message: "Single extension binary handled by FRABBIT installer.".to_string(),
                    message_code:
                        frabbit_core::operation::PackageOperationMessage::ExtensionBinaryInstalled,
                }],
            },
            configuration_steps: Vec::new(),
        };

        let summary =
            super::summarize_setup_report(&model, &report, super::KeymapChoice::PreserveCurrent);

        assert!(
            summary
                .detail_lines
                .iter()
                .any(|line| line.contains("Backup file:"))
        );
        assert!(
            summary
                .detail_lines
                .iter()
                .any(|line| line.contains("Receipt backup:"))
        );
        assert!(
            summary
                .detail_lines
                .iter()
                .any(|line| line.contains("Backup manifest:"))
        );
    }

    #[test]
    fn setup_summary_includes_unattended_receipt_backup_paths() {
        let localizer = Localizer::embedded("en-US").unwrap();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            Vec::new(),
            None,
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );
        let report = SetupReport {
            resource_path: PathBuf::from("C:/PortableREAPER"),
            dry_run: false,
            resource_init: ResourceInitReport {
                resource_path: PathBuf::from("C:/PortableREAPER"),
                dry_run: false,
                portable: true,
                preflight: PreflightReport {
                    passed: true,
                    checks: Vec::new(),
                },
                actions: Vec::new(),
            },
            package_operation: PackageOperationReport {
                resource_path: PathBuf::from("C:/PortableREAPER"),
                dry_run: false,
                install_report: None,
                receipt_backup_path: Some(PathBuf::from(
                    "C:/PortableREAPER/FRABBIT/backups/unattended-1/FRABBIT/install-state.json",
                )),
                receipt_backup_manifest_path: Some(PathBuf::from(
                    "C:/PortableREAPER/FRABBIT/backups/unattended-1/backup-manifest.json",
                )),
                items: vec![PackageOperationItem {
                    package_id: PACKAGE_OSARA.to_string(),
                    plan_action: PlanActionKind::Install,
                    status: PackageOperationStatus::InstalledOrChecked,
                    artifact: ArtifactDescriptor {
                        package_id: PACKAGE_OSARA.to_string(),
                        version: Version::parse("2026.1").unwrap(),
                        platform: Platform::Windows,
                        architecture: Architecture::X64,
                        kind: ArtifactKind::Installer,
                        url: "https://example.test/osara.exe".to_string(),
                        file_name: "osara.exe".to_string(),
                    },
                    cached_artifact: None,
                    install_action: None,
                    backup_paths: Vec::new(),
                    backup_manifest_path: None,
                    planned_execution: None,
                    manual_instruction: None,
                    message: "FRABBIT ran the upstream installer unattended, verified the expected target paths, and updated the FRABBIT receipt.".to_string(),
                    message_code: frabbit_core::operation::PackageOperationMessage::UnattendedInstalled,
                }],
            },
            configuration_steps: Vec::new(),
        };

        let summary =
            super::summarize_setup_report(&model, &report, super::KeymapChoice::PreserveCurrent);

        assert!(
            summary
                .detail_lines
                .iter()
                .any(|line| line.contains("Receipt backup:"))
        );
        assert!(
            summary
                .detail_lines
                .iter()
                .any(|line| line.contains("Backup manifest:"))
        );
    }

    #[test]
    fn wizard_error_summary_includes_selected_request_context() {
        let localizer = Localizer::embedded("en-US").unwrap();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            vec![fake_installation()],
            Some(0),
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );
        let request = sample_install_request(PathBuf::from("C:/PortableREAPER"));
        let error = frabbit_core::FrabbitError::PreflightFailed {
            message: "REAPER is running.".to_string(),
        };

        let summary = super::summarize_wizard_error(&model, &request, &error);

        assert_eq!(
            summary.status_line,
            "Installation failed. Review the error below."
        );
        assert!(
            summary
                .detail_lines
                .iter()
                .any(|line| line.contains("Packages selected: OSARA, ReaPack"))
        );
        assert!(summary.detail_lines.iter().any(|line| line == "KeyMaps"));
        assert!(
            summary
                .detail_lines
                .iter()
                .any(|line| line.contains("KeyMap will be installed"))
        );
        assert!(
            summary
                .detail_lines
                .iter()
                .any(|line| line.contains("Error: preflight failed: REAPER is running."))
        );
    }

    fn french_model() -> WizardModel {
        let localizer = Localizer::embedded("fr-FR").unwrap();
        model_from_plan(
            &localizer,
            Platform::MacOs,
            Architecture::Arm64,
            vec![fake_installation()],
            Some(0),
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        )
    }

    fn french_error_line(error: &frabbit_core::FrabbitError) -> String {
        let model = french_model();
        let request = sample_install_request(PathBuf::from("/Users/test/PortableREAPER"));
        let summary = super::summarize_wizard_error(&model, &request, error);
        summary
            .detail_lines
            .iter()
            .find(|line| line.starts_with("Erreur :"))
            .expect("the summary should carry an error line")
            .clone()
    }

    #[test]
    fn cancelled_authorization_is_explained_in_french_without_naming_windows() {
        let line = french_error_line(&frabbit_core::FrabbitError::UserCancelledElevation {
            program: "/tmp/surge.dmg".to_string(),
        });

        // The wizard replaces the technical English text with an actionable
        // sentence — no exit codes, no Windows wording on a Mac. It must NOT
        // claim the whole batch was wiped ("Rien n'a été installé") now that
        // failures are reported per package; it points at the per-package
        // details instead.
        assert!(!line.contains("cancelled or declined"));
        assert!(!line.contains("Rien n'a été installé"));
        assert!(line.contains("détail par paquet"));
        if cfg!(target_os = "macos") {
            assert!(!line.contains("Windows"));
            assert!(line.contains("mot de passe administrateur"));
        } else {
            assert!(line.contains("REAPER portable"));
        }
    }

    #[test]
    fn failed_pkg_installer_is_explained_in_french_with_its_exit_code() {
        let line = french_error_line(&frabbit_core::FrabbitError::PkgInstallerFailed {
            image: PathBuf::from("/tmp/surge.dmg"),
            exit_code: Some(1),
        });

        assert!(line.contains("L'installateur macOS"));
        assert!(line.contains("code 1"));
        assert!(line.contains("FRABBIT/logs"));
    }

    #[test]
    fn failed_pkg_installer_without_exit_code_still_reads_as_a_sentence() {
        let line = french_error_line(&frabbit_core::FrabbitError::PkgInstallerFailed {
            image: PathBuf::from("/tmp/surge.dmg"),
            exit_code: None,
        });

        assert!(line.contains("code inconnu"));
    }

    #[test]
    fn failed_app_bundle_install_points_at_the_destination_folder_in_french() {
        let line = french_error_line(&frabbit_core::FrabbitError::AppBundleInstallFailed {
            destination: PathBuf::from("/Applications"),
            message: "Permission denied (os error 13)".to_string(),
        });

        assert!(line.contains("/Applications"));
        assert!(line.contains("droit d'écrire"));
        assert!(!line.contains("os error 13"));
    }

    #[test]
    fn unmapped_errors_keep_their_technical_text() {
        let line = french_error_line(&frabbit_core::FrabbitError::PreflightFailed {
            message: "REAPER is running.".to_string(),
        });

        assert!(line.contains("preflight failed: REAPER is running."));
    }

    #[test]
    fn saved_report_keeps_the_technical_error_text_for_diagnosis() {
        let dir = tempdir().unwrap();
        let model = french_model();
        let request = sample_install_request(dir.path().join("PortableREAPER"));
        let error = frabbit_core::FrabbitError::UserCancelledElevation {
            program: "/tmp/surge.dmg".to_string(),
        };

        let report = super::wizard_outcome_report_from_error(&model, &request, &error);

        // The wizard shows the friendly sentence; the report keeps the raw
        // text so a failure can still be diagnosed from the log file.
        let technical = error.to_string();
        assert_eq!(report.error_message.as_deref(), Some(technical.as_str()));
        assert!(technical.contains("/tmp/surge.dmg"));
    }

    #[test]
    fn saves_wizard_outcome_error_report_under_resource_logs() {
        let dir = tempdir().unwrap();
        let localizer = Localizer::embedded("en-US").unwrap();
        let model = model_from_plan(
            &localizer,
            Platform::Windows,
            Architecture::X64,
            vec![fake_installation()],
            Some(0),
            InstallPlan {
                target: None,
                actions: Vec::new(),
                notes: Vec::new(),
            },
        );
        let request = sample_install_request(dir.path().join("PortableREAPER"));
        let error = frabbit_core::FrabbitError::PreflightFailed {
            message: "Target path blocked".to_string(),
        };
        let report = super::wizard_outcome_report_from_error(&model, &request, &error);

        let path = super::save_wizard_outcome_report(&report).unwrap();
        let json_path = path.with_extension("json");

        assert!(path.starts_with(dir.path().join("PortableREAPER/FRABBIT/logs")));
        assert!(path.is_file());
        assert!(json_path.is_file());
        let content = std::fs::read_to_string(path).unwrap();
        assert!(content.contains("status: error"));
        assert!(content.contains("error_message: preflight failed: Target path blocked"));
    }

    #[test]
    fn saves_wizard_setup_report_under_resource_logs() {
        let dir = tempdir().unwrap();
        let report = empty_setup_report(dir.path().join("PortableREAPER"));

        let path = super::save_wizard_setup_report(&report).unwrap();
        let json_path = path.with_extension("json");

        assert!(path.starts_with(dir.path().join("PortableREAPER/FRABBIT/logs")));
        assert!(path.is_file());
        assert!(json_path.is_file());
        let content = std::fs::read_to_string(path).unwrap();
        assert!(content.contains("FRABBIT Report"));
        assert!(content.contains("resource_path:"));
    }

    fn fake_installation() -> Installation {
        Installation {
            kind: InstallationKind::Portable,
            platform: Platform::Windows,
            app_path: PathBuf::from("C:/REAPER/reaper.exe"),
            resource_path: PathBuf::from("C:/REAPER"),
            version: Some(Version::parse("7.69").unwrap()),
            architecture: Some(Architecture::X64),
            writable: true,
            confidence: Confidence::High,
            evidence: Vec::new(),
        }
    }

    fn fake_standard_installation() -> Installation {
        Installation {
            kind: InstallationKind::Standard,
            platform: Platform::Windows,
            app_path: PathBuf::from("C:/Program Files/REAPER/reaper.exe"),
            resource_path: PathBuf::from("C:/Users/Test/AppData/Roaming/REAPER"),
            version: Some(Version::parse("7.69").unwrap()),
            architecture: Some(Architecture::X64),
            writable: true,
            confidence: Confidence::High,
            evidence: Vec::new(),
        }
    }

    fn empty_setup_report(resource_path: PathBuf) -> SetupReport {
        SetupReport {
            resource_path: resource_path.clone(),
            dry_run: true,
            resource_init: ResourceInitReport {
                resource_path: resource_path.clone(),
                dry_run: true,
                portable: true,
                preflight: PreflightReport {
                    passed: true,
                    checks: Vec::new(),
                },
                actions: Vec::new(),
            },
            package_operation: PackageOperationReport {
                resource_path,
                dry_run: true,
                install_report: None,
                receipt_backup_path: None,
                receipt_backup_manifest_path: None,
                items: Vec::new(),
            },
            configuration_steps: Vec::new(),
        }
    }

    fn sample_install_request(resource_path: PathBuf) -> WizardInstallRequest {
        WizardInstallRequest {
            resource_path: resource_path.clone(),
            package_ids: vec![PACKAGE_OSARA.to_string(), PACKAGE_REAPACK.to_string()],
            platform: Platform::Windows,
            architecture: Architecture::X64,
            portable: true,
            target_app_path: Some(resource_path.join("reaper.exe")),
            dry_run: false,
            allow_reaper_running: false,
            stage_unsupported: true,
            keymap_choice: KeymapChoice::Osara,
            cache_dir: PathBuf::from("C:/cache"),
            force_reinstall_packages: Vec::new(),
            configuration_step_ids: Vec::new(),
            active_locale: "fr-FR".to_string(),
        }
    }
}
