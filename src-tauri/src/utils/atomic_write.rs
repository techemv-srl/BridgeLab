//! Replace a file without ever leaving it half-written.
//!
//! `fs::write` truncates the target first and then writes: if the disk
//! fills or the process dies in between, the original is gone and a
//! partial file is left behind (a failed Save could destroy the message it
//! was saving). Here the new content goes to a temporary file in
//! the same directory, is flushed to disk, and only then renamed over the
//! target in one step. On any error the target is untouched.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The end of a temporary file's name: `.<file name>.<16 hex digits>` and this.
const TEMP_SUFFIX: &str = ".bridgelab-tmp";

/// Before [`TEMP_SUFFIX`] in the name of the temporary file of a save that
/// creates its file (`.<file name>.<16 hex digits>.new.bridgelab-tmp`):
/// nothing else holds its text, so one left by a killed save can go
/// whether or not a file of that name exists.
const NEW_FILE_MARK: &str = ".new";

/// The longest file name the usual file systems take: 255 bytes on Linux,
/// 255 UTF-16 units on Windows and macOS (never more than the UTF-8 bytes).
const MAX_NAME_BYTES: usize = 255;

/// The name of a temporary file for a save of `name`, told apart from
/// other saves by the 16 hex digits of `unique_id` (a collision guard, not
/// a secret nor any input to cryptography). The file name is cut
/// (at a character boundary) to keep the whole within [`MAX_NAME_BYTES`]:
/// with the full name, a save of any file whose name was over 223 bytes
/// failed, its temporary file's name being too long to create.
fn temp_name(name: &str, unique_id: u64, new_file: bool) -> String {
    let mark = if new_file { NEW_FILE_MARK } else { "" };
    let mut cut = name.len().min(name_room(new_file));
    while !name.is_char_boundary(cut) {
        cut -= 1;
    }
    format!(".{}.{:016x}{}{}", &name[..cut], unique_id, mark, TEMP_SUFFIX)
}

/// How many bytes of the file name a temporary file's name keeps at most:
/// what [`MAX_NAME_BYTES`] leaves beside the dots, the 16 hex digits, the
/// mark and the suffix.
const fn name_room(new_file: bool) -> usize {
    let mark = if new_file { NEW_FILE_MARK.len() } else { 0 };
    MAX_NAME_BYTES - (1 + 1 + 16 + mark + TEMP_SUFFIX.len())
}

/// Create a fresh temporary file next to `target`: a name no other save uses,
/// opened with create_new so an existing file or a planted symlink is
/// never followed or truncated. Retries on a name collision.
///
/// `private`: readable and writable by us only (Unix), for every temporary
/// file that will hold text. Created with the default mode (0644 under the
/// usual umask), it held the whole new text, readable by every local user
/// who could list the folder, until its mode was set to the target's (or,
/// for a new file, never), and for good if the save was killed in between.
fn create_temp(dir: &Path, name: &str, new_file: bool, private: bool) -> io::Result<(PathBuf, File)> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    for _ in 0..32 {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let unique_id = (nanos as u64) ^ (std::process::id() as u64).rotate_left(32) ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let tmp = dir.join(temp_name(name, unique_id, new_file));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        if private {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        #[cfg(not(unix))]
        let _ = private;
        match options.open(&tmp) {
            Ok(f) => return Ok((tmp, f)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "could not create a unique temporary file"))
}

/// How old a temporary file left in the folder must be before a save
/// removes it: long past any save still running in another BridgeLab
/// window or in the CLI.
const STALE_TEMP_AGE: Duration = Duration::from_secs(10 * 60);

/// What a temporary file's name says of the save that made it.
#[derive(Debug, PartialEq)]
struct TempOwner<'a> {
    /// The name of the file it was saving, or its start when it was cut
    /// (see [`temp_name`]).
    name: &'a str,
    /// The save was creating the file.
    new_file: bool,
}

/// What the save that made a temporary file named `temp_name` was saving,
/// when `temp_name` is exactly one of ours:
/// `.<name>.<16 hex>[.new].bridgelab-tmp`.
fn temp_owner(temp_name: &str) -> Option<TempOwner<'_>> {
    let rest = temp_name.strip_prefix('.')?.strip_suffix(TEMP_SUFFIX)?;
    // A replacing save's name ends with its 16 hex digits, never with the mark.
    let (rest, new_file) = match rest.strip_suffix(NEW_FILE_MARK) {
        Some(rest) => (rest, true),
        None => (rest, false),
    };
    let (name, unique_id) = rest.rsplit_once('.')?;
    let ours = !name.is_empty() && unique_id.len() == 16 && unique_id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    ours.then_some(TempOwner { name, new_file })
}

/// Whether the file a replacing save's temporary file was for is still in
/// `dir`. A name long enough to have been cut (see [`temp_name`]) does not
/// say which file it was for: another file may share its start while the
/// save's own file is the one that is gone, and the temporary file then
/// holds the only copy of the saved text. Such a file is never taken as
/// there, so its temporary file is kept.
fn owner_is_there(dir: &Path, name: &str) -> bool {
    // A cut keeps name_room bytes, or up to 3 fewer at a character
    // boundary: only a shorter name is surely whole.
    if name.len() + 3 >= name_room(false) {
        return false;
    }
    dir.join(name).is_file()
}

/// Remove the temporary files that saves into `dir` left behind when the
/// app was killed or the machine went down before the rename: each holds
/// a full copy of a message, and before 2.1 it could be readable by
/// everyone. Only regular files with exactly our name pattern, made by
/// us (Unix) and at least [`STALE_TEMP_AGE`] old go, and of those made by
/// a save replacing a file, only the ones whose file is still there (the
/// save never replaced it): where it is gone, the temporary file may be
/// the one copy of the saved text (see `write_atomic`). Best effort:
/// errors are ignored.
fn remove_stale_temps(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(owner) = file_name.to_str().and_then(temp_owner) else { continue };
        // Not following a symbolic link: only our own regular files.
        let Ok(meta) = entry.metadata() else { continue };
        let old = meta.modified().ok().and_then(|m| now.duration_since(m).ok()).is_some_and(|age| age >= STALE_TEMP_AGE);
        if meta.is_file() && old && made_by_us(&meta) && (owner.new_file || owner_is_there(dir, owner.name)) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Give the temporary file of a new file the permissions any program
/// creating that file would give it: what the umask, or the folder's
/// default ACL, leaves of rw-rw-rw-. It was created readable by us only,
/// so the text is never more open than that while it is written. The mode
/// is read from an empty file created and removed here, which never holds
/// any text; should that fail, the file keeps the private mode.
#[cfg(unix)]
fn give_new_file_mode(dir: &Path, name: &str, tmp: &Path) {
    let Ok((probe, file)) = create_temp(dir, name, true, false) else { return };
    let mode = file.metadata().map(|m| m.permissions());
    drop(file);
    let _ = fs::remove_file(&probe);
    if let Ok(mode) = mode {
        let _ = fs::set_permissions(tmp, mode);
    }
}

/// Windows: the temporary file has the folder's inherited ACL, as the new
/// file would.
#[cfg(not(unix))]
fn give_new_file_mode(_dir: &Path, _name: &str, _tmp: &Path) {}

#[cfg(unix)]
fn made_by_us(meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    // SAFETY: geteuid has no preconditions and cannot fail.
    meta.uid() == unsafe { libc::geteuid() }
}

#[cfg(not(unix))]
fn made_by_us(_meta: &fs::Metadata) -> bool {
    true
}

#[cfg(test)]
type TempHook = Box<dyn Fn(&Path)>;

// Lets a test look at the temporary file once it holds the new text,
// before its mode is set to the target's.
#[cfg(test)]
thread_local! {
    static TEMP_WRITTEN: std::cell::RefCell<Option<TempHook>> = const { std::cell::RefCell::new(None) };
}

/// Write `bytes` to `path` atomically. A symlink is followed (the file it
/// points to is replaced, the link stays; a link to a missing file creates
/// that file), and an existing file keeps its permissions and, where the
/// OS lets us, its owner and group. A path that is not a regular file (a
/// named pipe, a device, a folder) is refused and left as it is.
///
/// Replacing the file is what makes the save atomic, but a new file is not
/// the same file in every respect. Where the difference would lose
/// something, the file is rewritten in place instead, which keeps it but
/// is not atomic (a crash mid-write can leave it partly written):
/// - a hard-linked file: a new file would leave the other names holding
///   the old text;
/// - a file whose owner or group we cannot give the new file (someone
///   else's file we may write to through the group): replacing it would
///   hand it to us and could lock its owner out;
/// - a writable file in a folder we cannot create files in, which the
///   pre-1.9 plain write could save and the temporary file cannot;
/// - a file whose ACL or extended attributes cannot be given to the new
///   file (see `copy_extended_attributes`).
///
/// The new file gets the ACL and extended attributes of the one it
/// replaces: on Linux by copying them, on macOS with copyfile(3), on
/// Windows through ReplaceFileW (see `replace`).
pub fn write_atomic(path: impl AsRef<Path>, bytes: &[u8]) -> io::Result<()> {
    let path = path.as_ref();
    let target = resolve_target(path);
    let existing = match fs::metadata(&target) {
        Ok(meta) if meta.is_file() => Some(meta),
        // A named pipe, a device, a socket or a folder: the rename would
        // put a regular file in its place (a pipe a program reads from was
        // replaced by a save).
        Ok(_) => return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a regular file")),
        Err(_) => None,
    };
    if let Some(meta) = &existing {
        refuse_read_only(&target, meta)?;
    }
    if existing.as_ref().is_some_and(|meta| is_hard_linked(&target, meta)) {
        return write_in_place(&target, bytes);
    }
    let dir = target.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
    remove_stale_temps(dir);
    let (tmp, mut f) = match create_temp(dir, &name, existing.is_none(), true) {
        Ok(created) => created,
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied && existing.is_some() => {
            return write_in_place(&target, bytes);
        }
        Err(e) => return Err(e),
    };

    let result = (|| {
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        #[cfg(test)]
        TEMP_WRITTEN.with(|hook| {
            if let Some(hook) = &*hook.borrow() {
                hook(&tmp);
            }
        });
        if let Some(meta) = &existing {
            if !copy_owner(meta, &tmp) {
                return Ok(false);
            }
            let _ = fs::set_permissions(&tmp, meta.permissions());
            // After the mode: on Linux, setting the ACL sets the group
            // bits from its mask again.
            if !copy_extended_attributes(&target, &tmp) {
                return Ok(false);
            }
        } else {
            give_new_file_mode(dir, &name, &tmp);
        }
        replace(&tmp, &target, existing.is_some()).map(|_| true)
    })();
    match result {
        Ok(true) => Ok(()),
        Ok(false) => {
            let _ = fs::remove_file(&tmp);
            write_in_place(&target, bytes)
        }
        Err(e) => {
            // A failed replace on Windows can leave the original gone and
            // the new text only in the temporary file: that copy stays.
            if existing.is_some() && !target.exists() && tmp.exists() {
                return Err(io::Error::new(e.kind(), format!("{}; the saved text is in {}", e, tmp.display())));
            }
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// Put `tmp` in the place of `target`. An existing file on Windows is
/// replaced with ReplaceFileW, which gives the new file the old one's ACL,
/// attributes, alternate data streams and creation time; a rename keeps
/// none of them. Where ReplaceFileW fails (a file system or share that
/// does not support it), the rename is used as before.
#[cfg(windows)]
fn replace(tmp: &Path, target: &Path, existed: bool) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{ReplaceFileW, REPLACEFILE_IGNORE_MERGE_ERRORS};
    if existed {
        let wide = |p: &Path| p.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<u16>>();
        let (replaced, replacement) = (wide(target), wide(tmp));
        // SAFETY: two NUL-terminated paths that outlive the call; no backup
        // file, and the two reserved pointers are null as required.
        let ok = unsafe {
            ReplaceFileW(
                replaced.as_ptr(),
                replacement.as_ptr(),
                std::ptr::null(),
                REPLACEFILE_IGNORE_MERGE_ERRORS,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        if ok != 0 {
            return Ok(());
        }
    }
    // MoveFileEx with MOVEFILE_REPLACE_EXISTING. After a failed
    // ReplaceFileW the original is still there, or already gone
    // (ERROR_UNABLE_TO_MOVE_REPLACEMENT): either way this puts the new
    // file in its place.
    fs::rename(tmp, target)
}

/// Put `tmp` in the place of `target`, in one step.
#[cfg(not(windows))]
fn replace(tmp: &Path, target: &Path, _existed: bool) -> io::Result<()> {
    fs::rename(tmp, target)
}

/// Give `tmp` the extended attributes of `target`, the file it replaces.
/// On Linux they hold its ACL (`system.posix_acl_access`), its SELinux
/// label and any `user.*` attribute. A new file has none of them, while
/// the mode it is given carries the ACL mask in its group bits: without
/// the ACL, a file its owning group could only read (or not open at all)
/// became one that group could write, and the users the ACL named lost
/// access. False when one cannot be copied: the caller then writes in
/// place, which keeps them all.
#[cfg(target_os = "linux")]
fn copy_extended_attributes(target: &Path, tmp: &Path) -> bool {
    const ACL: &str = "system.posix_acl_access";
    let names: Vec<std::ffi::OsString> = match xattr::list(target) {
        Ok(names) => names.collect(),
        // A file system without extended attributes: nothing to carry over.
        Err(e) if e.raw_os_error() == Some(libc::ENOTSUP) => return true,
        Err(_) => return false,
    };
    for name in &names {
        let value = match xattr::get(target, name) {
            Ok(Some(value)) => value,
            Ok(None) => continue,
            Err(_) => return false,
        };
        // Already there with that value: the SELinux label every new file
        // in the folder gets, or an ACL inherited from the folder.
        if matches!(xattr::get(tmp, name), Ok(Some(v)) if v == value) {
            continue;
        }
        if xattr::set(tmp, name, &value).is_err() {
            return false;
        }
    }
    // An ACL the new file inherited from the folder's default ACL, which
    // the file it replaces did not have, would give access to more users.
    if !names.iter().any(|n| n.as_os_str() == ACL) && matches!(xattr::get(tmp, ACL), Ok(Some(_))) {
        return xattr::remove(tmp, ACL).is_ok();
    }
    true
}

/// Give `tmp` the ACL and extended attributes (Finder tags and the like)
/// of `target`, the file it replaces, with copyfile(3). False when they
/// cannot be copied: the caller then writes in place, which keeps them.
#[cfg(target_os = "macos")]
fn copy_extended_attributes(target: &Path, tmp: &Path) -> bool {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let (Ok(from), Ok(to)) = (CString::new(target.as_os_str().as_bytes()), CString::new(tmp.as_os_str().as_bytes())) else {
        return false;
    };
    // SAFETY: two NUL-terminated paths that outlive the call, and no state.
    unsafe { libc::copyfile(from.as_ptr(), to.as_ptr(), std::ptr::null_mut(), libc::COPYFILE_ACL | libc::COPYFILE_XATTR) == 0 }
}

/// Nothing to copy here: on Windows `replace` carries them over.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn copy_extended_attributes(_target: &Path, _tmp: &Path) -> bool {
    true
}

/// A write-protected file is not replaced. Renaming over a file only needs
/// a writable folder, so without this check a read-only file (`chmod 444`,
/// or one we may not write to) was silently replaced on Linux and macOS,
/// while Windows refuses. Read-only means no write permission bit at all
/// (checked for root too, as on Windows), or a file we cannot open for
/// writing.
fn refuse_read_only(target: &Path, meta: &fs::Metadata) -> io::Result<()> {
    let denied = meta.permissions().readonly()
        || matches!(OpenOptions::new().write(true).open(target), Err(e) if e.kind() == io::ErrorKind::PermissionDenied);
    if denied {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "the file is read-only"));
    }
    Ok(())
}

/// The file a save of `path` must write: `path` with every symlink
/// resolved. `canonicalize` fails on a link to a file that does not exist
/// yet; its target is then followed by hand, so the save creates that file
/// instead of replacing the link with a regular file.
fn resolve_target(path: &Path) -> PathBuf {
    if let Ok(real) = fs::canonicalize(path) {
        return real;
    }
    let mut current = path.to_path_buf();
    for _ in 0..40 {
        match fs::symlink_metadata(&current) {
            Ok(m) if m.file_type().is_symlink() => match fs::read_link(&current) {
                Ok(next) => {
                    current = if next.is_absolute() {
                        next
                    } else {
                        current.parent().map(|p| p.join(&next)).unwrap_or(next)
                    };
                }
                Err(_) => break,
            },
            _ => break,
        }
    }
    current
}

#[cfg(unix)]
fn is_hard_linked(_target: &Path, meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    meta.nlink() > 1
}

/// The link count is not in std's stable metadata on Windows: it is asked
/// of the file itself. A hard-linked file used to be replaced on save, so
/// the other name kept the old text.
#[cfg(windows)]
fn is_hard_linked(target: &Path, _meta: &fs::Metadata) -> bool {
    super::same_file::information(target).is_some_and(|info| info.nNumberOfLinks > 1)
}

#[cfg(not(any(unix, windows)))]
fn is_hard_linked(_target: &Path, _meta: &fs::Metadata) -> bool {
    false
}

/// Give `tmp` the owner and group of the file it replaces. False when that
/// is not possible (the caller then writes in place).
#[cfg(unix)]
fn copy_owner(meta: &fs::Metadata, tmp: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(now) = fs::metadata(tmp) else { return false };
    if now.uid() == meta.uid() && now.gid() == meta.gid() {
        return true;
    }
    if std::os::unix::fs::chown(tmp, Some(meta.uid()), Some(meta.gid())).is_ok() {
        return true;
    }
    // Not root: the owner can only be ours, the group any we belong to.
    now.uid() == meta.uid() && std::os::unix::fs::chown(tmp, None, Some(meta.gid())).is_ok()
}

#[cfg(not(unix))]
fn copy_owner(_meta: &fs::Metadata, _tmp: &Path) -> bool {
    true
}

/// Overwrite the file itself (truncate and write): keeps its inode, owner,
/// links and attributes, but is not atomic.
fn write_in_place(target: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut f = OpenOptions::new().write(true).truncate(true).open(target)?;
    f.write_all(bytes)?;
    f.sync_all()
}

#[cfg(test)]
mod tests {
    use super::write_atomic;
    use std::fs;

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("bl-atomic-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn replaces_and_creates() {
        let d = dir("basic");
        let p = d.join("m.hl7");
        write_atomic(&p, b"one").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"one");
        write_atomic(&p, b"two, longer").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"two, longer");
        // No temporary file left behind.
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_failed_write_leaves_the_original_intact() {
        let d = dir("fail");
        let p = d.join("m.hl7");
        fs::write(&p, b"original").unwrap();
        // Make the directory read-only: the temporary file cannot be created.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&d, fs::Permissions::from_mode(0o555)).unwrap();
            let r = write_atomic(&p, b"new content");
            fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).unwrap();
            // root ignores directory permissions; only assert when it failed.
            if r.is_err() {
                assert_eq!(fs::read(&p).unwrap(), b"original");
            }
        }
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn concurrent_saves_never_share_a_temporary_file() {
        let d = dir("concurrent");
        let p = d.join("m.hl7");
        let handles: Vec<_> = (0..8)
            .map(|i| {
                let p = p.clone();
                std::thread::spawn(move || write_atomic(&p, format!("version {i}").repeat(1000).as_bytes()).unwrap())
            })
            .collect();
        for h in handles { h.join().unwrap(); }
        let text = String::from_utf8(fs::read(&p).unwrap()).unwrap();
        // One whole version, never an interleaving of two.
        let first = &text[..9];
        assert_eq!(text, first.repeat(1000));
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "no temporary file left");
        fs::remove_dir_all(&d).ok();
    }

    #[cfg(unix)]
    #[test]
    fn follows_a_symlink_and_keeps_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("link");
        let real = d.join("real.hl7");
        let link = d.join("link.hl7");
        fs::write(&real, b"old").unwrap();
        fs::set_permissions(&real, fs::Permissions::from_mode(0o640)).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        write_atomic(&link, b"new").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(fs::read(&real).unwrap(), b"new");
        assert_eq!(fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o640);
        fs::remove_dir_all(&d).ok();
    }

    // NTFS has hard links too (`fsutil hardlink create`), and a save there
    // must reach the other name as it does on Unix.
    #[test]
    fn a_hard_linked_file_is_written_through() {
        let d = dir("hardlink");
        let a = d.join("a.hl7");
        let b = d.join("b.hl7");
        fs::write(&a, b"old").unwrap();
        fs::hard_link(&a, &b).unwrap();
        write_atomic(&a, b"new").unwrap();
        assert_eq!(fs::read(&b).unwrap(), b"new", "the other name sees the save");
        assert_eq!(fs::read_dir(&d).unwrap().count(), 2, "no temporary file left");
        fs::remove_dir_all(&d).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_dangling_symlink_creates_its_target() {
        let d = dir("dangling");
        let link = d.join("dangling.hl7");
        std::os::unix::fs::symlink("missing.hl7", &link).unwrap();
        write_atomic(&link, b"new").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "the link stays a link");
        assert_eq!(fs::read(d.join("missing.hl7")).unwrap(), b"new");
        fs::remove_dir_all(&d).ok();
    }

    #[cfg(unix)]
    #[test]
    fn owner_and_group_are_kept() {
        use std::os::unix::fs::MetadataExt;
        let d = dir("owner");
        let p = d.join("m.hl7");
        fs::write(&p, b"old").unwrap();
        let before = fs::metadata(&p).unwrap();
        // As root, give the file to another owner: the save must keep it.
        let other = if before.uid() == 0 { std::os::unix::fs::chown(&p, Some(1), Some(1)).is_ok() } else { false };
        write_atomic(&p, b"new").unwrap();
        let after = fs::metadata(&p).unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"new");
        if other {
            assert_eq!((after.uid(), after.gid()), (1, 1));
        } else {
            assert_eq!((after.uid(), after.gid()), (before.uid(), before.gid()));
        }
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_read_only_file_is_refused_and_left_as_it_is() {
        let d = dir("readonly");
        let p = d.join("golden.json");
        fs::write(&p, b"golden").unwrap();
        let mut perms = fs::metadata(&p).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&p, perms).unwrap();
        let err = write_atomic(&p, b"new").unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(err.to_string().contains("read-only"), "{err}");
        assert_eq!(fs::read(&p).unwrap(), b"golden");
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "no temporary file left");
        let mut perms = fs::metadata(&p).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        fs::set_permissions(&p, perms).unwrap();
        fs::remove_dir_all(&d).ok();
    }

    /// While the temporary file holds the new text it is never readable by
    /// more users than the file it replaces: it used to be created with
    /// the default mode and given the target's only before the rename.
    #[cfg(unix)]
    #[test]
    fn the_temporary_file_is_never_more_open_than_the_target() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("tempmode");
        let p = d.join("secret.hl7");
        for target_mode in [0o600, 0o640, 0o644] {
            fs::write(&p, b"old").unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(target_mode)).unwrap();
            let seen = std::rc::Rc::new(std::cell::Cell::new(None));
            let record = seen.clone();
            super::TEMP_WRITTEN.with(|hook| {
                *hook.borrow_mut() = Some(Box::new(move |tmp: &std::path::Path| {
                    assert_eq!(fs::read(tmp).unwrap(), b"patient");
                    record.set(Some(fs::metadata(tmp).unwrap().permissions().mode() & 0o7777));
                }));
            });
            let saved = write_atomic(&p, b"patient");
            super::TEMP_WRITTEN.with(|hook| *hook.borrow_mut() = None);
            saved.unwrap();
            let temp_mode = seen.get().expect("the hook saw the temporary file");
            assert_eq!(temp_mode & !target_mode, 0, "temporary {temp_mode:o}, target {target_mode:o}");
            assert_eq!(fs::metadata(&p).unwrap().permissions().mode() & 0o7777, target_mode);
            assert_eq!(fs::read(&p).unwrap(), b"patient");
        }
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn our_temporary_file_names_are_recognised_exactly() {
        use super::{temp_name, temp_owner, TempOwner};
        let owner = |name, new_file| Some(TempOwner { name, new_file });
        assert_eq!(temp_owner(".m.hl7.0123456789abcdef.bridgelab-tmp"), owner("m.hl7", false));
        assert_eq!(temp_owner("..hidden.0123456789abcdef.bridgelab-tmp"), owner(".hidden", false));
        assert_eq!(temp_owner(".m.hl7.0123456789abcdef.new.bridgelab-tmp"), owner("m.hl7", true));
        assert_eq!(temp_owner(".x.new.0123456789abcdef.bridgelab-tmp"), owner("x.new", false));
        for (name, new_file) in [("m.hl7", false), ("m.hl7", true), ("x.new", false), ("x.new", true)] {
            assert_eq!(temp_owner(&temp_name(name, 0xfeed, new_file)), owner(name, new_file));
        }
        for other in [
            "m.hl7.0123456789abcdef.bridgelab-tmp",
            ".m.hl7.0123456789ABCDEF.bridgelab-tmp",
            ".m.hl7.0123456789abcde.bridgelab-tmp",
            ".m.hl7.0123456789abcdef.bridgelab-tmp.bak",
            "..0123456789abcdef.bridgelab-tmp",
            ".0123456789abcdef.bridgelab-tmp",
            ".m.hl7.0123456789abcdef.old.bridgelab-tmp",
            "..0123456789abcdef.new.bridgelab-tmp",
        ] {
            assert_eq!(temp_owner(other), None, "{other}");
        }
    }

    /// The temporary file of a save that was killed before the rename is
    /// removed by a later save into the folder, but not one that may still
    /// be in use, nor one that may be the only copy of its text.
    #[test]
    fn temporary_files_left_by_killed_saves_are_removed() {
        use std::time::{Duration, SystemTime};
        let d = dir("stale");
        let p = d.join("m.hl7");
        fs::write(&p, b"old").unwrap();
        let hour_ago = SystemTime::now() - Duration::from_secs(3600);
        let leave = |name: &str, aged: bool| {
            let f = fs::File::create(d.join(name)).unwrap();
            if aged {
                f.set_modified(hour_ago).unwrap();
            }
        };
        leave(".m.hl7.00000000000000aa.bridgelab-tmp", true); // left by a killed save
        leave(".m.hl7.00000000000000bb.bridgelab-tmp", false); // a save running now
        leave(".gone.hl7.00000000000000cc.bridgelab-tmp", true); // its file is gone
        leave(".m.hl7.tmp", true); // not ours
        // Saves creating a file: whether or not it exists, nothing else
        // holds their text.
        leave(".never.hl7.00000000000000dd.new.bridgelab-tmp", true);
        leave(".m.hl7.00000000000000ee.new.bridgelab-tmp", true);
        leave(".never.hl7.00000000000000ff.new.bridgelab-tmp", false); // running now
        write_atomic(&p, b"new").unwrap();
        let mut left: Vec<String> = fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(
            left,
            [
                ".gone.hl7.00000000000000cc.bridgelab-tmp",
                ".m.hl7.00000000000000bb.bridgelab-tmp",
                ".m.hl7.tmp",
                ".never.hl7.00000000000000ff.new.bridgelab-tmp",
                "m.hl7",
            ],
        );
        assert_eq!(fs::read(&p).unwrap(), b"new");
        fs::remove_dir_all(&d).ok();
    }

    /// The text of a new file is readable by us only until it is in
    /// place: its temporary file used to get the default mode (0644 under
    /// the usual umask) from the start, and kept it when the save was
    /// killed. The file then gets the mode any new file gets there.
    #[cfg(unix)]
    #[test]
    fn a_new_files_text_is_private_until_the_file_is_in_place() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("newmode");
        let reference = d.join("reference");
        fs::File::create(&reference).unwrap();
        let usual = fs::metadata(&reference).unwrap().permissions().mode() & 0o7777;
        fs::remove_file(&reference).unwrap();
        let p = d.join("new.hl7");
        let seen = std::rc::Rc::new(std::cell::RefCell::new(None));
        let record = seen.clone();
        super::TEMP_WRITTEN.with(|hook| {
            *hook.borrow_mut() = Some(Box::new(move |tmp: &std::path::Path| {
                let name = tmp.file_name().unwrap().to_string_lossy().into_owned();
                *record.borrow_mut() = Some((name, fs::metadata(tmp).unwrap().permissions().mode() & 0o7777));
            }));
        });
        let saved = write_atomic(&p, b"patient");
        super::TEMP_WRITTEN.with(|hook| *hook.borrow_mut() = None);
        saved.unwrap();
        let (name, temp_mode) = seen.borrow_mut().take().expect("the hook saw the temporary file");
        assert!(name.starts_with(".new.hl7.") && name.ends_with(".new.bridgelab-tmp"), "{name}");
        assert_eq!(temp_mode & 0o077, 0, "temporary {temp_mode:o}");
        assert_eq!(fs::metadata(&p).unwrap().permissions().mode() & 0o7777, usual);
        assert_eq!(fs::read(&p).unwrap(), b"patient");
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "no temporary file left");
        fs::remove_dir_all(&d).ok();
    }

    /// A name of up to 255 bytes saves, new or replaced: the temporary
    /// file's name, 32 bytes longer, failed over 223. One left by a killed
    /// save is removed later when its name is whole, and kept when it was
    /// cut, since a cut name does not say which file it was for.
    #[test]
    fn a_long_file_name_is_saved() {
        use std::time::{Duration, SystemTime};
        let d = dir("longname");
        for name in [format!("{}.hl7", "a".repeat(251)), format!("{}.hl7", "\u{e8}".repeat(125)), format!("{}.hl7", "b".repeat(220))] {
            let p = d.join(&name);
            if fs::write(&p, b"probe").is_err() {
                fs::remove_dir_all(&d).ok();
                return; // a file system with a shorter limit
            }
            fs::remove_file(&p).unwrap();
            write_atomic(&p, b"one").unwrap();
            assert_eq!(fs::read(&p).unwrap(), b"one", "new {name}");
            write_atomic(&p, b"two").unwrap();
            assert_eq!(fs::read(&p).unwrap(), b"two", "replaced {name}");
            assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "no temporary file left");

            let left = d.join(super::temp_name(&name, 0xaa, false));
            assert!(left.file_name().unwrap().len() <= 255);
            fs::File::create(&left).unwrap().set_modified(SystemTime::now() - Duration::from_secs(3600)).unwrap();
            write_atomic(&p, b"three").unwrap();
            let cut = name.len() + 3 >= super::name_room(false);
            let expected = if cut { 2 } else { 1 };
            assert_eq!(fs::read_dir(&d).unwrap().count(), expected, "{name}: the one a killed save left is {}", if cut { "kept" } else { "removed" });
            if cut {
                fs::remove_file(&left).unwrap();
            }
            fs::remove_file(&p).unwrap();
        }
        fs::remove_dir_all(&d).ok();
    }

    /// Two long names that share their start: the temporary file a killed
    /// save of the first left, whose file is gone, is the only copy of its
    /// text and stays, although a file with the same start is there.
    #[test]
    fn a_cut_temporary_name_is_kept_when_another_file_shares_its_start() {
        use std::time::{Duration, SystemTime};
        let d = dir("cutowner");
        let start = "c".repeat(240);
        let (gone, there) = (format!("{start}-one.hl7"), format!("{start}-two.hl7"));
        if fs::write(d.join(&there), b"probe").is_err() {
            fs::remove_dir_all(&d).ok();
            return; // a file system with a shorter limit
        }
        let left = d.join(super::temp_name(&gone, 0xbb, false));
        fs::write(&left, b"the only copy").unwrap();
        fs::File::options().write(true).open(&left).unwrap().set_modified(SystemTime::now() - Duration::from_secs(3600)).unwrap();
        write_atomic(&d.join(&there), b"two").unwrap();
        assert_eq!(fs::read(&left).unwrap(), b"the only copy", "the recovery copy is kept");
        fs::remove_dir_all(&d).ok();
    }

    /// A named pipe or a folder at the path is refused and stays as it is:
    /// the rename put a regular file in the place of a pipe.
    #[cfg(unix)]
    #[test]
    fn a_named_pipe_or_a_folder_is_refused_and_left_as_it_is() {
        use std::os::unix::fs::FileTypeExt;
        let d = dir("fifo");
        let fifo = d.join("pipe.hl7");
        let c = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        let link = d.join("link.hl7");
        std::os::unix::fs::symlink(&fifo, &link).unwrap();
        let folder = d.join("folder.hl7");
        fs::create_dir(&folder).unwrap();
        for path in [&fifo, &link, &folder] {
            let err = write_atomic(path, b"new").unwrap_err();
            assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput, "{}", path.display());
            assert!(err.to_string().contains("not a regular file"), "{err}");
        }
        assert!(fs::symlink_metadata(&fifo).unwrap().file_type().is_fifo());
        assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert!(fs::metadata(&folder).unwrap().is_dir());
        assert_eq!(fs::read_dir(&d).unwrap().count(), 3, "no temporary file left");
        fs::remove_dir_all(&d).ok();
    }

    #[cfg(target_os = "linux")]
    const ACL: &str = "system.posix_acl_access";

    /// A POSIX access ACL in the kernel's xattr form: version 2, then
    /// (tag, permissions, id) per entry, sorted by tag.
    #[cfg(target_os = "linux")]
    fn posix_acl(entries: &[(u16, u16, u32)]) -> Vec<u8> {
        let mut acl = 2u32.to_le_bytes().to_vec();
        for (tag, perm, id) in entries {
            acl.extend(tag.to_le_bytes());
            acl.extend(perm.to_le_bytes());
            acl.extend(id.to_le_bytes());
        }
        acl
    }

    #[cfg(target_os = "linux")]
    fn mode(p: &std::path::Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(p).unwrap().permissions().mode() & 0o7777
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn extended_attributes_and_mode_are_kept() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("xattr");
        let p = d.join("m.hl7");
        fs::write(&p, b"old").unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o640)).unwrap();
        if xattr::set(&p, "user.department", b"radiology").is_err() {
            fs::remove_dir_all(&d).ok();
            return; // a file system that refuses user attributes
        }
        write_atomic(&p, b"new").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"new");
        assert_eq!(xattr::get(&p, "user.department").unwrap().as_deref(), Some(&b"radiology"[..]));
        assert_eq!(mode(&p), 0o640);
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "no temporary file left");
        fs::remove_dir_all(&d).ok();
    }

    /// The ACL survives, and the owning group gains nothing: the mode shows
    /// the ACL mask (rw) in its group bits, which on a file without the
    /// ACL would let the group write a file it had no access to.
    #[cfg(target_os = "linux")]
    #[test]
    fn an_acl_is_kept_and_the_owning_group_gains_no_access() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("acl");
        let p = d.join("m.hl7");
        fs::write(&p, b"old").unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o600)).unwrap();
        // user::rw-, user:65534:rw-, group::---, mask::rw-, other::---
        let acl = posix_acl(&[(0x01, 6, u32::MAX), (0x02, 6, 65534), (0x04, 0, u32::MAX), (0x10, 6, u32::MAX), (0x20, 0, u32::MAX)]);
        if xattr::set(&p, ACL, &acl).is_err() {
            fs::remove_dir_all(&d).ok();
            return; // a file system without POSIX ACLs
        }
        let before = xattr::get(&p, ACL).unwrap();
        assert_eq!(mode(&p), 0o660, "the group bits show the mask");
        write_atomic(&p, b"new").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"new");
        assert_eq!(xattr::get(&p, ACL).unwrap(), before, "the ACL, group::--- included, is kept");
        assert_eq!(mode(&p), 0o660);
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "no temporary file left");
        fs::remove_dir_all(&d).ok();
    }

    /// A file without an ACL does not get the one a default ACL on its
    /// folder gives every new file there.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_file_without_an_acl_gets_none_from_its_folder() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("acl-default");
        let p = d.join("m.hl7");
        fs::write(&p, b"old").unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o600)).unwrap();
        // user::rwx, user:65534:rw-, group::r-x, mask::rwx, other::r-x
        let acl = posix_acl(&[(0x01, 7, u32::MAX), (0x02, 6, 65534), (0x04, 5, u32::MAX), (0x10, 7, u32::MAX), (0x20, 5, u32::MAX)]);
        if xattr::set(&d, "system.posix_acl_default", &acl).is_err() {
            fs::remove_dir_all(&d).ok();
            return; // a file system without POSIX ACLs
        }
        write_atomic(&p, b"new").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"new");
        assert_eq!(xattr::get(&p, ACL).unwrap(), None);
        assert_eq!(mode(&p), 0o600);
        fs::remove_dir_all(&d).ok();
    }
}
