//! Compares what is seen of a fight of *Street Fighter Alpha 3* with the objects that the game leaves for the hardware.

use super::{hud, signs, steps};
use fightnow_core::{
    alpha::{
        AlphaSet,
        fight::{Cover, Fight, Random},
        scene,
        stage::{Mode, Stage},
    },
    video::{Object, SCREEN},
};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// What `tools/mame/alpha_steps.lua` writes for each step with `FN_WHOLE`: the picture, the memory from `0xFF8000`, the list of
/// objects and their colors.
const PICTURE: usize = 4;
const MEMORY: usize = 0x8000;
const LIST: usize = 0x2000;
const RECORD: usize = PICTURE + MEMORY + LIST + 0x400;
const OWN_LIST: usize = PICTURE + MEMORY;

pub(super) struct Dump<'a>(&'a [u8]);

impl<'a> Dump<'a> {
    pub(super) fn all(dump: &'a [u8]) -> Result<Vec<Self>, String> {
        if dump.is_empty() || !dump.len().is_multiple_of(RECORD) {
            return Err("not a dump made with FN_WHOLE and tools/mame/alpha_steps.lua".into());
        }
        Ok(dump.chunks_exact(RECORD).map(Self).collect())
    }

    /// What the comparison of the steps needs.
    fn part(&self) -> Vec<u8> {
        steps::part_of(&self.0[..PICTURE], &self.0[PICTURE..][..MEMORY])
    }

    pub(super) fn picture(&self) -> u16 {
        self.word(2)
    }

    pub(super) fn byte(&self, at: usize) -> u8 {
        self.0[PICTURE + at]
    }

    /// What the game asks the sound board for from another dump to this one.
    pub(super) fn asks(&self, before: &Self) -> Vec<&'a [u8]> {
        let [mut place, end] = [before, self].map(|one| one.low(Sounds::NEXT) as usize);
        let mut asks = Vec::new();
        while place != end {
            asks.push(&self.0[Sounds::QUEUE + place..][..12]);
            place = (place + 0x10) & 0xFF0;
        }
        asks
    }

    fn word(&self, at: usize) -> u16 {
        u16::from_be_bytes([self.0[at], self.0[at + 1]])
    }

    pub(super) fn low(&self, at: usize) -> i16 {
        self.word(PICTURE + at) as i16
    }

    /// The fights of a match are still going on, and not the screens that come after them. In a match of two players, who won goes on
    /// against the computer.
    pub(super) fn is_same_match(&self, first: &Self) -> bool {
        const IS_OVER: u8 = 8;
        self.byte(9) != IS_OVER && self.byte(0x110) == first.byte(0x110)
    }

    /// The colors that the game has left for one of the palettes of the hardware.
    pub(super) fn palette(&self, number: usize) -> [u16; 16] {
        let from = OWN_LIST + LIST + 32 * number;
        core::array::from_fn(|color| self.word(from + 2 * color))
    }

    pub(super) fn objects(&self) -> Vec<Object> {
        const END: u16 = 0x8000;
        (OWN_LIST..OWN_LIST + LIST)
            .step_by(8)
            .map(|at| [0, 2, 4, 6].map(|word| self.word(at + word)))
            .take_while(|[_, y, ..]| y & END == 0)
            .map(|[x, y, code, attributes]| Object { x, y, code, attributes })
            .collect()
    }
}

/// The sounds that are not the same, by what the players were doing.
#[derive(Default)]
struct Sounds {
    same: usize,
    others: BTreeMap<String, usize>,
}

impl Sounds {
    /// Where the game leaves what it asks for, 16 bytes each time, and the place for the next one.
    const QUEUE: usize = PICTURE + 0x5E80;
    const NEXT: usize = 0x6E80;
    /// From the left to the right.
    const PAN: usize = 6;

    fn compare(&mut self, before: &Dump, after: &Dump, fight: &Fight) {
        let mut ours: Vec<_> = fight.sounds.iter().map(|one| one.bytes()).collect();
        let doing = |side: usize| {
            let at = PICTURE + 0x400 * (side + 1);
            format!(
                "{} #{:x} {:02x?} from {:02x?}",
                after.0[at + 0x102],
                after.0[at + 0xAA],
                &after.0[at + 4..at + 8],
                &before.0[at + 4..at + 8]
            )
        };
        // They may move a bit more in the same step after it has sounded.
        let is_same = |ours: &[u8], theirs: &[u8]| {
            let [a, b] = [ours, theirs].map(|one| (one[Self::PAN], [&one[..6], &one[7..]]));
            a.0.abs_diff(b.0) <= 1 && a.1 == b.1
        };
        for theirs in after.asks(before) {
            if let Some(at) = ours.iter().position(|one| is_same(one, theirs)) {
                ours.remove(at);
                self.same += 1;
                continue;
            }
            self.add("missing", theirs, doing);
        }
        for one in ours {
            self.add("extra", &one, doing);
        }
    }

    fn add(&mut self, what: &str, order: &[u8], doing: impl Fn(usize) -> String) {
        let sound = u16::from_be_bytes([order[2], order[3]]);
        let key = format!("{what} {sound:x} {order:02x?}: {} | {}", doing(0), doing(1));
        *self.others.entry(key).or_default() += 1;
    }

    fn report(&self) -> String {
        let others: Vec<_> =
            self.others.iter().map(|(what, times)| format!("\n  {times} {what}")).collect();
        format!(", {} sounds, and {} others:{}", self.same, others.len(), others.concat())
    }
}

/// Follows how the players come in.
pub fn check_intros(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    let mut records = Dump::all(dump)?;
    // What the first step of a round does is seen twice, once in the middle of it.
    if records.len() > 1 {
        records.remove(1);
    }
    compare(set, &records, steps::follow_intros, true)
}

/// The rays that cover the stage after some of the last blows.
fn compare_burst(seen: &Dump, kind: u8, colors: &[u16]) -> Result<(), String> {
    const KIND: usize = 0x12B;
    const PALETTE: usize = 30;
    // They do not start until the next step.
    if seen.byte(0x124) == 0x90 {
        return Ok(());
    }
    if seen.byte(KIND) != kind {
        return Err(format!("picture {}: rays {kind}, not {}", seen.picture(), seen.byte(KIND)));
    }
    let [ours, theirs] = [&colors[16 * PALETTE..][..16], &seen.palette(PALETTE)];
    if ours.iter().zip(theirs).any(|(a, b)| (a ^ b) & 0xFFF != 0) {
        return Err(format!("picture {}: rays of {ours:x?}, not {theirs:x?}", seen.picture()));
    }
    Ok(())
}

/// What follows the steps of a dump, and tells each one.
type Follow = fn(
    &AlphaSet,
    &[u8],
    &mut dyn FnMut(usize, &mut Fight) -> Result<(), String>,
) -> Result<String, String>;

/// Follows the fight of a dump.
pub fn check(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    /// From where the players can move.
    const STARTS: u16 = 2500;
    let records: Vec<_> =
        Dump::all(dump)?.into_iter().skip_while(|one| one.picture() < STARTS).collect();
    compare(set, &records, steps::follow, false)
}

fn compare(
    set: &AlphaSet,
    records: &[Dump],
    follow: Follow,
    comes_in: bool,
) -> Result<String, String> {
    let error = |e: fightnow_core::DataError| e.to_string();
    let program = &set.program;
    let [first, ..] = records else { return Err("it ends too soon".into()) };
    let parts: Vec<u8> = records.iter().flat_map(Dump::part).collect();
    let number = (first.low(0x100) / 2) as u8;
    let mut stage: Option<Stage> = None;
    let mut found = 0;
    let mut lost = 0;
    let mut places = BTreeMap::new();
    /// Those of both players.
    const PALETTES: usize = 10;
    let mut painted = BTreeMap::new();
    let mut unseen = BTreeMap::new();
    /// Where the colors are then.
    const WHITE: u16 = 0x9280;
    let mut whites = BTreeMap::new();
    let mut report = String::new();
    /// How many effects that are not in their places are told.
    const MOST_LOST: usize = 4;
    let mut sounds = Sounds::default();
    let result = follow(set, &parts, &mut |index, fight| {
        let seen = &records[index];
        let is_first = stage.is_none();
        if is_first {
            fight.come_to(number, false);
            stage = Some(
                Stage::new(program, number, Mode::Versus, true, &fight.view, &mut Random(0))
                    .map_err(error)?,
            );
        }
        let Some(stage) = &mut stage else { return Ok(()) };
        // Only what moves the players matters here.
        stage.things = Default::default();
        stage.place_floor(number, seen.low(0x290), seen.low(0x294));
        stage.shaken = seen.low(0x14E);
        let before = &records[index - 1];
        sounds.compare(before, seen, fight);
        // Whether the picture is all white, or the next one.
        let theirs = [0x48, 0x20].map(|at| seen.word(PICTURE + at) == WHITE);
        let ours = [fight.white.is_new, fight.white.stays];
        if ours != theirs {
            whites.entry((ours, theirs)).or_insert((0, seen.word(2))).0 += 1;
        }
        // The meters are filling while they come in.
        if !comes_in {
            hud::compare_seen(before, seen, &fight.hud)?;
        }
        signs::compare_calls(before, seen, fight)?;
        const PLACES: usize = 0x3000;
        const SIZE: usize = 0x80;
        let taken = fight.effects.taken();
        let is_free = |place: usize| seen.low(PLACES + SIZE * place) == 0;
        let is_same = (0..taken.len()).all(|place| is_free(place) != taken[place]);
        if is_same && (is_first || !taken.contains(&true)) {
            const NEXT: usize = 0x6E8A;
            const COUNT: usize = 0x6EB9;
            let first = seen.word(PICTURE + NEXT) as usize & 0x7FFF;
            let count = usize::from(seen.byte(COUNT));
            let place = |at: usize| {
                (seen.word(PICTURE + first + 2 * at) as usize & 0x7FFF).wrapping_sub(PLACES) / SIZE
            };
            let free: Vec<_> =
                (0..count).rev().map(place).filter(|place| *place < taken.len()).collect();
            let at = |place: usize| {
                [0x12, 0x16, 0x42]
                    .map(|part| i32::from(seen.low(PLACES + SIZE * place + part) as u16))
            };
            if free.len() == taken.iter().filter(|one| !*one).count() {
                fight.effects.follow_on(
                    free.into_iter().map(|one| one as u8).collect(),
                    core::array::from_fn(at),
                );
            }
        }
        // The places of what is only seen for a while: which ones are taken only in the game.
        for (place, taken) in fight.effects.taken().into_iter().enumerate() {
            let at = PLACES + SIZE * place;
            let theirs = seen.low(at) != 0;
            let is_new = before.low(at) == 0 || before.low(at + 2) != seen.low(at + 2);
            if theirs != taken && (is_new || !theirs) {
                let who = [seen.low(0x4AA), seen.low(0x8AA)];
                *places.entry((theirs, seen.low(at + 2) as u16, who)).or_insert(0) += 1;
            }
        }
        // The colors of the players change with what happens to them.
        let ours = scene::colors(program, fight, stage).map_err(error)?;
        for (number, palette) in ours.chunks_exact(16).take(PALETTES).enumerate() {
            let has_same =
                palette.iter().zip(seen.palette(number)).all(|(a, b)| (a ^ b) & 0xFFF == 0);
            if !has_same {
                let at = PICTURE + 0x400 * (number / 5 + 1);
                let what = [0x102, 0x2A0, 0x2AE, 0x2AD].map(|one| seen.0[at + one]);
                painted.entry((number, what)).or_insert((0, seen.word(2))).0 += 1;
            }
        }
        if let Some(Cover::Burst(kind)) = fight.cover() {
            compare_burst(seen, kind, &ours)?;
        }
        let theirs = seen.objects();
        if theirs.is_empty() {
            // The game does not draw every step.
            return Ok(());
        }
        let mut from = 0;
        let mut left = theirs.clone();
        for piece in scene::pieces(program, fight, stage).map_err(error)? {
            let own = piece.compose(program, stage).map_err(error)?;
            if own.is_empty() {
                continue;
            }
            left.retain(|one| !own.contains(one));
            // The game does not always list what is out of the picture, which is not seen anyway.
            if own.iter().all(is_outside)
                && !theirs[from..].windows(own.len()).any(|some| some == own)
            {
                continue;
            }
            // What is only seen for a while may be in another place, because the game shares the places between more
            // kinds of things and its random numbers.
            const EFFECTS: core::ops::Range<u32> = 0x2E_50A0..0x2F_0000;
            // The friend of *Dhalsim*, and what *Cody* leaves when he comes in: they started before the first step here, so
            // they may be in another picture.
            const BEFORE: [core::ops::Range<u32>; 2] = [0x21_AF00..0x21_BA00, 0x27_D800..0x27_DE00];
            /// And what flies over the rays of a last blow, a step sooner or later.
            /// And the sparks of *Rose*, which start in the fractions of what was in their place before.
            const SPARKS: core::ops::Range<u32> = 0x1C_8700..0x1C_9300;
            const FLIES: core::ops::Range<u32> = 0x2F_4000..0x30_4000;
            let is_effect = EFFECTS.contains(&piece.sprite)
                || FLIES.contains(&piece.sprite)
                || SPARKS.contains(&piece.sprite)
                || BEFORE.iter().any(|some| some.contains(&piece.sprite));
            if (is_effect || comes_in) && !theirs[from..].windows(own.len()).any(|some| some == own)
            {
                lost += 1;
                if lost <= MOST_LOST {
                    let near = theirs.iter().filter(|one| one.code == own[0].code);
                    writeln!(
                        report,
                        "picture {}: {piece:x?}\n    it starts with {:x?}, and there is {:x?}",
                        seen.word(2),
                        own[0],
                        near.collect::<Vec<_>>()
                    )
                    .map_err(|e| e.to_string())?;
                }
                continue;
            }
            let Some(at) = theirs[from..].windows(own.len()).position(|some| some == own) else {
                let near: Vec<_> = theirs.iter().filter(|one| one.code == own[0].code).collect();
                return Err(format!(
                    "picture {}: {piece:x?}\n  it starts with {:x?}, and there is {near:x?}",
                    seen.word(2),
                    own[0]
                ));
            };
            from += at + own.len();
            found += 1;
        }
        // What the original draws and we do not. The things of the stage are there too, because they are not moved here.
        const PALETTE: u16 = 0x1F;
        const PART: u16 = 0x6000;
        let bars = [fight.hud.list(false), fight.hud.list(true)].concat();
        left.retain(|one| !bars.contains(one));
        for one in left {
            let palette = usize::from(one.attributes & PALETTE);
            let who = [0x502, 0x902].map(|at| seen.0[PICTURE + at]);
            let what = (one.y & PART, palette, who);
            unseen.entry(what).or_insert((0, seen.word(2), one)).0 += 1;
        }
        Ok(())
    })?;
    Ok(format!(
        "{result}, and {found} things in their places and {lost} effects that are not{}\n{report}",
        sounds.report()
    ) + &places
        .iter()
        .map(|(what, count)| format!("place {what:x?} {count}\n"))
        .collect::<String>()
        + &whites
            .into_iter()
            .map(|((ours, theirs), (count, first))| {
                format!(
                    "\nwhite now and later {ours:?}, and {theirs:?} in MAME, {count} times, first in picture {first}"
                )
            })
            .collect::<String>()
        + &painted
            .iter()
            .map(|(what, (count, picture))| {
                format!("palette {what:x?} {count} times, first in picture {picture}\n")
            })
            .collect::<String>()
        + &unseen
            .iter()
            .map(|(what, (count, picture, one))| {
                format!("unseen {what:x?} {count} times, first in picture {picture}: {one:x?}\n")
            })
            .collect::<String>())
}

/// Whether nothing of it is in the picture, to the sides.
fn is_outside(object: &Object) -> bool {
    const LEFT: i16 = 0x40;
    const POSITION: u16 = 0x3FF;
    const SIGN: i16 = 0x200;
    let x = (((object.x & POSITION) as i16) ^ SIGN) - SIGN;
    let right = x + 16 * object.columns() as i16;
    right <= LEFT || x >= LEFT + SCREEN.0 as i16
}
