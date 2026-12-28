// SPDX-License-Identifier: Apache-2.0
//! Takes the promised files out of a room that has ended. The names and what lies behind them were made by foreign code: a link, a pipe
//! or a second name of a file elsewhere is refused by its name, and nothing of it is read.
use std::ffi::CString;
use std::fs::{File, Metadata};
use std::io::{Error, ErrorKind, Result as Io};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::{chown, MetadataExt, PermissionsExt};
use std::path::{Component, Path};

/// Only below the folder it starts from, and through no link of any kind.
fn open_below(folder: &File, name: &str, flags: i32) -> Io<File> {
    let name = CString::new(name).map_err(|_| Error::from(ErrorKind::InvalidInput))?;
    // SAFETY: the struct is plain numbers and may be all zero; the kernel reads it during the call
    unsafe {
        let mut how: libc::open_how = std::mem::zeroed();
        how.flags = (flags | libc::O_CLOEXEC | libc::O_NOFOLLOW) as u64;
        how.resolve =
            libc::RESOLVE_BENEATH | libc::RESOLVE_NO_SYMLINKS | libc::RESOLVE_NO_MAGICLINKS;
        let size = std::mem::size_of::<libc::open_how>();
        let fd = libc::syscall(
            libc::SYS_openat2,
            folder.as_raw_fd(),
            name.as_ptr(),
            &how,
            size,
        );
        if fd < 0 {
            return Err(Error::last_os_error());
        }
        Ok(File::from_raw_fd(fd as i32))
    }
}

/// The way to exactly the file that is held, whatever its name leads to now.
fn held(file: &File) -> String {
    format!("/proc/self/fd/{}", file.as_raw_fd())
}
fn take(file: &File, mode: u32) -> Io<()> {
    chown(held(file), Some(0), Some(0))?;
    std::fs::set_permissions(held(file), std::fs::Permissions::from_mode(mode))
}

pub fn is_plain(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && !name.contains(['\0', '\n'])
        && !name.ends_with('/')
        && Path::new(name)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

/// The file, open for reading, or the code that says why not. `most` is how large it may be.
pub fn result(home: &Path, name: &str, most: u64) -> Result<(File, Metadata), &'static str> {
    let code = |e: Error| match e.kind() {
        ErrorKind::NotFound => "room.missing",
        _ => "room.not_a_file",
    };
    let no = "room.not_a_file";
    if !is_plain(name) {
        return Err(no);
    }
    let go = || -> Io<Result<File, &'static str>> {
        // the room is over, so its folder is taken over from the top down: root here may not enter a folder of somebody else
        chown(home, Some(0), Some(0))?;
        std::fs::set_permissions(home, std::fs::Permissions::from_mode(0o700))?;
        let mut folder = File::open(home)?;
        let mut parts = name.split('/').filter(|p| !p.is_empty()).peekable();
        while let Some(part) = parts.next() {
            let at = open_below(&folder, part, libc::O_PATH)?;
            let m = at.metadata()?;
            if parts.peek().is_some() {
                if !m.is_dir() {
                    return Ok(Err(no));
                }
                take(&at, 0o700)?;
                folder = open_below(&folder, part, libc::O_DIRECTORY)?;
                continue;
            }
            // looked at before it is touched: a second name may belong to a file outside
            if !m.is_file() || m.nlink() != 1 {
                return Ok(Err(no));
            }
            if m.len() > most {
                return Ok(Err("room.too_big"));
            }
            take(&at, 0o600)?;
            return Ok(Ok(File::open(held(&at))?));
        }
        Ok(Err(no))
    };
    let file = go().map_err(code)??;
    let m = file.metadata().map_err(code)?;
    Ok((file, m))
}
