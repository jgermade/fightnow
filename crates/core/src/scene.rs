//! Everything that is drawn with sprites, in the order of the original (`0x7EA1E`).

use crate::{
    DataError,
    fight::{Camera, Effect, Fight, Fighter, Layer, effects::STAGE_END},
    hud::Hud,
    rom::Program,
    sprite::{Placement, Sprite},
    stage::Stage,
    video::{Object, SCREEN, WIDE_SCREEN},
};
use alloc::vec::Vec;
use core::ops::Range;

/// Palette of the fireballs that come out red.
const RED_FIREBALL: u16 = 15;

/// The parts of the object list, from front to back. Objects go before those that they cover.
pub struct Scene {
    /// Scores, bars, clock and texts. They have a fixed place in the list.
    pub board: Vec<Object>,
    /// The other messages, and what is seen in front of the players.
    pub front: Vec<Object>,
    /// The players, and the rest.
    pub back: Vec<Object>,
}

impl Scene {
    /// Draws the state of a fight.
    pub fn new(
        program: &Program,
        fight: &Fight,
        stage: &Stage,
        hud: &Hud,
    ) -> Result<Self, DataError> {
        Self::build(program, (fight, stage, hud), None)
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
        Self::build(program, (fight, stage, hud), Some(left))
    }

    fn build(
        program: &Program,
        (fight, stage, hud): (&Fight, &Stage, &Hud),
        left: Option<i32>,
    ) -> Result<Self, DataError> {
        let wide = left.is_some();
        let margin = (WIDE_SCREEN.0 - SCREEN.0) as i32 / 2;
        let shift = left.map_or(0, |left| left + margin) as i16;
        let fixed = |object: Object| Object { x: object.x.wrapping_add_signed(shift), ..object };
        let fixed_all = |list: Vec<Object>| list.into_iter().map(fixed);
        let props = |in_front| {
            if wide {
                stage.wide_objects(program, in_front)
            } else {
                stage.objects(program, in_front)
            }
        };
        let mut front: Vec<_> = fixed_all(hud.messages(program)?).collect();
        let camera = &fight.camera;
        // The marks of the points and what the stage has in front are together.
        let tallies: Vec<(u8, Vec<_>)> = hud
            .tallies(program)?
            .into_iter()
            .map(|(place, list)| (place, fixed_all(list).collect()))
            .collect();
        let over = |place: u8| place >= STAGE_END;
        front.extend(tallies.iter().filter(|(place, _)| over(*place)).flat_map(|(_, it)| it));
        front.extend(props(true)?);
        front.extend(tallies.iter().filter(|(place, _)| !over(*place)).flat_map(|(_, it)| it));

        let effects = |list: &mut Vec<Object>, layer, places: Range<u8>| {
            let effects = fight.effects().rev();
            let mut effects =
                effects.filter(|(place, effect)| effect.layer() == layer && places.contains(place));
            effects.try_for_each(|(_, effect)| {
                let x = match effect.line() {
                    None => Some(effect.pixel_x()),
                    Some((line, seen)) => stage.on_line(effect.pixel_x(), line, seen, wide),
                };
                let Some(x) = x else { return Ok(()) };
                draw_effect(program, effect, x, (camera, wide), list)
            })
        };
        if let Some((place, winner)) = hud.winner(program)? {
            effects(&mut front, Layer::Front, place..u8::MAX)?;
            front.extend(fixed_all(winner));
            effects(&mut front, Layer::Front, 0..place)?;
        } else {
            effects(&mut front, Layer::Front, 0..u8::MAX)?;
        }

        let mut back = Vec::new();
        for projectile in fight.projectiles().filter(|projectile| projectile.is_visible()) {
            let sprite = Sprite::read(program, projectile.pose.sprite)?;
            let at = (projectile.pixel_x(), projectile.pixel_y());
            let placement = Placement {
                flip: projectile.faces_right.into(),
                palette: projectile.red.then_some(RED_FIREBALL),
                wide,
                ..Placement::screen(at, (camera.x, camera.y))
            };
            back.extend(sprite.compose(&projectile.pose, &placement));
        }
        let order = if fight.first_in_front() { [0, 1] } else { [1, 0] };
        for player in order {
            effects(&mut back, Layer::Player(player), 0..u8::MAX)?;
            let fighter = &fight.fighters[player];
            // When the ground shakes, those in the air do not.
            let shake = if fighter.airborne { fight.shake_height() } else { 0 };
            let camera = Camera { y: camera.y - shake, ..*camera };
            draw_fighter(program, fighter, (&camera, wide), &mut back)?;
        }
        for fighter in &fight.fighters {
            draw_shadow(program, fighter, (camera, wide), &mut back)?;
        }
        effects(&mut back, Layer::Back, 0..u8::MAX)?;
        for one in fight.crates().rev().filter(|one| one.is_visible(wide)) {
            let sprite = Sprite::read(program, one.pose.sprite)?;
            let placement = Placement {
                flip: one.faces_right().into(),
                wide,
                ..Placement::screen(one.position(), (camera.x, camera.y))
            };
            back.extend(sprite.compose(&one.pose, &placement));
        }
        // The stage has its own places among these.
        effects(&mut back, Layer::Stage, STAGE_END..u8::MAX)?;
        back.extend(props(false)?);
        effects(&mut back, Layer::Stage, 0..STAGE_END)?;
        let board = hud.board().iter().filter(|object| object.code != 0);
        let board = board.copied().map(fixed).collect();
        Ok(Self { board, front, back })
    }

    /// All of it, in order.
    pub fn objects(self) -> Vec<Object> {
        let Self { mut board, front, back } = self;
        board.extend(front);
        board.extend(back);
        board
    }
}

fn draw_fighter(
    program: &Program,
    fighter: &Fighter,
    (camera, wide): (&Camera, bool),
    list: &mut Vec<Object>,
) -> Result<(), DataError> {
    let sprite = Sprite::read(program, fighter.pose.sprite)?;
    let at = (fighter.drawn_x(), fighter.pixel_y());
    let placement = Placement {
        flip: fighter.faces_right.into(),
        wide,
        ..Placement::screen(at, (camera.x, camera.y))
    };
    list.extend(sprite.compose(&fighter.pose, &placement));
    Ok(())
}

fn draw_shadow(
    program: &Program,
    fighter: &Fighter,
    (camera, wide): (&Camera, bool),
    list: &mut Vec<Object>,
) -> Result<(), DataError> {
    let Some(shadow) = fighter.pose.shadow(program)? else { return Ok(()) };
    let sprite = Sprite::read(program, shadow.sprite)?;
    let placement = Placement {
        flip: fighter.faces_right.into(),
        wide,
        ..Placement::screen((fighter.pixel_x(), Fighter::GROUND), (camera.x, camera.y))
    };
    list.extend(sprite.compose(&shadow, &placement));
    Ok(())
}

fn draw_effect(
    program: &Program,
    effect: &Effect,
    x: i16,
    (camera, wide): (&Camera, bool),
    list: &mut Vec<Object>,
) -> Result<(), DataError> {
    let Some(pose) = effect.pose() else { return Ok(()) };
    let sprite = Sprite::read(program, pose.sprite)?;
    let placement = Placement {
        flip: effect.faces_right().into(),
        palette: effect.palette(),
        wide,
        ..Placement::screen((x, effect.pixel_y()), (camera.x, camera.y))
    };
    list.extend(sprite.compose(pose, &placement));
    Ok(())
}
