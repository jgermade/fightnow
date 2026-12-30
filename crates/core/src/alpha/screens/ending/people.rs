//! The people of the endings (`0xA7562`). What each one does is a list of steps.

mod acts;

use super::actor::{Act, Actor, Done, E, LAST, State, WHO, high, kind, put, wide};
use crate::{
    DataError,
    alpha::character::{byte, long, part, word},
    rom::Memory,
};

/// How somebody moves in a step.
#[derive(Clone, Copy)]
enum Moves {
    Not,
    /// Across and upwards.
    Run,
    /// Only across, or only upwards, and always as fast.
    Slide,
    Climb,
    /// Up and down, or to one side and to the other.
    Swing,
    SwingAcross,
}

/// Until when.
#[derive(Clone, Copy)]
enum Until {
    /// The cue that one of the arguments says.
    Cue(usize),
    /// The animation has ended.
    End,
    /// The animation has a mark, or not.
    Marked,
    Unmarked,
    /// It has got to where it goes.
    Across,
    Upwards,
    Both,
    /// It is back on the floor.
    Fallen,
    /// There are no steps left: in the word, or in its first byte.
    Counted,
    CountedByte,
    Now,
    Never,
}

/// What comes then.
#[derive(Clone, Copy)]
enum Then {
    Turn,
    /// Another animation, which can be the one that an argument says.
    Show(u8),
    ShowArgument(usize),
    Aim(u8),
    Wait(i16),
    /// It keeps where the floor is.
    Stand,
    Float,
    Sway,
    Leave,
    /// Something else.
    Do(fn(&mut Actor)),
    Act(fn(&mut Actor, &mut Act) -> Done),
    /// The same, but it leaves another animation.
    Pose(fn(&mut Actor, &mut Act) -> Done),
}

/// One of the steps of what somebody does.
#[derive(Clone, Copy)]
struct Step {
    moves: Moves,
    until: Until,
    then: &'static [Then],
    /// The step that comes after it, if it is not the next one.
    to: Option<u8>,
    /// Meanwhile, the animation does not go on.
    is_still: bool,
    /// Once it is over, the next one starts at once.
    chains: bool,
    /// This, and not the rest.
    own: Option<fn(&mut Actor, &mut Act) -> Done>,
}

const fn until(moves: Moves, until: Until, then: &'static [Then]) -> Step {
    Step { moves, until, then, to: None, is_still: false, chains: false, own: None }
}

/// Nothing but the animation goes on.
const fn rest() -> Step {
    until(Moves::Not, Until::Never, &[])
}

const fn own(act: fn(&mut Actor, &mut Act) -> Done) -> Step {
    Step { own: Some(act), ..rest() }
}

impl Step {
    const fn still(self) -> Self {
        Self { is_still: true, ..self }
    }

    const fn chained(self) -> Self {
        Self { chains: true, ..self }
    }

    const fn back_to(self, step: u8) -> Self {
        Self { to: Some(step), ..self }
    }
}

/// All that somebody does.
struct Way {
    steps: &'static [Step],
    /// It says where it is for what *Vega* has.
    shares: bool,
    /// It leaves a trail for others.
    leaves_trail: bool,
    /// It is always seen. If not, its steps say when.
    draws: bool,
}

/// Goes on for a step.
pub(super) fn step(actor: &mut Actor, act: &mut Act) -> Done {
    if actor.state == State::Waits {
        actor.state = State::Acts;
        actor.line = 0;
        actor.layer = 0;
        actor.scale();
        if actor.source == 0 {
            actor.part = part(act.program, actor.args[WHO])?;
            actor.pose(act.program, actor.option)?;
        } else {
            act.world.take_player(actor);
        }
    }
    if actor.has_to_leave(act) {
        return Ok(());
    }
    let Some(way) = acts::way(actor.sub) else { return Ok(()) };
    if way.draws {
        actor.draw();
    }
    loop {
        let phase = actor.phase;
        let Some(step) = way.steps.get(usize::from(phase)) else { break };
        if actor.take(act, step)? || !step.chains || actor.phase == phase {
            break;
        }
    }
    if way.shares {
        actor.share(act)?;
    }
    if way.leaves_trail {
        act.world.trails[usize::from(actor.trail)].push(actor);
    }
    Ok(())
}

impl Actor {
    /// Takes one of the steps. It says whether it goes on for longer.
    fn take(&mut self, act: &mut Act, step: &Step) -> Result<bool, DataError> {
        let program = act.program;
        if let Some(own) = step.own {
            own(self, act)?;
            return Ok(!step.chains);
        }
        match step.moves {
            Moves::Not => {}
            Moves::Run => self.run(),
            Moves::Slide => self.x = self.x.wrapping_add(self.speed[0]),
            Moves::Climb => self.y = self.y.wrapping_add(self.speed[1]),
            Moves::Swing => self.swing(),
            Moves::SwingAcross => self.swing_across(),
        }
        let is_over = match step.until {
            Until::Cue(argument) => self.hears(act, argument),
            Until::End => self.animation.is_over(),
            Until::Marked => self.animation.mark[1] != 0,
            Until::Unmarked => self.animation.mark[1] == 0,
            Until::Across => self.arrives_across(),
            Until::Upwards => self.arrives_upwards(),
            Until::Both => {
                self.arrives_across();
                self.arrives_upwards();
                self.aim == 0
            }
            Until::Fallen => self.has_fallen(),
            Until::Counted => self.count_down(),
            Until::CountedByte => self.count_byte(0),
            Until::Now => true,
            Until::Never => false,
        };
        let mut is_shown = false;
        if is_over {
            self.phase = step.to.unwrap_or(self.phase + 1);
            for then in step.then {
                match *then {
                    Then::Turn => self.is_turned = !self.is_turned,
                    Then::Show(number) => {
                        self.pose(program, number)?;
                        is_shown = true;
                    }
                    Then::ShowArgument(argument) => {
                        self.pose(program, self.args[argument])?;
                        is_shown = true;
                    }
                    Then::Aim(aim) => self.aim = aim,
                    Then::Wait(steps) => self.wait(steps),
                    Then::Stand => self.floor = high(self.y),
                    Then::Float => self.float(),
                    Then::Sway => self.sway(),
                    Then::Leave => {
                        self.leave();
                        is_shown = true;
                    }
                    Then::Do(act) => act(self),
                    Then::Act(then) => then(self, act)?,
                    Then::Pose(then) => {
                        then(self, act)?;
                        is_shown = true;
                    }
                }
            }
            if step.chains {
                return Ok(false);
            }
        }
        if !is_shown && !step.is_still {
            self.animate_body(program)?;
        }
        Ok(true)
    }

    /// One of the animations of who it is (`0xAA630`).
    pub fn pose(&mut self, program: &Memory, number: u8) -> Done {
        const LISTS: u32 = Memory::encrypted(0xA_A644);
        let list = long(program, LISTS + 4 * u32::from(self.args[WHO]))?;
        self.show(program, list, number)
    }

    /// Something that its picture says: `$9` is what flies away, `$10` is where the hand is, and `$12` what it has in it.
    pub fn detail(&self, program: &Memory, at: u32) -> Result<u8, DataError> {
        byte(program, self.animation.frame + at)
    }

    /// It has gone out of the picture by some columns, so it leaves.
    fn goes_out(&mut self, columns: i16) -> bool {
        let is_out = !(0..=0x180 + 2 * columns).contains(&(high(self.x) + columns));
        if is_out {
            self.leave();
        }
        is_out
    }

    /// Whether it has gone as far as its goals are, in the way that it looks. It says which one is that goal.
    fn passes(&self) -> Option<i16> {
        let at = high(self.x);
        let [left, right] = self.goal;
        if self.is_turned { (right <= at).then_some(right) } else { (at <= left).then_some(left) }
    }

    /// Something flies out of it, if its picture says so and it has not yet (`0xA888E`).
    fn sparkle(&mut self, act: &mut Act) -> Done {
        let note = self.detail(act.program, 9)?;
        if note != self.noted {
            self.noted = note;
            if note != 0 {
                self.throw(act, note)?;
            }
        }
        Ok(())
    }

    /// Something flies out of it (`0xAAB90`), as in the fights.
    fn throw(&mut self, act: &mut Act, number: u8) -> Done {
        const LISTS: u32 = 0xD_D012;
        if act.cast.free_places() == 0 {
            return Ok(());
        }
        let program = act.program;
        let list = long(program, long(program, LISTS + 4 * u32::from(self.args[WHO]))?)?;
        let at = list + u32::from(word(program, list + 8)?) + 0x20 * u32::from(number);
        let near = |act: &mut Act, middle: u32, around: u32| {
            let around = word(program, at + around)? as i16;
            let more = (around >> 1) - (act.roll() & around);
            Ok::<_, DataError>(more.wrapping_add(word(program, at + middle)? as i16))
        };
        let up = near(act, 2, 6)?;
        let across = near(act, 0, 4)?;
        let turns = byte(program, at + 0xB)? & 1 != 0;
        let option = byte(program, at + 0x14)?;
        let Some(spark) = act.cast.take(kind::SPARK, 3) else { return Ok(()) };
        spark.args[LAST] = self.args[LAST];
        spark.paint = 1;
        spark.palette = self.args[E] & 0x1F;
        spark.option = option;
        let across = if self.is_turned { -across } else { across };
        put(&mut spark.x, high(self.x).wrapping_add(across));
        put(&mut spark.y, high(self.y).wrapping_add(up));
        spark.is_turned = self.is_turned != turns;
        Ok(())
    }

    /// One of the bursts that go with it (`0xAAB44`).
    fn burst(&mut self, act: &mut Act, number: u8) -> Done {
        const BURSTS: u32 = 0xA_AC3C;
        let program = act.program;
        let at = BURSTS + 8 * u32::from(number);
        let own = act.place;
        let [x, y] = [0, 2].map(|more| word(program, at + more).map(|one| one as i16));
        let (sub, option) = (byte(program, at + 4)?, byte(program, at + 5)?);
        if let Some(spark) = act.cast.take(kind::SPARK, sub) {
            put(&mut spark.x, x?);
            put(&mut spark.y, y?);
            spark.option = option;
            spark.paint = 1;
            spark.palette = self.args[E];
            spark.leader = own;
            spark.args[LAST] = self.args[LAST];
        }
        Ok(())
    }

    /// It keeps where it is, for the mask and the claw of *Vega* (`0xAA83C`).
    fn share(&mut self, act: &mut Act) -> Done {
        let worn = &mut act.world.worn;
        worn.pair = word(act.program, self.animation.frame + 0x12)?;
        (worn.x, worn.y) = (high(self.x), high(self.y));
        worn.is_turned = self.is_turned;
        Ok(())
    }

    /// It is where the hand of the other one is (`0xAA6CA`), with a picture of its own.
    fn follow(&mut self, act: &mut Act) -> Done {
        const ROW: u8 = 4;
        let program = act.program;
        let [places, pictures] = self.held;
        let leader = act.leader(self);
        let own = places + u32::from(word(program, places + 2 * u32::from(self.args[WHO]))?);
        let at = own + 8 * u32::from(leader.detail(program, 0x10)?);
        let [x, y] = [0, 2].map(|more| word(program, at + more).map(|one| one as i16));
        let x = if leader.is_turned { -x? } else { x? };
        put(&mut self.x, high(leader.x).wrapping_add(x));
        put(&mut self.y, high(leader.y).wrapping_add(y?));
        self.row = if byte(program, at + 4)? & 0x80 != 0 { ROW } else { 0 };
        let turns = byte(program, at + 5)?;
        self.is_turned = leader.is_turned != (turns & 1 != 0);
        self.is_upside_down = leader.is_upside_down != (turns & 2 != 0);
        let picture = pictures + u32::from(word(program, at + 6)?);
        self.animation = crate::alpha::stage::Animation::at(program, picture)?;
        Ok(())
    }

    /// It leaves the floor again, not so fast (`0xAA604`).
    fn bounce(&mut self) {
        let back = if self.is_turned { -0x2_8000 } else { 0x2_8000 };
        self.speed = [back, 0x2_8000];
        self.more = [0, -0x4800];
    }

    /// It goes forward, to where it looks.
    fn advance(&mut self) {
        let speed = if self.is_turned { self.speed[0] } else { -self.speed[0] };
        self.x = self.x.wrapping_add(speed);
        self.speed[0] = self.speed[0].wrapping_add(self.more[0]);
    }

    fn end_swing(&mut self) {
        self.speed[1] = self.speed[0];
        self.more[1] = self.more[0];
        self.speed[0] = 0;
        self.more[0] = 0;
        self.float();
    }

    /// A number that takes the place of a speed.
    fn goal_speed(&self, which: usize) -> i32 {
        wide(self.goal[which]) >> 8
    }
}
