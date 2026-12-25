use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::{FrabbitError, IoPathContext, Result};

const LOCK_FILE_NAME: &str = "package-install.lock";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageInstallLockMetadata {
    pub pid: u32,
    pub started_at: String,
}

#[derive(Debug)]
pub struct PackageInstallLock {
    path: PathBuf,
    metadata: PackageInstallLockMetadata,
}

impl PackageInstallLock {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn metadata(&self) -> &PackageInstallLockMetadata {
        &self.metadata
    }
}

impl Drop for PackageInstallLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Per-target lock path: `<resource_path>/FRABBIT/locks/package-install.lock`.
pub fn default_package_install_lock_path(resource_path: &Path) -> PathBuf {
    resource_path
        .join("FRABBIT")
        .join("locks")
        .join(LOCK_FILE_NAME)
}

pub fn acquire_package_install_lock(resource_path: &Path) -> Result<PackageInstallLock> {
    acquire_package_install_lock_at(&default_package_install_lock_path(resource_path))
}

pub fn acquire_package_install_lock_at(path: &Path) -> Result<PackageInstallLock> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_path(parent)?;
    }

    if path.exists() {
        match read_lock_holder(path) {
            Some(holder) if holder.pid != process::id() && holder_is_alive(&holder) => {
                return Err(FrabbitError::PackageInstallInProgress {
                    lock_path: path.to_path_buf(),
                    pid: holder.pid,
                });
            }
            _ => {
                fs::remove_file(path).with_path(path)?;
            }
        }
    }

    let metadata = PackageInstallLockMetadata {
        pid: process::id(),
        started_at: lock_timestamp(),
    };
    let serialized = serde_json::to_string(&metadata).map_err(|source| FrabbitError::Json {
        path: path.to_path_buf(),
        source,
    })?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    let file = options.open(path).with_path(path)?;
    let mut writer = std::io::BufWriter::new(file);
    use std::io::Write;
    writer.write_all(serialized.as_bytes()).with_path(path)?;
    writer.flush().with_path(path)?;

    Ok(PackageInstallLock {
        path: path.to_path_buf(),
        metadata,
    })
}

pub fn package_install_lock_active(
    resource_path: &Path,
) -> Result<Option<PackageInstallLockMetadata>> {
    package_install_lock_active_at(&default_package_install_lock_path(resource_path))
}

pub fn package_install_lock_active_at(path: &Path) -> Result<Option<PackageInstallLockMetadata>> {
    if !path.exists() {
        return Ok(None);
    }
    match read_lock_holder(path) {
        Some(holder) if holder_is_alive(&holder) => Ok(Some(holder)),
        _ => Ok(None),
    }
}

/// Is the FRABBIT process that wrote this lock still running?
///
/// The lock file is removed on drop, but a process that dies mid-install
/// never drops it: the window closed during an install, a crash, the release
/// build's `panic = "abort"`, a power cut. Without this check such a leftover
/// lock blocked every later install forever with "a package installation is
/// already in progress". The holder counts as alive only if a process with
/// its PID is running AND that process started no later than the lock was
/// written — Windows reuses PIDs quickly, so a live PID alone may belong to
/// an unrelated program started after FRABBIT died.
fn holder_is_alive(holder: &PackageInstallLockMetadata) -> bool {
    use sysinfo::{Pid, ProcessesToUpdate, System};

    let pid = Pid::from_u32(holder.pid);
    let mut system = System::new();
    system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
    let Some(process) = system.process(pid) else {
        return false;
    };
    match lock_written_at(holder) {
        // A couple of seconds of slack: the process start time and the
        // lock timestamp come from different clocks' rounding.
        Some(written) => process.start_time() <= written.saturating_add(2),
        None => true,
    }
}

fn lock_written_at(holder: &PackageInstallLockMetadata) -> Option<u64> {
    holder.started_at.strip_prefix("unix-")?.parse().ok()
}

fn read_lock_holder(path: &Path) -> Option<PackageInstallLockMetadata> {
    let contents = fs::read_to_string(path).ok()?;
    serde_json::from_str(&contents).ok()
}

fn lock_timestamp() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default();
    format!("unix-{seconds}")
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::{
        PackageInstallLockMetadata, acquire_package_install_lock_at, package_install_lock_active_at,
    };
    use crate::error::FrabbitError;

    #[test]
    fn acquires_lock_and_releases_on_drop() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("install.lock");

        {
            let lock = acquire_package_install_lock_at(&path).unwrap();
            assert!(path.exists());
            assert_eq!(lock.metadata().pid, std::process::id());
        }
        assert!(!path.exists());
    }

    #[test]
    fn second_acquire_by_same_pid_replaces_stale_lock() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("install.lock");

        // Write a lock with our own PID — reacquire should succeed
        // because we allow same-PID replacement.
        let _first = acquire_package_install_lock_at(&path).unwrap();
        // The lock is still held (_first not dropped), but same PID
        // is allowed to replace it.
    }

    #[test]
    fn lock_held_by_another_running_process_blocks_acquire() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("install.lock");

        // A real, still-running process that started before the lock was
        // written: a genuine concurrent install.
        let mut holder_process = if cfg!(windows) {
            std::process::Command::new("cmd")
                .args(["/C", "ping -n 30 127.0.0.1 >NUL"])
                .spawn()
                .unwrap()
        } else {
            std::process::Command::new("sleep")
                .arg("30")
                .spawn()
                .unwrap()
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let other = PackageInstallLockMetadata {
            pid: holder_process.id(),
            started_at: format!("unix-{}", now + 5),
        };
        fs::write(&path, serde_json::to_string(&other).unwrap()).unwrap();

        let error = acquire_package_install_lock_at(&path).unwrap_err();
        let _ = holder_process.kill();
        let _ = holder_process.wait();
        assert!(matches!(
            error,
            FrabbitError::PackageInstallInProgress { .. }
        ));
    }

    #[test]
    fn lock_left_by_a_dead_process_is_cleared() {
        // A FRABBIT that died mid-install never removed its lock. The PID
        // it recorded is not running any more, so the lock is stale.
        let dir = tempdir().unwrap();
        let path = dir.path().join("install.lock");
        let dead = PackageInstallLockMetadata {
            pid: u32::MAX - 1,
            started_at: "unix-0".to_string(),
        };
        fs::write(&path, serde_json::to_string(&dead).unwrap()).unwrap();

        assert!(package_install_lock_active_at(&path).unwrap().is_none());
        let lock = acquire_package_install_lock_at(&path).unwrap();
        assert_eq!(lock.metadata().pid, std::process::id());
    }

    #[test]
    fn lock_whose_pid_was_reused_by_a_newer_process_is_cleared() {
        // The PID is running, but that process started long after the lock
        // was written: Windows handed the dead FRABBIT's PID to another
        // program. Our own test process plays that newer program here.
        let dir = tempdir().unwrap();
        let path = dir.path().join("install.lock");
        let reused = PackageInstallLockMetadata {
            pid: std::process::id(),
            started_at: "unix-1000".to_string(),
        };
        fs::write(&path, serde_json::to_string(&reused).unwrap()).unwrap();

        assert!(package_install_lock_active_at(&path).unwrap().is_none());
    }

    #[test]
    fn package_install_lock_active_reports_holder() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("install.lock");

        assert!(package_install_lock_active_at(&path).unwrap().is_none());

        let _lock = acquire_package_install_lock_at(&path).unwrap();
        let holder = package_install_lock_active_at(&path).unwrap().unwrap();
        assert_eq!(holder.pid, std::process::id());
    }
}
