//! Checks against the user's ROM set. Ignored, with a reason, when the set is not there.
//! They hold no data taken from the ROM, only checksums and addresses.

use fightnow_core::{checksum::crc32, rom::RomSet, zip::Zip};

fn rom_bytes() -> Vec<u8> {
    std::fs::read(env!("FIGHTNOW_ROM_PATH")).expect("the ROM set could be read at build time")
}

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn loads_from_zip_and_from_loose_files() {
    let data = rom_bytes();
    let from_zip = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(from_zip.graphics.len(), 0x60_0000);
    assert_eq!(from_zip.sound_program.len(), 0x1_0000);
    assert_eq!(from_zip.samples.len(), 0x4_0000);
    // The graphics checksum was taken from the region MAME builds, the program one from the
    // independent loader in tools/check_motion.py.
    assert_eq!(crc32(&from_zip.graphics), 0xB758_DB52);
    let program: Vec<u8> = (0..0x10_0000).map(|a| from_zip.program.u8(a).unwrap()).collect();
    assert_eq!(crc32(&program), 0x43FC_C23E);
    assert_eq!(from_zip.program.u8(0x10_0000), None);

    let zip = Zip::new(&data).unwrap();
    let files: Vec<_> = zip
        .entries()
        .iter()
        .enumerate()
        .map(|(i, entry)| (format!("renamed-{i}"), zip.read(entry).unwrap()))
        .collect();
    assert!(files.iter().zip(zip.entries()).all(|((_, data), e)| crc32(data) == e.crc));
    assert!(RomSet::from_files(&files).is_ok_and(|set| set == from_zip));
}
