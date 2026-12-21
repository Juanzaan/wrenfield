//! Profile folder walk (share side) and guarded destination writes (import
//! side). `research/147` §1.4 and §1.8.
//!
//! The walk follows the client: regular files only (`NOFOLLOW_LINKS`, so a
//! symlink is never shared), paths passing the archive rules, and
//! `mods/<id>.json` excluded. Content is read with a hard 1 MiB bound, filtered
//! for sensitive keys, and the whole set is kept under 200 files / 8 MiB.
//!
//! Writing an imported profile refuses to traverse a symlink anywhere in the
//! destination chain. The check is best-effort against a concurrent attacker
//! (there is no `openat` on Windows), but it catches a pre-planted link.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use super::archive::{validate_share_files, validate_share_path};
use super::filter::filter_for_export;
use super::{
    ProfileShareError, ShareFile, MAX_SHARE_FILES, MAX_SHARE_FILE_BYTES, MAX_SHARE_TOTAL_BYTES,
};

/// Most directory entries the walk will look at before giving up.
pub const MAX_PROFILE_WALK_ENTRIES: usize = 4096;

/// Reads a profile directory into the sorted, filtered share file list.
///
/// Unreadable entries, symlinks and paths that fail the archive rules are
/// skipped exactly like the client's `Files.walk` predicate; oversized or
/// over-count files are hard errors.
pub fn collect_profile_files(root: &Path) -> Result<Vec<ShareFile>, ProfileShareError> {
    let mut relative_paths: Vec<String> = Vec::new();
    walk(root, root, 0, &mut relative_paths)?;
    relative_paths.sort();

    let mut files: Vec<ShareFile> = Vec::new();
    let mut total = 0usize;
    for relative in relative_paths {
        if is_excluded_mod_file(&relative) {
            continue;
        }
        if validate_share_path(&relative).is_err() {
            continue;
        }
        if files.len() >= MAX_SHARE_FILES {
            return Err(ProfileShareError::TooManyFiles {
                count: files.len() + 1,
                max: MAX_SHARE_FILES,
            });
        }
        let full = join_relative(root, &relative);
        let data = read_bounded(&full, &relative)?;
        let content = String::from_utf8(data).map_err(|_| ProfileShareError::InvalidUtf8 {
            path: relative.clone(),
        })?;
        let filtered = filter_for_export(&relative, &content)?;
        total = total.saturating_add(filtered.len());
        if total > MAX_SHARE_TOTAL_BYTES {
            return Err(ProfileShareError::TotalTooLarge {
                size: total,
                max: MAX_SHARE_TOTAL_BYTES,
            });
        }
        files.push(ShareFile { path: relative, content: filtered });
    }
    Ok(files)
}

fn walk(
    root: &Path,
    directory: &Path,
    depth: usize,
    out: &mut Vec<String>,
) -> Result<(), ProfileShareError> {
    if depth > 8 {
        return Ok(());
    }
    if out.len() > MAX_PROFILE_WALK_ENTRIES {
        return Err(ProfileShareError::Io(format!(
            "profile has more than {MAX_PROFILE_WALK_ENTRIES} entries"
        )));
    }
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(io_error(directory, &error)),
    };
    for entry in entries {
        if out.len() > MAX_PROFILE_WALK_ENTRIES {
            return Err(ProfileShareError::Io(format!(
                "profile has more than {MAX_PROFILE_WALK_ENTRIES} entries"
            )));
        }
        let entry = entry.map_err(|error| io_error(directory, &error))?;
        let file_type = entry.file_type().map_err(|error| io_error(&entry.path(), &error))?;
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            walk(root, &entry.path(), depth + 1, out)?;
        } else if file_type.is_file() {
            let entry_path = entry.path();
            let relative = entry_path
                .strip_prefix(root)
                .map_err(|_| ProfileShareError::Io("profile entry escaped its root".to_string()))?;
            let text = relative
                .components()
                .map(|component| component.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            out.push(text);
        }
    }
    Ok(())
}

fn is_excluded_mod_file(relative: &str) -> bool {
    let segments: Vec<&str> = relative.split('/').collect();
    segments.len() == 2 && segments[0] == "mods" && segments[1].ends_with(".json")
}

fn join_relative(root: &Path, relative: &str) -> PathBuf {
    let mut path = root.to_path_buf();
    for segment in relative.split('/') {
        path.push(segment);
    }
    path
}

fn read_bounded(path: &Path, relative: &str) -> Result<Vec<u8>, ProfileShareError> {
    let file = fs::File::open(path).map_err(|error| io_error(path, &error))?;
    let mut data = Vec::new();
    file.take((MAX_SHARE_FILE_BYTES + 1) as u64)
        .read_to_end(&mut data)
        .map_err(|error| io_error(path, &error))?;
    if data.len() > MAX_SHARE_FILE_BYTES {
        return Err(ProfileShareError::FileTooLarge {
            path: relative.to_string(),
            size: data.len(),
            max: MAX_SHARE_FILE_BYTES,
        });
    }
    Ok(data)
}

/// Writes imported files under `destination`, creating directories as needed.
///
/// Every existing component of the destination chain is checked with
/// `symlink_metadata`; a symlink anywhere in it (or at a target file) aborts
/// the import instead of redirecting the write.
pub fn write_imported_profile(
    destination: &Path,
    files: &[ShareFile],
) -> Result<(), ProfileShareError> {
    validate_share_files(files)?;
    ensure_no_symlink_components(destination)?;
    fs::create_dir_all(destination).map_err(|error| io_error(destination, &error))?;
    for file in files {
        let segments: Vec<&str> = file.path.split('/').collect();
        let mut directory = destination.to_path_buf();
        for segment in &segments[..segments.len() - 1] {
            directory.push(segment);
            match fs::symlink_metadata(&directory) {
                Ok(meta) if meta.file_type().is_symlink() => {
                    return Err(ProfileShareError::SymlinkInDestination {
                        path: directory.display().to_string(),
                    });
                }
                Ok(meta) if !meta.is_dir() => {
                    return Err(ProfileShareError::Io(format!(
                        "{} exists and is not a directory",
                        directory.display()
                    )));
                }
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    fs::create_dir(&directory).map_err(|error| io_error(&directory, &error))?;
                }
                Err(error) => return Err(io_error(&directory, &error)),
            }
        }
        let target = directory.join(segments[segments.len() - 1]);
        if let Ok(meta) = fs::symlink_metadata(&target) {
            if meta.file_type().is_symlink() {
                return Err(ProfileShareError::SymlinkInDestination {
                    path: target.display().to_string(),
                });
            }
        }
        fs::write(&target, file.content.as_bytes()).map_err(|error| io_error(&target, &error))?;
    }
    Ok(())
}

fn ensure_no_symlink_components(path: &Path) -> Result<(), ProfileShareError> {
    let absolute = std::path::absolute(path)
        .map_err(|error| ProfileShareError::Io(format!("{}: {error}", path.display())))?;
    let mut current = PathBuf::new();
    for component in absolute.components() {
        current.push(component);
        match fs::symlink_metadata(&current) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(ProfileShareError::SymlinkInDestination {
                    path: current.display().to_string(),
                });
            }
            Ok(_) => {}
            // The rest of the chain does not exist yet; create_dir_all makes it.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
            Err(error) => return Err(io_error(&current, &error)),
        }
    }
    Ok(())
}

fn io_error(path: &Path, error: &std::io::Error) -> ProfileShareError {
    ProfileShareError::Io(format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ojbs-profile-share-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn collects_and_filters_a_profile_directory() {
        let root = scratch("collect");
        fs::write(root.join("general.json"), r#"{"verifyTransfers":true,"keep":1}"#).unwrap();
        fs::write(root.join("sound_settings.txt"), "raw").unwrap();
        fs::write(root.join("ignored.md"), "not shared").unwrap();
        fs::create_dir_all(root.join("mods")).unwrap();
        fs::write(root.join("mods").join("123.json"), "{}").unwrap();

        let files = collect_profile_files(&root).unwrap();
        let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(paths, vec!["general.json", "sound_settings.txt"]);
        let general = files.iter().find(|file| file.path == "general.json").unwrap();
        assert!(!general.content.contains("verifyTransfers"));
        assert!(general.content.contains("keep"));
        assert_eq!(files.iter().find(|file| file.path == "sound_settings.txt").unwrap().content, "raw");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn skips_symlinked_files_and_directories() {
        let root = scratch("symlink");
        let outside = scratch("outside");
        fs::write(outside.join("secret.json"), "{}").unwrap();
        #[cfg(windows)]
        let linked = std::os::windows::fs::symlink_file(outside.join("secret.json"), root.join("secret.json")).is_ok();
        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(outside.join("secret.json"), root.join("secret.json")).is_ok();
        if linked {
            assert!(collect_profile_files(&root).unwrap().is_empty());
        }
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn writes_imported_files_and_refuses_symlink_targets() {
        let root = scratch("write");
        let files = vec![
            ShareFile { path: "general.json".to_string(), content: "{}".to_string() },
            ShareFile { path: "mods/1.json".to_string(), content: "{\"a\":1}".to_string() },
        ];
        write_imported_profile(&root, &files).unwrap();
        assert_eq!(fs::read_to_string(root.join("general.json")).unwrap(), "{}");
        assert_eq!(fs::read_to_string(root.join("mods").join("1.json")).unwrap(), "{\"a\":1}");

        // A symlinked target is refused instead of followed.
        let target = root.join("linked.json");
        let outside = scratch("write-outside");
        let created = {
            #[cfg(windows)]
            {
                std::os::windows::fs::symlink_file(outside.join("victim.json"), &target).is_ok()
            }
            #[cfg(unix)]
            {
                std::os::unix::fs::symlink(outside.join("victim.json"), &target).is_ok()
            }
        };
        if created {
            let files = vec![ShareFile { path: "linked.json".to_string(), content: "{}".to_string() }];
            assert!(matches!(
                write_imported_profile(&root, &files),
                Err(ProfileShareError::SymlinkInDestination { .. })
            ));
        }
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn refuses_oversized_files() {
        let root = scratch("large");
        fs::write(root.join("big.json"), vec![b'a'; MAX_SHARE_FILE_BYTES + 1]).unwrap();
        assert!(matches!(
            collect_profile_files(&root),
            Err(ProfileShareError::FileTooLarge { .. })
        ));
        let _ = fs::remove_dir_all(&root);
    }
}
