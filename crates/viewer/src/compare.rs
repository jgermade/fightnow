//! Compares what the core draws with a MAME trace, frame by frame.
//!
//! The game writes an object list while the other one is on screen. The state seen at the end
//! of frame `n` is in the list written last, which the hardware is told to show in `n + 1`.
//! The picture of a frame is the list that was shown two frames before, so that state is on
//! the picture of `n + 3`. The scroll layers wait as long, but the people of the stage are
//! drawn on them at once, and are on the picture of `n + 1`. The lines of the floor are those
//! of the step before the last one, on the picture of `n + 2`.

use crate::{
    image::PoseImage,
    trace::{Frame, SCREEN, SCREEN_ORIGIN},
};
use fightnow_core::{
    DataError,
    animation::Pose,
    boxes::{BoxKind, BoxTable},
    fight::{self, Droplet, DrumPose, Fight, Fighter, Performer, Shown, Walker, Water},
    game::Match,
    palette::{self, Rgb, SPRITE_PALETTES},
    rng::Rng,
    rom::RomSet,
    sprite::{Placement, Sprite},
    stage::{self, Animation, Depth, Stage},
    video::{Object, ObjectLayer},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    ops::RangeInclusive,
};

const PLAYERS: [(&str, u32); 2] = [("player 1", 0xFF_83C6), ("player 2", 0xFF_86C6)];
/// Number of the stage.
const STAGE: u32 = 0xFF_89CA;
const CAMERA: (u32, u32) = (0xFF_8BD8, 0xFF_8BDC);
/// The seconds left, in decimal digits, and the frames until the next one.
const CLOCK: u32 = 0xFF_8ACE;
/// Horizontal position of the sky, and how much the wind moves it in the stage of Blanka.
const SKY: u32 = 0xFF_8B58;
const WIND: usize = 0x4000;
/// Counts the steps.
const STEP: u32 = 0xFF_801D;
/// Whether there is an earthquake, and whether people cheer.
const QUAKE: u32 = 0xFF_8ADB;
const CHEERING: u32 = 0xFF_8AE1;
/// Places of the elephants of Dhalsim's stage, from the first one. Then, where the kind
/// and the number of an object are.
const ELEPHANTS: [u32; 4] = [0xFF_CBCA, 0xFF_CC8A, 0xFF_CD4A, 0xFF_CE0A];
const KIND: u32 = 0x20;
const ELEPHANT: u8 = 7;
/// What goes up with the camera in Ryu's stage, and its place.
const RISING: (u32, i16) = (0xFF_CF8A, 124);
/// The drops of E. Honda's stage, and the water of the bath, with the drawing that it has and whether it
/// is still to be done.
const DROPS: [u32; 6] = [0xFF_CECA, 0xFF_CE0A, 0xFF_CD4A, 0xFF_CC8A, 0xFF_CBCA, 0xFF_CB0A];
const BATH: u32 = 0xFF_C8CA;
const BATH_DRAWN: (u32, u32) = (BATH + 0x80, BATH + 0x82);
/// The ship of Ken's stage.
const SHIP: u32 = 0xFF_C74A;
/// The things of Chun-Li's stage with a place at random, and where they would be without it.
const SHIFTED: [(u32, i16); 2] = [(0xFF_C98A, 448), (0xFF_C8CA, 895)];
const PICTURE_DELAY: usize = 3;
const LIST_DELAY: usize = 2;
const LINES_DELAY: usize = 2;
const PEOPLE_DELAY: usize = 1;

/// Marks the origin of an object when the game draws the boxes.
const ORIGIN_MARK: u16 = 0x801D;
/// Tile of each corner of a box: bottom left, top left, top right and bottom right.
const CORNERS: [u16; 4] = [0x801A, 0x8019, 0x801B, 0x801C];
/// Palette the game uses for each kind of box.
const BOX_PALETTES: [u16; 6] = [0, 1, 7, 1, 10, 7];

/// Result of a comparison.
#[derive(Debug, Default)]
pub struct Report {
    /// Pictures compared with the object list that the hardware was showing.
    pub pictures: usize,
    /// Palettes of the sprites compared with video RAM.
    pub palettes: usize,
    /// Pixels of those pictures covered by sprites.
    pub sprite_pixels: usize,
    /// Pixels of those pictures where only the stage is seen.
    pub stage_pixels: usize,
    /// Objects of the stage that are in the list the game wrote.
    pub stage_objects: usize,
    /// Poses whose composition was compared with the list the game wrote.
    pub compositions: usize,
    /// Shadows that are in that list.
    pub shadows: usize,
    /// Poses compared with the picture, drawn from ROM data only.
    pub images: usize,
    /// Pixels of those poses that are equal in the picture.
    pub image_pixels: usize,
    /// Pixels of those poses hidden by objects in front.
    pub hidden_pixels: usize,
    /// Boxes compared with the ones the game drew.
    pub boxes: usize,
    /// Different poses of player 1 seen.
    pub poses: BTreeSet<u32>,
    /// Frames in which a player was not drawn or uses a mode that is not compared.
    pub skipped: BTreeMap<&'static str, usize>,
    /// Every difference found.
    pub mismatches: Vec<String>,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "pictures: {} ({} pixels of sprites, {} of the stage)",
            self.pictures, self.sprite_pixels, self.stage_pixels
        )?;
        writeln!(f, "sprite palettes compared with video RAM: {}", self.palettes)?;
        writeln!(f, "stage objects equal to the game's object list: {}", self.stage_objects)?;
        writeln!(f, "compositions equal to the game's object list: {}", self.compositions)?;
        writeln!(f, "shadows equal to the game's object list: {}", self.shadows)?;
        writeln!(
            f,
            "player 1 images: {} ({} equal pixels, {} behind other objects)",
            self.images, self.image_pixels, self.hidden_pixels
        )?;
        writeln!(f, "boxes equal to the ones the game draws: {}", self.boxes)?;
        writeln!(f, "different poses of player 1: {}", self.poses.len())?;
        for (reason, count) in &self.skipped {
            writeln!(f, "not compared, {reason}: {count}")?;
        }
        for mismatch in &self.mismatches {
            writeln!(f, "MISMATCH {mismatch}")?;
        }
        match self.mismatches.len() {
            0 => write!(f, "OK"),
            count => write!(f, "{count} mismatches"),
        }
    }
}

/// A player as the drawing code sees it.
struct Player {
    pose: Pose,
    placement: Placement,
    boxes: BoxTable,
}

/// Reads a player from work RAM, or says why it cannot be compared.
fn player(rom: &RomSet, frame: &Frame, at: u32) -> Result<Result<Player, &'static str>, DataError> {
    if frame.u8(at) == 0 || frame.u8(at + 1) == 0 {
        return Ok(Err("player not drawn"));
    }
    if frame.u8(at + 0x13) & 0x80 != 0 {
        return Ok(Err("rotated sprite"));
    }
    if frame.u8(at + 0x25) != 0 || frame.u16(at + 0x0E) != 0 {
        return Ok(Err("position relative to another layer"));
    }
    let shake = if frame.u8(at + 0x5A) != 0 { frame.i16(0xFF_8ADC) } else { 0 };
    let position = (frame.i16(at + 6), frame.i16(at + 10).wrapping_add(shake));
    let placement = Placement {
        flip: frame.u8(at + 0x12) & 3,
        shift: frame.i16(at + 0x52),
        palette: (frame.u8(at + 0x13) != 0).then(|| frame.u16(at + 0x16)),
        ..Placement::screen(position, (frame.i16(CAMERA.0), frame.i16(CAMERA.1)))
    };
    Ok(Ok(Player {
        pose: Pose::read(&rom.program, frame.u32(at + 0x1A))?,
        placement,
        boxes: BoxTable::for_character(&rom.program, frame.u8(at + 0x291))?,
    }))
}

/// Compares every frame of a trace. Consecutive frames are needed.
pub fn compare(rom: &RomSet, frames: &[Frame]) -> Result<Report, DataError> {
    let mut report = Report::default();
    if let Some(gap) = frames.windows(2).find(|w| w[1].number() != w[0].number() + 1) {
        report.mismatches.push(format!("frames missing after {}", gap[0].number()));
        return Ok(report);
    }
    let number = frames.first().map_or(stage::BLANKA, |frame| frame.u16(STAGE).into());
    let mut palettes = palette::sprites(&rom.program, number)?;
    if let Some(frame) = frames.first() {
        let players = PLAYERS.map(|(_, address)| address);
        let characters = players.map(|address| frame.u8(address + 0x291).into());
        if let Some(playing) = Match::choose(rom.program.variant(), characters, 0, None) {
            let mut fight = Fight::new(playing.players, number, Rng::POWER_ON);
            for (fighter, address) in fight.fighters.iter_mut().zip(players) {
                fighter.outfit =
                    frame.u8(address + if rom.program.is_super() { 0x3B1 } else { 0x2B4 });
            }
            fight.dress(&rom.program, &mut palettes)?;
        }
    }
    let stages = stages(rom, number, frames)?;
    for (i, frame) in frames.iter().enumerate() {
        // The cape of M. Bison leaves its palette to the flames, and until then he has it. The screen shows
        // that one frame earlier than the list.
        let mut shown = palettes;
        if number == stage::BISON {
            for (delay, palettes) in [(LIST_DELAY, &mut palettes), (LIST_DELAY - 1, &mut shown)] {
                if i >= delay && !has_cape(&frames[i - delay]) {
                    palettes[palette::BLUE_FLAMES] = palette::blue_flames(&rom.program)?;
                }
            }
        }
        if let Some(first) = i.checked_sub(PICTURE_DELAY) {
            let mut stage = stages[first].clone();
            stage.show_later(&stages[i - PEOPLE_DELAY], &stages[i - LINES_DELAY]);
            let source = &frames[i - LIST_DELAY];
            compare_palettes(source, &palettes, &mut report);
            compare_picture(rom, (&stage, &shown), source, frame, &mut report);
        }
        // The board of the barrels counts what the trace does not have. The steps check it.
        if number != stage::BARRELS {
            compare_stage_objects(rom, &stages[i], frame, &mut report)?;
        }
        for (name, address) in PLAYERS {
            let player = match player(rom, frame, address)? {
                Ok(player) => player,
                Err(reason) => {
                    *report.skipped.entry(reason).or_default() += 1;
                    continue;
                }
            };
            let list = frame.objects(frame.written_list());
            let in_front = compare_composition(rom, (name, frame), &player, &list, &mut report)?;
            compare_shadow(rom, (name, frame), address, &player.pose, &list, &mut report)?;
            if address != PLAYERS[0].1 {
                continue;
            }
            report.poses.insert(player.pose.address);
            if let (Some(in_front), Some(picture)) = (in_front, frames.get(i + PICTURE_DELAY)) {
                // The timer digits, in front of the players, can still change after the end of
                // the frame. Take the list as it was shown.
                let shown = &frames[i + PICTURE_DELAY - LIST_DELAY];
                let list = shown.objects(shown.shown_list());
                let layer = ObjectLayer::new(&rom.graphics, &list[..in_front.min(list.len())]);
                compare_image(rom, (&stages[i], &palettes), &player, &layer, picture, &mut report)?;
            }
        }
    }
    Ok(report)
}

/// Steps of a fight until the clock starts, and what it takes for each second.
const STEPS_BEFORE_CLOCK: usize = 159;
const FIRST_SECOND: usize = 40;
const SECOND: usize = 30;
const CHAMPION_SECOND: usize = 40;

/// The frame before the first step of a bonus stage, in every script that starts with one.
const BONUS_START: u32 = 1370;

/// Steps from the start of the fight to the first frame. The clock can still be waiting there, so
/// it is counted back from the first change of the clock.
fn first_steps(frames: &[Frame], champion: bool) -> usize {
    let second = if champion { CHAMPION_SECOND } else { SECOND };
    let Some(first) = frames.first() else { return 0 };
    let clock = |frame: &Frame| {
        let [seconds, left] = frame.u16(CLOCK).to_be_bytes();
        let whole = 99 - usize::from(seconds >> 4) * 10 - usize::from(seconds & 0xF);
        let next = if whole == 0 { FIRST_SECOND } else { FIRST_SECOND + whole * second };
        next - usize::from(left)
    };
    let runs = frames.iter().find(|frame| clock(frame) > 0).unwrap_or(first);
    let since = runs.u8(STEP).wrapping_sub(first.u8(STEP));
    (STEPS_BEFORE_CLOCK + clock(runs)).saturating_sub(since.into())
}

/// How many objects the list of the effects and the stage has, and where each one is (`0x2172`).
const STAGE_OBJECTS: u32 = 60;
const fn stage_object(place: u32) -> u32 {
    0xFF_A58A + 0xC0 * place
}
/// The two things of Sagat's stage with a place at random, and that place without it. *Champion Edition* does not have
/// the palm tree, whose two parts come before.
const TREES: [(u32, i16); 2] = [(55, 781), (54, 463)];
/// The dancers of Balrog's stage.
const WALKERS: [u32; 2] = [stage_object(57), stage_object(56)];
/// The things that can be hit, and the kind of the drums.
const OBJECTS: RangeInclusive<u32> = 0xFF_998A..=0xFF_A4CA;
const DRUM: u8 = 5;
/// The kind of who breaks the lamps in that of M. Bison.
const LAMP: u8 = 0x18;
/// The kind of his cape, and whether he has it on, in the first round.
const CAPE: u8 = 0x3C;
const ROUND: u32 = 0xFF_8A4C;
const WEARS_CAPE: u32 = 0xFF_8306;

/// The people of the stage that depend on the random numbers of the fight, which are not in the trace.
fn performers(rom: &RomSet, number: u32, frame: &Frame) -> Result<Vec<Performer>, DataError> {
    if number != stage::DHALSIM {
        return Ok(Vec::new());
    }
    let elephants = ELEPHANTS.iter().filter(|&&at| frame.u8(at + KIND) == ELEPHANT);
    let performer = |&at: &u32| {
        let (pose, timer) = (frame.u32(at + 0x1A), frame.u16(at + 0x18));
        let duration = rom.program.u16(pose).ok_or(DataError { address: pose })?;
        let sky = frame.u8(at + KIND + 1) == 1 && frame.u8(CHEERING) != 0;
        Ok(Performer {
            position: (frame.i16(at + 6), frame.i16(at + 10)),
            far: frame.u8(at + 0x25) != 0,
            animation: Animation { pose, timer, changed: pose != 0 && timer == duration },
            sky_y: sky.then(|| frame.i16(SKY + 4)),
        })
    };
    elephants.map(performer).collect()
}

/// How the drums that are on the floor are. Once they are gone, it does not change.
fn read_drums(frame: &Frame, drums: &mut [Option<DrumPose>; 3]) {
    for at in OBJECTS.step_by(0xC0).filter(|&at| frame.u8(at) != 0 && frame.u8(at + KIND) == DRUM) {
        let number = usize::from(frame.u8(at + KIND + 1));
        if let Some(one) = number.checked_sub(3).and_then(|number| drums.get_mut(number)) {
            let (mark, faces_right) = (frame.u8(at + 0x15), frame.u8(at + 0x12) != 0);
            *one = Some(DrumPose { mark, faces_right });
        }
    }
}

/// The stage at the end of each frame. Before the first one, only what does not depend on the
/// camera has moved.
fn stages(rom: &RomSet, number: u32, frames: &[Frame]) -> Result<Vec<Stage>, DataError> {
    let Some(first) = frames.first() else { return Ok(Vec::new()) };
    // The camera starts in another place if they are not as wide.
    let players = PLAYERS.map(|(_, address)| first.u8(address + 0x291).into());
    let camera = Match::choose(rom.program.variant(), players, number, Some(0))
        .map_or(448, |playing| Fight::new(playing.players, number, Rng::POWER_ON).camera.x);
    let camera = if fight::is_bonus(number) { 0 } else { camera };
    let mut stage = Stage::new(&rom.program, number, true, camera)?;
    let still = stage.state().far;
    let without_tree = if rom.program.is_champion() { 2 } else { 0 };
    let mut stages = Vec::new();
    let mut last_step = None;
    let mut changed = false;
    let mut broken_before = [false; 2];
    let mut last_poses = Vec::new();
    let mut drums = [None; 3];
    for frame in frames {
        let step = frame.u8(STEP);
        let steps = if matches!(number, stage::BLANKA | stage::RYU) {
            // The wind moves the sky at the end of every step. A frame can be in the middle of one,
            // when the counter has already changed.
            (frame.u32(SKY) as i32 - stage.state().sky_x).max(0) as usize / WIND
        } else {
            let first = || match fight::is_bonus(number) {
                true => (first.number() - BONUS_START) as usize,
                false => first_steps(frames, rom.program.is_champion()),
            };
            last_step.map_or_else(first, |last| step.wrapping_sub(last).into())
        };
        let mut performers = performers(rom, number, frame)?;
        let shifts = match number {
            stage::CHUN_LI => SHIFTED.map(|(at, x)| frame.i16(at + 6) - x),
            stage::SAGAT => {
                TREES.map(|(place, x)| frame.i16(stage_object(place + without_tree) + 6) - x)
            }
            _ => [0; 2],
        };
        // What they did before is not known, but if they did something they were drawn. A frame can have several
        // steps, and then only the pose tells that it is new.
        for (i, one) in performers.iter_mut().enumerate() {
            let pose = one.animation.pose;
            one.animation.changed |= pose != 0 && last_poses.get(i) != Some(&pose);
        }
        last_poses = performers.iter().map(|one| one.animation.pose).collect();
        let ship = if number == stage::KEN { frame.u32(SHIP + 0x1A) } else { 0 };
        let ship = if ship == 0 { None } else { Some(Pose::read(&rom.program, ship)?) };
        let lift = if number == stage::RYU { frame.i16(RISING.0 + 10) - RISING.1 } else { 0 };
        let pose = |at: u32| match frame.u32(at + 0x1A) {
            0 => Ok(Pose::default()),
            pose => Pose::read(&rom.program, pose),
        };
        let (mut water, mut drops) = (None, Vec::new());
        if number == stage::HONDA {
            for at in DROPS {
                drops.push(Droplet::showing(pose(at)?, frame.i16(at + 10)));
            }
            let waits = frame.u8(BATH_DRAWN.1) != 0;
            // Until the first change, there is only what the layer has.
            changed |= waits;
            let drawn = (changed && !waits).then(|| frame.u16(BATH_DRAWN.0));
            water = Some(Water::showing(pose(BATH)?, drawn));
        }
        let mut walkers = Vec::new();
        if number == stage::BALROG {
            for at in WALKERS {
                let faces_right = frame.u8(at + 0x12) != 0;
                walkers.push(Walker::showing(frame.i16(at + 6), faces_right, pose(at)?));
            }
        }
        // Who breaks a lamp takes any place, and stays in it.
        let (mut broken, mut noticed) = ([false; 2], broken_before);
        if number == stage::BISON {
            for place in 0..STAGE_OBJECTS {
                let at = stage_object(place);
                if frame.u8(at) != 0 && frame.u8(at + KIND) == LAMP && frame.u8(at + 3) != 0 {
                    let lamp = usize::from(frame.u8(at + KIND + 1) % 2);
                    broken[lamp] = true;
                    // In the last place, those who wait for it have already looked.
                    noticed[lamp] |= place < STAGE_OBJECTS - 2;
                }
            }
        }
        if number == stage::DRUMS {
            read_drums(frame, &mut drums);
        }
        for left in (0..steps).rev() {
            let camera = (frame.i16(CAMERA.0), frame.i16(CAMERA.1));
            let camera = if left > 0 && last_step.is_none() { still } else { camera };
            stage.step(
                &rom.program,
                camera,
                frame.u8(QUAKE) != 0,
                frame.u8(CHEERING) != 0,
                Shown {
                    performers: &performers,
                    shifts: &shifts,
                    ship: ship.as_ref(),
                    camera_y: 2 * lift,
                    wreck: false,
                    broken_barrels: None,
                    drums,
                    water: water.as_ref(),
                    drops: &drops,
                    walkers: &walkers,
                    broken,
                    noticed,
                    ..Shown::default()
                },
            )?;
        }
        last_step = Some(step);
        broken_before = broken;
        stages.push(stage.clone());
    }
    Ok(stages)
}

/// The game leaves out a whole sprite that does not fit in the 256 objects of the hardware, and counts
/// some that are not in the list. With the boxes, that can happen to the last ones, which are of the
/// stage. From this length on, it can be so.
const LONG_LIST: usize = 200;

/// Looks for the objects of the stage in the list the game wrote.
fn compare_stage_objects(
    rom: &RomSet,
    stage: &Stage,
    frame: &Frame,
    report: &mut Report,
) -> Result<(), DataError> {
    let list = frame.objects(frame.written_list());
    let seen = |object: &Object| {
        let right = SCREEN_ORIGIN.0 + SCREEN.0;
        let left = usize::from(object.x) + 16 * usize::from(object.columns());
        usize::from(object.x) < right && left > SCREEN_ORIGIN.0
    };
    for depth in [Depth::Front, Depth::Effects, Depth::Back] {
        // The game leaves out the ones that are far from the screen.
        let mut place = 0;
        for sprite in stage.sprites(&rom.program, depth, false)? {
            let ours: Vec<_> = sprite.objects.iter().filter(|object| seen(object)).collect();
            if !ours.is_empty()
                && list.len() >= LONG_LIST
                && !ours.iter().any(|object| list[place..].contains(object))
            {
                *report
                    .skipped
                    .entry("sprites of the stage without room in the list")
                    .or_default() += 1;
                continue;
            }
            for object in ours {
                let Some(next) = list[place..].iter().position(|other| other == object) else {
                    report.mismatches.push(format!(
                        "frame {}: {object:x?} of the stage is not in the object list",
                        frame.number()
                    ));
                    return Ok(());
                };
                place += next + 1;
                report.stage_objects += 1;
            }
        }
    }
    Ok(())
}

/// M. Bison has his cape on, or it flies.
fn has_cape(frame: &Frame) -> bool {
    // In its last step it is not there any more.
    let flies = |at| frame.u8(at) != 0 && frame.u8(at + KIND) == CAPE && frame.u8(at + 2) < 6;
    let wears = frame.u16(ROUND) == 0 && frame.u8(WEARS_CAPE) != 0;
    wears || (0..STAGE_OBJECTS).map(stage_object).any(flies)
}

/// Compares our palettes of the sprites with those of the game. Pen 15 is never drawn.
fn compare_palettes(frame: &Frame, palettes: &[[Rgb; 16]; SPRITE_PALETTES], report: &mut Report) {
    for (index, (ours, theirs)) in palettes.iter().zip(frame.palettes()).enumerate() {
        report.palettes += 1;
        if let Some(pen) = (0..15).find(|&pen| ours[pen] != theirs[pen]) {
            report.mismatches.push(format!(
                "frame {}: pen {pen} of sprite palette {index} is {:?}, expected {:?}",
                frame.number(),
                ours[pen],
                theirs[pen]
            ));
        }
    }
}

/// Draws the list the game wrote on the stage, and compares it with the picture.
fn compare_picture(
    rom: &RomSet,
    (stage, palettes): (&Stage, &[[Rgb; 16]; SPRITE_PALETTES]),
    source: &Frame,
    picture: &Frame,
    report: &mut Report,
) {
    let layer = ObjectLayer::new(&rom.graphics, &source.objects(source.shown_list()));
    let mut different = 0;
    for y in 0..SCREEN.1 {
        for x in 0..SCREEN.0 {
            let drawn = layer.get(x + SCREEN_ORIGIN.0, y + SCREEN_ORIGIN.1);
            let covered = stage.pixel_in_front(&rom.graphics, x as i32, y);
            let color = match (covered, drawn) {
                (Some(color), _) => color,
                (_, Some((palette, pen))) => palettes[palette as usize][pen as usize],
                _ => stage.pixel(&rom.graphics, x as i32, y).unwrap_or_default(),
            };
            let drawn = drawn.filter(|_| covered.is_none());
            report.stage_pixels += usize::from(drawn.is_none());
            report.sprite_pixels += usize::from(drawn.is_some());
            different += usize::from(color != picture.pixel(x, y));
        }
    }
    report.pictures += 1;
    if different != 0 {
        let number = picture.number();
        report.mismatches.push(format!("frame {number}: {different} pixels differ"));
    }
}

/// A player or a shadow that the game leaves out.
const WITHOUT_ROOM: &str = "players and shadows without room in the list";

/// Looks for the composed sprite, and the boxes if the game draws them, in the list the
/// game wrote. Returns how many objects are in front of the sprite.
fn compare_composition(
    rom: &RomSet,
    (name, frame): (&str, &Frame),
    player: &Player,
    list: &[Object],
    report: &mut Report,
) -> Result<Option<usize>, DataError> {
    let sprite = Sprite::read(&rom.program, player.pose.sprite)?;
    let mut expected = Vec::new();
    let mut boxes = 0;
    if list.iter().any(|object| object.code == ORIGIN_MARK) {
        (expected, boxes) = expected_boxes(rom, player)?;
    }
    let marks = expected.len();
    expected.extend(sprite.compose(&player.pose, &player.placement));
    let found = list.windows(expected.len().max(1)).position(|window| window == expected);
    if found.is_some() {
        report.compositions += 1;
        report.boxes += boxes;
    } else if list.len() >= LONG_LIST {
        *report.skipped.entry(WITHOUT_ROOM).or_default() += 1;
    } else {
        report.mismatches.push(format!(
            "frame {}: {name}, pose {:06x} is not in the object list",
            frame.number(),
            player.pose.address
        ));
    }
    Ok(found.map(|position| position + marks))
}

/// Looks for the shadow of a player in the list the game wrote.
fn compare_shadow(
    rom: &RomSet,
    (name, frame): (&str, &Frame),
    player: u32,
    pose: &Pose,
    list: &[Object],
    report: &mut Report,
) -> Result<(), DataError> {
    // Those who climb on something have no shadow there. The steps check it.
    if [stage::CAR, stage::DRUMS].contains(&frame.u16(STAGE).into()) {
        return Ok(());
    }
    let Some(shadow) = pose.shadow(&rom.program)? else { return Ok(()) };
    let camera = (frame.i16(CAMERA.0), frame.i16(CAMERA.1));
    let placement = Placement {
        flip: frame.u8(player + 0x12) & 3,
        ..Placement::screen((frame.i16(player + 6), Fighter::GROUND), camera)
    };
    let objects = Sprite::read(&rom.program, shadow.sprite)?.compose(&shadow, &placement);
    if list.windows(objects.len().max(1)).any(|window| window == objects) {
        report.shadows += 1;
    } else if list.len() >= LONG_LIST {
        *report.skipped.entry(WITHOUT_ROOM).or_default() += 1;
    } else {
        report.mismatches.push(format!(
            "frame {}: the shadow of {name}, pose {:06x}, is not in the object list",
            frame.number(),
            pose.address
        ));
    }
    Ok(())
}

/// The objects with which the game marks the boxes of a player, and the number of boxes.
fn expected_boxes(rom: &RomSet, player: &Player) -> Result<(Vec<Object>, usize), DataError> {
    let mut objects = Vec::new();
    for (kind, index) in BoxKind::ALL.into_iter().zip(player.pose.boxes) {
        let Some(found) = player.boxes.get(&rom.program, kind, index)? else { continue };
        let edges = found.place(&player.placement);
        let (left, top) = (edges.left as u16, edges.top as u16);
        let (right, bottom) =
            (edges.right.wrapping_sub(16) as u16, edges.bottom.wrapping_sub(16) as u16);
        let positions = [(left, bottom), (left, top), (right, top), (right, bottom)];
        objects.extend(CORNERS.into_iter().zip(positions).map(|(code, (x, y))| Object {
            x,
            y,
            code,
            attributes: BOX_PALETTES[kind as usize],
        }));
    }
    let boxes = objects.len() / 4;
    let (x, y) = (player.placement.x.wrapping_sub(8), player.placement.y.wrapping_sub(8));
    objects.push(Object { x, y, code: ORIGIN_MARK, attributes: 0 });
    Ok((objects, boxes))
}

/// Compares the image that the viewer shows, made only from ROM data, with the picture.
fn compare_image(
    rom: &RomSet,
    (stage, palettes): (&Stage, &[[Rgb; 16]; SPRITE_PALETTES]),
    player: &Player,
    in_front: &ObjectLayer,
    picture: &Frame,
    report: &mut Report,
) -> Result<(), DataError> {
    let Placement { x, y, flip, shift, palette, .. } = player.placement;
    if flip & 2 != 0 || palette.is_some() {
        *report.skipped.entry("image changed by the game").or_default() += 1;
        return Ok(());
    }
    let image = PoseImage::render(&rom.program, &rom.graphics, &player.pose)?;
    let shift = i32::from(if flip & 1 == 0 { shift } else { -shift });
    let mut different = 0;
    for (dx, dy, (palette, pen)) in image.visible(flip & 1 != 0) {
        let (x, y) = (i32::from(x) + shift + dx, i32::from(y) + dy);
        let (screen_x, screen_y) = (x - SCREEN_ORIGIN.0 as i32, y - SCREEN_ORIGIN.1 as i32);
        if !(0..SCREEN.0 as i32).contains(&screen_x) || !(0..SCREEN.1 as i32).contains(&screen_y) {
            continue;
        }
        if in_front.get(x as usize, y as usize).is_some()
            || stage.pixel_in_front(&rom.graphics, screen_x, screen_y as usize).is_some()
        {
            report.hidden_pixels += 1;
        } else if picture.pixel(screen_x as usize, screen_y as usize)
            == palettes[usize::from(palette)][usize::from(pen)]
        {
            report.image_pixels += 1;
        } else {
            different += 1;
        }
    }
    report.images += 1;
    if different != 0 {
        report.mismatches.push(format!(
            "frame {}: image of pose {:06x} has {different} different pixels",
            picture.number(),
            player.pose.address
        ));
    }
    Ok(())
}
