//! Drawings between those that the fighters have, so that they move in every picture.
//!
//! The arcade shows each drawing for some pictures, and then the next one. As the next one is known, what is between
//! both can be made from them, without any delay: the points go [from one to the other](motion), and some
//! [limbs turn](joints). Where that is not good enough, the drawings change as in the arcade. Only the picture is different: the
//! fight never knows.

mod art;
mod body;
mod joints;
mod leg;
mod motion;

pub(crate) use art::Art;

use crate::{
    DataError,
    animation::Pose,
    checksum::crc32,
    fight::{Fight, Fighter},
    palette::Rgb,
    rom::RomSet,
    scene,
    sprite::Placement,
};
use alloc::{boxed::Box, collections::BTreeMap, rc::Rc, vec::Vec};
use body::Body;
use joints::{Borrowed, Limbs, Rest};
use motion::{Way, Work};

/// A drawing that is shown for longer waits, and moves to the next one only in its last pictures.
const LONGEST: u16 = 6;
/// How many pairs are remembered.
const MOST: usize = 400;
/// How many of the next drawings of each fighter are looked at before they are needed.
const AHEAD: usize = 12;

/// How many drawings between others are remembered.
const MOST_ARTS: usize = 500;

/// Two drawings.
type Key = [u32; 2];

/// What is known of two drawings.
enum Pair {
    Working(Box<(Work, Option<Limbs>)>),
    Known(Box<Found>),
    /// Nothing good.
    Cut,
}

/// What there is between two drawings.
struct Found {
    body: Moving,
    limbs: Option<Limbs>,
}

/// How the body goes from a drawing to the next one. The limbs can be apart.
enum Moving {
    Way(Way),
    /// It changes as in the arcade, because the way is not good.
    Cut(Way),
    Bends(Box<Body>),
}

impl Found {
    fn at(&self, progress: (i32, i32)) -> Art {
        let mut art = match &self.body {
            Moving::Way(way) => way.at(progress),
            Moving::Cut(way) => way.nearest(progress),
            Moving::Bends(body) => body.at(progress),
        };
        if let Some(limbs) = &self.limbs {
            let (part, all) = progress;
            limbs.put(&mut art, progress, |[one, other]| match &self.body {
                Moving::Way(_) => {
                    let between = |a: i32, b: i32| a + (b - a) * part / all;
                    (between(one.0, other.0), between(one.1, other.1))
                }
                // They are held where it is.
                Moving::Cut(_) => [one, other][usize::from(2 * part > all)],
                Moving::Bends(body) => body.held([one, other], progress),
            });
        }
        if matches!(self.body, Moving::Bends(_)) {
            art.tidy();
        }
        art
    }
}

/// What there is between the drawings that have been seen. It is found little by little, and the first times there can be nothing.
#[derive(Default)]
pub(crate) struct Betweens {
    pairs: BTreeMap<Key, (Pair, u32)>,
    /// Those that are not finished, in order.
    working: Vec<Key>,
    /// For each fighter, a pose and how many after it have been looked at.
    ahead: [(u32, usize); 2],
    /// What has been drawn: how much of the way of which pair, and when it was used.
    arts: BTreeMap<(Key, i32, i32), (Rc<Art>, u32)>,
    clock: u32,
}

/// The state is not worth anything: it can be found again.
impl Clone for Betweens {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl core::fmt::Debug for Betweens {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{} pairs, {} not finished", self.pairs.len(), self.working.len())
    }
}

/// How far a fighter is from a drawing to the next one: how many parts, and of how many.
fn progress(timer: u16, duration: u16) -> (i32, i32) {
    let all = duration.clamp(1, LONGEST);
    (all.saturating_sub(timer).into(), all.into())
}

impl Betweens {
    /// How many pairs have something between them, of how many.
    pub(crate) fn known(&self) -> [usize; 2] {
        let known = self.pairs.values().filter(|pair| matches!(pair.0, Pair::Known(_)));
        [known.count(), self.pairs.len()]
    }

    /// What each fighter looks like in this picture, if it is not one of their drawings.
    pub(crate) fn find(
        &mut self,
        rom: &RomSet,
        palettes: &[[Rgb; 16]],
        fight: &Fight,
    ) -> Result<[Option<Rc<Art>>; 2], DataError> {
        self.clock += 1;
        let colors = fight.other_palettes(&rom.program);
        let mut arts = [None, None];
        let fighters = [0, 1].map(|i| (&fight.fighters[i], colors[i]));
        let is_seen = |fighter: &Fighter| !fighter.absent && fighter.pose.sprite != 0;
        let mut wanted = Vec::new();
        for (i, one) in fighters.iter().enumerate().filter(|(_, one)| is_seen(one.0)) {
            let key = self.look(rom, palettes, *one, &one.0.pose)?;
            let Some(key) = key else { continue };
            let (part, all) = progress(one.0.timer, one.0.pose.duration);
            match &self.pairs[&key].0 {
                Pair::Known(pair) if part > 0 && one.0.timer > 0 => {
                    if self.arts.len() >= MOST_ARTS
                        && let Some(oldest) =
                            self.arts.iter().min_by_key(|(_, one)| one.1).map(|one| *one.0)
                    {
                        self.arts.remove(&oldest);
                    }
                    let draw = || (Rc::new(pair.at((part, all))), 0);
                    let art = self.arts.entry((key, part, all)).or_insert_with(draw);
                    art.1 = self.clock;
                    arts[i] = Some(art.0.clone());
                }
                Pair::Working(_) => wanted.push(key),
                _ => {}
            }
        }
        // Only a little for each picture: what is seen now, then what was left, and then what comes next.
        if let Some(key) = wanted.first().or(self.working.first()).copied() {
            self.work(key);
        } else {
            for (i, one) in fighters.iter().enumerate().filter(|(_, one)| is_seen(one.0)) {
                self.look_ahead(rom, palettes, i, *one)?;
            }
        }
        Ok(arts)
    }

    /// Does a part of the work of a pair.
    fn work(&mut self, key: Key) {
        let Some((pair, _)) = self.pairs.get_mut(&key) else {
            self.working.retain(|one| *one != key);
            return;
        };
        if let Pair::Working(work) = pair
            && !work.0.step()
        {
            return;
        }
        if let Pair::Working(work) = core::mem::replace(pair, Pair::Cut) {
            let (work, limbs) = *work;
            if let Some((way, is_good)) = work.finish()
                && (is_good || limbs.is_some())
            {
                *pair = {
                    let body = if is_good { Moving::Way(way) } else { Moving::Cut(way) };
                    Pair::Known(Box::new(Found { body, limbs }))
                };
            }
        }
        self.working.retain(|one| *one != key);
    }

    /// Looks at one more of the drawings that come after that of a fighter.
    fn look_ahead(
        &mut self,
        rom: &RomSet,
        palettes: &[[Rgb; 16]],
        player: usize,
        one: (&Fighter, Option<u16>),
    ) -> Result<(), DataError> {
        let ahead = &mut self.ahead[player];
        if ahead.0 != one.0.pose.address {
            *ahead = (one.0.pose.address, 0);
        }
        if ahead.1 >= AHEAD {
            return Ok(());
        }
        ahead.1 += 1;
        let mut pose = one.0.pose;
        for _ in 0..ahead.1 {
            pose = Pose::read(&rom.program, pose.next(&rom.program)?)?;
        }
        self.look(rom, palettes, one, &pose).map(|_| ())
    }

    /// Finds the pair of a pose and the next one, or starts to work in it.
    fn look(
        &mut self,
        rom: &RomSet,
        palettes: &[[Rgb; 16]],
        (fighter, palette): (&Fighter, Option<u16>),
        pose: &Pose,
    ) -> Result<Option<Key>, DataError> {
        let next = Pose::read(&rom.program, pose.next(&rom.program)?)?;
        if pose.sprite == 0 || next.sprite == 0 || pose.duration < 2 {
            return Ok(None);
        }
        if (next.sprite, next.flip) == (pose.sprite, pose.flip) {
            return Ok(None);
        }
        // What is in the hand would not move with it.
        if fighter.claw(&rom.program)?.is_some() {
            return Ok(None);
        }
        let draw = |pose: &Pose| {
            let sprite = scene::fighter_sprite(&rom.program, (fighter, palette), pose.sprite)?;
            let place = Placement { x: Art::ORIGIN, y: Art::ORIGIN, ..Placement::default() };
            Ok(Art::new(&rom.graphics, &sprite.compose(pose, &place)))
        };
        let arts = [draw(pose)?, draw(&next)?];
        let key = [0, 1].map(|i| {
            let art: &Art = &arts[i];
            let sizes = [art.left as u16, art.top as u16, art.width as u16];
            let bytes = sizes.iter().chain(&art.dots).flat_map(|value| value.to_le_bytes());
            crc32(&bytes.collect::<Vec<u8>>())
        });
        if let Some(pair) = self.pairs.get_mut(&key) {
            pair.1 = self.clock;
            return Ok(Some(key));
        }
        if self.pairs.len() >= MOST
            && let Some(oldest) = self.pairs.iter().min_by_key(|(_, pair)| pair.1).map(|one| *one.0)
        {
            self.pairs.remove(&oldest);
            self.working.retain(|one| *one != oldest);
        }
        let pair = match Art::together(&arts[0], &arts[1]) {
            Some(arts) => {
                let mut work = |arts, limbs| {
                    self.working.push(key);
                    let work = Work::new(arts, palettes.iter().flatten().copied().collect());
                    Pair::Working(Box::new((work, limbs)))
                };
                let borrow = |one: &Borrowed| {
                    let poses = fighter.poses(&rom.program, one.action, one.variant).ok()?;
                    let mut arts = poses.iter().filter(|pose| pose.sprite != 0).map(draw);
                    arts.find_map(|art| art.ok().filter(|art| one.is(art)))
                };
                match Limbs::find(&arts, borrow) {
                    Some((limbs, Rest::Bends(body))) => {
                        let (body, limbs) = (Moving::Bends(body), Some(limbs));
                        Pair::Known(Box::new(Found { body, limbs }))
                    }
                    Some((limbs, Rest::Moves(bodies))) => work(bodies, Some(limbs)),
                    None => work(arts, None),
                }
            }
            None => Pair::Cut,
        };
        self.pairs.insert(key, (pair, self.clock));
        Ok(Some(key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::{FLIP_X, Object, ObjectLayer, Stamp};
    use alloc::vec;

    #[test]
    fn a_drawing_moves_only_at_the_end_of_a_long_wait() {
        let all = |duration: u16| {
            (1..=duration).rev().map(|timer| progress(timer, duration).0).collect::<Vec<_>>()
        };
        assert_eq!(all(4), [0, 1, 2, 3]);
        assert_eq!(all(8), [0, 0, 0, 1, 2, 3, 4, 5]);
        assert_eq!(all(1), [0]);
        // One that waits for something else.
        assert_eq!(progress(300, 4), (0, 4));
    }

    #[test]
    fn a_drawing_is_put_as_its_objects_are() {
        // A tile with a different pen in each half.
        let mut graphics = vec![0; 0x80];
        graphics
            .iter_mut()
            .enumerate()
            .for_each(|(i, one)| *one = if i % 8 < 4 { 0 } else { 0xF0 });
        let object =
            |x: u16, y: u16, flip: u16| Object { x, y, code: 0, attributes: 0x0102 | flip };
        let art = Art::new(&graphics, &[object(Art::ORIGIN + 8, Art::ORIGIN - 16, 0)]);
        let hidden = object(0, 0, 0);
        for (is_mirrored, x, flip) in [(false, 108, 0), (true, 100 - 8 - 32, FLIP_X)] {
            let stamp = Stamp { objects: 0..1, art: &art, at: (100, 100), is_mirrored };
            let layer = ObjectLayer::with_stamps(&graphics, &[hidden], None, None, &[stamp]);
            let other = ObjectLayer::new(&graphics, &[object(x, 84, flip)]);
            let places = (0..512 * 256).map(|i| (i % 512, i / 512));
            assert!(places.clone().any(|(x, y)| other.get(x, y).is_some()));
            assert!(
                places.clone().all(|(x, y)| layer.get(x, y) == other.get(x, y)),
                "{is_mirrored}"
            );
        }
    }
}
