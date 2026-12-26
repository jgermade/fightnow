//! Reads the user's ROM set from disk.

use fightnow_core::{
    alpha::AlphaSet,
    any::AnySet,
    rom::{Kind, RomError, RomSet},
    zip::Zip,
};
use std::{fs, path::Path};

/// No file of the set is larger than this, so larger ones are not read.
const LARGEST_CHIP: u64 = 0x40_0000;

/// Loads a ROM set from a zip file or from a folder with loose files.
pub fn load_rom(path: &Path) -> Result<RomSet, String> {
    RomSet::from_files(&read(path)?).map_err(|e| format!("{}: {e}", path.display()))
}

/// Loads a set of *Street Fighter Alpha 3*, in the same way.
pub fn load_alpha(path: &Path) -> Result<AlphaSet, String> {
    AlphaSet::from_files(&read(path)?).map_err(|e| format!("{}: {e}", path.display()))
}

/// Loads a set of any of the games.
pub fn load_any(path: &Path) -> Result<AnySet, String> {
    let files = read(path)?;
    match RomSet::from_files(&files) {
        Ok(set) => Ok(AnySet::Street(set.into())),
        Err(RomError::Another(Kind::Alpha(_))) => Ok(AnySet::Alpha(load_alpha(path)?.into())),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// The files of a zip file or folder. The key of a zip file can be next to it, with the same name.
fn read(path: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let context = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    let mut files = Vec::new();
    if !path.is_dir() {
        let data = fs::read(path).map_err(|e| context(&e))?;
        let zip = Zip::new(&data).map_err(|e| context(&e))?;
        for entry in zip.entries().iter().filter(|one| one.size as u64 <= LARGEST_CHIP) {
            files.push((entry.name.clone(), zip.read(entry).map_err(|e| context(&e))?));
        }
        let key = path.with_extension("key");
        if key.is_file() {
            let name = key.file_name().unwrap_or_default().to_string_lossy().into_owned();
            files.push((name, fs::read(&key).map_err(|e| format!("{}: {e}", key.display()))?));
        }
        return Ok(files);
    }
    for entry in fs::read_dir(path).map_err(|e| context(&e))? {
        let file = entry.map_err(|e| context(&e))?.path();
        let info = fs::metadata(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        if info.is_file() && info.len() <= LARGEST_CHIP {
            let data = fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
            files.push((name, data));
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_name_the_path() {
        let missing = load_rom(Path::new("/nonexistent/sf2.zip")).err().unwrap();
        assert!(missing.starts_with("/nonexistent/sf2.zip: "), "{missing}");
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
        let incomplete = load_rom(folder).err().unwrap();
        assert!(incomplete.contains("23 of 23 files are missing"), "{incomplete}");
    }
}
