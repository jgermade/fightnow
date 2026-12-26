//! Compares what is seen of a fight of *Street Fighter Alpha 3* with the objects that the game leaves for the hardware.

use super::steps;
use fightnow_core::{
    alpha::{
        AlphaSet,
        fight::Random,
        scene,
        stage::{Mode, Stage},
    },
    video::Object,
};

/// What `tools/mame/alpha_steps.lua` writes for each step with `FN_WHOLE`: the picture, the memory from `0xFF8000`, the list of
/// objects and their colors.
const PICTURE: usize = 4;
const MEMORY: usize = 0x8000;
const LIST: usize = 0x2000;
const RECORD: usize = PICTURE + MEMORY + LIST + 0x400;
const OWN_LIST: usize = PICTURE + MEMORY;

struct Dump<'a>(&'a [u8]);

impl Dump<'_> {
    fn word(&self, at: usize) -> u16 {
        u16::from_be_bytes([self.0[at], self.0[at + 1]])
    }

    fn low(&self, at: usize) -> i16 {
        self.word(PICTURE + at) as i16
    }

    fn objects(&self) -> Vec<Object> {
        const END: u16 = 0x8000;
        (OWN_LIST..OWN_LIST + LIST)
            .step_by(8)
            .map(|at| [0, 2, 4, 6].map(|word| self.word(at + word)))
            .take_while(|[_, y, ..]| y & END == 0)
            .map(|[x, y, code, attributes]| Object { x, y, code, attributes })
            .collect()
    }
}

/// Follows the fight of a dump.
pub fn check(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    /// From where the players can move.
    const STARTS: u16 = 2500;
    if dump.is_empty() || !dump.len().is_multiple_of(RECORD) {
        return Err("not a dump made with FN_WHOLE and tools/mame/alpha_steps.lua".into());
    }
    let error = |e: fightnow_core::DataError| e.to_string();
    let program = &set.program;
    let records: Vec<_> =
        dump.chunks_exact(RECORD).map(Dump).skip_while(|one| one.word(2) < STARTS).collect();
    let [first, ..] = &records[..] else { return Err("it ends too soon".into()) };
    let parts: Vec<u8> = records
        .iter()
        .flat_map(|one| steps::part_of(&one.0[..PICTURE], &one.0[PICTURE..][..MEMORY]))
        .collect();
    let number = (first.low(0x100) / 2) as u8;
    let mut stage: Option<Stage> = None;
    let mut found = 0;
    let result = steps::follow(set, &parts, &mut |index, fight| {
        let seen = &records[index];
        if stage.is_none() {
            stage = Some(
                Stage::new(program, number, Mode::Versus, true, &fight.view, &mut Random(0))
                    .map_err(error)?,
            );
        }
        let Some(stage) = &mut stage else { return Ok(()) };
        // Only what moves the players matters here.
        stage.things = Default::default();
        [stage.layers[1].x, stage.layers[1].y] = [seen.low(0x290), seen.low(0x294)];
        stage.shaken = seen.low(0x14E);
        let theirs = seen.objects();
        if theirs.is_empty() {
            // The game does not draw every step.
            return Ok(());
        }
        let mut from = 0;
        for piece in scene::pieces(program, fight, stage).map_err(error)? {
            let own = piece.compose(program, stage).map_err(error)?;
            if own.is_empty() {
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
        Ok(())
    })?;
    Ok(format!("{result}, and {found} things in their places"))
}
