use std::path::PathBuf;

use crate::artifact::ArtifactKind;
use crate::model::Platform;

use super::{PackageAutomationSupport, PlannedAutomationKind};

pub(super) const TITLE: &str = "Syntherceptor";

/// Folder the upstream NSIS script installs into. It targets
/// `$PROGRAMFILES64`, so this sits under `%ProgramFiles%` even for the
/// `x86` subfolder it also creates — the `(x86)` root is never used.
const INSTALL_FOLDER: &str = "syntherceptor";

/// Windows-only vendor installer. Upstream publishes no macOS asset at
/// all, so there is nothing to route on that platform.
pub(super) fn automation_support_for(
    kind: ArtifactKind,
    platform: Platform,
) -> Option<PackageAutomationSupport> {
    match (kind, platform) {
        (ArtifactKind::Installer, Platform::Windows) => Some(
            PackageAutomationSupport::AvailableUnattended(PlannedAutomationKind::VendorInstaller),
        ),
        _ => None,
    }
}

pub(super) fn installer_arguments(kind: ArtifactKind, platform: Platform) -> Option<Vec<String>> {
    match (kind, platform) {
        (ArtifactKind::Installer, Platform::Windows) => Some(syntherceptor_nsis_arguments()),
        _ => None,
    }
}

/// NSIS silent-install switch. Syntherceptor's installer is NSIS
/// (Nullsoft), not Inno Setup, so the Surge XT flag set does not apply:
/// `/S` is the whole unattended contract, and it is case-sensitive.
///
/// The installer manifest declares `requireAdministrator`, so this has to
/// run elevated — see `package_requires_elevation`, which returns `true`
/// for this package. An NSIS `requireAdministrator` installer launched
/// with `/S` from an unelevated parent shows no prompt and silently does
/// nothing at all.
fn syntherceptor_nsis_arguments() -> Vec<String> {
    vec!["/S".to_string()]
}

/// Paths post-install verification expects. `verification_paths` is a
/// conjunction — every listed path must exist — so only assert what the
/// installer always writes. Both architecture subfolders are created
/// together by the same NSIS script, and both live under the *native*
/// `%ProgramFiles%` root (the script uses `$PROGRAMFILES64`), so naming
/// them both is safe here in a way it would not be for a package that
/// splits across the `(x86)` root.
pub(super) fn verification_paths(platform: Platform) -> Vec<PathBuf> {
    match platform {
        Platform::Windows => {
            let Some(program_files) = frabbit_platform::windows_program_files_dir() else {
                return Vec::new();
            };
            let root = program_files.join(INSTALL_FOLDER);
            vec![
                root.join("x64").join("syntherceptor.dll"),
                root.join("x86").join("syntherceptor.dll"),
            ]
        }
        Platform::MacOs => Vec::new(),
    }
}

/// Files the receipt should reference after a successful run, filtered to
/// the ones actually on disk so the receipt never claims a path the
/// installer didn't create.
///
/// The receipt is the *only* usable version source for this package: the
/// vendor hardcodes `DisplayVersion` to "1.0" in its uninstall key and
/// ships DLLs with no VERSIONINFO resource, so nothing on disk reveals
/// which build is installed. `verify_package_receipt` compares existence
/// and size, and these DLLs change size between builds, so the receipt
/// probe stays meaningful in practice.
pub(super) fn receipt_paths(platform: Platform) -> Vec<PathBuf> {
    verification_paths(platform)
        .into_iter()
        .filter(|path| path.exists())
        .collect()
}
