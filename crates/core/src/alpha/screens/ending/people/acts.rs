//! What each kind of person does (`0xA75D4`). Some of the kinds are in no ending, so they are not here.

use super::{
    super::{
        actor::{A, ACROSS, Act, Actor, B, BOTH, C, D, Done, E, UPWARDS, high, put},
        sparks,
    },
    Moves::{self, *},
    Step,
    Then::{self, *},
    Until::{self, *},
    Way, own, rest, until,
};
use crate::alpha::character::{byte, word};

/// The edges of the picture, for what is in no layer.
const EDGE: i16 = 0x40;
const TOP: i16 = 0x100;

const fn waits(cue: usize, then: &'static [Then]) -> Step {
    until(Not, Cue(cue), then)
}

const fn ends(then: &'static [Then]) -> Step {
    until(Not, End, then)
}

const fn goes(moves: Moves, end: Until, then: &'static [Then]) -> Step {
    until(moves, end, then)
}

/// It goes across until it is out of the picture.
const fn exits() -> Step {
    own(|actor, act| {
        actor.x = actor.x.wrapping_add(actor.speed[0]);
        if actor.goes_out(EDGE) { Ok(()) } else { actor.animate_body(act.program) }
    })
}

/// It goes up until then.
const fn flies() -> Step {
    own(|actor, act| {
        actor.run();
        if high(actor.y) >= TOP {
            actor.leave();
            return Ok(());
        }
        actor.animate_body(act.program)
    })
}

/// It goes across until one of its two goals, and then turns.
const fn walks(goes_back: bool, then: Option<u8>) -> Step {
    match (goes_back, then) {
        (true, _) => own(|actor, act| {
            actor.x = actor.x.wrapping_add(actor.speed[0]);
            if let Some(goal) = actor.passes() {
                actor.next();
                put(&mut actor.x, goal);
                actor.is_turned = !actor.is_turned;
                actor.speed[0] = -actor.speed[0];
            }
            actor.animate_body(act.program)
        }),
        (_, Some(0x41)) => own(|actor, act| actor.stops_and_shows(act, 0x41)),
        _ => own(|actor, act| actor.stops_and_shows(act, 0x44)),
    }
}

/// It turns, says something with the hands and goes away.
const TURNS_AND_GOES: &[Step] =
    &[waits(A, &[Turn, Show(0x42)]), ends(&[Show(0x40)]), waits(B, &[Turn, Show(0x41)]), exits()];

/// It comes down, or goes up, until it stays floating.
const fn floats_up(then: &'static [Then]) -> Step {
    until(Climb, Upwards, then)
}

const SWINGS: Step = until(Swing, Never, &[]);
const RUNS: Step = until(Run, Never, &[]);
const SWAYS: Step = until(SwingAcross, Never, &[]);

/// It falls from a jump.
const fn falls(then: &'static [Then]) -> Step {
    until(Run, Fallen, then)
}

fn starts(actor: &mut Actor) {
    actor.signal = 0;
}

fn lands(actor: &mut Actor) {
    let floor = actor.floor;
    put(&mut actor.y, floor);
}

fn lands_well(actor: &mut Actor) {
    actor.y = i32::from(actor.floor) << 16;
}

/// The next goal is the other one.
fn goes_on(actor: &mut Actor) {
    actor.goal[0] = actor.goal[1];
    actor.aim = ACROSS;
}

/// What it has in the hand: where it is in each picture, and what it is.
fn takes_first(actor: &mut Actor) {
    actor.held = [0x12_57F4, 0x24_CD3C];
}

fn takes_second(actor: &mut Actor) {
    actor.held = [0x11_1048, 0x1C_B32A];
}

/// Those of the machine for a match that ends without time do not turn.
fn turns_as_it_was(actor: &mut Actor) {
    actor.is_turned = actor.other;
}

/// The colors of everything but it are darker while it shines, or bright again.
fn shines(actor: &mut Actor, act: &mut Act, [x, y]: [i16; 2]) -> Done {
    sparks::shine(actor, act, [x, y]);
    act.world.dim(true);
    Ok(())
}

fn brightens(_: &mut Actor, act: &mut Act) -> Done {
    act.world.dim(false);
    Ok(())
}

const DROPS: Then = Then::Act(|actor, act| {
    actor.count[0] = actor.args[E];
    actor.drip(act)
});

const POSES: Then = Then::Pose(|actor, act| {
    const LIST: [u8; 4] = [0x43, 0x44, 0x45, 0x46];
    actor.wait((actor.count_word() + 1) & 3);
    actor.pose(act.program, LIST[actor.count_word() as usize])
});

pub(super) fn way(sub: u8) -> Option<Way> {
    let plain = |steps| Some(Way { steps, shares: false, leaves_trail: false, draws: true });
    let shared = |steps| Some(Way { steps, shares: true, leaves_trail: false, draws: true });
    let hidden = |steps| Some(Way { steps, shares: false, leaves_trail: false, draws: false });
    match sub {
        0x00 => plain(const { &[rest()] }),
        0x01 => plain(const { &[waits(A, &[]).still().chained(), RUNS] }),
        0x02 => hidden(
            const {
                &[
                    waits(A, &[]).still().chained(),
                    own(|actor, act| {
                        actor.draw();
                        actor.animate_body(act.program)
                    }),
                ]
            },
        ),
        0x03 => plain(const { &[until(Not, Now, &[Float]).chained(), SWINGS] }),
        0x04 | 0x10 => plain(TURNS_AND_GOES),
        0x05 => plain(
            const {
                &[
                    waits(A, &[Aim(ACROSS)]).still(),
                    goes(Slide, Across, &[Show(0x40)]),
                    waits(B, &[Do(goes_on), Show(0x41)]),
                    goes(Slide, Across, &[Show(0x40)]),
                    rest(),
                ]
            },
        ),
        0x06 => plain(
            const {
                &[
                    waits(
                        A,
                        &[
                            Do(|actor| {
                                actor.is_turned = !actor.is_turned;
                                if !actor.is_turned {
                                    actor.speed[0] = -actor.speed[0];
                                }
                            }),
                            ShowArgument(E),
                        ],
                    ),
                    own(|actor, act| {
                        actor.run();
                        let column = high(actor.x) - act.world.origin(8)[0] + EDGE;
                        if !(0..=0x200).contains(&column) {
                            actor.leave();
                            return Ok(());
                        }
                        actor.animate_body(act.program)
                    }),
                ]
            },
        ),
        0x07 => plain(
            const {
                &[
                    waits(A, &[]).still(),
                    ends(&[Float]),
                    goes(Swing, Cue(B), &[Show(0x43)]),
                    ends(&[]),
                    waits(
                        C,
                        &[
                            Do(|actor| {
                                const FAR: u8 = 4;
                                let [x, y] = actor.goal;
                                put(&mut actor.x, x);
                                put(&mut actor.y, y);
                                actor.row = FAR;
                            }),
                            Show(0x42),
                        ],
                    )
                    .still(),
                    SWINGS,
                ]
            },
        ),
        0x08 => shared(
            const {
                &[
                    waits(A, &[Show(0x42)]),
                    ends(&[Stand, Show(0x43)]),
                    own(|actor, act| {
                        actor.run();
                        if actor.floor >= high(actor.y) {
                            actor.leave();
                            return Ok(());
                        }
                        actor.animate_body(act.program)
                    }),
                ]
            },
        ),
        0x09 => shared(
            const {
                &[
                    waits(A, &[Aim(ACROSS)]).still(),
                    goes(Slide, Across, &[Show(0x40)]),
                    waits(B, &[Show(0x44)]),
                    rest(),
                ]
            },
        ),
        0x0A => hidden(
            const {
                &[
                    own(|actor, act| {
                        const STEPS: i16 = 0x28;
                        if actor.hears(act, A) {
                            actor.next();
                            actor.wait(STEPS);
                        }
                        actor.draw();
                        actor.animate_body(act.program)
                    }),
                    own(|actor, act| {
                        if actor.count_down() {
                            actor.leave();
                            return Ok(());
                        }
                        actor.is_seen = !actor.is_seen;
                        if actor.is_seen {
                            actor.draw();
                            actor.animate_body(act.program)?;
                        }
                        Ok(())
                    }),
                ]
            },
        ),
        0x0B => plain(
            const {
                &[
                    until(Not, Now, &[Float]),
                    goes(
                        Swing,
                        Cue(A),
                        &[Do(|actor| {
                            actor.speed[1] = actor.goal_speed(0);
                            actor.more[1] = actor.goal_speed(1);
                        })],
                    ),
                    flies(),
                ]
            },
        ),
        0x0C => plain(
            const { &[waits(A, &[Aim(UPWARDS)]).still(), floats_up(&[Do(Actor::end_swing)]), SWINGS] },
        ),
        0x0D => plain(
            const {
                &[
                    waits(A, &[Aim(ACROSS)]).still(),
                    goes(Slide, Across, &[Show(0x40)]),
                    waits(B, &[Turn, Do(|actor| actor.speed[0] = -actor.speed[0]), Show(0x41)]),
                    exits(),
                ]
            },
        ),
        0x0E => plain(
            const {
                &[
                    waits(A, &[]).still(),
                    own(|actor, act| {
                        const BURST: u8 = 0xD;
                        if actor.animation.is_over() {
                            actor.phase += 2;
                            return actor.pose(act.program, 0x43);
                        }
                        if actor.detail(act.program, 9)? != 0 {
                            actor.next();
                            actor.burst(act, BURST)?;
                        }
                        actor.animate_body(act.program)
                    }),
                    ends(&[Show(0x43)]),
                    waits(B, &[Aim(ACROSS)]),
                    goes(Slide, Across, &[Show(0x42)]),
                    waits(C, &[Show(0x43)]),
                    exits(),
                ]
            },
        ),
        0x0F => plain(
            const {
                &[
                    waits(A, &[Do(|actor| actor.count[0] = actor.args[B])]),
                    until(
                        Not,
                        CountedByte,
                        &[Stand, Do(|actor| actor.is_turned = false), Show(0x42)],
                    ),
                    falls(&[Do(Actor::bounce), Show(0x43)]),
                    falls(&[Wait(0x40), Show(0x44)]),
                    own(|actor, act| {
                        if actor.count_down() {
                            actor.leave();
                        }
                        if actor.count_word() & 1 != 0 {
                            actor.is_drawn = false;
                            return Ok(());
                        }
                        actor.animate_body(act.program)
                    }),
                ]
            },
        ),
        0x11 => plain(
            const {
                &[
                    waits(A, &[Aim(ACROSS)]).still(),
                    goes(Slide, Across, &[Show(0x42)]),
                    waits(B, &[Show(0x45)]),
                    own(|actor, act| {
                        const STEPS: u8 = 4;
                        if actor.animation.mark[0] != 0 {
                            actor.next();
                            actor.animation.left = STEPS;
                            actor.speed[0] = actor.more[0];
                            goes_on(actor);
                        }
                        actor.animate_body(act.program)
                    }),
                    goes(
                        Slide,
                        Across,
                        &[
                            Act(|actor, act| actor.burst(act, 0xC)),
                            Do(|actor| actor.noted = 0),
                            Wait(2),
                            Show(0x46),
                        ],
                    ),
                    own(|actor, act| {
                        actor.animate_body(act.program)?;
                        actor.sparkle(act)?;
                        actor.is_turned = actor.animation.mark[0] & 1 == 0;
                        if actor.animation.mark[1] != 0 {
                            actor.animation.mark[1] = 0;
                            actor.wait(actor.count_word() - 1);
                            if actor.count_word() == 0 {
                                actor.next();
                                return actor.pose(act.program, 0x47);
                            }
                        }
                        Ok(())
                    }),
                    own(|actor, act| {
                        actor.sparkle(act)?;
                        actor.animate_body(act.program)
                    }),
                ]
            },
        ),
        0x12 => plain(
            const {
                &[
                    waits(A, &[Wait(0x40), Do(|actor| actor.beat = actor.palette)]),
                    own(|actor, act| {
                        let steps = actor.count_word();
                        actor.palette = if steps & 2 != 0 { actor.beat } else { actor.args[E] };
                        actor.wait(steps - 1);
                        if steps != 1 {
                            return actor.animate_body(act.program);
                        }
                        actor.next();
                        actor.palette = actor.args[E];
                        actor.pose(act.program, 0x42)
                    }),
                    waits(B, &[]),
                    flies(),
                ]
            },
        ),
        0x14 => plain(
            const { &[waits(A, &[Do(turns_as_it_was), Show(0x43)]), ends(&[ShowArgument(E)]), rest()] },
        ),
        0x15 => plain(const { &[waits(A, &[]), goes(Slide, Cue(B), &[]), rest().still()] }),
        0x16 => plain(const { &[waits(A, &[Wait(0), POSES]), ends(&[POSES]).back_to(1)] }),
        0x17 => plain(
            const {
                &[
                    waits(A, &[Stand, Do(|actor| actor.ends[1] = actor.speed[1]), Show(0x47)]),
                    until(Not, Unmarked, &[]),
                    own(|actor, act| {
                        actor.run();
                        if actor.has_fallen() {
                            actor.next();
                            lands(actor);
                        } else if actor.animation.mark[1] != 0 {
                            return Ok(());
                        }
                        actor.animate_body(act.program)
                    }),
                    ends(&[Do(|actor| actor.speed[1] = actor.ends[1]), Show(0x47)]).back_to(1),
                ]
            },
        ),
        0x19 => plain(
            const {
                &[
                    waits(A, &[Aim(UPWARDS)]).still(),
                    goes(
                        Run,
                        Upwards,
                        &[
                            Wait(TOP),
                            Do(|actor| {
                                actor.speed[1] = 0x6000;
                                actor.more[1] = -0x200;
                            }),
                            Float,
                        ],
                    ),
                    goes(Swing, Cue(B), &[Do(|actor| actor.speed[0] = 0x2_0000)]),
                    own(|actor, act| {
                        actor.x = actor.x.wrapping_add(actor.speed[0]);
                        if !(0..=0x200).contains(&(high(actor.x) + EDGE)) {
                            actor.next();
                        }
                        actor.animate_body(act.program)
                    }),
                    waits(
                        C,
                        &[
                            Aim(ACROSS),
                            Do(|actor| {
                                actor.speed = [-0x8_0000, 0];
                                actor.more = [0x800, 0];
                                put(&mut actor.x, 0x1F0);
                            }),
                            Show(0x4B),
                        ],
                    ),
                    own(|actor, act| {
                        actor.run();
                        if actor.more[0] != 0 && actor.speed[0] >= -0x2_0000 {
                            actor.more[0] = 0;
                        }
                        if actor.arrives_across() {
                            actor.next();
                            actor.speed[0] = 0x1_0000;
                            actor.more[0] = -0x8000;
                            actor.sway();
                        }
                        actor.animate_body(act.program)
                    }),
                    SWAYS,
                ]
            },
        ),
        0x1A => plain(const { &[waits(A, &[Show(0x43)]), ends(&[Show(0x40)]), rest()] }),
        0x1B => plain(const { &[waits(A, &[Show(0x45)]), ends(&[Show(0x43)]), rest()] }),
        0x1C => {
            plain(const { &[waits(A, &[Aim(BOTH)]), goes(Run, Both, &[ShowArgument(E)]), rest()] })
        }
        0x1D => plain(
            const {
                &[
                    waits(A, &[Do(starts), Show(0x41)]),
                    own(|actor, act| {
                        actor.strides(act, true)?;
                        if actor.signal != 0 {
                            actor.next();
                            return actor.is_pushed(act);
                        }
                        if actor.animation.mark[1] & 8 != 0 {
                            actor.next();
                        }
                        Ok(())
                    }),
                    own(|actor, act| {
                        actor.x = actor.x.wrapping_add(actor.speed[0]);
                        if actor.signal != 0 {
                            return actor.is_pushed(act);
                        }
                        actor.animate_body(act.program)
                    }),
                    own(|actor, act| {
                        actor.advance();
                        if actor.speed[0] < 0 {
                            actor.speed[0] = 0;
                            actor.more[0] = 0;
                        }
                        actor.animate_body(act.program)
                    }),
                ]
            },
        ),
        0x1E => plain(
            const {
                &[
                    until(Not, Now, &[]),
                    own(|actor, act| {
                        const NEAR: i16 = 0x30;
                        let leader = act.leader(actor);
                        if (high(actor.x) - high(leader.x)).abs() > NEAR {
                            return actor.animate_body(act.program);
                        }
                        leader.signal = 0xFF;
                        actor.next();
                        actor.pose(act.program, 0x45)?;
                        actor.count[0] = 0;
                        actor.burst(act, 0)
                    }),
                    own(|actor, act| {
                        const BURSTS: u8 = 5;
                        let leader = act.leader(actor);
                        let mark = leader.animation.mark[1];
                        if mark == 0 {
                            return Ok(());
                        }
                        if mark & 0x80 != 0 {
                            actor.next();
                            return Ok(());
                        }
                        leader.animation.mark[1] = 0;
                        actor.pose(act.program, if mark & 2 != 0 { 0x47 } else { 0x46 })?;
                        actor.count[0] += 1;
                        if actor.count[0] > BURSTS {
                            actor.count[0] = 0;
                        }
                        actor.burst(act, actor.count[0])
                    }),
                    rest().still(),
                ]
            },
        ),
        0x1F => plain(
            const {
                &[
                    waits(
                        A,
                        &[
                            Stand,
                            Do(|actor| {
                                actor.beat = 0;
                                actor.noted = 0;
                            }),
                            Show(0x45),
                        ],
                    ),
                    own(|actor, act| {
                        actor.x = actor.x.wrapping_add(actor.speed[0]);
                        let at = high(actor.x);
                        let goal = actor.goal[0];
                        let is_there = if actor.is_turned { goal <= at } else { at <= goal };
                        if !is_there {
                            return actor.animate_body(act.program);
                        }
                        actor.next();
                        actor.pose(act.program, 0x42)
                    }),
                    until(
                        Not,
                        Marked,
                        &[Do(|actor| {
                            const STEPS: u8 = 4;
                            actor.animation.mark[1] = 0;
                            actor.animation.left = STEPS;
                        })],
                    ),
                    own(|actor, act| {
                        if actor.is_hit(act)? && actor.animation.mark[1] != 0 {
                            actor.next();
                        }
                        Ok(())
                    }),
                    own(|actor, act| {
                        if actor.is_hit(act)? && actor.animation.mark[1] == 0 {
                            actor.next();
                            actor.speed = [0x3_0000, 0x9_0000];
                            actor.more = [-0x8000, -0x6000];
                        }
                        Ok(())
                    }),
                    own(|actor, act| {
                        if actor.speed[0] < 0 {
                            actor.next();
                        } else {
                            actor.rise();
                            actor.advance();
                        }
                        actor.animate_body(act.program)
                    }),
                    own(|actor, act| {
                        actor.rise();
                        if actor.has_fallen() {
                            actor.next();
                            lands(actor);
                        } else if actor.animation.mark[1] != 0 {
                            return Ok(());
                        }
                        actor.animate_body(act.program)
                    }),
                    ends(&[Show(0x40)]),
                    rest(),
                ]
            },
        ),
        0x20 => plain(
            const {
                &[
                    until(Not, Now, &[Do(|actor| actor.noted = 0), Stand]),
                    own(|actor, act| {
                        /// What it takes from each blow, as in the fights.
                        const BLOWS: u32 = 0x11_C65A;
                        const THROWN: u8 = 0xD;
                        let program = act.program;
                        let Some(note) = actor.hears_blow(act)? else {
                            return actor.animate_body(program);
                        };
                        let list = BLOWS + u32::from(word(program, BLOWS + 8)?);
                        if byte(program, list + 0x20 * u32::from(note) + 0xD)? == THROWN {
                            actor.next();
                            return actor.is_launched(act);
                        }
                        actor.pose(program, if note & 2 != 0 { 0x46 } else { 0x47 })
                    }),
                    own(|actor, act| {
                        actor.run();
                        if actor.speed[1] < 0 {
                            actor.next();
                        } else if actor.hears_blow(act)?.is_some() {
                            return actor.is_launched(act);
                        }
                        actor.animate_body(act.program)
                    }),
                    falls(&[Do(lands_well), Show(0x52)]),
                    ends(&[Do(Actor::bounce), Show(0x53)]),
                    falls(&[Do(lands_well), Show(0x54)]),
                    rest(),
                ]
            },
        ),
        0x21 => plain(
            const { &[waits(A, &[Show(0x44)]), walks(true, None), walks(false, Some(0x41)), rest()] },
        ),
        0x22 => plain(
            const {
                &[
                    waits(A, &[Show(0x45)]),
                    walks(true, None),
                    walks(false, None),
                    waits(B, &[Do(|actor| actor.speed[0] = actor.speed[1]), Show(0x45)]),
                    walks(true, None),
                    walks(false, None),
                    rest(),
                ]
            },
        ),
        0x23 => plain(
            const {
                &[own(|actor, act| {
                    actor.x = actor.x.wrapping_add(actor.speed[0]);
                    if let Some(goal) = actor.passes() {
                        put(&mut actor.x, goal);
                        actor.is_turned = !actor.is_turned;
                        actor.speed[0] = -actor.speed[0];
                    }
                    actor.animate_body(act.program)
                })]
            },
        ),
        0x24 => plain(
            const {
                &[
                    waits(A, &[Do(turns_as_it_was), Show(0x43)]),
                    ends(&[Aim(UPWARDS), Show(0x42)]),
                    floats_up(&[Do(|actor| actor.speed[1] = actor.speed[0]), Float]),
                    SWINGS,
                ]
            },
        ),
        0x25 => plain(
            const {
                &[
                    waits(A, &[Do(|actor| actor.ends[1] = actor.speed[1]), Stand, Show(0x42)])
                        .still(),
                    until(Not, Marked, &[]),
                    own(|actor, act| {
                        actor.run();
                        if actor.passes().is_some() {
                            actor.is_turned = !actor.is_turned;
                            actor.speed[0] = -actor.speed[0];
                        }
                        if !actor.has_fallen() {
                            return actor.animate_body(act.program);
                        }
                        actor.next();
                        lands_well(actor);
                        actor.pose(act.program, 0x43)
                    }),
                    ends(&[Do(|actor| actor.speed[1] = actor.ends[1]), Show(0x44)]).back_to(2),
                ]
            },
        ),
        0x26 => plain(const { &[waits(A, &[Do(takes_first)]).chained(), own(Actor::follow)] }),
        0x29 => plain(
            const {
                &[
                    until(Not, Now, &[Do(starts)]).chained(),
                    waits(A, &[Aim(ACROSS)]).still(),
                    goes(
                        Slide,
                        Across,
                        &[Do(|actor| actor.signal = 0xFF), Act(|actor, act| actor.burst(act, 7))],
                    )
                    .still(),
                    rest().still(),
                ]
            },
        ),
        0x2A => plain(
            const {
                &[
                    own(|actor, act| {
                        if act.leader(actor).signal == 0 {
                            return actor.animate_body(act.program);
                        }
                        actor.next();
                        actor.sway();
                        actor.pose(act.program, 0x47)
                    }),
                    SWAYS.still(),
                ]
            },
        ),
        0x2F => plain(const { &[waits(A, &[ShowArgument(E)]), rest()] }),
        0x30 => plain(const { &[waits(A, &[ShowArgument(E)]), RUNS] }),
        0x31 => plain(
            const {
                &[
                    waits(A, &[Aim(ACROSS)]).still(),
                    own(|actor, act| {
                        actor.slide();
                        if actor.arrives_across() {
                            actor.next();
                            actor.speed[0] = -0x2_0000;
                            actor.more[0] = 0x8000;
                            actor.sway();
                        }
                        actor.animate_body(act.program)
                    }),
                    goes(
                        SwingAcross,
                        Cue(B),
                        &[Do(|actor| {
                            actor.speed[0] = actor.speed[1];
                            actor.more[0] = actor.more[1];
                        })],
                    ),
                    own(|actor, act| {
                        const FAR: i16 = 0xB0;
                        actor.slide();
                        if actor.goes_out(FAR) { Ok(()) } else { actor.animate_body(act.program) }
                    }),
                ]
            },
        ),
        0x33 => plain(
            const {
                &[
                    own(|actor, act| {
                        actor.y = actor.y.wrapping_add(actor.speed[1]);
                        if high(actor.y) >= TOP {
                            actor.next();
                            actor.wait(act.roll() & 0x1F);
                        }
                        Ok(())
                    }),
                    until(Not, Counted, &[Do(|actor| put(&mut actor.y, 0))]).still().back_to(0),
                ]
            },
        ),
        0x34 => plain(
            const {
                &[
                    waits(A, &[Turn, Show(0x4F)]),
                    ends(&[Show(0x50)]),
                    ends(&[Do(|actor| actor.count[0] = 0)]),
                    until(Not, CountedByte, &[DROPS]).back_to(3),
                ]
            },
        ),
        0x35 => plain(
            const {
                &[
                    until(Not, Now, &[Aim(BOTH)]).chained(),
                    goes(Run, Both, &[]),
                    until(Not, Now, &[Leave]),
                ]
            },
        ),
        0x36 => plain(
            const {
                &[
                    until(
                        Not,
                        Now,
                        &[Do(|actor| {
                            actor.args[E] = actor.args[E].wrapping_sub(1);
                            actor.count[0] = actor.args[E];
                        })],
                    )
                    .chained(),
                    own(|actor, act| {
                        if actor.hears(act, A) {
                            actor.next();
                            actor.run();
                        }
                        actor.animate_slowly(act)
                    }),
                    own(|actor, act| {
                        actor.run();
                        actor.animate_slowly(act)
                    }),
                ]
            },
        ),
        0x37 => plain(
            const { &[until(Not, Now, &[DROPS]), until(Not, CountedByte, &[DROPS]).back_to(1)] },
        ),
        0x38 => plain(
            const {
                &[
                    waits(A, &[Do(|actor| actor.is_held = false)]),
                    waits(B, &[Show(0x44)]).still(),
                    until(Not, Marked, &[Act(|actor, act| shines(actor, act, [0xA, 0x58]))]),
                    until(Not, Unmarked, &[Act(brightens)]),
                    until(Not, Marked, &[Do(|actor| actor.is_held = true)]),
                    rest(),
                ]
            },
        ),
        0x39 => plain(
            const {
                &[
                    waits(A, &[Do(takes_second)]),
                    goes(Slide, Cue(B), &[]),
                    own(|actor, act| {
                        if act.leader(actor).is_held {
                            actor.next();
                            return actor.follow(act);
                        }
                        Ok(())
                    }),
                    own(Actor::follow),
                ]
            },
        ),
        0x3D => plain(
            const {
                &[
                    waits(A, &[Aim(BOTH), ShowArgument(C)]),
                    goes(Run, Both, &[ShowArgument(D)]),
                    waits(B, &[ShowArgument(E)]),
                    rest(),
                ]
            },
        ),
        0x42 => plain(
            const {
                &[
                    waits(A, &[Show(0x42)]),
                    until(Not, Marked, &[Act(|actor, act| shines(actor, act, [0, 0x5C]))]),
                    until(Not, Unmarked, &[Act(brightens)]),
                    until(Not, Marked, &[]),
                    own(|actor, _| {
                        const FAR: i16 = 0x70;
                        actor.x = actor.x.wrapping_add(actor.speed[0]);
                        actor.goes_out(FAR);
                        Ok(())
                    }),
                ]
            },
        ),
        0x43 => plain(
            const {
                &[
                    until(
                        Not,
                        Now,
                        &[Do(|actor| {
                            const SECOND: u8 = 8;
                            actor.count[0] = actor.args[E];
                            actor.layer = SECOND;
                        })],
                    )
                    .chained(),
                    until(
                        Not,
                        CountedByte,
                        &[Do(|actor| actor.count[0] = actor.args[E]), ShowArgument(B)],
                    ),
                    own(|actor, act| actor.shows_after(act, 3)),
                    until(
                        Not,
                        CountedByte,
                        &[Do(|actor| actor.count[0] = actor.args[E]), ShowArgument(C)],
                    ),
                    own(|actor, act| actor.shows_after(act, 1)),
                ]
            },
        ),
        0x44 => hidden(
            const {
                &[
                    until(Not, Now, &[Wait(0)]).chained(),
                    own(|actor, act| {
                        actor.count[0] = (actor.count[0] + 1) & 3;
                        if actor.count[0] != 0 {
                            return Ok(());
                        }
                        let which = if act.roll() & 1 != 0 { 0x69 } else { 0x6A };
                        actor.throw(act, which)
                    }),
                ]
            },
        ),
        0x45 => trailed(
            const {
                &[
                    own(|actor, act| actor.starts_trail(act, 0)).chained(),
                    waits(A, &[Do(starts), Show(0x41)]),
                    own(|actor, act| {
                        actor.strides(act, false)?;
                        if actor.animation.mark[1] & 8 != 0 {
                            actor.next();
                        }
                        Ok(())
                    }),
                    until(Slide, Never, &[]).still(),
                ]
            },
        ),
        0x46 => hidden(
            const {
                &[
                    own(|actor, act| {
                        if actor.hears(act, A) {
                            actor.next();
                            actor.count[0] = actor.args[D];
                            actor.trail = u8::from(actor.args[E] != 0);
                        }
                        Ok(())
                    }),
                    own(|actor, act| {
                        if actor.count_byte(0) {
                            actor.next();
                            actor.follows_trail(act)?;
                        }
                        Ok(())
                    }),
                    own(Actor::follows_trail),
                ]
            },
        ),
        0x47 => trailed(
            const {
                &[
                    own(|actor, act| actor.starts_trail(act, 1)).chained(),
                    waits(A, &[Show(0x40)]),
                    until(Slide, Never, &[]).still(),
                ]
            },
        ),
        0x48 => hidden(
            const {
                &[
                    own(|actor, act| {
                        const STEPS: i16 = 0xA;
                        actor.next();
                        actor.is_seen = false;
                        actor.is_held = true;
                        actor.wait(STEPS);
                        actor.flashes(act)
                    }),
                    own(|actor, act| actor.flashes_until(act, A)),
                    own(|actor, act| {
                        if actor.hears(act, B) {
                            actor.next();
                        }
                        actor.draw();
                        Ok(())
                    }),
                    own(|actor, act| actor.flashes_until(act, C)),
                    own(|actor, _| {
                        actor.draw();
                        Ok(())
                    }),
                    own(|actor, act| {
                        actor.draw();
                        actor.run();
                        if !actor.has_fallen() {
                            return actor.animate_body(act.program);
                        }
                        actor.next();
                        lands(actor);
                        actor.pose(act.program, 0x46)
                    }),
                    own(|actor, act| {
                        if actor.animation.is_over() {
                            // It is not seen for a step.
                            actor.next();
                            return actor.pose(act.program, 0x40);
                        }
                        actor.draw();
                        actor.animate_body(act.program)
                    }),
                    own(|actor, act| {
                        actor.draw();
                        actor.animate_body(act.program)
                    }),
                ]
            },
        ),
        0x49 => hidden(
            const {
                &[
                    until(Not, Now, &[Do(takes_second)]).still().chained(),
                    own(|actor, act| {
                        let leader = act.leader(actor);
                        let (is_held, is_seen) = (leader.is_held, leader.is_seen);
                        if is_held {
                            actor.follow(act)?;
                            if is_seen {
                                actor.draw();
                            }
                            actor.is_seen = is_seen;
                            return Ok(());
                        }
                        actor.next();
                        actor.draw();
                        actor.palette = actor.args[E];
                        actor.speed = [0x2_0000, 0x8_8000];
                        actor.more = [0, -0x3000];
                        actor.floor = high(actor.y);
                        actor.pose(act.program, 0x51)
                    }),
                    drawn(0x52),
                    own(|actor, act| {
                        actor.draw();
                        if !actor.animation.is_over() {
                            return actor.animate_body(act.program);
                        }
                        actor.next();
                        actor.bounce();
                        actor.pose(act.program, 0x53)
                    }),
                    drawn(0x54),
                    own(|actor, act| {
                        actor.draw();
                        actor.animate_body(act.program)
                    }),
                ]
            },
        ),
        0x4A => plain(const { &[waits(A, &[Sway, Show(0x47)]), SWAYS.still()] }),
        0x4B => hidden(
            const {
                &[
                    until(Not, Now, &[]).still(),
                    until(
                        Not,
                        Now,
                        &[Act(|actor, act| {
                            let leader = act.leader(actor);
                            (actor.paint, actor.palette) = (leader.paint, leader.palette);
                            actor.blink = [actor.palette, 0];
                            Ok(())
                        })],
                    )
                    .chained(),
                    own(Actor::glows_with),
                ]
            },
        ),
        0x4C => plain(const { &[until(Not, Now, &[Do(|actor| actor.layer = 8)]), rest()] }),
        0x4D => shared(const { &[rest()] }),
        _ => None,
    }
}

const fn trailed(steps: &'static [Step]) -> Option<Way> {
    Some(Way { steps, shares: false, leaves_trail: true, draws: true })
}

/// It falls, seen, and then another animation comes.
const fn drawn(then: u8) -> Step {
    if then == 0x52 {
        own(|actor, act| actor.falls_and_shows(act, 0x52))
    } else {
        own(|actor, act| actor.falls_and_shows(act, 0x54))
    }
}

impl Actor {
    fn stops_and_shows(&mut self, act: &mut Act, number: u8) -> Done {
        self.x = self.x.wrapping_add(self.speed[0]);
        let Some(goal) = self.passes() else { return self.animate_body(act.program) };
        self.next();
        put(&mut self.x, goal);
        self.is_turned = !self.is_turned;
        self.pose(act.program, number)
    }

    fn falls_and_shows(&mut self, act: &mut Act, number: u8) -> Done {
        self.draw();
        self.run();
        if !self.has_fallen() {
            return self.animate_body(act.program);
        }
        self.next();
        lands_well(self);
        self.pose(act.program, number)
    }

    /// It walks as its animation says (`0xA85BA` and `0xAA0B0`).
    fn strides(&mut self, act: &mut Act, moves: bool) -> Done {
        const HURRIES: u8 = 2;
        const STRIDES: u8 = 4;
        const STEPS: u8 = 4;
        self.animate_body(act.program)?;
        let [far, mark] = self.animation.mark;
        if mark & HURRIES != 0 {
            self.animation.mark[1] &= !HURRIES;
            self.animation.left = STEPS;
        }
        if mark & STRIDES != 0 && moves {
            let far = i16::from(far);
            let to = high(self.x).wrapping_add(if self.is_turned { far } else { -far });
            put(&mut self.x, to);
        }
        Ok(())
    }

    /// Somebody has got to it (`0xA8618`).
    fn is_pushed(&mut self, act: &mut Act) -> Done {
        self.next();
        self.speed[0] = 0xC_0000;
        self.more[0] = -0x8000;
        self.pose(act.program, 0x42)
    }

    /// It is stopped, or its blow goes on. It says whether it does.
    fn is_hit(&mut self, act: &mut Act) -> Result<bool, crate::DataError> {
        if self.beat != 0 {
            self.beat -= 1;
            return Ok(false);
        }
        self.animate_body(act.program)?;
        self.sparkle(act)?;
        Ok(true)
    }

    /// Whether there is another blow in what the other one does.
    fn hears_blow(&mut self, act: &mut Act) -> Result<Option<u8>, crate::DataError> {
        let program = act.program;
        let note = act.leader(self).detail(program, 9)?;
        if note == 0 || note == self.noted {
            return Ok(None);
        }
        self.noted = note;
        Ok(Some(note))
    }

    fn is_launched(&mut self, act: &mut Act) -> Done {
        self.speed = [0x4_0000, 0x5_C000];
        self.more = [0, -0x5800];
        self.pose(act.program, 0x51)
    }

    fn shows_after(&mut self, act: &mut Act, phase: u8) -> Done {
        self.count_byte(0);
        if !self.animation.is_over() {
            return self.animate_body(act.program);
        }
        self.phase = phase;
        self.pose(act.program, self.args[D])
    }

    fn animate_slowly(&mut self, act: &mut Act) -> Done {
        if self.count_byte(0) {
            self.count[0] = self.args[E];
            self.animate_body(act.program)?;
        }
        Ok(())
    }

    /// One more falls beside it (`0xAA85E`).
    fn drip(&mut self, act: &mut Act) -> Done {
        /// Where they go, how fast, and how far each one is.
        const WAYS: [([i16; 2], [i16; 4], u8); 3] = [
            ([0x110, 0x90], [0x400, -0x200, 0, 0], 2),
            ([0x120, 0], [0x400, 0, 0, 0], 2),
            ([0x58, 0], [-0x400, 0, 0, 0], 2),
        ];
        const KIND: u8 = 0x35;
        const WHOSE: u8 = 0xA;
        const ANIMATION: u8 = 0x4C;
        let Some(other) = act.cast.take(super::kind::PERSON, KIND) else { return Ok(()) };
        put(&mut other.x, high(self.x).wrapping_add(self.goal[0]));
        put(&mut other.y, high(self.y).wrapping_add(self.goal[1]));
        other.is_turned = self.is_turned;
        other.priority = self.priority;
        other.paint = 1;
        other.palette = self.args[D];
        other.args = self.args;
        other.args[super::WHO] = WHOSE;
        other.option = ANIMATION;
        if let Some((goal, speeds, row)) = WAYS.get(usize::from(self.args[C])) {
            other.goal = *goal;
            let all = other.speed.iter_mut().chain(&mut other.more);
            all.zip(speeds).for_each(|(to, speed)| put(to, *speed));
            other.row = *row;
        }
        Ok(())
    }

    fn starts_trail(&mut self, act: &mut Act, which: u8) -> Done {
        self.next();
        self.trail = which;
        act.world.trails[usize::from(which)].fill(self);
        Ok(())
    }

    /// Seen where the other one was some steps before (`0xAA782`).
    fn follows_trail(&mut self, act: &mut Act) -> Done {
        let trail = &act.world.trails[usize::from(self.trail)];
        let (frame, x, y, is_turned) = trail.before(self.args[D]);
        self.animation.frame = frame;
        put(&mut self.x, x);
        put(&mut self.y, y);
        self.is_turned = is_turned;
        self.draw();
        Ok(())
    }

    /// The light behind it goes off little by little (`0xAA334`), and it is seen now and then.
    fn flashes(&mut self, act: &mut Act) -> Done {
        const LIGHTS: [u16; 6] = [0xF000, 0xFF00, 0xFFFF, 0xFFFF, 0xFFFF, 0x7000];
        const STEPS: i16 = 0xA;
        const SPARK: u8 = 0x66;
        let [throws, seen] = self.animation.mark;
        if seen & 0x80 != 0 {
            const FALLS: u8 = 5;
            self.phase = FALLS;
            act.world.light(0xFFFF);
            // The game puts there the high word of something else, which is not seen.
            self.palette = self.args[D];
            self.is_held = false;
            self.floor = high(self.y);
            self.draw();
            return Ok(());
        }
        if seen != 0 && throws != 0 {
            self.animation.mark[0] = 0;
            self.wait(STEPS);
            self.throw(act, SPARK)?;
        }
        if self.count_word() != 0 {
            self.wait(self.count_word() - 2);
        }
        act.world.light(LIGHTS[self.count_word() as usize / 2]);
        if seen != 0 {
            self.draw();
        }
        self.is_seen = seen != 0;
        Ok(())
    }

    fn flashes_until(&mut self, act: &mut Act, cue: usize) -> Done {
        if self.hears(act, cue) {
            self.next();
            act.world.light(0xFFFF);
            self.draw();
            return Ok(());
        }
        self.animate_body(act.program)?;
        self.flashes(act)
    }

    /// It is where the other one is, if their picture has something that shines (`0xAA504`).
    fn glows_with(&mut self, act: &mut Act) -> Done {
        const LIST: u32 = 0x1C_F38A;
        const DETAIL: u32 = 0x12;
        const STEPS: u8 = 3;
        let program = act.program;
        let leader = act.leader(self);
        let number = leader.detail(program, DETAIL)?;
        if number == 0 || number & 0x80 != 0 {
            return Ok(());
        }
        let (x, y) = (high(leader.x), high(leader.y));
        self.is_turned = leader.is_turned;
        put(&mut self.x, x);
        put(&mut self.y, y);
        if number != self.aim {
            self.count[0] = STEPS;
            self.palette = self.blink[0];
            self.blink[1] = 0;
            self.aim = number;
            self.show(program, LIST, number)?;
        }
        if self.count_byte(0) {
            self.count[0] = STEPS;
            self.blink[1] ^= 1;
            self.palette = self.blink[0] + self.blink[1];
        }
        self.draw();
        Ok(())
    }
}
