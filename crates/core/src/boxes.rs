//! Collision boxes.
//!
//! Follows the code at `0x7F8D8`-`0x7FA1E`, which draws them as a debugging aid, and at
//! `0x7E3D2`-`0x7E508`, which tests them.

use crate::{
    DataError,
    rom::{Program, Table},
    sprite::Placement,
};

/// Table with 8 bytes per character that starts with a pointer to its boxes.
pub(crate) const CHARACTERS: Table = Table(0x3486);

/// In *Super Street Fighter II* there are only the pointers.
const SUPER_CHARACTERS: Table = Table::only_super(0x10_0180);

/// Ryu's position in the tables ordered by character.
pub const RYU: u8 = 0;

/// Kinds of boxes, in the order in which poses list them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxKind {
    /// Vulnerable: head.
    Head,
    /// Vulnerable: body.
    Body,
    /// Vulnerable: legs.
    Legs,
    /// Hits here can do more damage. See [`Pose::weakness`](crate::animation::Pose::weakness).
    Weak,
    /// Hits the opponent.
    Attack,
    /// Keeps the players apart.
    Push,
}

impl BoxKind {
    /// All kinds, in the order of [`Pose::boxes`](crate::animation::Pose::boxes).
    pub const ALL: [Self; 6] =
        [Self::Head, Self::Body, Self::Legs, Self::Weak, Self::Attack, Self::Push];
}

/// A box relative to the character's origin, as it is when facing left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollisionBox {
    /// Center. Mirrored when the character faces right.
    pub x: i16,
    /// Center. It grows upwards.
    pub y: i16,
    /// Distance from the center to the left and right edges.
    pub half_width: i16,
    /// Distance from the center to the top and bottom edges.
    pub half_height: i16,
}

/// The rest of an attack box, as the ROM has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttackEffect {
    /// It is that of the claw of Vega.
    pub claw: bool,
    /// Entry of the table of damage.
    pub damage: u8,
    /// It has other points if it is the last hit. Only in *Champion Edition*.
    pub scores_more: bool,
    /// Boxes in a row with the same number hit only once.
    pub id: u8,
    /// Sound of the hit, unless it is blocked.
    pub sound: u8,
    /// 0 to 2 say which guards stop it and how a standing opponent reacts. From 3 on, the
    /// reaction is the one in `reaction`.
    pub height: u8,
    /// 0 to 2: how long the opponent is pushed back and how much it dizzies.
    pub strength: u8,
    /// Entry of the table of random changes of the damage.
    pub spread: u8,
    /// The same, when the attacker has little health.
    pub spread_hurt: u8,
    /// Number of the reaction.
    pub reaction: u8,
    /// Entry of the table of what the special moves dizzy, or 0. Only in *Super Street Fighter II*,
    /// which has no height.
    pub stun: u8,
}

/// Edges of a box in object coordinates. The right and bottom edges are exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edges {
    /// Left edge.
    pub left: i16,
    /// Top edge.
    pub top: i16,
    /// Right edge.
    pub right: i16,
    /// Bottom edge.
    pub bottom: i16,
}

impl CollisionBox {
    /// Places the box where the sprite of the same pose is drawn.
    pub fn place(&self, placement: &Placement) -> Edges {
        let x = placement.x as i16 + if placement.flip & 1 == 0 { self.x } else { -self.x };
        let y = placement.y as i16 + if placement.flip & 2 == 0 { -self.y } else { self.y };
        Edges {
            left: x - self.half_width,
            top: y - self.half_height,
            right: x + self.half_width,
            bottom: y + self.half_height,
        }
    }
}

/// The boxes of a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoxTable {
    address: u32,
}

impl BoxTable {
    /// Finds the boxes of a character.
    pub fn for_character(program: &Program, character: u8) -> Result<Self, DataError> {
        let (table, size) =
            if program.is_super() { (SUPER_CHARACTERS, 4) } else { (CHARACTERS, 8) };
        let address = program.at(table) + size * u32::from(character);
        program.u32(address).map(|address| Self { address }).ok_or(DataError { address })
    }

    /// Boxes that do not belong to a character.
    pub const fn at(address: u32) -> Self {
        Self { address }
    }

    /// Reads the box with the index that a pose gives, where zero means none.
    pub fn get(
        &self,
        program: &Program,
        kind: BoxKind,
        index: u8,
    ) -> Result<Option<CollisionBox>, DataError> {
        if index == 0 || kind == BoxKind::Weak && program.is_super() {
            return Ok(None);
        }
        let address = self.entry(program, kind, index)?;
        let raw = program.bytes::<4>(address).ok_or(DataError { address })?;
        let [x, y, half_width, half_height] = raw.map(|byte| i16::from(byte as i8));
        // Attacks too long for a signed byte store the distance, unsigned, somewhere else.
        let x = match kind {
            BoxKind::Attack => match program.u8(address + 5) {
                Some(far) if far & 0x80 != 0 => -i16::from(far),
                _ => x,
            },
            _ => x,
        };
        Ok(Some(CollisionBox { x, y, half_width, half_height }))
    }

    /// What the attack box with that index does when it hits.
    pub fn attack(&self, program: &Program, index: u8) -> Result<Option<AttackEffect>, DataError> {
        if index == 0 {
            return Ok(None);
        }
        let address = self.entry(program, BoxKind::Attack, index)? + 4;
        let raw = program.bytes::<8>(address).ok_or(DataError { address })?;
        if program.is_super() {
            let [damage, id, sound, stun, strength, spread, spread_hurt, reaction] = raw;
            // A negative one is that of its place.
            let place = address - 4;
            let own = program.u8(place).ok_or(DataError { address: place })?;
            return Ok(Some(AttackEffect {
                claw: damage & 0x40 != 0,
                damage: damage & 0x3F,
                scores_more: damage & 0x80 != 0,
                id: if id & 0x80 == 0 { id } else { own },
                sound,
                height: 0,
                strength,
                spread,
                spread_hurt,
                reaction,
                stun,
            }));
        }
        let [damage, id, sound, height, strength, spread, spread_hurt, reaction] = raw;
        let new = program.is_champion();
        Ok(Some(AttackEffect {
            claw: damage & if new { 0x40 } else { 0x80 } != 0,
            damage: damage & if new { 0x3F } else { 0x7F },
            scores_more: new && damage & 0x80 != 0,
            id: if id & 0x80 == 0 { id } else { 1 },
            sound,
            height,
            strength,
            spread,
            spread_hurt,
            reaction,
            stun: 0,
        }))
    }

    fn entry(&self, program: &Program, kind: BoxKind, index: u8) -> Result<u32, DataError> {
        // The table starts with the offset of the list of each kind.
        let kinds = match kind {
            // *Super Street Fighter II* does not have the weak ones.
            BoxKind::Attack | BoxKind::Push if program.is_super() => kind as u32 - 1,
            _ => kind as u32,
        };
        let header = self.address + 2 * kinds;
        let list = program.i16(header).ok_or(DataError { address: header })?;
        let size = if kind == BoxKind::Attack { 12 } else { 4 };
        Ok(self.address.wrapping_add_signed(list.into()) + size * u32::from(index))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn boxes_are_mirrored_with_the_character() {
        let head = CollisionBox { x: -4, y: 80, half_width: 10, half_height: 8 };
        let at = Placement { x: 200, y: 216, ..Placement::default() };
        let edges = |left, top, right, bottom| Edges { left, top, right, bottom };
        assert_eq!(head.place(&at), edges(186, 128, 206, 144));
        assert_eq!(head.place(&Placement { flip: 1, ..at }), edges(194, 128, 214, 144));
        assert_eq!(head.place(&Placement { flip: 2, ..at }), edges(186, 288, 206, 304));
    }

    #[test]
    fn finds_boxes_by_kind_and_index() {
        const TABLE: usize = 0x4000;
        let mut data = vec![0; TABLE + 0x100];
        data[CHARACTERS.0 as usize + 8..][..4].copy_from_slice(&(TABLE as u32).to_be_bytes());
        let mut header = [0u8; 12];
        (header[3], header[9]) = (0x20, 0x40); // body and attack lists
        data[TABLE..][..12].copy_from_slice(&header);
        data[TABLE + 0x20 + 8..][..4].copy_from_slice(&[0xFE, 0x30, 10, 20]);
        data[TABLE + 0x40 + 12..][..6].copy_from_slice(&[0xF0, 0x40, 8, 9, 0, 0x7F]);
        data[TABLE + 0x40 + 24..][..6].copy_from_slice(&[0, 0x40, 8, 9, 0, 0xC8]);
        let program = Program::new(data);
        let table = BoxTable::for_character(&program, 1).unwrap();
        let get = |kind, index| table.get(&program, kind, index).unwrap();

        assert_eq!(get(BoxKind::Body, 0), None);
        let found =
            |x, y, half_width, half_height| Some(CollisionBox { x, y, half_width, half_height });
        assert_eq!(get(BoxKind::Body, 2), found(-2, 0x30, 10, 20));
        assert_eq!(get(BoxKind::Attack, 1), found(-16, 0x40, 8, 9));
        assert_eq!(get(BoxKind::Attack, 2), found(-200, 0x40, 8, 9));
    }

    #[test]
    fn super_street_fighter_2_has_other_attack_boxes() {
        const TABLE: usize = 0x4000;
        let mut data = vec![0; 0x10_0200];
        data[0x10_0184..][..4].copy_from_slice(&(TABLE as u32).to_be_bytes());
        // Without the weak boxes, the attacks are the fourth kind.
        data[TABLE + 7] = 0x20;
        data[TABLE + 0x20 + 12..][..12]
            .copy_from_slice(&[0, 0, 0, 0, 0x8C, 0xFF, 1, 2, 3, 4, 5, 6]);
        data[TABLE + 0x20 + 24..][..12].copy_from_slice(&[0, 0, 0, 0, 0x45, 7, 1, 2, 3, 4, 5, 6]);
        let program = Program::super_game(data);
        let table = BoxTable::for_character(&program, 1).unwrap();
        assert_eq!(table.get(&program, BoxKind::Weak, 1).unwrap(), None);
        let first = table.attack(&program, 1).unwrap().unwrap();
        assert_eq!((first.damage, first.scores_more, first.claw), (12, true, false));
        assert_eq!((first.sound, first.stun, first.strength, first.reaction), (1, 2, 3, 6));
        let second = table.attack(&program, 2).unwrap().unwrap();
        assert_eq!((second.damage, second.id, second.claw), (5, 7, true));
    }
}
