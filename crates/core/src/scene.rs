//! Everything that is drawn with sprites, in the order of the original (`0x7EA1E`).

use crate::{
    DataError,
    fight::{Camera, Effect, Fight, Fighter, Layer, effects::STAGE_PLACES},
    hud::Hud,
    rom::Program,
    sprite::{Placement, Sprite},
    stage::Stage,
    video::Object,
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
        let mut front = hud.messages(program)?;
        let camera = &fight.camera;
        // The marks of the points and what the stage has in front are together.
        let tallies = hud.tallies(program)?;
        let over = |place: u8| place >= STAGE_PLACES.end;
        front.extend(tallies.iter().filter(|(place, _)| over(*place)).flat_map(|(_, it)| it));
        front.extend(stage.objects(program, true)?);
        front.extend(tallies.iter().filter(|(place, _)| !over(*place)).flat_map(|(_, it)| it));

        let effects = |list: &mut Vec<Object>, layer, places: Range<u8>| {
            let effects = fight.effects().rev();
            let mut effects =
                effects.filter(|(place, effect)| effect.layer() == layer && places.contains(place));
            effects.try_for_each(|(_, effect)| draw_effect(program, effect, camera, list))
        };
        if let Some((place, winner)) = hud.winner(program)? {
            effects(&mut front, Layer::Front, place..u8::MAX)?;
            front.extend(winner);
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
            draw_fighter(program, fighter, &camera, &mut back)?;
        }
        for fighter in &fight.fighters {
            draw_shadow(program, fighter, camera, &mut back)?;
        }
        effects(&mut back, Layer::Back, 0..u8::MAX)?;
        back.extend(stage.objects(program, false)?);
        let board = hud.board().iter().filter(|object| object.code != 0).copied().collect();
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
    camera: &Camera,
    list: &mut Vec<Object>,
) -> Result<(), DataError> {
    let sprite = Sprite::read(program, fighter.pose.sprite)?;
    let at = (fighter.drawn_x(), fighter.pixel_y());
    let placement = Placement {
        flip: fighter.faces_right.into(),
        ..Placement::screen(at, (camera.x, camera.y))
    };
    list.extend(sprite.compose(&fighter.pose, &placement));
    Ok(())
}

fn draw_shadow(
    program: &Program,
    fighter: &Fighter,
    camera: &Camera,
    list: &mut Vec<Object>,
) -> Result<(), DataError> {
    let Some(shadow) = fighter.pose.shadow(program)? else { return Ok(()) };
    let sprite = Sprite::read(program, shadow.sprite)?;
    let placement = Placement {
        flip: fighter.faces_right.into(),
        ..Placement::screen((fighter.pixel_x(), Fighter::GROUND), (camera.x, camera.y))
    };
    list.extend(sprite.compose(&shadow, &placement));
    Ok(())
}

fn draw_effect(
    program: &Program,
    effect: &Effect,
    camera: &Camera,
    list: &mut Vec<Object>,
) -> Result<(), DataError> {
    let Some(pose) = effect.pose() else { return Ok(()) };
    let sprite = Sprite::read(program, pose.sprite)?;
    let placement = Placement {
        flip: effect.faces_right().into(),
        palette: effect.palette(),
        ..Placement::screen((effect.pixel_x(), effect.pixel_y()), (camera.x, camera.y))
    };
    list.extend(sprite.compose(pose, &placement));
    Ok(())
}
