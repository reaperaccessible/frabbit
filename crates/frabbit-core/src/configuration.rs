//! Post-install configuration steps.
//!
//! A configuration step is a chunk of work that runs *after* the package
//! install pipeline has finished, typically to wire newly-installed
//! packages into REAPER's per-target config files. Today the only
//! builtin step is "add the REAPER Accessibility ReaPack remote to
//! `reapack.ini`"; more steps (CLI prefs, REAPER `.ini` tweaks, etc.)
//! can be added later by extending `ConfigurationStepKind`.
//!
//! The wizard UI surfaces these as a separate "Configuration" group in
//! the same tree the user picks packages in. CLI users opt in via
//! explicit flags.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::Result;
use crate::package::PACKAGE_REAPACK;
use crate::reapack::{
    CuratedDefaultsOutcome, RemoteUpsertOutcome, apply_curated_reapack_defaults,
    is_remote_configured_with_name, upsert_remote,
};

/// Stable id for the "configure REAPER Accessibility ReaPack remote"
/// step. Used by callers (CLI, wizard) to identify the step across
/// runs.
pub const CONFIG_REAPER_ACCESSIBILITY_REPACK_REMOTE: &str =
    "reapack-add-reaper-accessibility-remote";

/// Stable id for the always-on "curate ReaPack defaults" action FRABBIT
/// runs whenever ReaPack is installed or already present: it writes
/// `[general] version` and `[install] autoinstall=1` into `reapack.ini`
/// so ReaPack never seeds its default repositories, while the ones that
/// are configured (ReaperAccessible) install on every synchronize. This is *not* a user-selectable
/// step — FRABBIT must not impose repositories, so the safe defaults are
/// applied unconditionally rather than offered as an opt-in row.
pub const CONFIG_REAPACK_CURATED_DEFAULTS: &str = "reapack-curated-defaults";

/// Display name to write into `reapack.ini`'s `remote<N>=<name>|...`
/// entry. ReaPack shows this in its Manage Repositories UI.
// These MUST match the `name` attribute declared in each repository's
// `index.xml` (`ReaperAccessible scripts` / `ReaperAccessible scripts US`).
// ReaPack derives the on-disk scripts folder from this name, and REAPER
// derives each script's action-command id from its path — so a mismatched
// name lands the scripts in the wrong folder and breaks the key map bindings
// that reference them.
const REAPER_ACCESSIBLE_REPACK_NAME_FR: &str = "ReaperAccessible scripts";
const REAPER_ACCESSIBLE_REPACK_NAME_EN: &str = "ReaperAccessible scripts US";
/// Repository index URLs per language.
const REAPER_ACCESSIBLE_REPACK_URL_FR: &str =
    "https://github.com/reaperaccessible/rap_fr/raw/main/index.xml";
const REAPER_ACCESSIBLE_REPACK_URL_EN: &str =
    "https://github.com/reaperaccessible/rap_en/raw/main/index.xml";

/// One unit of post-install configuration work the wizard / CLI can
/// offer to the user. Steps are declarative — `kind` carries the data
/// `apply_configuration_step` needs to actually perform the work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigurationStep {
    pub id: String,
    /// Fluent key for the step's display name (shown in the wizard
    /// tree row and the Review/Done summaries).
    pub display_name_key: String,
    /// Fluent key for the human-readable explanation shown in the
    /// wizard's package-details pane.
    pub display_description_key: String,
    /// `true` ⇒ check the wizard row by default and have the CLI's
    /// "auto-apply recommended configuration" path enable it. The user
    /// can still untick it.
    pub recommended: bool,
    /// Package the step depends on. The wizard disables (greys out)
    /// the row when this package isn't already installed *and* isn't
    /// queued for install in the current plan; the CLI refuses to run
    /// the step in the same situation.
    pub requires_package_id: Option<String>,
    pub kind: ConfigurationStepKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "kind")]
pub enum ConfigurationStepKind {
    /// Append (or upsert) a remote repository under ReaPack's
    /// `[remotes]` section in `<resource_path>/reapack.ini`. Idempotent
    /// on URL: re-running the wizard doesn't add a duplicate.
    AddReapackRemote { name: String, url: String },
}

/// Outcome of applying a single configuration step. Mirrors the
/// per-package status types so reports can stitch them in alongside
/// `PackageOperationItem`. `message` is a stable English form for
/// the saved JSON report; `message_code` is the structured shape the
/// wizard / CLI dispatch on to produce a localized string.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigurationStepReport {
    pub step_id: String,
    pub status: ConfigurationStatus,
    pub message: String,
    #[serde(default)]
    pub message_code: ConfigurationMessage,
}

/// Structured message variants for [`ConfigurationStepReport`]. The
/// wizard's done-page summary localizes by dispatching on the variant
/// instead of inserting `message` verbatim into a translated wrapper
/// (which would otherwise leave English fragments in a German UI).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case", tag = "code")]
pub enum ConfigurationMessage {
    /// `AddReapackRemote` step ran and the URL was already in
    /// `reapack.ini`'s `[remotes]` section.
    ReapackRemoteAlreadyPresent { name: String, url: String },
    /// `AddReapackRemote` step appended a new remote into an existing
    /// `reapack.ini`.
    ReapackRemoteAdded { name: String, url: String },
    /// `AddReapackRemote` step created `reapack.ini` from scratch.
    ReapackRemoteCreatedFile { name: String, url: String },
    /// `AddReapackRemote` step found the URL under a stale name and
    /// corrected it to the canonical name (which ReaPack uses as the
    /// scripts folder).
    ReapackRemoteRenamed { name: String, url: String },
    /// Dry-run preview of an `AddReapackRemote` step.
    ReapackRemoteDryRun { name: String, url: String },
    /// Curated-defaults action wrote (or updated) `reapack.ini` to skip
    /// ReaPack's default repositories and disable auto-install.
    ReapackDefaultsCurated,
    /// Curated-defaults action found an existing ReaPack config and left
    /// it completely untouched (no repo removed, no setting overridden).
    ReapackDefaultsLeftExisting,
    /// Dry-run preview of the curated-defaults action.
    ReapackDefaultsCuratedDryRun,
    /// User opted out of this configuration step.
    Skipped { step_id: String },
    /// The step's `requires_package_id` dependency wasn't satisfied.
    SkippedDependencyMissing { step_id: String, dep_id: String },
    /// Generic "applied with no observable change" fallback used by
    /// [`skipped_step_report`] when called with `Applied`.
    #[default]
    AppliedNoOp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConfigurationStatus {
    /// Step ran and the configuration is now in place (whether we
    /// wrote anything or it was already correct).
    Applied,
    /// User opted out (or didn't opt in for non-recommended steps).
    Skipped,
    /// The step's `requires_package_id` dependency isn't satisfied —
    /// e.g. the user wants to add a ReaPack remote but didn't install
    /// ReaPack and it isn't already on disk.
    SkippedDependencyMissing,
    /// `dry_run` was set; we didn't write anything but report what
    /// would have happened.
    DryRun,
}

/// All configuration steps FRABBIT knows how to run. The ReaPack
/// repository URL is selected based on the active locale: French users
/// get the French resources, everyone else gets the English ones.
pub fn builtin_configuration_steps(active_locale: &str) -> Vec<ConfigurationStep> {
    let (name, url) = if active_locale.starts_with("fr") {
        (
            REAPER_ACCESSIBLE_REPACK_NAME_FR,
            REAPER_ACCESSIBLE_REPACK_URL_FR,
        )
    } else {
        (
            REAPER_ACCESSIBLE_REPACK_NAME_EN,
            REAPER_ACCESSIBLE_REPACK_URL_EN,
        )
    };

    vec![ConfigurationStep {
        id: CONFIG_REAPER_ACCESSIBILITY_REPACK_REMOTE.to_string(),
        display_name_key: "config-reapack-reaper-accessibility-name".to_string(),
        display_description_key: "config-reapack-reaper-accessibility-description".to_string(),
        recommended: true,
        requires_package_id: Some(PACKAGE_REAPACK.to_string()),
        kind: ConfigurationStepKind::AddReapackRemote {
            name: name.to_string(),
            url: url.to_string(),
        },
    }]
}

/// `true` when the on-disk state under `resource_path` already
/// reflects what `step` would write. Used by the wizard to grey out
/// the row (and by the CLI's auto-include path to suppress recommended
/// steps that are already in place) so we don't offer work that would
/// be a no-op. Returns `Ok(false)` for steps whose target doesn't
/// exist yet (e.g. no `reapack.ini` at all).
pub fn is_configuration_step_applied(
    resource_path: &Path,
    step: &ConfigurationStep,
) -> Result<bool> {
    match &step.kind {
        ConfigurationStepKind::AddReapackRemote { name, url } => {
            // Name-aware on purpose: a URL present under a STALE name (an
            // older FRABBIT wrote "ReaperAccessible FR") must read as
            // not-yet-applied, so the wizard keeps the step actionable and
            // `upsert_remote` gets to rename it. A plain URL check would
            // report "already done" and silently skip the correction.
            is_remote_configured_with_name(resource_path, name, url)
        }
    }
}

/// Apply a single configuration step. Caller decides whether to run it
/// (selection + dependency check live in the wizard / CLI plumbing);
/// this function just performs the work.
pub fn apply_configuration_step(
    resource_path: &Path,
    step: &ConfigurationStep,
    dry_run: bool,
) -> Result<ConfigurationStepReport> {
    if dry_run {
        let (message, message_code) = dry_run_message_for(step);
        return Ok(ConfigurationStepReport {
            step_id: step.id.clone(),
            status: ConfigurationStatus::DryRun,
            message,
            message_code,
        });
    }

    match &step.kind {
        ConfigurationStepKind::AddReapackRemote { name, url } => {
            let outcome = upsert_remote(resource_path, name, url)?;
            let (message, message_code) = match outcome {
                RemoteUpsertOutcome::AlreadyPresent => (
                    format!(
                        "ReaPack remote {name:?} ({url}) is already configured in reapack.ini."
                    ),
                    ConfigurationMessage::ReapackRemoteAlreadyPresent {
                        name: name.clone(),
                        url: url.clone(),
                    },
                ),
                RemoteUpsertOutcome::Added => (
                    format!("Added ReaPack remote {name:?} ({url}) to reapack.ini."),
                    ConfigurationMessage::ReapackRemoteAdded {
                        name: name.clone(),
                        url: url.clone(),
                    },
                ),
                RemoteUpsertOutcome::CreatedFile => (
                    format!("Created reapack.ini with ReaPack remote {name:?} ({url})."),
                    ConfigurationMessage::ReapackRemoteCreatedFile {
                        name: name.clone(),
                        url: url.clone(),
                    },
                ),
                RemoteUpsertOutcome::Renamed => (
                    format!(
                        "Corrected the ReaPack remote name to {name:?} for ({url}) in reapack.ini."
                    ),
                    ConfigurationMessage::ReapackRemoteRenamed {
                        name: name.clone(),
                        url: url.clone(),
                    },
                ),
            };
            Ok(ConfigurationStepReport {
                step_id: step.id.clone(),
                status: ConfigurationStatus::Applied,
                message,
                message_code,
            })
        }
    }
}

/// Apply FRABBIT's always-on curated ReaPack defaults and return a
/// report the wizard / CLI can fold in alongside the opt-in steps. Unlike
/// [`apply_configuration_step`], this isn't tied to a user selection —
/// callers run it unconditionally whenever ReaPack is installed or part
/// of the plan, because FRABBIT must not let ReaPack impose default
/// repositories or auto-install scripts the user never chose.
pub fn apply_reapack_curated_defaults(
    resource_path: &Path,
    dry_run: bool,
) -> Result<ConfigurationStepReport> {
    if dry_run {
        return Ok(ConfigurationStepReport {
            step_id: CONFIG_REAPACK_CURATED_DEFAULTS.to_string(),
            status: ConfigurationStatus::DryRun,
            message: "Would configure ReaPack to skip its default repositories and disable automatic installation of scripts.".to_string(),
            message_code: ConfigurationMessage::ReapackDefaultsCuratedDryRun,
        });
    }

    let outcome = apply_curated_reapack_defaults(resource_path)?;
    let (message, message_code) = match outcome {
        CuratedDefaultsOutcome::LeftExisting => (
            "ReaPack already had its own configuration; left it untouched — no repository removed, no setting changed.".to_string(),
            ConfigurationMessage::ReapackDefaultsLeftExisting,
        ),
        CuratedDefaultsOutcome::Updated | CuratedDefaultsOutcome::CreatedFile => (
            "Configured ReaPack to skip its default repositories and disable automatic installation, so synchronizing won't pull in unwanted scripts.".to_string(),
            ConfigurationMessage::ReapackDefaultsCurated,
        ),
    };
    Ok(ConfigurationStepReport {
        step_id: CONFIG_REAPACK_CURATED_DEFAULTS.to_string(),
        status: ConfigurationStatus::Applied,
        message,
        message_code,
    })
}

fn dry_run_message_for(step: &ConfigurationStep) -> (String, ConfigurationMessage) {
    match &step.kind {
        ConfigurationStepKind::AddReapackRemote { name, url } => (
            format!("Would add ReaPack remote {name:?} ({url}) to reapack.ini."),
            ConfigurationMessage::ReapackRemoteDryRun {
                name: name.clone(),
                url: url.clone(),
            },
        ),
    }
}

/// Build a "skipped" report for the case where the user didn't opt in
/// or the step's dependency is missing. Centralised so callers don't
/// have to hand-roll the message.
pub fn skipped_step_report(
    step: &ConfigurationStep,
    status: ConfigurationStatus,
) -> ConfigurationStepReport {
    let (message, message_code) = match status {
        ConfigurationStatus::Skipped => (
            format!("Configuration step {:?} was not selected.", step.id),
            ConfigurationMessage::Skipped {
                step_id: step.id.clone(),
            },
        ),
        ConfigurationStatus::SkippedDependencyMissing => {
            let dep = step
                .requires_package_id
                .clone()
                .unwrap_or_else(|| "(unknown package)".to_string());
            (
                format!(
                    "Configuration step {:?} skipped because its dependency package {dep:?} was not installed and is not part of this plan.",
                    step.id,
                ),
                ConfigurationMessage::SkippedDependencyMissing {
                    step_id: step.id.clone(),
                    dep_id: dep,
                },
            )
        }
        ConfigurationStatus::Applied => (
            format!("Configuration step {:?} applied without changes.", step.id),
            ConfigurationMessage::AppliedNoOp,
        ),
        ConfigurationStatus::DryRun => dry_run_message_for(step),
    };
    ConfigurationStepReport {
        step_id: step.id.clone(),
        status,
        message,
        message_code,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn builtin_steps_use_french_repo_for_french_locale() {
        let steps = builtin_configuration_steps("fr-FR");
        let step = steps
            .iter()
            .find(|s| s.id == CONFIG_REAPER_ACCESSIBILITY_REPACK_REMOTE)
            .expect("ReaperAccessible ReaPack remote step is missing");
        assert!(step.recommended);
        assert_eq!(step.requires_package_id.as_deref(), Some(PACKAGE_REAPACK));
        match &step.kind {
            ConfigurationStepKind::AddReapackRemote { name, url } => {
                // Must match the rap_fr index.xml `name` attribute exactly.
                assert_eq!(name, "ReaperAccessible scripts");
                assert_eq!(
                    url,
                    "https://github.com/reaperaccessible/rap_fr/raw/main/index.xml"
                );
            }
        }
    }

    #[test]
    fn builtin_steps_use_english_repo_for_english_locale() {
        let steps = builtin_configuration_steps("en-US");
        let step = steps
            .iter()
            .find(|s| s.id == CONFIG_REAPER_ACCESSIBILITY_REPACK_REMOTE)
            .unwrap();
        match &step.kind {
            ConfigurationStepKind::AddReapackRemote { name, url } => {
                // Must match the rap_en index.xml `name` attribute exactly.
                assert_eq!(name, "ReaperAccessible scripts US");
                assert_eq!(
                    url,
                    "https://github.com/reaperaccessible/rap_en/raw/main/index.xml"
                );
            }
        }
    }

    #[test]
    fn apply_writes_reapack_ini_when_not_dry_run() {
        let dir = tempdir().unwrap();
        let steps = builtin_configuration_steps("fr-FR");
        let step = steps
            .iter()
            .find(|s| s.id == CONFIG_REAPER_ACCESSIBILITY_REPACK_REMOTE)
            .unwrap();

        let report = apply_configuration_step(dir.path(), step, false).unwrap();
        assert_eq!(report.status, ConfigurationStatus::Applied);
        assert!(
            dir.path()
                .join(crate::reapack::REAPACK_INI_RELATIVE_PATH)
                .is_file()
        );
    }

    #[test]
    fn apply_does_not_touch_disk_when_dry_run() {
        let dir = tempdir().unwrap();
        let steps = builtin_configuration_steps("fr-FR");
        let step = steps
            .iter()
            .find(|s| s.id == CONFIG_REAPER_ACCESSIBILITY_REPACK_REMOTE)
            .unwrap();

        let report = apply_configuration_step(dir.path(), step, true).unwrap();
        assert_eq!(report.status, ConfigurationStatus::DryRun);
        assert!(
            !dir.path()
                .join(crate::reapack::REAPACK_INI_RELATIVE_PATH)
                .exists()
        );
    }

    #[test]
    fn is_applied_reports_false_when_remote_missing_then_true_after_apply() {
        let dir = tempdir().unwrap();
        let steps = builtin_configuration_steps("fr-FR");
        let step = steps
            .iter()
            .find(|s| s.id == CONFIG_REAPER_ACCESSIBILITY_REPACK_REMOTE)
            .unwrap();

        assert!(!is_configuration_step_applied(dir.path(), step).unwrap());
        apply_configuration_step(dir.path(), step, false).unwrap();
        assert!(is_configuration_step_applied(dir.path(), step).unwrap());
    }

    #[test]
    fn is_applied_reports_false_when_url_present_under_a_stale_name() {
        // The exact reproduction: an older FRABBIT wrote the FR repo under
        // "ReaperAccessible FR". The step must read as NOT applied so the
        // wizard keeps it actionable and the rename can run — a URL-only
        // check would wrongly report "done" and the wrong scripts folder
        // would stick.
        let dir = tempdir().unwrap();
        let ini_path = dir.path().join(crate::reapack::REAPACK_INI_RELATIVE_PATH);
        std::fs::write(
            &ini_path,
            "[remotes]\nsize=1\nremote0=ReaperAccessible FR|https://github.com/reaperaccessible/rap_fr/raw/main/index.xml|1|2\n",
        )
        .unwrap();

        let steps = builtin_configuration_steps("fr-FR");
        let step = steps
            .iter()
            .find(|s| s.id == CONFIG_REAPER_ACCESSIBILITY_REPACK_REMOTE)
            .unwrap();

        // Stale name → not applied → the step stays selectable.
        assert!(!is_configuration_step_applied(dir.path(), step).unwrap());

        // Running it corrects the name in place, and then it reads as applied.
        let report = apply_configuration_step(dir.path(), step, false).unwrap();
        assert_eq!(report.status, ConfigurationStatus::Applied);
        assert!(is_configuration_step_applied(dir.path(), step).unwrap());
        let ini = std::fs::read_to_string(&ini_path).unwrap();
        assert!(ini.contains("remote0=ReaperAccessible scripts|"));
        assert!(!ini.contains("ReaperAccessible FR"));
    }

    #[test]
    fn curated_defaults_apply_writes_and_reports_applied() {
        let dir = tempdir().unwrap();
        let report = apply_reapack_curated_defaults(dir.path(), false).unwrap();
        assert_eq!(report.step_id, CONFIG_REAPACK_CURATED_DEFAULTS);
        assert_eq!(report.status, ConfigurationStatus::Applied);
        assert_eq!(
            report.message_code,
            ConfigurationMessage::ReapackDefaultsCurated
        );

        let ini =
            std::fs::read_to_string(dir.path().join(crate::reapack::REAPACK_INI_RELATIVE_PATH))
                .unwrap();
        assert!(ini.contains("version=4"));
        assert!(ini.contains("autoinstall=1"));

        // Second run finds the config it wrote and leaves it untouched.
        let again = apply_reapack_curated_defaults(dir.path(), false).unwrap();
        assert_eq!(
            again.message_code,
            ConfigurationMessage::ReapackDefaultsLeftExisting
        );
    }

    #[test]
    fn curated_defaults_dry_run_does_not_touch_disk() {
        let dir = tempdir().unwrap();
        let report = apply_reapack_curated_defaults(dir.path(), true).unwrap();
        assert_eq!(report.status, ConfigurationStatus::DryRun);
        assert_eq!(
            report.message_code,
            ConfigurationMessage::ReapackDefaultsCuratedDryRun
        );
        assert!(
            !dir.path()
                .join(crate::reapack::REAPACK_INI_RELATIVE_PATH)
                .exists()
        );
    }

    #[test]
    fn apply_is_idempotent_across_repeat_runs() {
        let dir = tempdir().unwrap();
        let steps = builtin_configuration_steps("fr-FR");
        let step = steps
            .iter()
            .find(|s| s.id == CONFIG_REAPER_ACCESSIBILITY_REPACK_REMOTE)
            .unwrap();

        apply_configuration_step(dir.path(), step, false).unwrap();
        let second = apply_configuration_step(dir.path(), step, false).unwrap();
        assert_eq!(second.status, ConfigurationStatus::Applied);
        assert!(second.message.contains("already configured"));
    }
}
