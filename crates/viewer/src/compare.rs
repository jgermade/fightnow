//! Compares what the core draws with a MAME trace, frame by frame.
//!
//! The game writes an object list while the other one is on screen. The state seen at the end
//! of frame `n` is in the list written last, which the hardware is told to show in `n + 1`.
//! The picture of a frame is the list that was shown two frames before, so that state is on
//! the picture of `n + 3`.

use crate::{
    image::PoseImage,
    trace::{Frame, SCREEN, SCREEN_ORIGIN},
};
use fightnow_core::{
    DataError,
    animation::Pose,
    boxes::{BoxKind, BoxTable},
    palette::{Rgb, SPRITE_PALETTES, common_sprite_palette, decode_color},
    rom::RomSet,
    sprite::{Placement, Sprite},
    video::{Object, ObjectLayer},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

const PLAYERS: [(&str, u32); 2] = [("player 1", 0xFF_83C6), ("player 2", 0xFF_86C6)];
const CAMERA: (u32, u32) = (0xFF_8BD8, 0xFF_8BDC);
const PICTURE_DELAY: usize = 3;
const LIST_DELAY: usize = 2;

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
    /// Pixels of those pictures covered by sprites.
    pub sprite_pixels: usize,
    /// Poses whose composition was compared with the list the game wrote.
    pub compositions: usize,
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
        writeln!(f, "pictures: {} ({} sprite pixels)", self.pictures, self.sprite_pixels)?;
        writeln!(f, "compositions equal to the game's object list: {}", self.compositions)?;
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
    let mut palettes = [[[0; 3]; 16]; SPRITE_PALETTES];
    for (index, palette) in palettes.iter_mut().enumerate().take(SPRITE_PALETTES / 2) {
        *palette = common_sprite_palette(&rom.program, index as u8)?.map(decode_color);
    }
    for (i, frame) in frames.iter().enumerate() {
        if let Some(source) = i.checked_sub(LIST_DELAY).map(|i| &frames[i]) {
            compare_picture(rom, source, frame, &mut report);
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
                compare_image(rom, &palettes, &player, &layer, picture, &mut report)?;
            }
        }
    }
    Ok(report)
}

/// Draws the list the game wrote and compares it with the picture.
fn compare_picture(rom: &RomSet, source: &Frame, picture: &Frame, report: &mut Report) {
    let layer = ObjectLayer::new(&rom.graphics, &source.objects(source.shown_list()));
    let palettes = source.palettes();
    let mut different = 0;
    for y in 0..SCREEN.1 {
        for x in 0..SCREEN.0 {
            // Traces are made without the scroll layers, so everything else is black.
            let drawn = layer.get(x + SCREEN_ORIGIN.0, y + SCREEN_ORIGIN.1);
            let color =
                drawn.map_or([0; 3], |(palette, pen)| palettes[palette as usize][pen as usize]);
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
    } else {
        report.mismatches.push(format!(
            "frame {}: {name}, pose {:06x} is not in the object list",
            frame.number(),
            player.pose.address
        ));
    }
    Ok(found.map(|position| position + marks))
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
    palettes: &[[Rgb; 16]; SPRITE_PALETTES],
    player: &Player,
    in_front: &ObjectLayer,
    picture: &Frame,
    report: &mut Report,
) -> Result<(), DataError> {
    let Placement { x, y, flip, shift, palette } = player.placement;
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
        if in_front.get(x as usize, y as usize).is_some() {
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
