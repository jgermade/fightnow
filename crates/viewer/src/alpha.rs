//! *Street Fighter Alpha 3*: its characters in the viewer, and their comparison with MAME.

pub mod asks;
pub mod hud;
pub mod picture;
pub mod play;
pub mod scene;
pub mod screens;
pub mod signs;
pub mod stage;
pub mod steps;

use crate::{
    html::{self, Index, list},
    image::PoseImage,
};
use fightnow_core::{
    DataError,
    alpha::{
        AlphaSet,
        character::{Area, CHARACTERS, Character, Frame, List, Style},
        sprite::Sprite,
    },
    palette::decode_color,
    video::{FLIP_X, Object},
};
use std::collections::BTreeSet;

/// Who has each number. The ROM does not have their names as text: these come from looking at them. Number 20 is
/// Ryu with the graphics of somebody else, so it must be something that was left there.
pub const NAMES: [&str; CHARACTERS as usize] = [
    "Ryu", "Ken", "Akuma", "Charlie", "Chun-Li", "Adon", "Sodom", "Guy", "Birdie", "Rose",
    "M. Bison", "Sagat", "Dan", "Sakura", "Rolento", "Dhalsim", "Zangief", "Gen", "Ryu (18)",
    "Gen (19)", "Ryu (20)", "Balrog", "Cammy", "Evil Ryu", "E. Honda", "Blanka", "R. Mika", "Cody",
    "Vega", "Karin", "Juli", "Juni",
];

/// The page of the viewer for a character, given by name or number, with the usual style.
pub fn page(set: &AlphaSet, who: &str) -> Result<String, String> {
    let is_wanted =
        |(i, name): (usize, &&str)| name.eq_ignore_ascii_case(who) || i.to_string() == who;
    let index = NAMES.iter().enumerate().position(is_wanted);
    let index = index.ok_or_else(|| format!("{who} is none of these: {}", NAMES.join(", ")))?;
    let character = Character { index: index as u8, style: Style::A, is_bare: false };
    write_page(set, NAMES[index], character).map_err(|e| e.to_string())
}

fn write_page(set: &AlphaSet, name: &str, character: Character) -> Result<String, DataError> {
    let program = &set.program;
    let (mut addresses, mut sprites) = (Index(Vec::new()), Index(Vec::new()));
    let (mut actions, mut animations) = (Vec::new(), Vec::new());
    for kind in List::ALL {
        for (i, start) in character.animations(program, kind)?.into_iter().enumerate() {
            let Some(start) = start else { continue };
            let (mut poses, mut next, mut back) = (Vec::new(), Some(start), None);
            while let Some(address) = next {
                let position = addresses.position(address);
                back = poses.iter().position(|one| *one == position);
                if back.is_some() {
                    break;
                }
                poses.push(position);
                next = Frame::read(program, address)?.next(program)?;
            }
            let back = back.unwrap_or(poses.len() - 1);
            actions
                .push(format!("{{\"name\":\"{kind:?} {i}\",\"variants\":[{}]}}", animations.len()));
            animations.push(format!("{{\"poses\":{poses:?},\"loop\":{back}}}"));
        }
    }

    let (mut images, mut colors) = (Vec::new(), Index(Vec::new()));
    let mut poses = Vec::new();
    for address in addresses.0 {
        let frame = Frame::read(program, address)?;
        let image = sprites.position(frame.sprite);
        if image == images.len() {
            let sprite = Sprite::read(program, frame.sprite)?;
            let part = character.part(program)?;
            let picture = PoseImage::draw(&set.graphics, |x, y| {
                sprite.compose((x as i16, y as i16), 0, part)
            });
            images.push(html::image_data(&picture, &mut colors));
        }
        let boxes = character.boxes(program, &frame)?;
        let [head, body, legs] = boxes.weak;
        // As the page numbers them: there is no weak spot.
        let found = [(0, head), (1, body), (2, legs), (4, boxes.attack), (5, boxes.push)];
        let write = |(kind, area): (i32, Option<Area>)| {
            area.map(|b| [kind, b.x.into(), b.y.into(), b.width.into(), b.height.into()])
        };
        let found: Vec<_> = found.into_iter().filter_map(write).collect();
        poses.push(format!(
            "{{\"address\":\"{address:06x}\",\"duration\":{},\"flags\":\"{:02x}\",\"sprite\":\"{:06x}\",\
             \"image\":{image},\"boxes\":{found:?}}}",
            // The page needs that time passes.
            frame.steps.max(1),
            frame.flags,
            frame.sprite
        ));
    }
    let palettes = character.colors(program, false)?;
    let color = |(palette, pen): (u8, u8)| {
        format!("{:?}", palettes[usize::from(palette) % palettes.len()][usize::from(pen)])
    };
    Ok(html::fill(
        name,
        &format!(
            "{{\"actions\":{},\n\"animations\":{},\n\"poses\":{},\n\"colors\":{},\n\"images\":{}}}",
            list(actions, |a| a),
            list(animations, |a| a),
            list(poses, |p| p),
            list(colors.0, color),
            list(images, |i| i),
        ),
    ))
}

/// What `tools/mame/alpha.lua` writes each time.
const FRAME: usize = 4;
const PLAYER: usize = 0x400;
const COLORS: usize = 0xA0;
const OBJECTS: usize = 0x2000;
const MOMENT: usize = FRAME + 2 * PLAYER + 2 * COLORS + 2 * OBJECTS;

/// One of the players in a dump.
struct Seen<'a> {
    character: Character,
    is_flipped: bool,
    x: u16,
    y: u16,
    frame: u32,
    has_kick_colors: bool,
    colors: &'a [u8],
}

fn word(data: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([data[at], data[at + 1]])
}

impl<'a> Seen<'a> {
    fn read(moment: &'a [u8], player: usize) -> Option<Self> {
        let memory = &moment[FRAME + PLAYER * player..][..PLAYER];
        // It is there, and it is seen.
        if memory[0] == 0 || memory[1] == 0 {
            return None;
        }
        let style = match memory[0x132] {
            0 => Style::A,
            1 => Style::V,
            _ => Style::X,
        };
        Some(Self {
            character: Character { index: memory[0x102], style, is_bare: false },
            is_flipped: memory[0xB] & 1 != 0,
            // It shakes with the blows (`0x21BF0`).
            x: word(memory, 0x10).wrapping_add(word(memory, 0xD4)),
            y: word(memory, 0x14),
            frame: u32::from(word(memory, 0x1C)) << 16 | u32::from(word(memory, 0x1E)),
            has_kick_colors: memory[0x128] != 0,
            colors: &moment[FRAME + 2 * PLAYER + COLORS * player..][..COLORS],
        })
    }

    /// Where the game has drawn it, from the place that it has in the stage. A sprite can be drawn more than once, as in
    /// the shadows of a style. If it is one that is not seen, `None`.
    fn find(&self, set: &AlphaSet, lists: &[u8]) -> Result<Option<Vec<(u16, u16)>>, DataError> {
        const SCREEN: u16 = 0x1FF;
        let frame = Frame::read(&set.program, self.frame)?;
        let sprite = Sprite::read(&set.program, frame.sprite)?;
        let flip = if self.is_flipped { FLIP_X } else { 0 };
        let own = sprite.compose((0, 0), flip, self.character.part(&set.program)?);
        let Some(first) = own.first() else { return Ok(None) };
        let drawn: Vec<_> = lists
            .chunks_exact(8)
            .map(|o| [0, 2, 4, 6].map(|at| word(o, at)))
            .map(|[x, y, code, attributes]| Object { x, y, code, attributes })
            .collect();
        let distance = |a: &Object, b: &Object| {
            (a.x.wrapping_sub(b.x) & SCREEN, a.y.wrapping_sub(b.y) & SCREEN)
        };
        let is_it = |group: &&[Object]| {
            let place = distance(&group[0], first);
            group.iter().zip(&own).all(|(a, b)| {
                // The palette also says whose it is, and the bits above the part of the graphics are not the same.
                distance(a, b) == place
                    && a.code == b.code
                    && a.y & 0x6000 == b.y & 0x6000
                    && a.attributes & 0xFF60 == b.attributes & 0xFF60
            })
        };
        let places = drawn.windows(own.len()).filter(is_it).map(|group| {
            let (x, y) = distance(&group[0], first);
            (x.wrapping_sub(self.x) & SCREEN, y.wrapping_add(self.y) & SCREEN)
        });
        Ok(Some(places.collect()))
    }

    /// Whether it has our colors, in the palettes that its sprite uses. In the third style, the last ones are for the shadows.
    fn has_colors(&self, set: &AlphaSet) -> Result<bool, DataError> {
        let own = self.character.colors(&set.program, self.has_kick_colors)?;
        let frame = Frame::read(&set.program, self.frame)?;
        let blocks = Sprite::read(&set.program, frame.sprite)?.blocks;
        Ok(blocks.iter().map(|block| usize::from(block.attributes & 0x1F)).all(|palette| {
            let Some(own) = own.get(palette) else { return false };
            let seen = self.colors[32 * palette..][..32].chunks_exact(2);
            own.iter().copied().eq(seen.map(|color| decode_color(word(color, 0))))
        }))
    }
}

/// Checks a dump: that every player is drawn as we read them, both from the same view of the stage. Their
/// colors only have to be the same sometimes, because the game changes them for a moment with some moves.
pub fn compare(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    if dump.is_empty() || !dump.len().is_multiple_of(MOMENT) {
        return Err("not a dump made with tools/mame/alpha.lua".into());
    }
    let (mut sprites, mut colors) = (0, 0);
    let (mut who, mut colored) = (BTreeSet::new(), BTreeSet::new());
    for moment in dump.chunks_exact(MOMENT) {
        let number = u32::from(word(moment, 0)) << 16 | u32::from(word(moment, 2));
        let lists = &moment[MOMENT - 2 * OBJECTS..];
        let mut views = Vec::new();
        for player in 0..2 {
            let Some(seen) = Seen::read(moment, player) else { continue };
            let Character { index, style, .. } = seen.character;
            let context = |what: &str| {
                let name = NAMES.get(usize::from(index)).unwrap_or(&"?");
                format!("frame {number}, player {}, {name} ({style:?}): {what}", player + 1)
            };
            let view = seen.find(set, lists).map_err(|e| context(&e.to_string()))?;
            if let Some(view) = view {
                if view.is_empty() {
                    return Err(context("the sprite is not among the objects"));
                }
                views.push(view);
            }
            sprites += 1;
            who.insert((index, format!("{style:?}")));
            if seen.has_colors(set).map_err(|e| context(&e.to_string()))? {
                colors += 1;
                colored.insert((index, format!("{style:?}")));
            }
        }
        if let [first, second] = &views[..]
            && !first.iter().any(|one| second.contains(one))
        {
            return Err(format!("frame {number}: seen from {first:?} and {second:?}"));
        }
    }
    if colored != who {
        return Err(format!("never with our colors: {:?}", who.difference(&colored)));
    }
    let who: Vec<_> =
        who.iter().map(|(i, s)| format!("{} ({s})", NAMES[usize::from(*i)])).collect();
    Ok(format!("OK: {sprites} sprites, {colors} with these colors, of {}", who.join(" and ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_is_read_from_its_place_in_the_dump() {
        let mut moment = vec![0; MOMENT];
        assert!(Seen::read(&moment, 1).is_none());
        let second = FRAME + PLAYER;
        moment[second..][..2].fill(1);
        moment[second + 0xB] = 1;
        moment[second + 0x11] = 9;
        moment[second + 0x102] = 4;
        moment[second + 0x132] = 0xFF;
        moment[second + 0x1D] = 0x14;
        let seen = Seen::read(&moment, 1).unwrap();
        assert_eq!(seen.character, Character { index: 4, style: Style::X, is_bare: false });
        assert_eq!((seen.is_flipped, seen.x, seen.frame), (true, 9, 0x14_0000));
        assert!(Seen::read(&moment, 0).is_none());
    }
}
