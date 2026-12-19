//! Whether two paths name the same file: the same path spelled another
//! way (`..`, a relative path), a symbolic link to it in either direction,
//! or a hard link to it. The files are compared, not their names: by the
//! device and inode on Unix, the volume serial number and file index on
//! Windows. A save that resolves symbolic links and writes through hard
//! links (see `atomic_write::write_atomic`) reaches the file by any of
//! these names.

use std::fs;
use std::path::Path;

/// What the file system knows a file by, symbolic links followed.
#[cfg(unix)]
type Identity = (u64, u64);
#[cfg(windows)]
type Identity = (u32, u64);
#[cfg(not(any(unix, windows)))]
type Identity = std::path::PathBuf;

/// The identity of the file or folder `path` names; None when it is not
/// there (or cannot be looked at).
#[cfg(unix)]
fn identity(path: &Path) -> Option<Identity> {
    use std::os::unix::fs::MetadataExt;
    // stat, not open: a named pipe is not opened (which would wait for a
    // writer), and a file we may not read is known all the same.
    let meta = fs::metadata(path).ok()?;
    Some((meta.dev(), meta.ino()))
}

/// The file index can be shared by two files on ReFS, whose 128-bit IDs
/// it shortens: two files then compare as one, which refuses a write that
/// was safe, never the other way round.
#[cfg(windows)]
fn identity(path: &Path) -> Option<Identity> {
    let info = information(path)?;
    Some((info.dwVolumeSerialNumber, (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow)))
}

#[cfg(not(any(unix, windows)))]
fn identity(path: &Path) -> Option<Identity> {
    fs::canonicalize(path).ok()
}

/// What Windows says of the file or folder `path` names, symbolic links
/// followed: its volume, index and number of links. Opened for no access
/// at all: enough to read this, allowed while another program has the
/// file open, and without the right to read it.
#[cfg(windows)]
pub(crate) fn information(path: &Path) -> Option<windows_sys::Win32::Storage::FileSystem::BY_HANDLE_FILE_INFORMATION> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS};
    // FILE_FLAG_BACKUP_SEMANTICS lets a folder be opened too.
    let file = fs::OpenOptions::new().access_mode(0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(path).ok()?;
    // SAFETY: an all-zero BY_HANDLE_FILE_INFORMATION is a valid value of
    // this plain C struct, and the handle stays open for the call.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) };
    (ok != 0).then_some(info)
}

/// True when `a` and `b` name the same file. When neither is there, true
/// when they name the same place for one: the same file name in the same
/// folder, the folders compared as files are. One there and the other not
/// are never the same.
pub fn is_same_file(a: &Path, b: &Path) -> bool {
    match (identity(a), identity(b)) {
        (Some(x), Some(y)) => x == y,
        (None, None) => same_place(a, b),
        _ => false,
    }
}

/// The same file name in the same folder.
fn same_place(a: &Path, b: &Path) -> bool {
    let folder = |p: &Path| match p.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => identity(parent),
        _ => identity(Path::new(".")),
    };
    match (a.file_name(), b.file_name()) {
        (Some(x), Some(y)) if x == y => matches!((folder(a), folder(b)), (Some(f), Some(g)) if f == g),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A folder of its own for a test's files, emptied first.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bl-same-file-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// `to` as a path relative to the current folder, through `..`.
    #[cfg(unix)]
    fn relative(to: &Path) -> PathBuf {
        let cwd = std::env::current_dir().unwrap();
        let mut path = PathBuf::new();
        for _ in cwd.components().skip(1) {
            path.push("..");
        }
        path.join(to.strip_prefix("/").unwrap_or(to))
    }

    #[test]
    fn the_same_file_by_another_spelling() {
        let dir = scratch("spelling");
        fs::create_dir(dir.join("sub")).unwrap();
        let file = dir.join("a.hl7");
        fs::write(&file, "MSH|").unwrap();
        assert!(is_same_file(&file, &file));
        assert!(is_same_file(&file, &dir.join("sub").join("..").join("a.hl7")));
        #[cfg(unix)]
        assert!(is_same_file(&relative(&file), &file), "{}", relative(&file).display());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn another_file_of_the_same_name_or_content_is_another_file() {
        let dir = scratch("other");
        fs::create_dir(dir.join("sub")).unwrap();
        let file = dir.join("a.hl7");
        let other = dir.join("sub").join("a.hl7");
        fs::write(&file, "MSH|").unwrap();
        fs::write(&other, "MSH|").unwrap();
        assert!(!is_same_file(&file, &other));
        // A copy is another file.
        let copy = dir.join("copy.hl7");
        fs::copy(&file, &copy).unwrap();
        assert!(!is_same_file(&file, &copy));
        // A file not there yet is no file that is.
        assert!(!is_same_file(&file, &dir.join("new.hl7")));
        assert!(!is_same_file(&dir.join("new.hl7"), &file));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn two_names_of_a_file_not_there_are_the_same_place() {
        let dir = scratch("missing");
        fs::create_dir(dir.join("sub")).unwrap();
        let gone = dir.join("gone.hl7");
        assert!(is_same_file(&gone, &dir.join("sub").join("..").join("gone.hl7")));
        assert!(!is_same_file(&gone, &dir.join("sub").join("gone.hl7")));
        assert!(!is_same_file(&gone, &dir.join("other.hl7")));
        // In a folder that is not there either: nothing to compare.
        assert!(!is_same_file(&dir.join("nowhere").join("x.hl7"), &dir.join("nowhere").join("x.hl7")));
        fs::remove_dir_all(&dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_either_way_and_a_hard_link_are_the_same_file() {
        let dir = scratch("links");
        let file = dir.join("a.hl7");
        fs::write(&file, "MSH|").unwrap();
        let link = dir.join("link.hl7");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert!(is_same_file(&file, &link));
        assert!(is_same_file(&link, &file));
        // A link to a link, relative.
        let chain = dir.join("chain.hl7");
        std::os::unix::fs::symlink("link.hl7", &chain).unwrap();
        assert!(is_same_file(&chain, &file));
        // A folder reached through a link.
        let real = dir.join("real");
        fs::create_dir(&real).unwrap();
        fs::write(real.join("b.hl7"), "MSH|").unwrap();
        std::os::unix::fs::symlink(&real, dir.join("alias")).unwrap();
        assert!(is_same_file(&dir.join("alias").join("b.hl7"), &real.join("b.hl7")));
        let hard = dir.join("hard.hl7");
        fs::hard_link(&file, &hard).unwrap();
        assert!(is_same_file(&hard, &file));
        assert!(is_same_file(&link, &hard));
        // A dangling link names no file.
        std::os::unix::fs::symlink("missing.hl7", dir.join("dangling.hl7")).unwrap();
        assert!(!is_same_file(&dir.join("dangling.hl7"), &file));
        fs::remove_dir_all(&dir).ok();
    }

    /// A named pipe is looked at without being opened: opening it to read
    /// would wait for a writer that never comes.
    #[cfg(unix)]
    #[test]
    fn a_named_pipe_is_not_opened() {
        let dir = scratch("fifo");
        let fifo = dir.join("pipe");
        let c = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
        // SAFETY: a valid NUL-terminated path.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        let file = dir.join("a.hl7");
        fs::write(&file, "MSH|").unwrap();
        assert!(!is_same_file(&fifo, &file));
        assert!(is_same_file(&fifo, &dir.join(".").join("pipe")));
        fs::remove_dir_all(&dir).ok();
    }
}
