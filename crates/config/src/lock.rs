use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use anyhow::Context;

/// A guard for an advisory file lock.
///
/// Dropping the guard releases the lock and leaves the file in place so future
/// callers continue to lock the same inode.
pub struct FileLock {
    file: File,
    unlock_with_flock: bool,
}

impl FileLock {
    /// exclusive `flock`
    pub fn try_acquire(path: &Path) -> Result<Option<Self>, anyhow::Error> {
        let file = open_lock_file(path)?;

        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::WouldBlock {
                return Ok(None);
            }

            return Err(error).with_context(|| format!("locking {}", path.display()));
        }

        Ok(Some(Self {
            file,
            unlock_with_flock: true,
        }))
    }

    /// shared lock
    pub fn acquire_shared(path: &Path) -> anyhow::Result<(Self, bool)> {
        let file = open_lock_file(path)?;
        let mut lock = unsafe { std::mem::zeroed::<libc::flock>() };
        lock.l_type = libc::F_RDLCK as _;
        lock.l_whence = libc::SEEK_SET as _;
        if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_OFD_SETLK, &lock) } == -1 {
            return Err(std::io::Error::last_os_error())
                .with_context(|| format!("locking {}", path.display()));
        }

        lock.l_type = libc::F_WRLCK as _;
        if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_OFD_GETLK, &mut lock) } == -1 {
            return Err(std::io::Error::last_os_error())
                .with_context(|| format!("checking for other holders of {}", path.display()));
        }
        Ok((
            Self {
                file,
                unlock_with_flock: false,
            },
            lock.l_type != libc::F_UNLCK as _,
        ))
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        if self.unlock_with_flock {
            unsafe {
                libc::flock(self.file.as_raw_fd(), libc::LOCK_UN);
            }
        }
    }
}

fn open_lock_file(path: &Path) -> anyhow::Result<File> {
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .with_context(|| format!("opening lock file {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn a_second_holder_is_turned_away_until_the_first_one_is_gone() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("sandbox.lock");

        let held = FileLock::try_acquire(&path).unwrap();
        assert!(held.is_some());
        assert!(FileLock::try_acquire(&path).unwrap().is_none());

        drop(held);
        assert!(path.is_file());
        assert!(FileLock::try_acquire(&path).unwrap().is_some());
    }

    #[test]
    fn shared_holders_are_detected_after_the_first_holder_exits() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("wetopla.lock");

        let (first, occupied) = FileLock::acquire_shared(&path).unwrap();
        assert!(!occupied);
        let (second, occupied) = FileLock::acquire_shared(&path).unwrap();
        assert!(occupied);
        drop(first);
        let (third, occupied) = FileLock::acquire_shared(&path).unwrap();
        assert!(occupied);
        drop((second, third));
        assert!(!FileLock::acquire_shared(&path).unwrap().1);
    }
}
