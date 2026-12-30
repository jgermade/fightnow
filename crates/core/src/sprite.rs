//! Composition: from the sprite a pose points to, to entries of the hardware object list.
//!
//! Follows what the drawing code at `0x7F1A2`-`0x7F812` does.

use crate::{
    DataError,
    animation::Pose,
    fight::{BISON, Character, FEI_LONG, GUILE, KEN},
    rom::{Program, Table},
    video::{FLIP_X, FLIP_Y, Object},
};
use alloc::vec::Vec;

/// Pointers to the two sets of layouts, used by the code at `0x7F60A`.
const LAYOUT_SETS: Table = Table(0x7_F622);
const LAYOUT_SET_COUNT: u32 = 2;
/// In *Super Street Fighter II* there are four sets.
const SUPER_LAYOUT_SET_COUNT: u32 = 4;
/// There, codes that are not tiles: the next one is a block, with its size and the positions that it takes; and
/// the next one goes somewhere else.
const BLOCK: u16 = 0xF000;
const MOVED: u16 = 0xF200;
/// The low byte says how many positions are skipped.
const SKIP: u16 = 0xFF00;
/// How many of the counted tiles each size of a block takes, besides itself.
const BLOCK_TILES: Table = Table::only_super(0x9_787C);
/// How much each direction counts for the other one when a sprite turns, in 256ths, by angle (`0x7F416`).
const TURNS: Table = Table(0x7_F416);

/// Address of the first position of a layout, unless its set does not exist.
fn layout_address(program: &Program, layout: u16) -> Result<Option<u32>, DataError> {
    let set = u32::from(layout & 0x7F80) >> 7;
    if set >= if program.is_super() { SUPER_LAYOUT_SET_COUNT } else { LAYOUT_SET_COUNT } {
        return Ok(None);
    }
    let pointer = program.at(LAYOUT_SETS) + 4 * set;
    let set = program.u32(pointer).ok_or(DataError { address: pointer })?;
    let address = set + 2 * u32::from(layout & 0x7F);
    let offset = program.u16(address).ok_or(DataError { address })? as i16;
    Ok(Some(set.wrapping_add_signed(offset.into())))
}

/// Where to draw a pose. See [`Placement::screen`] for the usual case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Placement {
    /// Position of the character's origin (between the feet) in object coordinates.
    pub x: u16,
    /// See `x`. It grows downwards.
    pub y: u16,
    /// Bit 0 flips horizontally and bit 1 vertically. Graphics are drawn facing left.
    pub flip: u8,
    /// Moves the sprite backwards.
    pub shift: i16,
    /// Replaces the palette of the sprite.
    pub palette: Option<u16>,
    /// Keeps the parts to the sides of the 512 pixels of the hardware, for a wider view.
    pub wide: bool,
}

impl Placement {
    /// Converts a position in the stage to object coordinates like the game does.
    ///
    /// In the stage, y grows upwards.
    pub fn screen(position: (i16, i16), camera: (i16, i16)) -> Self {
        let x = position.0.wrapping_sub(camera.0).wrapping_add(0x40) as u16;
        let y = position.1.wrapping_sub(camera.1) as u16;
        // Only the low byte is negated.
        let y = (y & 0xFF00 | !y & 0x00FF).wrapping_add(1);
        Self { x, y, ..Self::default() }
    }

    /// The height in *Super Street Fighter II*, which turns it around by all of its bits.
    pub(crate) fn super_y(&self) -> u16 {
        let turned = self.y.wrapping_sub(1);
        let height = turned & 0xFF00 | !turned & 0x00FF;
        0x100_u16.wrapping_sub(height)
    }
}

/// A sprite as stored in the ROM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprite {
    /// Offset from the character's origin, towards the front.
    pub offset: (i16, i16),
    /// Common attributes, as in [`Object::attributes`].
    pub attributes: u16,
    /// Objects it is made of, in drawing order.
    pub parts: Vec<Part>,
    /// How many the original counts. It does it before it knows that a block is only one.
    pub count: u16,
    /// Its positions are those of *Super Street Fighter II*, which has more room around the screen.
    pub is_super: bool,
}

/// The objects of a sprite, and the room that the original looks for before it draws it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Drawn {
    /// In drawing order.
    pub objects: Vec<Object>,
    /// If the list has no room for as many, the whole sprite is left out.
    pub needs: usize,
    /// How much of that is left for the next ones, because some objects are out of the hardware.
    pub leaves: usize,
}

/// One object of a [`Sprite`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    /// Offset of the unflipped top left corner.
    pub offset: (i16, i16),
    /// Tile code.
    pub code: u16,
    /// Flips and palette, combined with those of the sprite by exclusive or.
    pub attributes: u16,
    /// The size of the block, as in [`Object::attributes`], if only this part of the sprite is one.
    pub block: u16,
}

const PALETTE: u16 = 0x1F;
/// The palettes of the dust, of the blue flames and of what is dark, which are not of the players.
const SHARED: [u16; 3] = [0x0F, 0x11, 0x09];

impl Sprite {
    /// Reads the sprite at an address.
    ///
    /// Format, in words: count, attributes, layout, x offset, y offset and the tile codes.
    /// If bit 15 of the count is set, each code is followed by its own attributes. If the
    /// attributes give a block size, there is a single code for the whole block. The layout
    /// lists the position of every tile; a code of zero skips a position.
    pub fn read(program: &Program, address: u32) -> Result<Self, DataError> {
        let word = |address| program.u16(address).ok_or(DataError { address });
        let signed = |address| word(address).map(|value| value as i16);
        let count = word(address)?;
        let own_attributes = count & 0x8000 != 0;
        let mut attributes = word(address + 2)?;
        let counted = count & 0x7FFF;
        let count = if own_attributes {
            attributes &= 0x00E0;
            count & 0x7FFF
        } else if count != 0 && attributes & 0xFF00 != 0 {
            1
        } else {
            count
        };

        let layout = word(address + 4)?;
        let mut position =
            layout_address(program, layout)?.ok_or(DataError { address: address + 4 })?;
        let mut code_address = address + 10;
        if program.is_super() {
            let start = (position, code_address);
            let parts = Self::read_super_parts(program, start, count, own_attributes)?;
            let offset = (signed(address + 6)?, signed(address + 8)?);
            return Ok(Self { offset, attributes, parts, count: counted, is_super: true });
        }
        let mut parts = Vec::with_capacity(count.into());
        while parts.len() < usize::from(count) {
            let code = word(code_address)?;
            if code != 0 {
                parts.push(Part {
                    offset: (signed(position)?, signed(position + 2)?),
                    code,
                    attributes: if own_attributes { word(code_address + 2)? } else { 0 },
                    block: 0,
                });
            }
            position += 4;
            code_address += if own_attributes { 4 } else { 2 };
        }
        let offset = (signed(address + 6)?, signed(address + 8)?);
        Ok(Self { offset, attributes, parts, count: counted, is_super: false })
    }

    /// Reads the tiles of *Super Street Fighter II* (`0x96C68` there), which can be blocks, move and skip positions.
    fn read_super_parts(
        program: &Program,
        (mut position, mut code_address): (u32, u32),
        count: u16,
        own_attributes: bool,
    ) -> Result<Vec<Part>, DataError> {
        let word = |address| program.u16(address).ok_or(DataError { address });
        let signed = |address| word(address).map(|value| value as i16);
        let mut parts = Vec::with_capacity(count.into());
        let mut left = i32::from(count);
        let mut moved = (0i16, 0i16);
        while left > 0 {
            let code = word(code_address)?;
            if code == 0 {
                position += 4;
                code_address += if own_attributes { 4 } else { 2 };
                continue;
            } else if code == MOVED {
                moved = (signed(code_address + 2)?, signed(code_address + 4)?);
                code_address += 6;
                continue;
            } else if code & SKIP == SKIP {
                position += 4 * u32::from(code & !SKIP);
                code_address += 2;
                continue;
            }
            let block = if code == BLOCK { word(code_address + 2)? } else { 0 };
            if code == BLOCK {
                let taken = program.at(BLOCK_TILES) + u32::from(block >> 8);
                left -= i32::from(program.u8(taken).ok_or(DataError { address: taken })?);
                code_address += 4;
            }
            let own = if own_attributes { word(code_address + 2)? } else { 0 };
            parts.push(Part {
                offset: (
                    signed(position)?.wrapping_add(moved.0),
                    signed(position + 2)?.wrapping_add(moved.1),
                ),
                code: word(code_address)?,
                attributes: own,
                block,
            });
            position += 4;
            code_address += if own_attributes { 4 } else { 2 };
            if code == BLOCK {
                position += 4 * u32::from(word(code_address)?);
                code_address += 2;
            }
            moved = (0, 0);
            left -= 1;
        }
        Ok(parts)
    }

    /// A sprite that the game makes, with the codes of all the positions of a layout.
    pub fn from_codes(
        program: &Program,
        attributes: u16,
        layout: u16,
        codes: &[u16],
    ) -> Result<Self, DataError> {
        let start = layout_address(program, layout)?
            .ok_or(DataError { address: program.at(LAYOUT_SETS) })?;
        let mut parts = Vec::new();
        for (address, code) in (start..).step_by(4).zip(codes).filter(|(_, code)| **code != 0) {
            let position = program.u32(address).ok_or(DataError { address })?;
            let offset = ((position >> 16) as i16, position as i16);
            parts.push(Part { offset, code: *code, attributes: 0, block: 0 });
        }
        let count = parts.len() as u16;
        Ok(Self { offset: (0, 0), attributes, parts, count, is_super: program.is_super() })
    }

    /// The same in *Super Street Fighter II*, where everybody has their palettes from the first one of the
    /// player (`0x96C68` and `0x97796` there).
    pub fn recolor_super(&mut self, first: u16, character: Character) {
        let own = self.attributes & PALETTE;
        if own != 0 || self.parts.iter().all(|part| part.attributes & PALETTE == 0) {
            if !SHARED.contains(&own) {
                self.attributes = self.attributes & !PALETTE | first;
            }
            return;
        }
        for part in &mut self.parts {
            let own = part.attributes & PALETTE;
            let new = match own {
                _ if character == BISON => (own + first).wrapping_sub(0x10),
                0x0E if character == GUILE => first + 2,
                0x0E | 0x0F if character == KEN => own,
                0x0F | 0x1F if character == FEI_LONG => own,
                _ => first,
            };
            part.attributes = part.attributes & 0xE0 | new;
        }
    }

    /// Changes the palette of a player that has [others](crate::fight::Fight::other_palettes)
    /// (`0x96D0C` and `0x97084` in *Champion Edition*). M. Bison has several.
    pub fn recolor(&mut self, palette: u16, is_bison: bool) {
        let own = self.attributes & PALETTE;
        if own == 0 && self.parts.iter().any(|part| part.attributes & PALETTE != 0) {
            for part in &mut self.parts {
                let own = part.attributes & PALETTE;
                let new = if is_bison { own.wrapping_sub(0x0F) } else { palette };
                part.attributes = part.attributes & 0xE0 | new;
            }
        } else if !SHARED.contains(&own) {
            let new = if is_bison && own == 0x12 { 3 } else { palette };
            self.attributes = self.attributes & !PALETTE | new;
        }
    }

    /// Lists the objects of this sprite when it opens from its center (`0x7F288`): from -16,
    /// with everything together, to 0, which is its normal size.
    pub fn compose_spread(&self, placement: &Placement, spread: i16) -> Vec<Object> {
        let placement = &self.place(placement);
        let axis = |origin: u16, offset: i16| {
            let scaled = ((offset + 8) * spread) >> 4;
            origin.wrapping_add_signed(scaled + offset)
        };
        let object = |part: &Part| Object {
            x: axis(placement.x, part.offset.0),
            y: axis(placement.y, part.offset.1),
            code: part.code,
            attributes: (self.attributes | part.block) ^ part.attributes,
        };
        self.keep(self.parts.iter().map(object), true)
    }

    /// Lists the objects of this sprite when it turns around its position (`0x7F288`), by its angle. It can also
    /// [open](Self::compose_spread).
    pub fn compose_turned(
        &self,
        program: &Program,
        placement: &Placement,
        (angle, spread): (u8, i16),
    ) -> Result<Vec<Object>, DataError> {
        let mut turn = [0; 4];
        for (value, address) in
            turn.iter_mut().zip((program.at(TURNS) + 8 * u32::from(angle)..).step_by(2))
        {
            *value = program.i16(address).ok_or(DataError { address })?.into();
        }
        let placement = &self.place(placement);
        let axis = |origin: u16, part: &Part, across: i32, down: i32| {
            let share = |offset: i16, share: i32| {
                let middle = i32::from(offset) + 8;
                (((middle + ((middle * i32::from(spread)) >> 4)) * share) >> 8) as i16
            };
            let moved = share(part.offset.0, across) + share(part.offset.1, down);
            origin.wrapping_add_signed(moved - 8)
        };
        let object = |part: &Part| Object {
            x: axis(placement.x, part, turn[0], turn[2]),
            y: axis(placement.y, part, turn[1], turn[3]),
            code: part.code,
            attributes: (self.attributes | part.block) ^ part.attributes,
        };
        Ok(self.keep(self.parts.iter().map(object), false))
    }

    fn drawn(&self, objects: Vec<Object>) -> Drawn {
        let leaves = self.parts.len() - objects.len();
        Drawn { objects, needs: self.count.into(), leaves }
    }

    /// Like [`compose`](Self::compose), with the room that it needs.
    pub fn draw(&self, pose: &Pose, placement: &Placement) -> Drawn {
        self.drawn(self.compose(pose, placement))
    }

    /// Like [`compose_spread`](Self::compose_spread), with the room that it needs.
    pub fn draw_spread(&self, placement: &Placement, spread: i16) -> Drawn {
        self.drawn(self.compose_spread(placement, spread))
    }

    /// Lists the objects that draw this sprite as part of `pose`.
    pub fn compose(&self, pose: &Pose, placement: &Placement) -> Vec<Object> {
        let mut attributes = self.attributes ^ u16::from(pose.flip) << 5;
        if let Some(palette) = placement.palette {
            attributes = attributes & 0xFFE0 | palette;
        }
        attributes ^= u16::from(placement.flip & 3) << 5;

        let offset_x = self.offset.0.wrapping_sub(placement.shift);
        let raise = if pose.flip == 0 { 0 } else { pose.flip_offset.into() };
        let offset_y = self.offset.1.wrapping_add(raise);

        // A flipped object is placed by its opposite edge. Flips of single tiles do not move
        // them.
        let size =
            |part: &Part| Object { x: 0, y: 0, code: 0, attributes: attributes | part.block };
        let axis = |origin: u16, offset: i16, part: i16, flipped: bool, size: u16| {
            if flipped {
                origin.wrapping_sub_signed(part).wrapping_sub(size).wrapping_add_signed(offset)
            } else {
                origin.wrapping_add_signed(part).wrapping_sub_signed(offset)
            }
        };
        let (flip_x, flip_y) = (attributes & FLIP_X != 0, attributes & FLIP_Y != 0);
        let at = self.place(placement);
        let object = |part: &Part| Object {
            x: axis(at.x, offset_x, part.offset.0, flip_x, 16 * size(part).columns()),
            // The vertical offset has the opposite sign.
            y: axis(at.y, offset_y.wrapping_neg(), part.offset.1, flip_y, 16 * size(part).rows()),
            code: part.code,
            attributes: (attributes | part.block) ^ part.attributes,
        };
        self.keep(self.parts.iter().map(object), placement.wide)
    }

    /// *Super Street Fighter II* turns heights around by all of their bits (`0x97184` there).
    fn place(&self, placement: &Placement) -> Placement {
        if !self.is_super {
            return *placement;
        }
        Placement { y: placement.super_y(), ..*placement }
    }

    /// Objects out of the 512 pixels of the hardware are dropped, not wrapped, unless they are `all` kept. The
    /// second board has 1024.
    fn keep(&self, objects: impl Iterator<Item = Object>, all: bool) -> Vec<Object> {
        let height = if self.is_super { 0x3FF } else { 0x1FF };
        let width = if self.is_super && !all { 0x3FF } else { 0xFFFF };
        objects
            .map(|object| Object { x: object.x & width, y: object.y & height, ..object })
            .filter(|object| all || self.is_super || object.x < 0x200)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::RYU;
    use alloc::vec;

    const SPRITE: u32 = 0x100;
    const LAYOUT: u32 = 0x200;

    /// A program with one sprite, using layout 1 of set 0.
    fn program(sprite: &[u16], layout: &[(i16, i16)]) -> Program {
        let mut data = vec![0; LAYOUT_SETS.0 as usize + 8];
        let mut put = |address: u32, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[address as usize + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        put(SPRITE, sprite);
        put(LAYOUT_SETS.0, &[0, LAYOUT as u16, 0, 0]);
        put(LAYOUT + 2, &[8]);
        let layout: Vec<_> = layout.iter().flat_map(|&(x, y)| [x as u16, y as u16]).collect();
        put(LAYOUT + 8, &layout);
        Program::new(data)
    }

    fn pose(flip: u8, flip_offset: u8) -> Pose {
        Pose {
            address: 0,
            duration: 1,
            flags: 0,
            sprite: SPRITE,
            boxes: [0; 6],
            flip,
            flip_offset,
            ..Pose::default()
        }
    }

    fn object(x: u16, y: u16, code: u16, attributes: u16) -> Object {
        Object { x, y, code, attributes }
    }

    #[test]
    fn stage_position_to_object_coordinates() {
        let placement = Placement::screen((500, 40), (400, 0));
        assert_eq!((placement.x, placement.y), (164, 216));
        assert_eq!(Placement::screen((0, 0), (0, 0)).y, 256);
    }

    #[test]
    fn super_keeps_what_is_out_of_the_screen() {
        let mut sprite = Sprite::read(&program(&[1, 0, 1, 0, 0, 7], &[(0, 0)]), SPRITE).unwrap();
        let objects = [object(0x1F0, 0x210, 7, 0), object(0x7F0, 0, 7, 0)];
        assert_eq!(sprite.keep(objects.into_iter(), false), [object(0x1F0, 0x10, 7, 0)]);
        sprite.is_super = true;
        let kept = [object(0x1F0, 0x210, 7, 0), object(0x3F0, 0, 7, 0)];
        assert_eq!(sprite.keep(objects.into_iter(), false), kept);
    }

    #[test]
    fn super_has_codes_that_are_not_tiles() {
        const LAYOUTS: usize = 0x9_727C;
        let mut data = vec![0; LAYOUTS + 0x700];
        let mut put = |address: usize, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[address + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        // Two tiles and a block of 2x1, which counts as two.
        let codes = [0xFF01, 0x11, MOVED, 3, 4, 0x22, BLOCK, 0x0100, 0x33, 1, 0, 0];
        put(SPRITE as usize, &[4, 0x0001, 1, 0, 0]);
        put(SPRITE as usize + 10, &codes);
        put(LAYOUTS, &[0, LAYOUT as u16]);
        put(LAYOUT as usize + 2, &[8]);
        put(LAYOUT as usize + 8, &[0, 0, 10, 0, 20, 0, 30, 0]);
        data[0x9_787C + 1] = 1;
        let sprite = Sprite::read(&Program::super_game(data), SPRITE).unwrap();
        let found: Vec<_> = sprite.parts.iter().map(|p| (p.offset, p.code, p.block)).collect();
        assert_eq!(found, [((10, 0), 0x11, 0), ((23, 4), 0x22, 0), ((30, 0), 0x33, 0x0100)]);
    }

    #[test]
    fn plain_tiles_skip_empty_positions() {
        let program =
            program(&[2, 0x0001, 1, 10, 0xFFFC, 0x11, 0, 0x22], &[(-8, -32), (8, -32), (-8, -16)]);
        let sprite = Sprite::read(&program, SPRITE).unwrap();
        let at = Placement { x: 200, y: 216, ..Placement::default() };
        assert_eq!(
            sprite.compose(&pose(0, 9), &at),
            [object(182, 180, 0x11, 1), object(182, 196, 0x22, 1)]
        );
        assert_eq!(
            sprite.compose(&pose(0, 0), &Placement { flip: 1, ..at }),
            [object(202, 180, 0x11, 0x21), object(202, 196, 0x22, 0x21)]
        );
        assert_eq!(
            sprite.compose(&pose(2, 4), &at),
            [object(182, 232, 0x11, 0x41), object(182, 216, 0x22, 0x41)]
        );
        let changed = Placement { shift: 3, palette: Some(7), ..at };
        assert_eq!(sprite.compose(&pose(0, 0), &changed)[0], object(185, 180, 0x11, 7));
    }

    #[test]
    fn blocks_have_one_code_and_flip_by_their_whole_size() {
        let program = program(&[6, 0x1201, 1, 0, 0, 0x50], &[(-24, -32)]);
        let sprite = Sprite::read(&program, SPRITE).unwrap();
        assert_eq!(sprite.parts.len(), 1);
        let at = Placement { x: 100, y: 100, ..Placement::default() };
        assert_eq!(sprite.compose(&pose(0, 0), &at), [object(76, 68, 0x50, 0x1201)]);
        let flipped = Placement { flip: 3, ..at };
        assert_eq!(sprite.compose(&pose(0, 0), &flipped), [object(76, 100, 0x50, 0x1261)]);
    }

    #[test]
    fn tiles_with_their_own_attributes() {
        let program = program(&[0x8001, 0xFF3F, 1, 0, 0, 0x50, 0x0021], &[(0, 0)]);
        let sprite = Sprite::read(&program, SPRITE).unwrap();
        let at = Placement { x: 100, y: 100, ..Placement::default() };
        // The flips cancel out, but the position still uses the one of the sprite.
        assert_eq!(sprite.compose(&pose(0, 0), &at), [object(84, 100, 0x50, 0x01)]);
    }

    #[test]
    fn a_sprite_opens_from_its_center() {
        let program = program(&[0], &[(-24, 0), (0, 0), (8, 0)]);
        let sprite = Sprite::from_codes(&program, 0xD, 1, &[5, 0, 6]).unwrap();
        let at = Placement { x: 100, y: 100, ..Placement::default() };
        let spread = |spread| sprite.compose_spread(&at, spread);
        assert_eq!(spread(-16), [object(92, 92, 5, 0xD), object(92, 92, 6, 0xD)]);
        assert_eq!(spread(-8), [object(84, 96, 5, 0xD), object(100, 96, 6, 0xD)]);
        assert_eq!(spread(0), [object(76, 100, 5, 0xD), object(108, 100, 6, 0xD)]);
    }

    #[test]
    fn a_quarter_of_a_turn() {
        let mut data = vec![0; 0x8_0000];
        // The angle 8: what was to the right goes down.
        let turn = TURNS.0 as usize + 64;
        data[turn..turn + 8].copy_from_slice(&[0, 0, 1, 0, 0xFF, 0, 0, 0]);
        let part = |x, code| Part { offset: (x, -8), code, attributes: 0x20, block: 0 };
        let parts = vec![part(-40, 5), part(24, 6)];
        let sprite = Sprite { offset: (0, 0), attributes: 0xD, parts, count: 2, is_super: false };
        let at = Placement { x: 100, y: 100, ..Placement::default() };
        let turned = sprite.compose_turned(&Program::new(data), &at, (8, 0)).unwrap();
        assert_eq!(turned, [object(92, 60, 5, 0x2D), object(92, 124, 6, 0x2D)]);
    }

    #[test]
    fn objects_out_of_range_are_dropped() {
        let program = program(&[2, 1, 1, 0, 0, 1, 2], &[(-16, 0), (0, 0)]);
        let sprite = Sprite::read(&program, SPRITE).unwrap();
        let at = Placement { x: 10, y: 0, ..Placement::default() };
        assert_eq!(sprite.compose(&pose(0, 0), &at), [object(10, 0, 2, 1)]);
        // The room is counted before, and given back after.
        let drawn = sprite.draw(&pose(0, 0), &at);
        assert_eq!((drawn.needs, drawn.leaves), (2, 1));
    }

    #[test]
    fn unknown_layout_sets_are_an_error() {
        let program = program(&[1, 1, 0x100, 0, 0, 1], &[(0, 0)]);
        assert_eq!(Sprite::read(&program, SPRITE), Err(DataError { address: SPRITE + 4 }));
    }

    #[test]
    fn super_has_the_palettes_of_each_player_in_their_place() {
        let part = |attributes| Part { offset: (0, 0), code: 1, attributes, block: 0 };
        let recolor = |attributes: u16, parts: &[u16], character, first| {
            let parts: Vec<_> = parts.iter().copied().map(part).collect();
            let mut sprite =
                Sprite { offset: (0, 0), attributes, count: 1, parts, is_super: false };
            sprite.recolor_super(first, character);
            let parts: Vec<_> = sprite.parts.iter().map(|part| part.attributes).collect();
            (sprite.attributes, parts)
        };
        assert_eq!(recolor(0x23, &[0x40], RYU, 0x10), (0x30, vec![0x40]));
        // The dust keeps its own.
        assert_eq!(recolor(0x2F, &[0], RYU, 0x10), (0x2F, vec![0]));
        assert_eq!(recolor(0, &[0x23, 0x0E], RYU, 0x10), (0, vec![0x30, 0x10]));
        assert_eq!(recolor(0, &[3, 0x0E], GUILE, 0x10), (0, vec![0x10, 0x12]));
        assert_eq!(recolor(0, &[4, 0x0F], KEN, 1), (0, vec![1, 0x0F]));
        assert_eq!(recolor(0, &[4, 0x1F], FEI_LONG, 1), (0, vec![1, 0x1F]));
        assert_eq!(recolor(0, &[0x10, 0x14], BISON, 1), (0, vec![1, 5]));
        assert_eq!(recolor(0, &[0x10, 0x14], BISON, 0x10), (0, vec![0x10, 0x14]));
    }
}
