//! Writes the viewer: one HTML file that holds every animation and works offline.
//!
//! The file contains graphics from the user's ROM, so it must not be shared or committed.

use crate::image::PoseImage;
use fightnow_core::{
    DataError,
    animation::{Animation, RYU},
    boxes::{self, BoxKind, BoxTable},
    palette::{common_sprite_palette, decode_color},
    rom::RomSet,
};
use std::fmt::Write;

const TEMPLATE: &str = include_str!("viewer.html");
const PLACEHOLDER: &str = "/*DATA*/null";
const NAME: &str = "<!--NAME-->";

/// Pixels are written with one character each: the first one is transparent.
const ALPHABET: &[u8] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/!#$%&()*,-.:;=?@[]^_`{|}~";

/// What each entry of Ryu's action table is. The names are ours, given by looking at
/// the animations: the ROM has none.
const ACTIONS: [&str; 43] = [
    "Walk",
    "Stand",
    "Crouch",
    "Stand up",
    "Jump",
    "Jump (neutral only)",
    "Turn around",
    "Turn around crouching",
    "Fall",
    "Block, start",
    "Block, end",
    "Crouching block, start",
    "Crouching block, end",
    "Hit, high",
    "Hit, low",
    "Blocking",
    "Blocking crouched",
    "Hit crouching",
    "Knocked down backwards",
    "Knocked down",
    "Get up",
    "Dizzy",
    "Recover in the air",
    "Electrocuted",
    "Knocked down, landing",
    "Knocked down, from standing",
    "Knocked down, falling",
    "Knocked down, upside down",
    "Win, fist raised",
    "Win, arms crossed",
    "Win, still",
    "Thrown",
    "Punches",
    "Kicks",
    "Crouching punches",
    "Crouching kicks",
    "Jumping punches",
    "Jumping kicks",
    "Hadouken",
    "Shoryuken",
    "Hurricane kick",
    "Win",
    "Throws",
];

/// Values without repetitions, addressed by position.
pub(crate) struct Index<T>(pub Vec<T>);

impl<T: PartialEq> Index<T> {
    pub fn position(&mut self, value: T) -> usize {
        self.0.iter().position(|v| *v == value).unwrap_or_else(|| {
            self.0.push(value);
            self.0.len() - 1
        })
    }
}

/// A list of the page's data.
pub(crate) fn list<T>(
    items: impl IntoIterator<Item = T>,
    write: impl FnMut(T) -> String,
) -> String {
    format!("[{}]", items.into_iter().map(write).collect::<Vec<_>>().join(","))
}

/// Builds the viewer for Ryu.
pub fn ryu(rom: &RomSet) -> Result<String, DataError> {
    let boxes = BoxTable::for_character(&rom.program, boxes::RYU)?;
    let (mut animations, mut poses, mut sprites) =
        (Index(Vec::new()), Index(Vec::new()), Index(Vec::new()));
    let mut actions = Vec::new();
    for (name, variants) in ACTIONS.iter().zip(RYU.read(&rom.program)?) {
        let variants: Vec<_> = variants.into_iter().map(|v| animations.position(v)).collect();
        actions.push(format!("{{\"name\":\"{name}\",\"variants\":{variants:?}}}"));
    }

    let animations = animations
        .0
        .into_iter()
        .map(|start| {
            let animation = Animation::read(&rom.program, start)?;
            let indices: Vec<_> = animation.poses.iter().map(|&p| poses.position(p)).collect();
            Ok(format!("{{\"poses\":{indices:?},\"loop\":{}}}", animation.loop_start))
        })
        .collect::<Result<Vec<_>, DataError>>()?;

    let (mut images, mut colors) = (Vec::new(), Index(Vec::new()));
    let mut pose_data = Vec::new();
    for pose in &poses.0 {
        // The extra flips of a pose change its picture.
        let image = sprites.position((pose.sprite, pose.flip, pose.flip_offset));
        if image == images.len() {
            let picture = PoseImage::render(&rom.program, &rom.graphics, pose)?;
            images.push(image_data(&picture, &mut colors));
        }
        let mut found = Vec::new();
        for (kind, index) in BoxKind::ALL.into_iter().zip(pose.boxes) {
            if let Some(b) = boxes.get(&rom.program, kind, index)? {
                found.push(vec![kind as i16, b.x, b.y, b.half_width, b.half_height]);
            }
        }
        pose_data.push(format!(
            "{{\"address\":\"{:06x}\",\"duration\":{},\"flags\":\"{:04x}\",\"sprite\":\"{:06x}\",\
             \"image\":{image},\"boxes\":{found:?}}}",
            pose.address, pose.duration, pose.flags, pose.sprite
        ));
    }

    let colors = colors
        .0
        .into_iter()
        .map(|(palette, pen): (u8, u8)| {
            let raw = common_sprite_palette(&rom.program, palette)?[usize::from(pen)];
            Ok(format!("{:?}", decode_color(raw)))
        })
        .collect::<Result<Vec<_>, DataError>>()?;

    let data = format!(
        "{{\"actions\":{},\n\"animations\":{},\n\"poses\":{},\n\"colors\":{},\n\"images\":{}}}",
        list(actions, |a| a),
        list(animations, |a| a),
        list(pose_data, |p| p),
        list(colors, |c| c),
        list(images, |i| i),
    );
    Ok(fill("Ryu", &data))
}

/// The page of a character with its data.
pub(crate) fn fill(name: &str, data: &str) -> String {
    TEMPLATE.replacen(NAME, name, 1).replacen(PLACEHOLDER, data, 1)
}

pub(crate) fn image_data(image: &PoseImage, colors: &mut Index<(u8, u8)>) -> String {
    let mut out = format!(
        "{{\"left\":{},\"top\":{},\"width\":{},\"pixels\":\"",
        image.left, image.top, image.width
    );
    out.extend(image.pixels.iter().map(|pixel| {
        let digit = pixel.map_or(0, |color| 1 + colors.position(color));
        // A character has five palettes at most, of 15 visible colors each.
        char::from(ALPHABET[digit])
    }));
    let _ = write!(out, "\"}}");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_template_has_one_place_for_the_data() {
        assert_eq!(TEMPLATE.matches(PLACEHOLDER).count(), 1);
        assert!(fill("Ken", "{}").contains("<title>Ken: animation viewer</title>"));
        assert!(ALPHABET.len() > 5 * 15);
        let alphabet = std::str::from_utf8(ALPHABET).unwrap();
        assert!(TEMPLATE.contains(&format!("\"{alphabet}\"")));
    }

    #[test]
    fn pixels_become_one_character_each() {
        let image = PoseImage {
            left: -2,
            top: -1,
            width: 2,
            pixels: vec![None, Some((1, 3)), Some((1, 4)), Some((1, 3))],
        };
        let mut colors = Index(Vec::new());
        assert_eq!(
            image_data(&image, &mut colors),
            r#"{"left":-2,"top":-1,"width":2,"pixels":"ABCB"}"#
        );
        assert_eq!(colors.0, [(1, 3), (1, 4)]);
    }
}
