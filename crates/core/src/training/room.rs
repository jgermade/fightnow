//! The stages of the training, which are of this project and not of any of the games. `tools/make_rooms.py` makes their
//! pictures.

use crate::{palette::Rgb, png::Picture, video::SCREEN};
use alloc::{vec, vec::Vec};

/// One of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Room {
    /// The dojo, with a garden and some mountains behind it.
    Dojo,
    /// An old factory with a ring. It has marks on the floor.
    Gym,
    /// The square of a city, with people who look. It has the same marks.
    Square,
}

macro_rules! art {
    ($name:literal) => {
        include_bytes!(concat!("../../assets/rooms/", $name, ".png"))
    };
}

/// The people of the square, in all their poses.
const PEOPLE: &[u8] = art!("square-people");

impl Room {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::Dojo, Self::Gym, Self::Square];

    /// Its layers from back to front, with how much they move for each 20 columns of the view.
    fn files(self) -> &'static [(&'static [u8], i32)] {
        match self {
            Self::Dojo => &[
                (art!("dojo-mountains"), 3),
                (art!("dojo-garden"), 8),
                (art!("dojo-dojo"), 16),
                (art!("dojo-floor"), 20),
            ],
            Self::Gym => &[
                (art!("gym-wall"), 10),
                (art!("gym-floor"), 20),
                (art!("gym-things"), 10),
                (art!("gym-columns"), 20),
            ],
            Self::Square => &[
                (art!("square-city"), 10),
                (art!("square-floor"), 20),
                (PEOPLE, 18),
                (art!("square-things"), 20),
            ],
        }
    }
}

/// A layer moves as much as the view if it has this speed.
const WHOLE: i32 = 20;
/// The middle of the stages, in every game.
const MIDDLE: i32 = 640;
/// Rows of the pictures over what is seen when the view is not up.
const OVER: i32 = 16;

/// The people who look are drawn in this many ways, one after another, each one for some pictures.
const POSES: usize = 16;
const EACH_POSE: u32 = 5;
/// The first row of the room that they have.
const PEOPLE_TOP: usize = 88;

/// Its pictures, ready to be seen.
pub(crate) struct Art {
    /// Each layer has one picture, or several if it moves.
    layers: Vec<(Vec<Picture>, i32)>,
}

/// What is seen of it.
pub struct Scene<'a> {
    /// Each layer, with the column that is at the left of the picture.
    layers: Vec<(&'a Picture, i32)>,
    top: i32,
}

impl Art {
    pub fn new(room: Room) -> Self {
        let read = |&(data, speed): &(&'static [u8], i32)| {
            let picture = Picture::read_any(data).ok()?;
            let poses = if data == PEOPLE { poses(&picture) } else { vec![picture] };
            Some((poses, speed))
        };
        Self { layers: room.files().iter().filter_map(read).collect() }
    }

    /// From the column of the stage that is at the left of the picture, how wide it is, and how far up the view is.
    /// The people move with the `time`, in steps of the game.
    pub fn scene(&self, left: i32, width: usize, up: i32, time: u32) -> Scene<'_> {
        let half = width as i32 / 2;
        let layers = self.layers.iter().map(|(poses, speed)| {
            let picture = &poses[(time / EACH_POSE) as usize % poses.len()];
            let moved = (left + half - MIDDLE) * speed / WHOLE;
            (picture, picture.width as i32 / 2 + moved - half)
        });
        Scene { layers: layers.collect(), top: OVER - up }
    }
}

/// Each of the ways in which the people are drawn, from the picture that has them one over another.
fn poses(sheet: &Picture) -> Vec<Picture> {
    let each = sheet.pens.len() / POSES;
    let all = sheet.pens.chunks_exact(each.max(1)).take(POSES).map(|own| {
        let mut pens = vec![0; sheet.width * PEOPLE_TOP];
        pens.extend_from_slice(own);
        pens.resize(sheet.width * (SCREEN.1 + OVER as usize), 0);
        Picture {
            width: sheet.width,
            height: SCREEN.1 + OVER as usize,
            colors: sheet.colors.clone(),
            pens,
        }
    });
    all.collect()
}

impl Scene<'_> {
    /// The color of a place of the picture.
    pub fn pixel(&self, x: usize, y: usize) -> Rgb {
        let color = |&(picture, left): &(&Picture, i32)| {
            let column = (left + x as i32).clamp(0, picture.width as i32 - 1) as usize;
            let row = (self.top + y as i32).clamp(0, picture.height as i32 - 1) as usize;
            // The first one is nothing.
            let pen = picture.pens[row * picture.width + column];
            (pen != 0).then(|| picture.colors.get(usize::from(pen)).copied()).flatten()
        };
        self.layers.iter().rev().find_map(color).unwrap_or_default()
    }
}

const _: () = assert!(SCREEN.1 == 224);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rooms_have_something_everywhere() {
        for room in Room::ALL {
            let art = Art::new(room);
            assert_eq!(art.layers.len(), room.files().len());
            let all = art
                .layers
                .iter()
                .flat_map(|(poses, speed)| poses.iter().map(move |picture| (picture, speed)));
            for (picture, speed) in all {
                // As wide as the widest view, and all that it moves.
                assert!(picture.width as i32 >= 512 + 2 * 192 * speed / WHOLE);
                assert_eq!(picture.height as i32, SCREEN.1 as i32 + OVER);
                assert!(picture.colors.len() <= 256);
            }
            for (left, up) in [(192, 0), (576, 16), (384, 8)] {
                let scene = art.scene(left, 512, up, 0);
                let is_seen = |x, y| {
                    scene.layers.iter().any(|&(picture, left)| {
                        let row = (scene.top + y) as usize * picture.width;
                        picture.pens[row + (left + x) as usize] != 0
                    })
                };
                assert!((0..512).all(|x| (0..224).all(|y| is_seen(x, y))));
            }
        }
    }

    #[test]
    fn the_people_of_the_square_move() {
        let art = Art::new(Room::Square);
        let people = |time| art.scene(384, 512, 0, time).layers[2].0;
        let steps = POSES as u32 * EACH_POSE;
        assert_eq!(people(0), people(steps));
        assert!(
            (0..steps)
                .step_by(EACH_POSE as usize)
                .all(|one| people(one) != people(one + EACH_POSE))
        );
        // The rest is still.
        let others = |time| {
            let scene = art.scene(384, 512, 0, time);
            [0, 1, 3].map(|layer| scene.layers[layer].0 as *const Picture)
        };
        assert_eq!(others(0), others(EACH_POSE));
        // Everybody has somewhere to go up to.
        assert!(people(0).pens[..4 * people(0).width].iter().all(|pen| *pen == 0));
    }

    #[test]
    fn what_is_far_moves_less() {
        let art = Art::new(Room::Dojo);
        let lefts = |left| -> Vec<_> {
            art.scene(left, SCREEN.0, 0, 0).layers.iter().map(|(_, left)| *left).collect()
        };
        assert_eq!(lefts(448), [256; 4]);
        assert_eq!(lefts(548), [271, 296, 336, 356]);
    }
}
