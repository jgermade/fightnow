//! The mods of this computer: zip files in a folder of the game.

use fightnow_core::{any::AnySet, mods::Mod};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// The one that comes with the game, among the files of the settings. It cannot be the name of a zip file.
pub const FIXES: &str = "bug-fixes";

/// A mod of the folder, or [`FIXES`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// Its file, which is how the settings name it.
    pub file: String,
    /// Its name, or that of the file if there is something wrong.
    pub name: String,
    /// What it does and who made it, or why it cannot be used.
    pub note: String,
    /// It can be used.
    pub works: bool,
}

fn listed(file: String, data: &[u8]) -> Listed {
    match Mod::from_zip(data) {
        Ok(one) => {
            let game = format!("For {}", one.game());
            let Mod { name, author, about, .. } = one;
            let by = if author.is_empty() { author } else { format!("By {author}") };
            let texts: Vec<_> =
                [about, game, by].into_iter().filter(|text| !text.is_empty()).collect();
            Listed { file, name, note: texts.join(". "), works: true }
        }
        Err(error) => Listed { name: file.clone(), file, note: error.to_string(), works: false },
    }
}

/// The one that comes with the game.
fn fixes() -> Listed {
    Listed {
        file: FIXES.into(),
        name: "Bug fixes".into(),
        note: "Corrects known mistakes of the arcade. For all the games".into(),
        works: true,
    }
}

/// The one that comes with the game, and those of the folder, by the names of their files. That is also the
/// order in which they change the game.
pub fn list(folder: Option<&Path>) -> Vec<Listed> {
    let files = folder
        .map(fs::read_dir)
        .into_iter()
        .flatten()
        .flatten()
        .flatten()
        .map(|entry| entry.path());
    let is_zip = |path: &PathBuf| {
        path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
    };
    let mut all: Vec<_> = files
        .filter(is_zip)
        .filter_map(|path| {
            let file = path.file_name()?.to_str()?.to_owned();
            Some(listed(file, &fs::read(path).ok()?))
        })
        .collect();
    all.sort_by(|one, other| one.file.cmp(&other.file));
    all.insert(0, fixes());
    all
}

/// Copies a mod to the folder, if there is nothing wrong in it, and returns the name of its file.
pub fn install(folder: &Path, path: &Path, data: &[u8]) -> Result<String, String> {
    let file = path.file_name().and_then(|name| name.to_str()).ok_or("its name is not valid")?;
    Mod::from_zip(data).map_err(|e| format!("{file}: {e}"))?;
    let place = folder.join(file);
    // It can be there already.
    let same = |one: &Path, other: &Path| {
        fs::canonicalize(one).is_ok_and(|one| fs::canonicalize(other).is_ok_and(|it| it == one))
    };
    if !same(&place, path) {
        fs::create_dir_all(folder)
            .and_then(|()| fs::write(&place, data))
            .map_err(|e| format!("{}: {e}", place.display()))?;
    }
    Ok(file.into())
}

/// Changes a ROM set with these files of the folder, or with [`FIXES`]. Those for other games do nothing.
pub fn apply(folder: Option<&Path>, files: &[String], set: &mut AnySet) -> Result<(), String> {
    for file in files {
        if file == FIXES {
            set.fix_bugs();
            continue;
        }
        let Some(folder) = folder else { continue };
        let data = fs::read(folder.join(file)).map_err(|e| format!("{file}: {e}"))?;
        Mod::from_zip(&data).map_err(|e| format!("{file}: {e}"))?.apply(set);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A zip file with only a list of changes, which is not compressed.
    fn zip(list: &str) -> Vec<u8> {
        let length = list.len() as u32;
        let mut common = vec![20, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        common.extend(fightnow_core::checksum::crc32(list.as_bytes()).to_le_bytes());
        common.extend([length.to_le_bytes(), length.to_le_bytes(), [7, 0, 0, 0]].concat());
        let mut out = [b"PK\x03\x04", &common[..], b"mod.txt", list.as_bytes()].concat();
        let start = out.len() as u32;
        out.extend([b"PK\x01\x02\x14\0", &common[..], &[0; 14], b"mod.txt"].concat());
        let size = out.len() as u32 - start;
        out.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
        out.extend([size.to_le_bytes(), start.to_le_bytes()].concat());
        out.extend([0, 0]);
        out
    }

    #[test]
    fn the_folder_keeps_the_mods() {
        let folder = std::env::temp_dir().join(format!("fightnow-mods-{}", std::process::id()));
        assert_eq!(list(None), [fixes()]);
        assert_eq!(list(Some(&folder)), [fixes()]);
        let one = zip("fightnow-mod 1\ngame sf2\nname One\nabout Nothing\nauthor Me\n");
        let put = |name: &str, data: &[u8]| install(&folder, Path::new(name), data);
        assert_eq!(put("/some/b.zip", &one), Ok("b.zip".into()));
        // The copy of the folder can be chosen too.
        let inside = folder.join("b.zip");
        assert_eq!(install(&folder, &inside, &one), Ok("b.zip".into()));
        assert!(put("c.zip", b"?").unwrap_err().starts_with("c.zip: "));
        fs::write(folder.join("a.ZIP"), "?").unwrap();
        fs::write(folder.join("notes.txt"), "?").unwrap();
        let all = list(Some(&folder));
        fs::remove_dir_all(&folder).unwrap();
        let texts: Vec<_> = all.iter().map(|one| (&*one.name, &*one.note, one.works)).collect();
        assert_eq!(
            texts,
            [
                ("Bug fixes", "Corrects known mistakes of the arcade. For all the games", true),
                ("a.ZIP", "not a zip file", false),
                ("One", "Nothing. For Street Fighter II. By Me", true)
            ]
        );
    }
}
