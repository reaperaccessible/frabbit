//! Platform-specific OS API bindings for FRABBIT.
//!
//! This crate isolates the Windows/macOS native-API code (file-version probes,
//! and in future slices: disk-image mounting, code-signing verification) from
//! the cross-platform package engine in `frabbit-core`. Functions here return
//! plain Rust types (no `FrabbitError`, no `Version`) so the boundary stays one
//! way: `frabbit-core` depends on `frabbit-platform`, never the reverse.
//!
//! The first slice exports `read_file_version_parts`, which wraps the Windows
//! VersionInfo APIs. On macOS and other targets it is a no-op that returns
//! `None` so callers don't have to spread `cfg(windows)` everywhere.

pub mod app_bundle;
pub mod arch;
pub mod disk_image;
pub mod elevation;
pub mod exe_replace;
pub mod file_version;
pub mod jaws;
pub mod komplete_kontrol;
pub mod locale;
pub mod paths;
pub mod registry;
pub mod signature;

pub use app_bundle::{
    AppBundleError, app_bundle_is_replaceable, current_app_bundle, relaunch_app_bundle,
    replace_app_bundle,
};
pub use arch::is_running_under_rosetta;
pub use disk_image::{
    DiskImageError, MountedDiskImage, copy_directory_recursive, find_app_bundle_in_directory,
    install_app_bundle_from_disk_image, mount_disk_image, run_pkg_installer_from_disk_image,
};
pub use elevation::{ElevationError, needs_runas_to_elevate, run_elevated_and_wait};
pub use file_version::{
    read_file_version_parts, read_file_version_string, read_string_file_info_key,
};
pub use jaws::{JawsInstall, detect_jaws_install, detect_jaws_install_under, is_jaws_installed};
pub use komplete_kontrol::is_komplete_kontrol_installed;
pub use locale::os_default_locale;
pub use paths::{
    user_appdata_dir, user_home_dir, user_local_appdata_dir, windows_common_program_files_dir,
    windows_common_program_files_dirs, windows_program_data_dir, windows_program_files_dir,
    windows_program_files_dirs,
};
pub use registry::{
    read_uninstall_display_version, read_uninstall_install_location, read_uninstall_value,
};
pub use signature::{SignatureVerdict, verify_executable_signature};
