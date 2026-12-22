//! Reads the user's ROM set from disk.

use fightnow_core::rom::RomSet;
use std::{fs, path::Path};

/// No file of the set is larger than this, so larger ones are not read.
const LARGEST_CHIP: u64 = 0x8_0000;

/// Loads a ROM set from a zip file or from a folder with loose files.
pub fn load_rom(path: &Path) -> Result<RomSet, String> {
    let context = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    if !path.is_dir() {
        let data = fs::read(path).map_err(|e| context(&e))?;
        return RomSet::from_zip(&data).map_err(|e| context(&e));
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(path).map_err(|e| context(&e))? {
        let file = entry.map_err(|e| context(&e))?.path();
        let info = fs::metadata(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        if info.is_file() && info.len() <= LARGEST_CHIP {
            let data = fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
            files.push((name, data));
        }
    }
    RomSet::from_files(&files).map_err(|e| context(&e))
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
