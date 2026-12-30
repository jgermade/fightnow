//! The stages of the training, which are of this project and not of any of the games. `tools/make_rooms.py` makes their
//! pictures.

use super::crowd;
use crate::{palette::Rgb, png::Picture, video::SCREEN};
use alloc::{borrow::Cow, vec::Vec};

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

/// The people of the square, one over another, each one with all their poses.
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
/// How wide the layer of the people is, as those that move with the players.
const WIDTH: usize = 896;

enum Layer {
    Still(Picture),
    /// What there is of the people to draw them, and how wide their layer is.
    People(Picture, usize),
}

/// Its pictures, ready to be seen.
pub(crate) struct Art {
    layers: Vec<(Layer, i32)>,
}

/// What is seen of it.
pub struct Scene<'a> {
    /// Each layer, with the column that is at the left of the picture.
    layers: Vec<(Cow<'a, Picture>, i32)>,
    top: i32,
}

impl Art {
    pub fn new(room: Room) -> Self {
        let read = |&(data, speed): &(&'static [u8], i32)| {
            let picture = Picture::read_any(data).ok()?;
            let is_people = data == PEOPLE;
            let layer =
                if is_people { Layer::People(picture, WIDTH) } else { Layer::Still(picture) };
            Some((layer, speed))
        };
        Self { layers: room.files().iter().filter_map(read).collect() }
    }

    /// From the column of the stage that is at the left of the picture, how wide it is, and how far up the view is.
    /// The people move with the `time`, in steps of the game.
    pub fn scene(&self, left: i32, width: usize, up: i32, time: u32) -> Scene<'_> {
        let half = width as i32 / 2;
        let layers = self.layers.iter().map(|(layer, speed)| {
            let picture = match layer {
                Layer::Still(picture) => Cow::Borrowed(picture),
                Layer::People(people, width) => {
                    Cow::Owned(crowd::draw(people, [*width, SCREEN.1 + OVER as usize], time))
                }
            };
            let moved = (left + half - MIDDLE) * speed / WHOLE;
            let middle = picture.width as i32 / 2;
            (picture, middle + moved - half)
        });
        Scene { layers: layers.collect(), top: OVER - up }
    }
}

impl Scene<'_> {
    /// The color of a place of the picture.
    pub fn pixel(&self, x: usize, y: usize) -> Rgb {
        let color = |(picture, left): &(Cow<'_, Picture>, i32)| {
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
            let scene = art.scene(384, 512, 0, 0);
            let speeds = room.files().iter().map(|(_, speed)| speed);
            for ((picture, _), speed) in scene.layers.iter().zip(speeds) {
                // As wide as the widest view, and all that it moves.
                assert!(picture.width as i32 >= 512 + 2 * 192 * speed / WHOLE);
                assert_eq!(picture.height as i32, SCREEN.1 as i32 + OVER);
                assert!(picture.colors.len() <= 256);
            }
            for (left, up) in [(192, 0), (576, 16), (384, 8)] {
                let scene = art.scene(left, 512, up, 0);
                let is_seen = |x, y| {
                    scene.layers.iter().any(|(picture, left)| {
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
        let seen = |time| art.scene(384, 512, 0, time).layers;
        let people = |time| seen(time)[2].0.clone().into_owned();
        assert_eq!(people(7), people(7));
        assert!((0..200).step_by(20).all(|time| people(time) != people(time + 20)));
        // The rest is still.
        assert!([0, 1, 3].iter().all(|layer| seen(0)[*layer].0 == seen(20)[*layer].0));
        // Nobody is cut at the top, and they do not stand where the players are.
        for time in (0..400).step_by(5) {
            let people = people(time);
            assert!(people.pens[..4 * WIDTH].iter().all(|pen| *pen == 0));
            assert!(people.pens[196 * WIDTH..].iter().all(|pen| *pen == 0));
        }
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
