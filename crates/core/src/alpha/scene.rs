//! What is seen of a fight: the list of objects, from back to front, as the game leaves it for the hardware (`0x20C4A`).

use super::{
    AlphaSet,
    character::{self, Character, byte, long, word},
    fight::{Accessory, Cover, Effect, FLOOR, Fight, Loose, Player, Shot, effects},
    picture::{Frame, Picture, Seen},
    sprite::{ADDED_TILES, Sprite},
    stage::{Stage, Thing, change_colors},
};
use crate::{
    DataError,
    rom::Memory,
    smooth::Canvas,
    training,
    video::{FLIP_X, FLIP_Y, Object, SCREEN, SCREEN_ORIGIN, WIDE_SCREEN},
};
use alloc::{vec, vec::Vec};

/// Which palette something is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    /// The ones that its picture says.
    Own,
    /// Those, but so many further on. Each player has some palettes.
    Further(u8),
    /// Always this one.
    Only(u8),
}

/// The shadow that goes with a frame, if any, and how far it is from who has it.
pub(super) fn shadow(
    program: &Memory,
    who: u8,
    frame: u32,
) -> Result<Option<(u32, i16)>, DataError> {
    let found = shadow_picture(program, who, frame)?;
    found.map(|(picture, away)| Ok((long(program, picture + 4)?, away))).transpose()
}

/// The same, with the picture of an animation.
pub(super) fn shadow_picture(
    program: &Memory,
    who: u8,
    frame: u32,
) -> Result<Option<(u32, i16)>, DataError> {
    /// For each frame of each character, a picture and that.
    const LISTS: u32 = 0xD_F892;
    const PICTURES: u32 = 0x2E_514C;
    const NUMBER: u32 = 0xE;
    let number = byte(program, frame + NUMBER)?;
    if number == 0 {
        return Ok(None);
    }
    let at = long(program, LISTS + 4 * u32::from(who))? + 4 * u32::from(number);
    let picture =
        PICTURES + u32::from(word(program, PICTURES + 2 * u32::from(word(program, at)?))?);
    Ok(Some((picture, word(program, at + 2)? as i16)))
}

/// Palettes of each player.
pub(super) const PALETTES: u8 = 5;

impl Paint {
    /// With the palettes of a player.
    pub fn of(side: u8) -> Self {
        Self::Further(PALETTES * side)
    }

    pub(super) fn and(self, more: u8) -> Self {
        if let Self::Further(palettes) = self { Self::Further(palettes + more) } else { self }
    }

    pub(super) fn apply(self, attributes: u16) -> u16 {
        const PALETTE: u16 = 0x1F;
        let palette = match self {
            Self::Own => return attributes,
            Self::Further(more) => attributes + u16::from(more),
            Self::Only(palette) => palette.into(),
        };
        attributes & !PALETTE | palette & PALETTE
    }
}

/// Something that is drawn with a sprite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drawn {
    /// The address of the sprite.
    pub sprite: u32,
    /// Where it is, in the layer that it moves with.
    pub x: i16,
    /// Upwards.
    pub y: i16,
    /// It looks to the right, and it is upside down.
    pub turns: [bool; 2],
    /// The layer that it moves with. If it is none, it counts from the corner of the picture.
    pub layer: Option<u8>,
    /// Which line of the floor it is on, if any (`$26`).
    pub line: i16,
    /// It shakes when everything does.
    pub shakes: bool,
    /// Its palette.
    pub paint: Paint,
    /// For the hardware, before or after which layers it goes.
    pub priority: u16,
    /// The part of the graphics where it is.
    pub part: u16,
    /// The only tile that it has, if it is not the one that the sprite says.
    pub tile: Option<u16>,
}

/// Usual objects are over all the layers.
pub const OVER_ALL: u16 = 0xE000;
/// What moves with the players.
pub(super) const FIGHT_LAYER: u8 = 1;

impl Drawn {
    /// Something that is where the players are, in the usual way.
    pub fn new(sprite: u32, x: i16, y: i16, paint: Paint) -> Self {
        Self {
            sprite,
            x,
            y,
            turns: [false; 2],
            layer: Some(FIGHT_LAYER),
            line: 0,
            shakes: false,
            paint,
            priority: OVER_ALL,
            part: 0,
            tile: None,
        }
    }

    fn player(player: &Player, program: &Memory) -> Result<Self, DataError> {
        let (x, y) = (player.column() + player.trembles, player.row());
        Ok(Self {
            turns: [player.looks_right, player.is_upside_down],
            part: player.character.part(program)?,
            line: player.line(),
            ..Self::new(
                player.animation.frame.sprite,
                x,
                y,
                Paint::of(player.side()).and(player.flickers.into()),
            )
        })
    }

    fn accessory(
        accessory: &Accessory,
        player: &Player,
        program: &Memory,
    ) -> Result<Self, DataError> {
        let sprite = accessory.animation.content(program)?;
        Ok(Self {
            turns: [accessory.looks_right, false],
            part: player.character.part(program)?,
            line: player.line(),
            ..Self::new(sprite, accessory.x, accessory.y, accessory.paint(player))
        })
    }

    /// The shadow of a player on the floor (`0x224E6`), if their frame has one.
    fn shadow(player: &Player, program: &Memory) -> Result<Option<Self>, DataError> {
        const ROW: i16 = (FLOOR >> 16) as i16;
        const PART: u16 = 0x6000;
        let found = shadow(program, player.character.index, player.animation.frame.address)?;
        let Some((sprite, away)) = found else { return Ok(None) };
        let away = if player.looks_right { -away } else { away };
        let x = player.column() + player.trembles + away;
        Ok(Some(Self {
            turns: [player.looks_right, false],
            part: PART,
            ..Self::new(sprite, x, ROW, Paint::Own)
        }))
    }

    fn shot(shot: &Shot, by: &Player, program: &Memory) -> Result<Self, DataError> {
        const ROSE: u8 = 9;
        // Hers have palettes of their own.
        let paint = if by.character.index == ROSE && shot.image().is_none() {
            Paint::Own
        } else {
            let more = shot.image().unwrap_or(shot.is_burning().into());
            Paint::of(by.side()).and(more)
        };
        Ok(Self {
            turns: [shot.looks_right, false],
            part: by.character.part(program)?,
            ..Self::new(shot.animation.frame.sprite, shot.column(), (shot.y >> 16) as i16, paint)
        })
    }

    fn effect(effect: &Effect, fight: &Fight, program: &Memory) -> Result<Self, DataError> {
        let part = match effect.of {
            Some(side) => fight.players[usize::from(side)].character.part(program)?,
            None => effect.part,
        };
        let part = match effect.whose {
            Some(who) => character::part(program, who)?,
            None => part,
        };
        let [x, y] = [effect.x, effect.y].map(|at| (at >> 16) as i16);
        let paint = effect.palette.unwrap_or(Paint::Own);
        Ok(Self {
            turns: effect.turns,
            part,
            layer: effect.layer,
            priority: effect.priority,
            tile: effect.tile,
            ..Self::new(effect.sprite(program)?, x, y, paint)
        })
    }

    /// What says where something of theirs is, over it.
    fn sign(loose: &Loose, program: &Memory) -> Result<Option<Self>, DataError> {
        const SIGNS: u16 = 0x6000;
        let Some(sign) = loose.sign else { return Ok(None) };
        let [x, y] = [loose.x, loose.y].map(|at| (at >> 16) as i16);
        Ok(Some(Self { part: SIGNS, ..Self::new(sign.content(program)?, x, y, Paint::Own) }))
    }

    fn thing(thing: &Thing, program: &Memory) -> Result<Option<Self>, DataError> {
        let sprite = thing.sprite(program)?;
        Ok(sprite.map(|sprite| Self {
            layer: thing.layer,
            line: thing.line,
            shakes: thing.shakes,
            priority: thing.priority,
            part: thing.part,
            ..Self::new(sprite, (thing.x >> 16) as i16, (thing.y >> 16) as i16, Paint::Own)
        }))
    }

    /// The objects that draw it.
    pub fn compose(&self, program: &Memory, stage: &Stage) -> Result<Vec<Object>, DataError> {
        let (x, y) = self.place(program, stage)?;
        let flip = [FLIP_X, FLIP_Y].into_iter().zip(self.turns).filter(|(_, turns)| *turns);
        let flip = flip.fold(0, |sum, (bit, _)| sum | bit);
        let mut sprite = Sprite::read(program, self.sprite)?;
        if let Some(tile) = self.tile {
            for block in &mut sprite.blocks {
                block.code = ADDED_TILES.wrapping_add(tile);
            }
        }
        let mut objects = sprite.compose((x, y), flip, self.part);
        for object in &mut objects {
            object.x |= self.priority;
            object.attributes = self.paint.apply(object.attributes);
        }
        Ok(objects)
    }

    /// Where it is in what the hardware draws (`0x21B6E`).
    fn place(&self, program: &Memory, stage: &Stage) -> Result<(i16, i16), DataError> {
        const LEFT: i16 = 0x40;
        const BOTTOM: i16 = 0x100;
        let shift = if self.layer == Some(FIGHT_LAYER) && self.line != 0 {
            stage.floor.shift(program, self.line.into())?
        } else {
            0
        };
        let from = self.layer.map(|layer| &stage.layers[usize::from(layer)]);
        let (x, y) = from.map_or((0, 0), |layer| (layer.x, layer.y));
        let shaken = if self.shakes { stage.shaken } else { 0 };
        Ok((self.x - x + LEFT - shift, y - (self.y + shaken) + BOTTOM))
    }
}

/// The players, the one in front last (`0x2F608`).
fn order(fight: &Fight, program: &Memory) -> Result<Vec<usize>, DataError> {
    /// How far in front a frame is.
    const FRONT: u32 = 0xF;
    let players = &fight.players;
    let front = |who: usize| byte(program, players[who].animation.frame.address + FRONT);
    let alone = players.alone();
    let mut order: Vec<usize> = core::iter::once(alone).chain(players.foes()).collect();
    if order.len() == 2 {
        order = vec![1, 0];
        let held = [0, 1].map(|who| players[who].held_in_front());
        let first_is_front = match held {
            [Some(is_front), _] => is_front,
            [_, Some(is_front)] => !is_front,
            _ => front(0)? >= front(1)?,
        };
        if !first_is_front {
            order.reverse();
        }
        return Ok(order);
    }
    if !players[alone].is_in_hold() {
        // The later ones are in front of those that are as far.
        let mut fronts = [0; 3];
        for (front_of, &who) in fronts.iter_mut().zip(&order) {
            *front_of = front(who)?;
        }
        let mut places = [0, 1, 2];
        places.sort_by_key(|&place| (fronts[place], place));
        return Ok(places.map(|place| order[place]).into());
    }
    if !players[order[1]].is_in_hold() {
        order.swap(1, 2);
    }
    let is_front = match (players[alone].held_in_front(), players[order[1]].held_in_front()) {
        (Some(is_front), _) => is_front,
        (_, is_front) => !is_front.unwrap_or_default(),
    };
    if !is_front {
        order.swap(0, 1);
    }
    order.reverse();
    Ok(order)
}

/// The things of the stage that are behind everything else, or in front.
fn things(program: &Memory, stage: &Stage, is_behind: bool) -> Result<Vec<Drawn>, DataError> {
    let is_seen = |one: &&Thing| !stage.is_bare && one.is_behind == is_behind;
    let things = stage.things.iter().flatten().filter(is_seen);
    things.filter_map(|thing| Drawn::thing(thing, program).transpose()).collect()
}

/// What a wide view has of the things that the original never shows: those of the other side, and the rest of what is far.
pub(super) fn beside(
    program: &Memory,
    stage: &Stage,
    is_behind: bool,
) -> Result<Vec<Object>, DataError> {
    let mut objects = Vec::new();
    for thing in stage.things.iter().flatten() {
        if stage.is_bare || thing.is_behind != is_behind {
            continue;
        }
        let compose = |thing| match Drawn::thing(thing, program)? {
            Some(piece) => piece.compose(program, stage),
            None => Ok(Vec::new()),
        };
        if let Some(other) = thing.beside() {
            let own = compose(&other)?;
            if own.iter().all(is_aside) {
                objects.extend(own);
            }
        } else if thing.is_far() {
            objects.extend(mirrored(&compose(thing)?).into_iter().filter(is_aside));
        }
    }
    Ok(objects)
}

/// The columns of the picture where an object starts and ends.
fn columns_of(object: &Object) -> (i32, i32) {
    const TILE: i32 = 16;
    const AROUND: i32 = POSITION as i32 + 1;
    let first = SCREEN_ORIGIN.0 as i32;
    // Those of the end are before the first one.
    let start = (i32::from(object.x & POSITION) - first + AROUND / 4) % AROUND - AROUND / 4;
    (start, start + TILE * i32::from(object.columns()))
}

/// Whether nothing of it is where the original shows something.
fn is_aside(object: &Object) -> bool {
    let (start, end) = columns_of(object);
    end <= 0 || start >= SCREEN.0 as i32
}

/// The same objects at both sides of them, as in a mirror.
fn mirrored(objects: &[Object]) -> Vec<Object> {
    let start = objects.iter().map(|one| columns_of(one).0).min();
    let end = objects.iter().map(|one| columns_of(one).1).max();
    let edges = start.into_iter().chain(end);
    let turn = |object: &Object, edge: i32| {
        let to = 2 * edge - columns_of(object).1 + SCREEN_ORIGIN.0 as i32;
        Object {
            x: object.x & !POSITION | to as u16 & POSITION,
            attributes: object.attributes ^ FLIP_X,
            ..*object
        }
    };
    edges.flat_map(|edge| objects.iter().map(move |one| turn(one, edge))).collect()
}

/// All that is seen of a fight but the texts, from back to front.
pub fn pieces(program: &Memory, fight: &Fight, stage: &Stage) -> Result<Vec<Drawn>, DataError> {
    let mut pieces = backs(program, fight, stage)?;
    pieces.extend(floor(program, fight)?);
    pieces.extend(fronts(program, fight, stage)?.into_iter().flatten());
    Ok(pieces)
}

fn backs(program: &Memory, fight: &Fight, stage: &Stage) -> Result<Vec<Drawn>, DataError> {
    if fight.cover().is_some() {
        return Ok(Vec::new());
    }
    let mut pieces = shots(program, fight, true)?;
    pieces.extend(things(program, stage, true)?);
    Ok(pieces)
}

/// The projectiles, or the shadows that go after the players with style V, which are behind everything (`0x20EBE`).
fn shots(program: &Memory, fight: &Fight, are_shadows: bool) -> Result<Vec<Drawn>, DataError> {
    let mut pieces = Vec::new();
    for shot in fight.shots.iter().filter(|one| one.image().is_some() == are_shadows) {
        let by = &fight.players[usize::from(shot.owner)];
        let is_hidden = are_shadows && (by.is_unseen || by.is_followed() || shot.is_unseen);
        if shot.is_seen(&fight.view) && !is_hidden {
            pieces.push(Drawn::shot(shot, by, program)?);
        }
    }
    Ok(pieces)
}

/// The effects of one of the rows.
fn effects(program: &Memory, fight: &Fight, row: u8) -> Result<Vec<Drawn>, DataError> {
    let mut pieces = Vec::new();
    for one in fight.effects.all().filter(|one| one.row == row) {
        // What goes with one of them is right behind it, and is there even when it is not seen.
        for (at, looks_right, animation) in one.beside() {
            let [x, y] = at.map(|at| (at >> 16) as i16);
            pieces.push(Drawn {
                turns: [looks_right, false],
                part: fight.players[usize::from(one.side)].character.part(program)?,
                ..Drawn::new(animation.content(program)?, x, y, Paint::Own)
            });
        }
        if one.is_seen() {
            pieces.push(Drawn::effect(one, fight, program)?);
        }
    }
    Ok(pieces)
}

/// What is behind the players and the bars.
fn floor(program: &Memory, fight: &Fight) -> Result<Vec<Drawn>, DataError> {
    let mut pieces = Vec::new();
    let is_covered = fight.cover().is_some();
    let seen = |player: &&Player| !player.is_unseen;
    for player in fight.players.all().rev().filter(|one| !is_covered && seen(one)) {
        pieces.extend(Drawn::shadow(player, program)?);
    }
    pieces.extend(effects(program, fight, 6)?);
    pieces.extend(effects(program, fight, 4)?);
    Ok(pieces)
}

/// The players and what goes with them, the front of the stage, and what is over it.
fn fronts(program: &Memory, fight: &Fight, stage: &Stage) -> Result<[Vec<Drawn>; 3], DataError> {
    let mut pieces = Vec::new();
    for index in order(fight, program)? {
        if let Some(player) = Some(&fight.players[index]).filter(|one| !one.is_unseen) {
            let wears = fight.accessories.get(index).into_iter().flat_map(|one| one.iter());
            let (behind, front): (Vec<_>, Vec<_>) = wears.partition(|one| one.is_behind);
            for one in behind {
                pieces.push(Drawn::accessory(one, player, program)?);
            }
            pieces.push(Drawn::player(player, program)?);
            for one in front {
                pieces.push(Drawn::accessory(one, player, program)?);
            }
        }
    }
    pieces.extend(shots(program, fight, false)?);
    pieces.extend(effects(program, fight, 2)?);
    let is_covered = fight.cover().is_some();
    let stages = if is_covered { Vec::new() } else { things(program, stage, false)? };
    let mut last = effects(program, fight, 0)?;
    for worn in fight.worn.iter().flatten() {
        for loose in worn.loose().iter().flatten() {
            last.extend(Drawn::sign(loose, program)?);
        }
    }
    Ok([pieces, stages, last])
}

/// The bits of the column of an object that say where it is.
const POSITION: u16 = 0x3FF;

/// Moves to the side what always is in the same place of the picture.
pub(super) fn moved(mut objects: Vec<Object>, columns: i16) -> Vec<Object> {
    for object in &mut objects {
        object.x = object.x & !POSITION | object.x.wrapping_add_signed(columns) & POSITION;
    }
    objects
}

/// Goes on to both sides with the bands that a sign has from one side of the picture to the other one.
pub(super) fn widened(mut objects: Vec<Object>) -> Vec<Object> {
    const TILE: u16 = 16;
    let extra = (WIDE_SCREEN.0 - SCREEN.0) as u16 / 2;
    let first = SCREEN_ORIGIN.0 as u16;
    let last = first + SCREEN.0 as u16 - TILE;
    // The tiles that end exactly at the edges are those of the bands.
    for place in 0..objects.len() {
        let object = objects[place];
        let is_one = object.columns() == 1;
        let column = object.x & POSITION;
        for away in (TILE..=extra).step_by(TILE.into()) {
            if is_one && column == first {
                objects.push(Object { x: object.x - away, ..object });
            } else if is_one && column == last {
                objects.push(Object { x: object.x + away, ..object });
            }
        }
    }
    objects
}

/// The objects that draw it. In a wide view, what does not move with the stage goes so many columns to the right of its
/// place.
pub fn list(
    program: &Memory,
    fight: &Fight,
    stage: &Stage,
    wide: Option<i16>,
) -> Result<Vec<Object>, DataError> {
    list_with(program, fight, stage, wide, [Vec::new(), Vec::new()])
}

/// The same with something else, already in its place: what goes behind the front of the stage, and what is over it but for
/// the bars.
pub(super) fn list_with(
    program: &Memory,
    fight: &Fight,
    stage: &Stage,
    wide: Option<i16>,
    [behind, front]: [Vec<Object>; 2],
) -> Result<Vec<Object>, DataError> {
    let columns = wide.unwrap_or(0);
    let compose_with = |pieces: Vec<Drawn>, columns| {
        let mut objects = Vec::new();
        for piece in pieces {
            let own = piece.compose(program, stage)?;
            objects.extend(if piece.layer.is_none() { moved(own, columns) } else { own });
        }
        Ok(objects)
    };
    let compose = |pieces| compose_with(pieces, columns);
    // The things of the stage follow the view, each one at its own pace, also those that go with no layer.
    let compose_stage = |pieces| compose_with(pieces, 0);
    let mut objects = compose_stage(backs(program, fight, stage)?)?;
    if wide.is_some() && fight.cover().is_none() {
        objects.extend(beside(program, stage, true)?);
    }
    let signs = |are_behind| {
        let own = match fight.hides_signs {
            true => Vec::new(),
            false => fight.signs.list(program, are_behind)?,
        };
        Ok(moved(if wide.is_some() { widened(own) } else { own }, columns))
    };
    let bars = |is_front| {
        moved(if fight.shows_hud() { fight.hud.list(is_front) } else { Vec::new() }, columns)
    };
    objects.extend(signs(true)?);
    objects.extend(compose(floor(program, fight)?)?);
    objects.extend(bars(false));
    let [players, stages, lights] = fronts(program, fight, stage)?;
    objects.extend(compose(players)?);
    objects.extend(behind);
    objects.extend(compose_stage(stages)?);
    if wide.is_some() && fight.cover().is_none() {
        objects.extend(beside(program, stage, false)?);
    }
    objects.extend(compose(lights)?);
    objects.extend(front);
    objects.extend(bars(true));
    objects.extend(signs(false)?);
    Ok(objects)
}

/// The palettes that are the same in every fight: the first one, the address, and how many there are.
const FIXED: [(usize, u32, usize); 2] = [(21, 0x33_BB14, 9), (30, 0x33_C034, 2)];

/// The palette of the big texts.
const SIGNS: usize = 30;

/// Puts some palettes with all of their light.
fn paint_palettes(
    program: &Memory,
    colors: &mut [u16],
    (to, from, count): (usize, u32, usize),
) -> Result<(), DataError> {
    for (color, at) in colors[16 * to..][..16 * count].iter_mut().zip((from..).step_by(2)) {
        *color = word(program, at)? | 0xF000;
    }
    Ok(())
}

/// Puts the colors of the players, each one with whether they are those of the kicks, and those that are the same in every
/// fight.
pub fn paint_fixed(
    program: &Memory,
    colors: &mut [u16],
    players: impl IntoIterator<Item = (Character, bool)>,
) -> Result<(), DataError> {
    for palettes in FIXED {
        paint_palettes(program, colors, palettes)?;
    }
    for (side, (character, has_kick_colors)) in players.into_iter().enumerate() {
        let from = character.colors_at(program, has_kick_colors)?;
        let first = usize::from(PALETTES) * side;
        paint_palettes(program, colors, (first, from, PALETTES.into()))?;
    }
    Ok(())
}

/// Puts those of what covers the stage.
pub(super) fn paint_burst(
    program: &Memory,
    colors: &mut [u16],
    list: u32,
    stage: u8,
) -> Result<(), DataError> {
    const TABLES: u32 = Memory::encrypted(0xA_5C90);
    change_colors(program, colors, list, (TABLES, stage), 0)
}

/// The colors of the hardware for a fight: those of the stage, with the players and what is always the same.
pub fn colors(program: &Memory, fight: &Fight, stage: &Stage) -> Result<Vec<u16>, DataError> {
    let mut colors = stage.colors.clone();
    let players = fight.players.all().map(|player| (player.character, player.has_kick_colors));
    paint_fixed(program, &mut colors, players)?;
    if let Some(from) = fight.signs.colors(program, stage.number)? {
        paint_palettes(program, &mut colors, (SIGNS, from, 1))?;
    }
    for player in fight.players.all() {
        let first = 16 * usize::from(PALETTES * player.side());
        if let Some(palettes) = player.glow.palettes() {
            for (color, from) in colors[first..].iter_mut().zip(palettes.as_flattened()) {
                *color = from | 0xF000;
            }
        }
    }
    if let Some(list) = fight.effects.colors(program)? {
        paint_burst(program, &mut colors, list, stage.number)?;
    }
    if let Some((first, palettes)) = fight.hud.colors() {
        for (color, from) in colors[16 * first..].iter_mut().zip(palettes.as_flattened()) {
            *color = from | 0xF000;
        }
    }
    Ok(colors)
}

/// What there is in a stage without the fight: what goes behind the players, or in front of them.
pub fn stage_list(
    program: &Memory,
    stage: &Stage,
    is_behind: bool,
) -> Result<Vec<Object>, DataError> {
    let mut objects = Vec::new();
    for piece in things(program, stage, is_behind)? {
        objects.extend(piece.compose(program, stage)?);
    }
    Ok(objects)
}

/// The first column of a wide view, from the one that the original shows. It stops at the ends of the stage, because there is
/// nothing more there.
pub(super) fn wide_left(fight: &Fight) -> i32 {
    i32::from(fight.view.wide_edges().left - fight.view.x)
}

/// Paints some objects over a stage, or over the color that hides it. `over` are those that hide it while the screen changes.
pub(super) fn paint(
    set: &AlphaSet,
    (stage, cover, room): (&Stage, Option<Cover>, Option<training::Scene<'_>>),
    [objects, over]: [&[Object]; 2],
    mut colors: Vec<u16>,
    mut frame: Frame,
    canvas: &mut impl Canvas,
) -> Result<(), DataError> {
    /// The part of the third layer that hides the rest (`0x17FFC`), and the order of all of them then.
    const COVER: [i32; 2] = [0x600, 0x10];
    const COVERED: [u16; 2] = [0x3900, 0x1111];
    /// The color that is behind everything.
    const BACKGROUND: usize = 0x7F0;
    let lines = SCREEN.1 as i32;
    /// How far down the hardware has each layer when it is at the start.
    const HEIGHTS: [i32; 3] = [0x100, 0x300, 0x700];
    /// The line of the floor that is at the top, when the layer is at the start.
    const HIGHEST: i32 = 0x3D8;
    let mut shifts = Vec::with_capacity(lines as usize);
    for line in 0..lines {
        let row = HEIGHTS[1] - i32::from(stage.layers[1].place(stage.shaken).1) + 16 + line;
        shifts.push(stage.floor.shift(&set.program, HIGHEST - (row & 0x3FF))?);
    }
    let layer = |index: usize, shifts| {
        let (x, y) = stage.layers[index].place(stage.shaken);
        Seen {
            map: stage.map(index),
            x: x.into(),
            y: HEIGHTS[index] - i32::from(y) + 16,
            shifts,
            ends: stage.ends(index),
        }
    };
    let mut layers = [layer(0, Vec::new()), layer(1, shifts), layer(2, Vec::new())];
    let mut order = stage.order(&set.program)?;
    if let Some(cover) = cover {
        order = COVERED;
        frame.has_neighbors = true;
        [layers[2].x, layers[2].y] = match cover {
            Cover::Color(color) => {
                colors[BACKGROUND] = color;
                COVER
            }
            Cover::Burst(kind) => {
                let [x, y] = effects::burst_place(&set.program, kind)?;
                [i32::from(x), HEIGHTS[2] - i32::from(y) + 0x10]
            }
        };
    }
    let beside = if frame.columns().is_some() && cover.is_none() {
        stage.beside(&set.program)?
    } else {
        None
    };
    let picture = Picture { layers, order, objects, colors: &colors, beside, room };
    picture.paint(&set.graphics, frame, over, canvas);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_reaches_the_edges_goes_on() {
        const LEFT: u16 = 64;
        const RIGHT: u16 = LEFT + 384 - 16;
        let columns = |x| -> Vec<u16> {
            let object = Object { x, y: 0, code: 1, attributes: 0 };
            widened(alloc::vec![object]).iter().map(|one| one.x).collect()
        };
        assert_eq!(columns(LEFT), [64, 48, 32, 16, 0]);
        assert_eq!(columns(RIGHT), [432, 448, 464, 480, 496]);
        assert_eq!(columns(200), [200]);
        // The other bits are the same.
        let object = Object { x: 0x6000 | 100, y: 0, code: 1, attributes: 0 };
        assert_eq!(moved(alloc::vec![object], -20)[0].x, 0x6000 | 80);
    }

    #[test]
    fn what_is_far_goes_on_as_in_a_mirror_out_of_the_original_view() {
        let object = |x: u16, code| Object { x: 0x2000 | x, y: 0, code, attributes: 3 };
        // From the third column of the original view to the end of it.
        let objects = [object(64 + 32, 1), object(64 + 384 - 16, 2)];
        let mirrored = mirrored(&objects);
        let at: Vec<_> = mirrored.iter().map(|one| (columns_of(one).0, one.code)).collect();
        assert_eq!(at, [(16, 1), (704, 2), (720, 1), (384, 2)]);
        assert!(mirrored.iter().all(|one| one.attributes == 3 | FLIP_X && one.x & 0x2000 != 0));
        let aside: Vec<_> = mirrored.iter().map(is_aside).collect();
        assert_eq!(aside, [false, true, true, true]);
        // One that is partly seen is not aside.
        assert!(!is_aside(&object(64 - 15, 1)) && is_aside(&object(64 - 16, 1)));
    }
}
