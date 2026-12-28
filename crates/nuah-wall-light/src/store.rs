// SPDX-License-Identifier: Apache-2.0
//! Package sets. One room makes a set, *hand* takes it over and seals it, and from then on rooms may read it and nobody writes to it. A set
//! is there whole or not at all: it gets its name in one step, after everything in it is on the disk.
use crate::orders::{problem, Problem, Sealed, Sets};
use std::fs::{symlink_metadata, File, Permissions};
use std::io::{ErrorKind, Result as Io};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{chown, lchown, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// The beginning of the name of a set that is being taken away.
const GOING: &str = ".going-";

pub struct Store(PathBuf);
impl Store {
    pub fn open(at: &Path, rooms: &Path) -> Io<Store> {
        std::fs::create_dir_all(at)?;
        std::fs::set_permissions(at, Permissions::from_mode(0o711))?;
        if at.metadata()?.dev() != rooms.metadata()?.dev() {
            return Err(std::io::Error::other(
                "must be on the same disk as the rooms",
            ));
        }
        for f in std::fs::read_dir(at)?.flatten() {
            if f.file_name().to_string_lossy().starts_with(GOING) {
                std::fs::remove_dir_all(f.path())?;
            }
        }
        Ok(Store(at.into()))
    }
    pub fn list(&self) -> Io<Sets> {
        let mut sets = vec![];
        for f in std::fs::read_dir(&self.0)? {
            sets.extend(f?.file_name().into_string().ok().filter(|n| is_set(n)));
        }
        sets.sort();
        Ok(Sets { sets })
    }
    /// Where a set is, and the folders in it.
    pub fn find(&self, set: &str) -> Result<(PathBuf, Vec<String>), Problem> {
        let at = self.0.join(set);
        if !is_set(set) || !at.is_dir() {
            return Err(problem("set.missing", "There is no such package set."));
        }
        let mut folders = vec![];
        for f in std::fs::read_dir(&at)? {
            folders.push(f?.file_name().to_string_lossy().into_owned());
        }
        Ok((at, folders))
    }
    /// Take `folder` out of a room that has ended, and keep it under the name `set`. The first one of a name stays.
    pub fn seal(&self, home: &Path, folder: &str, set: &str) -> Result<Sealed, Problem> {
        let from = home.join(folder);
        // root here may not enter a folder of somebody else, and from now on nobody else may put anything into it
        chown(home, Some(0), Some(0))?;
        std::fs::set_permissions(home, Permissions::from_mode(0o700))?;
        match symlink_metadata(&from) {
            Err(e) if e.kind() == ErrorKind::NotFound => {
                return Err(problem("set.nothing", "The room left no packages."))
            }
            m => {
                if !m?.is_dir() {
                    return Err(not_clean(folder));
                }
            }
        }
        // no file has this name: the names of files handed in are looked at by `check`
        let whole = home.join(format!("{GOING}{set}"));
        std::fs::create_dir(&whole)?;
        std::fs::set_permissions(&whole, Permissions::from_mode(0o755))?;
        let blocks = take_over(&from)?;
        std::fs::rename(&from, whole.join(folder))?;
        // SAFETY: an open folder of ours
        if unsafe { libc::syncfs(File::open(&whole)?.as_raw_fd()) } != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        match std::fs::rename(&whole, self.0.join(set)) {
            Err(e)
                if !matches!(
                    e.kind(),
                    ErrorKind::AlreadyExists | ErrorKind::DirectoryNotEmpty
                ) =>
            {
                return Err(e.into())
            }
            _ => {}
        }
        File::open(&self.0)?.sync_all()?;
        Ok(Sealed {
            size_mb: (blocks * 512).div_ceil(1 << 20),
        })
    }
    pub fn forget(&self, set: &str) -> Io<()> {
        let going = self.0.join(format!("{GOING}{set}"));
        match std::fs::rename(self.0.join(set), &going) {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
            Ok(()) => std::fs::remove_dir_all(&going),
        }
    }
}

pub fn is_set(name: &str) -> bool {
    let letters = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    (1..=64).contains(&name.len()) && name.chars().all(letters)
}
fn not_clean(name: &str) -> Problem {
    problem(
        "set.not_clean",
        format!("“{name}” is not a plain file or folder."),
    )
}

/// Everything below becomes root's and loses the right to be written. Nobody runs in the room any more, so nothing changes while it is
/// looked at. A link stays one and is never followed: a room that follows it gets no further than its wall. Answers how large it is.
fn take_over(top: &Path) -> Result<u64, Problem> {
    let mut blocks = 0;
    let mut waiting = vec![top.to_path_buf()];
    while let Some(at) = waiting.pop() {
        let m = symlink_metadata(&at)?;
        blocks += m.blocks();
        if m.is_symlink() {
            lchown(&at, Some(0), Some(0))?;
            continue;
        }
        // A second name may belong to a file that something else writes to. One that runs as its owner has no place among packages, and
        // Linux does not let us take it over.
        if !m.is_dir() && !(m.is_file() && m.nlink() == 1 && m.mode() & 0o6000 == 0) {
            return Err(not_clean(
                &at.strip_prefix(top).unwrap_or(&at).to_string_lossy(),
            ));
        }
        chown(&at, Some(0), Some(0))?;
        let runs = m.is_dir() || m.mode() & 0o111 != 0;
        std::fs::set_permissions(
            &at,
            Permissions::from_mode(if runs { 0o755 } else { 0o644 }),
        )?;
        if m.is_dir() {
            for f in std::fs::read_dir(&at)? {
                waiting.push(f?.path());
            }
        }
    }
    Ok(blocks)
}
