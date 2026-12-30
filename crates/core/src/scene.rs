//! Everything that is drawn with sprites, in the order of the original (`0x7EA1E`).

use crate::{
    DataError,
    fight::{Camera, Effect, Fight, Fighter, Layer, effects::STAGE_END},
    hud::Hud,
    rom::Program,
    sprite::{Drawn, Placement, Sprite},
    stage::{self, Depth, Stage},
    video::{Object, SCREEN, WIDE_SCREEN},
};
use alloc::vec::Vec;
use core::ops::Range;

/// The hardware draws as many (`0x7E97E`).
const OBJECTS: usize = 256;
/// The hardware of *Super Street Fighter II* has room for more, apart from the board (`0x96830`).
const SUPER_OBJECTS: usize = 500;

/// What there is around the players.
enum Around<'a> {
    Hud(&'a Hud),
    /// In front of them, and behind them.
    Others([Vec<Drawn>; 2]),
}

/// The parts of the object list, from front to back. Objects go before those that they cover.
pub struct Scene {
    /// Scores, bars, clock and texts. They have a fixed place in the list.
    pub board: Vec<Object>,
    /// The other messages, and what is seen in front of the players.
    pub front: Vec<Object>,
    /// The players, and the rest.
    pub back: Vec<Object>,
    /// Where each player is, if they are there.
    pub(crate) fighters: [Option<Place>; 2],
}

/// Where a fighter is drawn.
#[derive(Debug, Clone)]
pub(crate) struct Place {
    /// Their objects among [all](Scene::objects).
    pub objects: Range<usize>,
    /// The point between the feet, in object coordinates.
    pub at: (u16, u16),
    pub is_mirrored: bool,
}

impl Scene {
    /// Draws the state of a fight.
    pub fn new(
        program: &Program,
        fight: &Fight,
        stage: &Stage,
        hud: &Hud,
    ) -> Result<Self, DataError> {
        Self::build(program, (fight, stage, Around::Hud(hud)), None)
    }

    /// The same for a wide view that starts in this column of the original screen. The fight does
    /// not change. What has a fixed place in the screen is in the middle of the view.
    pub fn wide(
        program: &Program,
        fight: &Fight,
        stage: &Stage,
        hud: &Hud,
        left: i32,
    ) -> Result<Self, DataError> {
        Self::build(program, (fight, stage, Around::Hud(hud)), Some(left))
    }

    /// The end of the last fight, without the scores and with others in front of the players or behind them.
    pub(crate) fn last(
        program: &Program,
        fight: &Fight,
        stage: &Stage,
        others: [Vec<Drawn>; 2],
        left: Option<i32>,
    ) -> Result<Self, DataError> {
        Self::build(program, (fight, stage, Around::Others(others)), left)
    }

    fn build(
        program: &Program,
        (fight, stage, around): (&Fight, &Stage, Around),
        left: Option<i32>,
    ) -> Result<Self, DataError> {
        let (hud, [others_in_front, others_behind]) = match around {
            Around::Hud(hud) => (Some(hud), Default::default()),
            Around::Others(others) => (None, others),
        };
        let wide = left.is_some();
        let margin = (WIDE_SCREEN.0 - SCREEN.0) as i32 / 2;
        let shift = left.map_or(0, |left| left + margin) as i16;
        let fixed = |object: Object| Object { x: object.x.wrapping_add_signed(shift), ..object };
        let fixed_all = |mut sprite: Drawn| {
            sprite.objects.iter_mut().for_each(|object| *object = fixed(*object));
            sprite
        };
        let props = |depth| stage.sprites(program, depth, wide);
        let messages = hud.map(|hud| hud.messages(program)).transpose()?.unwrap_or_default();
        let mut front: Vec<_> = messages.into_iter().map(fixed_all).collect();
        let camera = &fight.camera;
        // The marks of the points and what the stage has in front are together.
        let tallies = hud.map(|hud| hud.tallies(program)).transpose()?.unwrap_or_default();
        let tallies: Vec<_> =
            tallies.into_iter().map(|(place, list)| (place, fixed_all(list))).collect();
        // In *Super Street Fighter II* the sign goes after everything of the stage.
        let last = if program.is_super() {
            STAGE_END - 2 - stage::places(program, fight.stage)
        } else {
            STAGE_END
        };
        let over = |place: u8| place >= last;
        front.extend(tallies.iter().filter(|(place, _)| over(*place)).map(|(_, it)| it.clone()));
        front.extend(props(Depth::Front)?);
        if let Some(hud) = hud.filter(|_| program.is_super()) {
            front.extend(hud.sign(program)?.map(fixed_all));
        }
        front.extend(tallies.iter().filter(|(place, _)| !over(*place)).map(|(_, it)| it.clone()));

        let effects = |list: &mut Vec<Drawn>, layer, places: Range<u8>| {
            let effects = fight.effects().rev();
            let mut effects =
                effects.filter(|(place, effect)| effect.layer() == layer && places.contains(place));
            effects.try_for_each(|(_, effect)| {
                let x = match effect.line() {
                    None => Some(effect.pixel_x()),
                    Some((line, seen)) => stage.on_line(effect.pixel_x(), line, seen, wide),
                };
                let Some(x) = x else { return Ok(()) };
                let (camera, near) = match effect.anchor() {
                    1 => ((camera.x, camera.y), true),
                    layer => {
                        let from = stage.camera_before(layer);
                        let near = (-0x40..=0x1C0).contains(&(x - from.0))
                            && (-0x40..=0x140).contains(&(effect.pixel_y() - from.1));
                        (stage.camera_of(layer), near || wide)
                    }
                };
                if !near {
                    return Ok(());
                }
                let shake = if effect.is_steady() { fight.shake_height() } else { 0 };
                let palette = effect.palette_with(fight.other_palettes(program));
                let at = (x, effect.pixel_y() + shake);
                draw_effect(program, (effect, palette), at, (camera, wide), list)
            })
        };
        let mut winner = hud.map(|hud| hud.winner(program)).transpose()?.flatten();
        for places in [STAGE_END..u8::MAX, 0..STAGE_END] {
            // The stage has the last places of the second ones.
            if places.start == 0 {
                front.extend(props(Depth::Effects)?);
            }
            if let Some((place, name)) = winner.take_if(|(place, _)| places.contains(place)) {
                effects(&mut front, Layer::Front, place..places.end)?;
                front.push(fixed_all(name));
                effects(&mut front, Layer::Front, places.start..place)?;
            } else {
                effects(&mut front, Layer::Front, places)?;
            }
        }

        let barrels = |list: &mut Vec<Drawn>, in_front| {
            let mut all = fight.barrels().filter(|one| one.is_visible(wide));
            all.try_for_each(|one| {
                if one.in_front == in_front {
                    let sprite = Sprite::read(program, one.pose.sprite)?;
                    let at = Placement::screen(one.position(), (camera.x, camera.y));
                    let placement = Placement { flip: one.faces_right().into(), wide, ..at };
                    list.push(sprite.draw(&one.pose, &placement));
                }
                Ok(())
            })
        };
        // The drums and their flames.
        let drums = |list: &mut Vec<Drawn>, layer| {
            let mut all = fight.drums().filter(|one| one.layer == layer && (one.near || wide));
            all.try_for_each(|one| {
                let sprite = Sprite::read(program, one.pose.sprite)?;
                let at = Placement::screen(one.at, (camera.x, camera.y));
                let placement = Placement { flip: one.faces_right.into(), wide, ..at };
                list.push(sprite.draw(one.pose, &placement));
                Ok(())
            })
        };
        let colors = fight.other_palettes(program);
        let mut back = others_in_front;
        let mut fighters = [None; 2];
        for projectile in fight.projectiles().filter(|projectile| projectile.is_visible()) {
            let sprite = Sprite::read(program, projectile.pose.sprite)?;
            let at = (projectile.pixel_x(), projectile.pixel_y());
            let placement = Placement {
                flip: projectile.faces_right.into(),
                palette: projectile.palette(program, colors[usize::from(projectile.owner)]),
                wide,
                ..Placement::screen(at, (camera.x, camera.y))
            };
            back.push(sprite.draw(&projectile.pose, &placement));
        }
        let order = if fight.first_in_front() { [0, 1] } else { [1, 0] };
        for player in order {
            effects(&mut back, Layer::Player(player), 0..u8::MAX)?;
            let fighter = &fight.fighters[player];
            if fighter.absent {
                continue;
            }
            // When the ground shakes, those in the air do not.
            let shake = |airborne| if airborne { fight.shake_height() } else { 0 };
            let (x, y) =
                if fighter.is_on_wall() { stage.camera_of(0) } else { (camera.x, camera.y) };
            let from = |airborne| (x, y - shake(airborne));
            let palette = colors[player];
            let claw = (from(fighter.has_claw_in_air()), wide);
            draw_claw(program, (fighter, palette), claw, &mut back)?;
            let view = (from(fighter.airborne), wide);
            let place = placement(fighter, view);
            let y = if program.is_super() { place.super_y() } else { place.y };
            fighters[player] = Some((back.len(), (place.x, y), fighter.faces_right));
            draw_fighter(program, (fighter, palette), view, &mut back)?;
        }
        for player in order {
            effects(&mut back, Layer::Behind(player), 0..u8::MAX)?;
        }
        barrels(&mut back, true)?;
        for fighter in fight.fighters.iter().filter(|one| !one.absent && !one.shadow_hidden) {
            let x = if fight.is_bonus() { fighter.shadow_x } else { fighter.pixel_x() };
            draw_shadow(program, (fighter, x), (camera, wide), &mut back)?;
        }
        back.extend(others_behind);
        effects(&mut back, Layer::Back, STAGE_END..u8::MAX)?;
        back.extend(props(Depth::Thrower)?);
        effects(&mut back, Layer::Back, 0..STAGE_END)?;
        barrels(&mut back, false)?;
        for layer in [4, 2, 0] {
            drums(&mut back, layer)?;
        }
        if let Some(car) = fight.car().filter(|car| car.is_visible()) {
            let sprite = Sprite::read(program, car.pose.sprite)?;
            let at = Placement::screen(car.position(), (camera.x, camera.y));
            back.push(sprite.draw(&car.pose, &Placement { wide, ..at }));
        }
        for one in fight.crates().rev().filter(|one| one.is_visible(wide)) {
            let (x, y) = one.position();
            let x = match one.line() {
                None => Some(x),
                // Whether it is near is already known.
                Some((line, seen)) => stage.on_line(x, line, seen, true),
            };
            let sprite = Sprite::read(program, one.pose.sprite)?;
            let placement = Placement {
                flip: one.faces_right().into(),
                wide,
                ..Placement::screen((x.unwrap_or_default(), y), (camera.x, camera.y))
            };
            back.push(sprite.draw(&one.pose, &placement));
        }
        // The stage has its own places among these.
        effects(&mut back, Layer::Stage, STAGE_END..u8::MAX)?;
        back.extend(props(Depth::Back)?);
        effects(&mut back, Layer::Stage, 0..STAGE_END)?;
        let board = hud.map(Hud::board).unwrap_or_default();
        let places = board.len();
        let board: Vec<_> =
            board.iter().filter(|object| object.code != 0).copied().map(fixed).collect();
        // The list of the original has little room, and there the last ones can be left out.
        let mut room = match wide {
            true => usize::MAX,
            false if program.is_super() => SUPER_OBJECTS,
            false => OBJECTS - places,
        };
        let mut fit = |list: Vec<Drawn>| {
            let mut objects = Vec::new();
            let mut places = Vec::new();
            for sprite in list {
                let start = objects.len();
                if let Some(left) = room.checked_sub(sprite.needs) {
                    room = left + sprite.leaves;
                    objects.extend(sprite.objects);
                }
                places.push(start..objects.len());
            }
            (objects, places)
        };
        let (front, _) = fit(front);
        let (back, places) = fit(back);
        let before = Vec::len(&board) + front.len();
        let fighters = fighters.map(|one| {
            let (place, at, is_mirrored) = one?;
            let objects = places.get(place).filter(|objects| !objects.is_empty())?;
            let objects = before + objects.start..before + objects.end;
            Some(Place { objects, at, is_mirrored })
        });
        Ok(Self { board, front, back, fighters })
    }

    /// All of it, in order.
    pub fn objects(self) -> Vec<Object> {
        let Self { mut board, front, back, .. } = self;
        board.extend(front);
        board.extend(back);
        board
    }
}

type View = ((i16, i16), bool);

fn placement(fighter: &Fighter, (camera, wide): View) -> Placement {
    let at = (fighter.drawn_x(), fighter.pixel_y());
    Placement { flip: fighter.faces_right.into(), wide, ..Placement::screen(at, camera) }
}

pub(crate) fn draw_fighter(
    program: &Program,
    (fighter, palette): (&Fighter, Option<u16>),
    view: View,
    list: &mut Vec<Drawn>,
) -> Result<(), DataError> {
    // Before the first step they have no pose.
    if fighter.pose.sprite == 0 {
        return Ok(());
    }
    let sprite = fighter_sprite(program, (fighter, palette), fighter.pose.sprite)?;
    list.push(sprite.draw(&fighter.pose, &placement(fighter, view)));
    Ok(())
}

/// Reads a sprite of a fighter, with their colors.
pub(crate) fn fighter_sprite(
    program: &Program,
    (fighter, palette): (&Fighter, Option<u16>),
    address: u32,
) -> Result<Sprite, DataError> {
    let mut sprite = Sprite::read(program, address)?;
    if let Some(palette) = palette {
        if program.is_super() {
            sprite.recolor_super(palette, fighter.character);
        } else {
            sprite.recolor(palette, fighter.is_bison());
        }
    }
    Ok(sprite)
}

pub(crate) fn draw_claw(
    program: &Program,
    (fighter, palette): (&Fighter, Option<u16>),
    view: View,
    list: &mut Vec<Drawn>,
) -> Result<(), DataError> {
    if fighter.pose.sprite == 0 {
        return Ok(());
    }
    if let Some((claw, place)) = fighter.claw(program)? {
        // It is placed from the feet. The original flips it with these bits of the attributes of the
        // sprite of the fighter, which are not those of its flips.
        let mut claw = Sprite::read(program, claw)?;
        claw.offset = (-place.0, -place.1);
        claw.attributes ^= (Sprite::read(program, fighter.pose.sprite)?.attributes & 3) << 5;
        // Shaking, it goes to the side that its own flip says, which in some poses is not that of the
        // fighter.
        let at = (fighter.pixel_x(), fighter.pixel_y());
        let place = Placement {
            flip: fighter.faces_right.into(),
            shift: fighter.shaking(),
            palette,
            wide: view.1,
            ..Placement::screen(at, view.0)
        };
        list.push(claw.draw(&fighter.pose, &place));
    }
    Ok(())
}

fn draw_shadow(
    program: &Program,
    (fighter, x): (&Fighter, i16),
    (camera, wide): (&Camera, bool),
    list: &mut Vec<Drawn>,
) -> Result<(), DataError> {
    let Some(shadow) = fighter.pose.shadow(program)? else { return Ok(()) };
    let sprite = Sprite::read(program, shadow.sprite)?;
    let placement = Placement {
        flip: fighter.faces_right.into(),
        wide,
        ..Placement::screen((x, Fighter::GROUND), (camera.x, camera.y))
    };
    list.push(sprite.draw(&shadow, &placement));
    Ok(())
}

pub(crate) fn draw_effect(
    program: &Program,
    (effect, palette): (&Effect, Option<u16>),
    at: (i16, i16),
    (camera, wide): ((i16, i16), bool),
    list: &mut Vec<Drawn>,
) -> Result<(), DataError> {
    let Some(pose) = effect.pose() else { return Ok(()) };
    let sprite = Sprite::read(program, pose.sprite)?;
    let placement = Placement {
        flip: effect.faces_right().into(),
        palette,
        wide,
        ..Placement::screen(at, camera)
    };
    list.push(sprite.draw(pose, &placement));
    Ok(())
}
