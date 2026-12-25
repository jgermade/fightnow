//! Checks against the user's ROM set. Ignored, with a reason, when the set is not there.
//! They hold no data taken from the ROM, only checksums and addresses.

use fightnow_core::{
    animation::{Animation, RYU},
    boxes::{self, BoxKind, BoxTable},
    checksum::crc32,
    fight::{Fight, KEN, RYU as RYU_FIGHTER, Shown},
    game::STAGES,
    hud::{Hud, Record},
    rng::Rng,
    rom::{Kind, RomError, RomSet, Table, Variant},
    scene::Scene,
    sprite::{Placement, Sprite},
    stage::{BLANKA, Depth, Stage},
    video::ObjectLayer,
    zip::Zip,
};
use std::collections::BTreeMap;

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

#[test]
#[cfg_attr(not(has_champion), ignore = "needs the user's ROM set in roms/sf2ce.zip")]
fn tells_champion_edition_and_finds_its_tables() {
    let data = std::fs::read(env!("FIGHTNOW_CHAMPION_ROM_PATH")).unwrap();
    let rom = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(rom.program.variant(), Variant::ChampionEdition);
    assert_eq!(rom.program.u8(0x17_FFFF).is_some(), rom.program.u8(0x18_0000).is_none());
    // The actions of Ryu are in another place, and can be read there.
    assert_eq!(rom.program.at(Table(0)), 0x8000_0000);
    let actions = RYU.read(&rom.program).unwrap();
    assert!(!Animation::read(&rom.program, actions[0][0]).unwrap().poses.is_empty());
}

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn ryu_actions_account_for_every_pose_in_his_data() {
    let rom = RomSet::from_zip(&rom_bytes()).unwrap_or_else(|e| panic!("{e}"));
    let boxes = BoxTable::for_character(&rom.program, boxes::RYU).unwrap();
    let mut poses = BTreeMap::new();
    for start in RYU.read(&rom.program).unwrap().into_iter().flatten() {
        let animation = Animation::read(&rom.program, start).unwrap();
        poses.extend(animation.poses.into_iter().map(|pose| (pose.address, pose)));
    }
    // The poses are stored one after another, between the action table and another table.
    let mut address = 0x7_6D80;
    for pose in poses.values() {
        assert_eq!(pose.address, address, "a pose that no action uses");
        address += if pose.flags & 0x8000 == 0 { 24 } else { 28 };
    }
    assert_eq!((address, poses.len()), (0x7_9478, 402));

    let at = Placement { x: 256, y: 320, ..Placement::default() };
    for pose in poses.values() {
        assert_ne!(pose.duration, 0);
        let sprite = Sprite::read(&rom.program, pose.sprite).unwrap();
        let objects = sprite.compose(pose, &at);
        assert_eq!(objects.len(), sprite.parts.len(), "no object is out of range");
        let layer = ObjectLayer::new(&rom.graphics, &objects);
        assert!((0..512 * 512).any(|i| layer.get(i % 512, i / 512).is_some()));
        for (kind, index) in BoxKind::ALL.into_iter().zip(pose.boxes) {
            boxes.get(&rom.program, kind, index).unwrap();
        }
    }
}

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn the_scene_goes_from_front_to_back() {
    let program = &RomSet::from_zip(&rom_bytes()).unwrap_or_else(|e| panic!("{e}")).program;
    let mut fight = Fight::new([RYU_FIGHTER, KEN], BLANKA, Rng::POWER_ON);
    let mut stage = Stage::new(program, BLANKA, true, 448).unwrap();
    let mut hud = Hud::new(program, Record::new(program).unwrap(), &fight).unwrap();
    fight.waiting = true;
    for _ in 0..30 {
        fight.step(program, [0, 0]).unwrap();
        stage
            .step(program, (fight.camera.x, fight.camera.y), false, false, Shown::default())
            .unwrap();
        hud.step(program, &mut fight).unwrap();
    }
    let scene = Scene::new(program, &fight, &stage, &hud).unwrap();
    assert!(scene.board.iter().all(|object| object.code != 0));
    let props = [Depth::Front, Depth::Back].map(|depth| stage.objects(program, depth).unwrap());
    assert!(scene.front.starts_with(&hud.messages(program).unwrap()[0].objects));
    assert!(scene.front.ends_with(&props[0]) && scene.back.ends_with(&props[1]));
    let length = scene.board.len() + scene.front.len() + scene.back.len();
    assert_eq!(scene.objects().len(), length);
}

#[test]
#[cfg_attr(not(has_rom), ignore = "needs the user's ROM set in roms/sf2.zip")]
fn the_stage_fills_a_wide_view() {
    let rom = RomSet::from_zip(&rom_bytes()).unwrap_or_else(|e| panic!("{e}"));
    // The drawing itself lacks a pixel of the hut of Blanka, some between two roofs of Ryu, and
    // a corner of the floor of E. Honda, which the original shows too.
    for (number, lacking) in STAGES.into_iter().zip([11, 7, 1, 0, 0, 0, 0, 0, 0, 0, 20, 0]) {
        let mut stage = Stage::new(&rom.program, number, true, 448).unwrap();
        for (x, y) in (256..=640).step_by(6).flat_map(|x| [(x, 0), (x, 16)]) {
            stage.step(&rom.program, (x, y), false, false, Shown::default()).unwrap();
            let left = stage.wide_left();
            // The view always has the original screen inside.
            assert!((-128..=0).contains(&left), "{left}");
            for column in (left..left + 512).step_by(3).chain([left + 511]) {
                let empty = |&row: &usize| {
                    stage.pixel_in_front(&rom.graphics, column, row).is_none()
                        && stage.pixel(&rom.graphics, column, row).is_none()
                };
                let found = (0..224).filter(empty).count();
                assert!(found <= lacking, "{number}: camera {x}, {y}, column {column}: {found}");
            }
        }
    }
}

#[test]
#[cfg_attr(not(has_super), ignore = "needs the user's ROM set in roms/ssf2.zip")]
fn reads_the_set_of_the_second_board() {
    let data = std::fs::read(env!("FIGHTNOW_SUPER_ROM_PATH")).unwrap();
    let rom = RomSet::from_zip(&data).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(rom.program.variant(), Variant::Super);
    // The checksum was taken from what MAME builds. So was the other one, only where the set says how to decrypt it.
    assert_eq!(crc32(&rom.graphics), 0x8B39_864D);
    let encrypted = rom.program.at(Table::encrypted(0));
    let code: Vec<u8> = (0..0x28_0000).map(|a| rom.program.u8(encrypted + a).unwrap()).collect();
    assert_eq!(crc32(&code), 0x60DF_31EC);
}

#[test]
#[cfg_attr(
    not(all(has_super, has_super_key)),
    ignore = "needs the user's ROM set in roms/ssf2.zip and its key in roms/ssf2.key"
)]
fn a_key_decrypts_the_second_board() {
    let data = std::fs::read(env!("FIGHTNOW_SUPER_ROM_PATH")).unwrap();
    let zip = Zip::new(&data).unwrap();
    // The newer sets have the key instead of the files with an "x".
    let is_kept = |name: &str| !name.contains("ssfex");
    let mut files: Vec<_> = zip
        .entries()
        .iter()
        .filter(|entry| is_kept(&entry.name))
        .map(|entry| (entry.name.clone(), zip.read(entry).unwrap()))
        .collect();
    let Err(RomError::Missing(Kind::Street(Variant::Super), missing)) = RomSet::from_files(&files)
    else {
        panic!("it should need the key");
    };
    assert_eq!(missing.iter().map(|chip| chip.name).collect::<Vec<_>>(), ["ssf2.key"]);

    files.push(("ssf2.key".into(), std::fs::read(env!("FIGHTNOW_SUPER_KEY_PATH")).unwrap()));
    let [new, old] = [RomSet::from_files(&files), RomSet::from_zip(&data)].map(|set| {
        let program = set.unwrap_or_else(|e| panic!("{e}")).program;
        let encrypted = program.at(Table::encrypted(0));
        let words = |from: u32| (0..0x14_0000).map(move |i| from + 2 * i);
        let read = |from| words(from).map(|at| program.u16(at).unwrap()).collect::<Vec<_>>();
        [read(0), read(encrypted)]
    });
    assert_eq!(new[0], old[0]);
    // The old files only say something about what is code, or was taken for it.
    let known = (0..0x14_0000).filter(|&i| old[0][i] != old[1][i]);
    let (equal, different): (Vec<_>, Vec<_>) = known.partition(|&i| new[1][i] == old[1][i]);
    assert_eq!(different, []);
    assert!(equal.len() > 200_000, "{}", equal.len());
}
