//! Unpack LWJGL/JInput/Twitch native classifier jars.

use std::fs;
use std::path::{Component, Path};

use ojbs_decomp::zip::ZipArchive;

use crate::{Error, Result};

/// Extract every non-directory member of `jar` into `dest`, skipping entries whose
/// name starts with any prefix in `excludes` (e.g. `META-INF/`).
/// Returns the number of files written.
pub fn extract_jar(jar: &Path, dest: &Path, excludes: &[String]) -> Result<usize> {
    let mut archive = ZipArchive::open(jar)
        .map_err(|e| Error::Zip(format!("{}: {e}", jar.display())))?;
    fs::create_dir_all(dest)?;

    let work: Vec<(String, usize)> = archive
        .entries()
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            !e.name.ends_with('/')
                && !excludes.iter().any(|prefix| e.name.starts_with(prefix))
        })
        .map(|(i, e)| (e.name.clone(), i))
        .collect();

    let mut written = 0;
    for (name, index) in work {
        let rel = Path::new(&name);
        // Refuse absolute paths and parent traversal from archive members.
        if !rel.components().all(|c| matches!(c, Component::Normal(_))) {
            continue;
        }
        let bytes = archive
            .read_index(index)
            .map_err(|e| Error::Zip(format!("{}!{name}: {e}", jar.display())))?;
        let out = dest.join(rel);
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&out, bytes)?;
        written += 1;
    }
    Ok(written)
}
