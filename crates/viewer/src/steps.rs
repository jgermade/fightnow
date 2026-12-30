//! Compares our simulation with the steps of a fight in MAME, made with `FN_STEPS=1` and
//! `tools/mame/dump.sh`.

use fightnow_core::{
    fight::{
        Attack, BALROG, BISON, BLANKA, CAMMY, CHUN_LI, Camera, DEE_JAY, DHALSIM, DefeatPhase,
        FEI_LONG, Fight, Fighter, GUILE, HAWK, HONDA, JumpPhase, KEN, Outcome, RYU, Rank, SAGAT,
        Skill, Special, SpecialPhase, State, VEGA, VictoryPhase, ZANGIEF,
    },
    hud::{Hud, Record},
    rng::Rng,
    rom::Program,
    scene::Scene,
    sound::{orders::Asking, voices},
    stage::{self, Stage},
    video::Object,
};
use std::{collections::HashMap, str::FromStr};

/// Mode in which the players wait for the round to start.
const WAIT: &str = "020408";
/// Mode from the moment the players get control to the end of the round.
const FIGHT: &str = "02040a";
const ROUNDS_TO_WIN: u8 = 2;
/// Mode after that, while the winner celebrates.
const VICTORY: &str = "02040c";
/// Mode in which the computer plays with both, while the names of who made the game go by.
const SHOW: &str = "020606";
/// The opponents that have been beaten by then.
const EVERYBODY: u8 = 12;

/// While the time and the health are being scored and somebody holds a button, the original does
/// not add the points at once. The scores take the first places of the board.
const SCORE_PLACES: usize = 26;
const MAX_LATE_POINTS: u32 = 600;

struct Row<'a> {
    columns: &'a HashMap<&'a str, usize>,
    fields: Vec<&'a str>,
}

impl Row<'_> {
    fn text(&self, name: &str) -> Result<&str, String> {
        let field = self.columns.get(name).and_then(|&i| self.fields.get(i));
        field.copied().ok_or_else(|| format!("no column {name}"))
    }

    fn number<T: FromStr>(&self, name: &str) -> Result<T, String> {
        self.text(name)?.parse().map_err(|_| format!("bad number in {name}"))
    }

    fn hex(&self, name: &str) -> Result<u32, String> {
        u32::from_str_radix(self.text(name)?, 16).map_err(|_| format!("bad number in {name}"))
    }

    /// The fixed point position of a player.
    fn position(&self, player: usize, axis: &str) -> Result<i32, String> {
        let whole: i32 = self.number(&format!("p{player}_{axis}"))?;
        Ok(whole << 16 | self.number::<i32>(&format!("p{player}_{axis}_sub"))?)
    }
}

fn start(program: &Program, row: &Row) -> Result<Fight, String> {
    let fighter = |player: usize| {
        let name = |field| format!("p{player}_{field}");
        let character = match row.number(&name("character"))? {
            0 => RYU,
            1 => HONDA,
            5 => CHUN_LI,
            6 => ZANGIEF,
            7 => DHALSIM,
            8 => BISON,
            9 => SAGAT,
            10 => BALROG,
            11 => VEGA,
            12 => CAMMY,
            13 => HAWK,
            14 => FEI_LONG,
            15 => DEE_JAY,
            2 => BLANKA,
            3 => GUILE,
            4 => KEN,
            other => return Err(format!("character {other} is not supported")),
        };
        if row.hex(&name("state"))? != state_number(State::Ready) {
            return Err(format!("player {player} is already doing something"));
        }
        let faces_right = row.number::<u8>(&name("facing"))? != 0;
        let mut fighter = Fighter::ready(character, 0, faces_right);
        (fighter.x, fighter.y) = (row.position(player, "x")?, row.position(player, "y")?);
        let (pose, timer) = (row.hex(&name("pose"))?, row.number(&name("pose_timer"))?);
        let still = row.number(&name("still"))?;
        (fighter.health, fighter.level) =
            (row.number(&name("health"))?, row.number(&name("level"))?);
        // The first step gives them a pose.
        if pose != 0 {
            fighter.resume(program, pose, timer, still).map_err(|e| e.to_string())?;
        }
        // Older dumps do not have it.
        if let Ok(skill) = row.text(&name("computer"))
            && let Some((difficulty, set)) = skill.split_once(':')
        {
            let number = |text: &str| text.parse().map_err(|_| format!("bad computer {skill}"));
            fighter.give_to_computer(Skill { difficulty: number(difficulty)?, set: number(set)? });
        }
        Ok(fighter)
    };
    let mut fighters = [fighter(1)?, fighter(2)?];
    // Older dumps do not have it. *Champion Edition* gives them to the second one if both are the same.
    fighters[0].outfit = row.number("p1_other").unwrap_or(0);
    fighters[1].outfit = match row.number::<u8>("p2_other") {
        Ok(other) => other,
        Err(_) => u8::from(program.is_champion() && fighters[0].character == fighters[1].character),
    };
    let camera = Camera {
        x: row.number("camera_x")?,
        y: row.number("camera_y")?,
        x_range: (row.number("camera_left")?, row.number("camera_right")?),
        y_range: (row.number("camera_bottom")?, row.number("camera_top")?),
        wide: None,
    };
    let rng = Rng::from_state(row.hex("rng")? as u16);
    // Older dumps do not have it.
    let mut stage = row.number("stage").unwrap_or(stage::BLANKA);
    if program.is_super() {
        stage = stage::from_super(stage);
    }
    if row.text("mode")? == SHOW {
        // There it is still that of the last opponent.
        stage = match fighters[0].character {
            BLANKA => stage::CHUN_LI,
            RYU => stage::KEN,
            one => one.index.into(),
        };
    }
    let mut fight = Fight::resume(fighters, camera, stage, rng);
    fight.clock = row.number("clock")?;
    Ok(fight)
}

/// The number that the original uses for a state. The low byte is the part of the state, and it
/// is left out where ours are not the same.
fn state_number(state: State) -> u32 {
    match state {
        State::Ready => 0x0000,
        State::Stand => 0x0002,
        State::Crouch { rising } => 0x0200 + 2 * u32::from(rising),
        State::Jump(JumpPhase::Start) => 0x0400,
        State::Jump(JumpPhase::Air) => 0x0402,
        State::Jump(JumpPhase::Attack) => 0x0406,
        State::Jump(JumpPhase::Wall(_)) => 0x0408,
        State::Jump(JumpPhase::Landing(_)) => 0x0404,
        State::Turn { crouching } => 0x0600 + 2 * u32::from(crouching),
        State::Flips => 0x0808,
        State::Guard { crouching, ending } => {
            0x0800 + 4 * u32::from(crouching) + 2 * u32::from(ending)
        }
        State::Attack { kind: Attack::Throw(_) | Attack::AirThrow(_), .. } => 0x0A00,
        State::Attack { started, .. } => 0x0A00 + 2 * u32::from(started),
        State::Special { phase, .. } => {
            0x0C00
                + match phase {
                    SpecialPhase::Start | SpecialPhase::Aim => 0,
                    SpecialPhase::End => 4,
                    _ => 2,
                }
        }
        State::Hurt(_) => 0x0E00,
        State::Thrown(_) => 0x1400,
        State::Victory(phase) | State::Regret(phase) => {
            let first = if matches!(state, State::Regret(_)) { 0x1200 } else { 0x1000 };
            first
                + match phase {
                    VictoryPhase::Start => 0,
                    VictoryPhase::Stand => 2,
                    VictoryPhase::SlowMotion => 4,
                    VictoryPhase::Wait => 6,
                    VictoryPhase::Prepare | VictoryPhase::Pose => 8,
                }
        }
        State::Defeated(DefeatPhase::Start) => 0x0000,
        State::Defeated(DefeatPhase::Shock) => 0x0602,
        State::Defeated(DefeatPhase::Fall) => 0x0002,
        State::Defeated(DefeatPhase::Rest) => 0x0200,
        State::Defeated(DefeatPhase::Down) => 0x0004,
    }
}

/// Lists what is different between our fight and a row.
fn differences(
    champion: bool,
    revised: bool,
    fight: &Fight,
    row: &Row,
) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    let mut check = |name: String, ours: i64, theirs: i64| {
        if ours != theirs {
            found.push(format!("{name} is {ours:#x}, expected {theirs:#x}"));
        }
    };
    check("rng".into(), fight.rng.state().into(), row.hex("rng")?.into());
    check("clock".into(), fight.clock.into(), row.number("clock")?);
    // The original leaves it as the last one had it.
    if !fight.is_show() {
        check("slow motion".into(), fight.slow_frames().into(), row.number("slowmo")?);
    }
    let outcome = match fight.outcome() {
        None => 0,
        Some(Outcome::Winner(player)) => i64::from(player) + 1,
        Some(Outcome::Draw) => 0xFF,
    };
    check("outcome".into(), outcome, row.number("over")?);
    check("ended".into(), fight.has_ended().into(), (row.text("mode")? == VICTORY).into());
    check("camera x".into(), fight.camera.x.into(), row.number("camera_x")?);
    check("camera y".into(), fight.camera.y.into(), row.number("camera_y")?);
    for (fighter, player) in fight.fighters.iter().zip(1..) {
        let name = |field| format!("p{player}_{field}");
        check(name("x"), fighter.x.into(), row.position(player, "x")?.into());
        check(name("y"), fighter.y.into(), row.position(player, "y")?.into());
        check(name("facing"), fighter.faces_right.into(), row.number(&name("facing"))?);
        let whole = !matches!(
            fighter.state,
            State::Hurt(_)
                | State::Thrown(_)
                | State::Attack { kind: Attack::Throw(_) | Attack::AirThrow(_), .. }
        );
        // The parts of the attacks of some have other numbers.
        let own = [BLANKA, CHUN_LI, HONDA, ZANGIEF, DHALSIM, BISON, SAGAT, BALROG, VEGA, CAMMY, HAWK, FEI_LONG, DEE_JAY]
            .contains(&fighter.character)
            && matches!(fighter.state, State::Attack { .. } | State::Special { .. })
            // Those of all, in *Super Street Fighter II*.
            || revised && matches!(fighter.state, State::Special { .. });
        // The computer does its special moves as any other attack.
        let special =
            fighter.computer().is_some() && matches!(fighter.state, State::Special { .. });
        let mask = if whole && !own && !special { 0xFFFF } else { 0xFF00 };
        let state = match row.hex(&name("state"))? {
            // On the ground after the kick of Guile that jumps.
            0x0A04 if matches!(fighter.state, State::Attack { started: true, .. }) => 0x0A02 & mask,
            // On the floor after a throw.
            0x0202 if fighter.state == State::Defeated(DefeatPhase::Down) => 0x0004,
            // Electrocuted.
            0x0600 if fighter.state == State::Defeated(DefeatPhase::Start) => 0x0000,
            state @ 0x0606..=0x0608 if matches!(fighter.state, State::Defeated(_)) => {
                (state & 0xF) - 4
            }
            // In flames.
            state @ 0x0400..=0x0404 if matches!(fighter.state, State::Defeated(_)) => state & 0xF,
            // Knocked out by a flash kick.
            state @ 0x0800..=0x0804 if matches!(fighter.state, State::Defeated(_)) => state & 0xF,
            // Knocked out by a psycho crusher, and by lightning.
            state @ (0x0A00..=0x0A04 | 0x0C00..=0x0C04)
                if matches!(fighter.state, State::Defeated(_)) =>
            {
                state & 0xF
            }
            state => state & mask,
        };
        let mut ours = state_number(fighter.state);
        // In *Champion Edition* he first waits for a pose, and it has its own number.
        ours += match fighter.state {
            State::Special { kind: Special::FlashKick, phase }
                if champion && fighter.computer().is_none() =>
            {
                match phase {
                    SpecialPhase::Aim | SpecialPhase::Rise => 2,
                    SpecialPhase::Land | SpecialPhase::End => 4,
                    _ => 0,
                }
            }
            _ => 0,
        };
        if matches!(ours, 0x0406 | 0x0408) && fighter.computer().is_some() {
            // Attacks and walls have each other's numbers for the computer.
            ours ^= 0x0406 ^ 0x0408;
        } else if special {
            ours = 0x0A00;
        }
        let ours = ours & mask;
        check(name("state"), ours.into(), state.into());
        check(name("health"), fighter.health.into(), row.number(&name("health"))?);
        check(name("pose"), fighter.pose.address.into(), row.hex(&name("pose"))?.into());
        check(name("pose_timer"), fighter.timer.into(), row.number(&name("pose_timer"))?);
    }
    for player in 0..2 {
        let name = |field| format!("p{}_projectile_{field}", player + 1);
        let mut projectiles = fight.projectiles().filter(|one| one.is_flying());
        let ours = projectiles.find(|projectile| projectile.owner == player);
        let pose = ours.map_or(0, |ours| ours.pose.address);
        check(name("pose"), pose.into(), row.hex(&name("pose"))?.into());
        if let Some(ours) = ours {
            check(name("x"), ours.pixel_x().into(), row.number(&name("x"))?);
            check(name("y"), ours.pixel_y().into(), row.number(&name("y"))?);
            check(name("timer"), ours.timer.into(), row.number(&name("timer"))?);
        }
    }
    Ok(found)
}

fn stage_differences(stage: &Stage, row: &Row) -> Result<Vec<String>, String> {
    let ours = stage.state();
    let people = ours.people.iter().map(|(pose, timer)| format!("{pose:x}:{timer}"));
    let pairs = [
        ("sky_x", ours.sky_x.to_string()),
        ("sky_y", ours.sky_y.to_string()),
        ("far_x", ours.far.0.to_string()),
        ("far_y", ours.far.1.to_string()),
        ("people", people.collect::<Vec<_>>().join(" ")),
    ];
    let mut found = Vec::new();
    for (name, ours) in pairs {
        let theirs = row.text(name)?;
        if ours != theirs {
            found.push(format!("{name} is {ours}, expected {theirs}"));
        }
    }
    Ok(found)
}

/// Compares what is over the fight. `board` is the part of the object list with fixed places.
fn hud_differences(
    fight: &Fight,
    (hud, scene): (&Hud, &Scene),
    (row, board): (&Row, &str),
    is_super: bool,
) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    let alone = fight.fighters[1].computer().is_some();
    let raw = |object: &Object| {
        let Object { x, y, code, attributes } = object;
        format!("{x:04x}{y:04x}{code:04x}{attributes:04x}")
    };
    // The small stars of *Super Street Fighter II* change with the frames since the machine started, and not
    // with the steps.
    let steady = |object: String| {
        let blinks = is_super && object[8..10] == *"09" && matches!(&object[13..], "00e" | "00b");
        if blinks { format!("{}00b", &object[..13]) } else { object }
    };
    let theirs = |list: &str| -> Vec<String> {
        list.as_bytes().chunks(16).map(|raw| String::from_utf8_lossy(raw).into()).collect()
    };
    let nothing = |object: &str| object[8..12] == *"0000";
    for (place, (ours, theirs)) in hud.board().iter().map(raw).zip(theirs(board)).enumerate() {
        let late = hud.is_counting() && place < SCORE_PLACES;
        // Where it asks for another player, we have nothing.
        let asks = alone && INVITATION.contains(&place);
        if ours != theirs && !late && !asks && !(nothing(&ours) && nothing(&theirs)) {
            found.push(format!("place {place} is {ours}, expected {theirs}"));
        }
    }
    let list: Vec<_> = theirs(row.text("objects")?).into_iter().map(steady).collect();
    let (front, back) = list.split_at(scene.front.len().min(list.len()));
    let ours: Vec<_> = scene.front.iter().map(raw).map(steady).collect();
    if ours != front {
        found.push(format!("in front there is {ours:?}, expected {front:?}"));
    }
    let ours: Vec<_> = scene.back.iter().map(raw).map(steady).collect();
    if let Some(place) = (0..ours.len().max(back.len())).find(|&i| ours.get(i) != back.get(i)) {
        let some = |list: &[String]| list.iter().skip(place).take(3).cloned().collect::<Vec<_>>();
        let (ours, theirs) = (some(&ours), some(back));
        found.push(format!("object {place} from the players on is {ours:?}, expected {theirs:?}"));
    }
    for (fighter, player) in fight.fighters.iter().zip(1..) {
        let theirs: u32 = row.number(&format!("p{player}_score"))?;
        let late = if hud.is_counting() { MAX_LATE_POINTS } else { 0 };
        if theirs > fighter.score || theirs + late < fighter.score {
            found.push(format!("score {player} is {}, expected {theirs}", fighter.score));
        }
    }
    let waiting = row.text("mode")? == WAIT;
    found.extend(places_difference(fight, row, is_super)?);
    if hud.is_waiting() != waiting {
        found.push(format!("waiting is {}, expected {waiting}", hud.is_waiting()));
    }
    Ok(found)
}

/// Compares which places in memory are free.
fn places_difference(fight: &Fight, row: &Row, is_super: bool) -> Result<Option<String>, String> {
    let free: Vec<_> = fight
        .free_places()
        .iter()
        .rev()
        // There, two messages have the last ones, and that of `ROUND` is before them.
        .map(|&place| if is_super && !fight.is_bonus() && place == 58 { 57 } else { place })
        .map(|place| place.to_string())
        .collect();
    let (free, expected) = (free.join(" "), row.text("free")?);
    Ok((free != expected).then(|| format!("free places are {free}, expected {expected}")))
}

fn ended_by_time(fight: &Fight) -> bool {
    fight.outcome().is_some() && fight.fighters.iter().all(|fighter| fighter.health >= 0)
}

/// Names of what the players can be doing, for the summary.
const DOING: [&str; 12] = [
    "standing",
    "crouching",
    "jumping",
    "turning",
    "guarding",
    "attacking",
    "throwing",
    "in special moves",
    "hurt",
    "defeated",
    "celebrating",
    "regretting",
];

fn doing(state: State) -> usize {
    match state {
        State::Ready | State::Stand => 0,
        State::Crouch { .. } => 1,
        State::Jump(JumpPhase::Attack) => 5,
        State::Jump(_) => 2,
        State::Turn { .. } => 3,
        State::Guard { .. } | State::Flips => 4,
        State::Attack { kind: Attack::Throw(_) | Attack::AirThrow(_), .. } => 6,
        State::Attack { .. } => 5,
        State::Special { .. } => 7,
        State::Hurt(_) | State::Thrown(_) => 8,
        State::Defeated(_) => 9,
        State::Victory(_) => 10,
        State::Regret(_) => 11,
    }
}

/// The part of the board of the second player, when the computer plays.
const INVITATION: core::ops::Range<usize> = 7..14;

/// The points, the steps and the presses of the rank of the computer, if the dump has them.
fn read_rank(row: &Row) -> Result<Option<(u16, u8, u16)>, String> {
    let Ok(text) = row.text("rank") else { return Ok(None) };
    let mut numbers = text.split(':');
    let mut next = || numbers.next()?.parse::<u16>().ok();
    let read = next().zip(next().and_then(|steps| steps.try_into().ok())).zip(next());
    let ((points, steps), presses) = read.ok_or_else(|| format!("bad rank: {text}"))?;
    Ok(Some((points, steps, presses)))
}

/// What the difficulty of the computer comes from.
fn rank_difference(rank: Option<Rank>, row: &Row) -> Result<Option<String>, String> {
    let (Some(rank), Some((points, steps, _))) = (rank, read_rank(row)?) else {
        return Ok(None);
    };
    let (ours, expected) = ((rank.points(), rank.steps()), (points, steps));
    Ok((ours != expected).then(|| format!("rank is {ours:?}, expected {expected:?}")))
}

/// What is compared of a drum.
fn drum(text: &str) -> String {
    let mut fields: Vec<_> = text.split(':').take(6).collect();
    // Once it is broken, what it was doing stays there.
    if fields[1].starts_with("0204") {
        fields[1] = "020400";
    }
    fields.join(":")
}

/// Compares what there is in a bonus stage: the time, and the car.
fn bonus_difference(fight: &Fight, row: &Row) -> Result<Option<String>, String> {
    let theirs = row.text("bonus").unwrap_or_default();
    let mut parts = theirs.split(' ');
    let state = parts.next().unwrap_or_default();
    if !fight.is_bonus() || state.is_empty() {
        return Ok(None);
    }
    let time: Vec<_> = state.split(':').collect();
    let (seconds, frames) = fight.time_and_frames();
    let frames = if fight.is_time_over() { 0 } else { frames };
    let digits = u32::from(seconds / 10 * 16 + seconds % 10);
    let (over, perfect) = (fight.is_time_over() as u8, fight.is_perfect() as u8);
    // The barrels are counted instead of the time.
    let (now, theirs) = if fight.stage == stage::BARRELS {
        // Nobody has thrown any yet.
        (if fight.barrels().next().is_some() { digits } else { 0 }, time[1])
    } else {
        (digits << 8 | u32::from(frames), time[0])
    };
    let mut ours = format!("{now:x} {over} {perfect}");
    let mut expected = format!("{theirs} {} {}", time[2], time[3]);
    // They are listed from the last one.
    let barrels = parts.clone().filter(|text| text.starts_with("9."));
    for (one, text) in fight.barrels().rev().zip(barrels) {
        let fields: Vec<_> = text.split(':').collect();
        // Once they are broken or gone, what they were doing stays there.
        let state = match &fields[1][..2] {
            "02" => fields[1].to_owned(),
            other => format!("{other}0000"),
        };
        ours += &format!(" {}", one.describe());
        expected += &format!(" {}:{}:{}:{}:{}", state, fields[2], fields[3], fields[4], fields[5]);
    }
    // Here only what is broken stays there.
    let drums = parts.clone().filter(|text| text.starts_with("5.") && !text.contains(":000000:"));
    let mut drums: Vec<_> = drums.map(drum).collect();
    let mut now = fight.describe_drums();
    now.retain(|text| !text.is_empty());
    if now != drums {
        now.append(&mut drums);
        return Ok(Some(format!("the drums are {}", now.join(" "))));
    }
    if let (Some(car), Some(text)) = (fight.car(), parts.find(|text| text.starts_with("6.0:"))) {
        let fields: Vec<_> = text.split(':').collect();
        let whole = |field: &str| field.split('.').next().unwrap_or_default().to_owned();
        let ((x, y), [left, right]) = (car.position(), car.resistance());
        let [left, right] = [left, right].map(|side| format!("{side:04x}"));
        ours += &format!(" at {x},{y} {:x} {left} {right}", car.pose.address);
        let numbers = &fields[7];
        expected += &format!(
            " at {},{} {} {} {}",
            whole(fields[2]),
            whole(fields[3]),
            fields[5],
            &numbers[..4],
            &numbers[8..12]
        );
    }
    Ok((ours != expected).then(|| format!("bonus is {ours}, expected {expected}")))
}

/// What we ask the board of *Super Street Fighter II* for, and what the original asked for, written in the same
/// way. The first sound of a pair is not there if it is not used, and neither is what does not count of the rest.
fn own_sounds(asked: &[Asking], expected: &str) -> (Vec<String>, Vec<String>) {
    let write = |[both, place, detail]: [u32; 3]| {
        let pair = both >> 16 != 0x5555 && matches!(place >> 16, 0 | 3 | 4);
        let both = if pair { both } else { both & 0xFFFF };
        let detail = if place & 0xFF == 0 { 0 } else { detail & 0xFFFF };
        format!("{both:x}.{place:x}.{detail:x}")
    };
    let ours = asked.iter().flat_map(|asked| voices::orders(*asked)).map(|order| {
        let pair = |[a, b]: [u16; 2]| u32::from(a) << 16 | u32::from(b);
        let place = [0, order.group, order.pan, order.kind];
        write([pair(order.sounds), u32::from_be_bytes(place), pair(order.detail)])
    });
    let theirs = expected.split_whitespace().map(|order| {
        let mut numbers = order.split(['.', '@']).map(|one| u32::from_str_radix(one, 16));
        write(std::array::from_fn(|_| numbers.next().and_then(Result::ok).unwrap_or_default()))
    });
    (ours.collect(), theirs.collect())
}

/// Plays the rounds of a dump, each one until the winner has celebrated. Returns a summary, or
/// the first step that is different.
pub fn check(program: &Program, dump: &str) -> Result<String, String> {
    let mut lines = dump.lines();
    let columns: HashMap<_, _> =
        lines.next().unwrap_or_default().split(',').enumerate().map(|(i, c)| (c, i)).collect();
    let mut fight: Option<Fight> = None;
    let mut last: Option<Fight> = None;
    let mut stage: Option<Stage> = None;
    let mut hud: Option<Hud> = None;
    // What the last step drew.
    let mut scene: Option<Scene> = None;
    let mut record = None;
    let mut rank = None;
    let mut scores = [Fighter::FIRST_SCORE; 2];
    let mut board = String::new();
    let mut steps = 0;
    let mut times = [0; DOING.len()];
    // Sounds of *Super Street Fighter II* that are the same, those of the original, and ours.
    let mut heard = (0, 0, 0);
    let (mut wins, mut rounds, mut late) = ([0; 2], 0_u8, 0);
    let (mut is_bonus, mut has_ended) = (false, false);
    for line in lines {
        let row = Row { columns: &columns, fields: line.split(',').collect() };
        let at = |message| format!("frame {}: {message}", row.text("frame").unwrap_or("?"));
        let changed = row.text("board").map_err(at)?;
        if !changed.is_empty() {
            board = changed.into();
        }
        let is_show = row.text("mode").map_err(at)? == SHOW;
        // Each one starts when both are nobody.
        if is_show && row.hex("p1_pose").map_err(at)? == 0 {
            (last, rank) = (fight.take(), None);
        }
        let mode = row.text("mode").map_err(at)?;
        // *Super Street Fighter II* may have no step between rounds.
        let follows = program.is_super() && mode == WAIT && has_ended;
        has_ended = mode == VICTORY;
        let is_between = !is_show && ![WAIT, FIGHT, VICTORY].contains(&mode);
        if is_between || follows {
            // Between rounds.
            if let Some(mut fight) = fight.take() {
                wins = fight.wins;
                is_bonus = fight.is_bonus();
                scores = [0, 1].map(|i: usize| fight.fighters[i].score);
                if let Some(hud) = &hud {
                    record = Some(hud.record().next_round());
                }
                late += u32::from(ended_by_time(&fight));
                rank = fight.next_rank(program, None).map_err(|e| at(e.to_string()))?;
            }
            // The next fight is another one, and there is only one round in a bonus stage.
            if wins.contains(&ROUNDS_TO_WIN) || is_bonus {
                break;
            }
            if is_between {
                continue;
            }
        }
        // Each row is the state before its step, so it is also the result of the last one.
        let fight = {
            match &mut fight {
                Some(ours) => {
                    loop {
                        ours.advance_rank(program).map_err(|e| at(e.to_string()))?;
                        let has_step = ours.starts_step(program);
                        if let Some(hud) = &mut hud {
                            hud.frame(program, ours).map_err(|e| at(e.to_string()))?;
                        }
                        if has_step {
                            break;
                        }
                        if let Some(stage) = stage.as_mut().filter(|_| ours.goes_on(program)) {
                            stage.wait((ours.camera.x, ours.camera.y));
                            if let Some(hud) = &hud {
                                let new = Scene::new(program, ours, stage, hud);
                                scene = Some(new.map_err(|e| at(e.to_string()))?);
                            }
                        }
                    }
                    let mut found =
                        differences(program.is_champion(), program.is_super(), ours, &row)
                            .map_err(at)?;
                    if program.is_super() {
                        let asked = ours.take_asked();
                        let (ours, theirs) = own_sounds(&asked, row.text("sounds").map_err(at)?);
                        heard.0 += ours.iter().filter(|one| theirs.contains(one)).count();
                        heard.1 += theirs.len();
                        heard.2 += ours.len();
                    }
                    let sounds: Vec<_> =
                        ours.take_sounds().iter().map(|order| format!("{order:x}")).collect();
                    let expected = row.text("sounds").map_err(at)?;
                    // *Super Street Fighter II* does not say these yet.
                    found.extend(rank_difference(ours.rank(), &row).map_err(at)?);
                    if !program.is_super() {
                        found.extend(bonus_difference(ours, &row).map_err(at)?);
                    }
                    if !program.is_super() && sounds.join(" ") != expected {
                        found.push(format!("sounds are {sounds:?}, expected {expected}"));
                    }
                    if let Some(stage) = stage.as_ref().filter(|_| !is_show) {
                        found.extend(stage_differences(stage, &row).map_err(at)?);
                    }
                    if is_show {
                        found.extend(places_difference(ours, &row, false).map_err(at)?);
                    }
                    if let (Some(hud), Some(scene)) = (&hud, &scene) {
                        let drawn = (hud, scene);
                        found.extend(
                            hud_differences(ours, drawn, (&row, &board), program.is_super())
                                .map_err(at)?,
                        );
                    }
                    if !found.is_empty() {
                        return Err(at(format!("after {steps} equal steps, {}", found.join("; "))));
                    }
                    steps += 1;
                    ours
                }
                None => {
                    rounds += 1;
                    scene = None;
                    let fight = fight.insert(start(program, &row).map_err(at)?);
                    fight.wins = wins;
                    if is_show && let Some((points, steps, _)) = read_rank(&row).map_err(at)? {
                        let rank = Rank::resume(program, Rank::USUAL, points, steps);
                        let rank =
                            rank.map_err(|e| at(e.to_string()))?.with_beaten(EVERYBODY, points);
                        *fight = fight.clone().into_show(rank, last.as_ref());
                    }
                    if let (Some(skill), Some((points, steps, _))) =
                        (fight.fighters[1].computer(), read_rank(&row).map_err(at)?)
                    {
                        let new = Rank::resume(program, Rank::USUAL, points, steps);
                        let new = rank.map_or(new, Ok).map_err(|e| at(e.to_string()))?;
                        if !is_show {
                            fight.play_alone(new, skill.set);
                            fight.remember_last_round(rounds - 1);
                            fight.remember_last_round(rounds - 1);
                        }
                    }
                    if let Some(found) = rank_difference(fight.rank(), &row).map_err(at)? {
                        return Err(at(found));
                    }
                    if rounds > 1 && !is_show {
                        fight.rest_camera();
                    }
                    if rounds == 1 && fight.fighters[1].computer().is_some() {
                        scores = [0; 2];
                    }
                    (fight.fighters[0].score, fight.fighters[1].score) = scores.into();
                    let record = record.map_or_else(|| Record::new(program), Ok);
                    let new = record.and_then(|record| Hud::new(program, record, fight));
                    hud = if is_show { None } else { Some(new.map_err(|e| at(e.to_string()))?) };
                    let new =
                        Stage::new(program, fight.stage, rounds == 1 || is_show, fight.camera.x);
                    stage = Some(new.map_err(|e| at(e.to_string()))?);
                    fight
                }
            }
        };
        if !is_show {
            fight.waiting = row.text("mode").map_err(at)? == WAIT;
        }
        for fighter in &fight.fighters {
            times[doing(fighter.state)] += 1;
        }
        let inputs = [row.hex("in1").map_err(at)? as u16, row.hex("in2").map_err(at)? as u16];
        // The original reads the input also in the frames that have no step, and it does not see
        // the buttons that were pressed in one of them.
        for (fighter, name) in fight.fighters.iter_mut().zip(["last1", "last2"]) {
            fighter.last_input = row.hex(name).map_err(at)? as u16;
        }
        if let (Some(rank), Some((.., presses))) = (fight.rank_mut(), read_rank(&row).map_err(at)?)
        {
            rank.set_presses(presses);
        }
        let has_rank = fight.rank().is_some();
        for (i, fighter) in fight.fighters.iter_mut().enumerate() {
            if let (Some(skill), Ok(text)) =
                (fighter.computer(), row.text(&format!("p{}_computer", i + 1)))
                && !has_rank
                && let Some((difficulty, _)) = text.split_once(':')
            {
                fighter.set_difficulty(difficulty.parse().unwrap_or(skill.difficulty));
            }
        }
        if std::env::var("FN_CPU").is_ok_and(|f| row.text("frame") == Ok(f.as_str())) {
            eprintln!("{:#?}", fight.fighters[1].computer_state());
        }
        fight.step(program, inputs).map_err(|e| at(e.to_string()))?;
        if std::env::var("FN_CPU").is_ok_and(|f| row.text("frame") == Ok(f.as_str())) {
            eprintln!("{:#?}", fight.fighters[1].computer_state());
        }
        if let Some(stage) = &mut stage {
            let camera = (fight.camera.x, fight.camera.y);
            stage
                .step(program, camera, fight.has_quake(), fight.has_celebration(), fight.shown())
                .map_err(|e| at(e.to_string()))?;
        }
        if let Some(hud) = &mut hud {
            hud.step(program, fight).map_err(|e| at(e.to_string()))?;
            if let Some(stage) = &stage {
                scene =
                    Some(Scene::new(program, fight, stage, hud).map_err(|e| at(e.to_string()))?);
            }
        }
    }
    late += u32::from(fight.is_some_and(|fight| ended_by_time(&fight)));
    if steps == 0 {
        return Err("no steps of a fight".into());
    }
    let done: Vec<_> = times
        .iter()
        .zip(DOING)
        .filter(|(times, _)| **times > 0)
        .map(|(times, name)| format!("{times} {name}"))
        .collect();
    let sounds = match heard {
        (_, 0, _) => String::new(),
        (same, theirs, ours) => format!("; {same} sounds equal of {theirs}, we make {ours}"),
    };
    Ok(format!(
        "{steps} steps equal in {rounds} rounds, {late} of them until the time ended (both players: \
         {}){sounds}",
        done.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_a_fight_that_it_can_follow() {
        let program = Program::new(vec![0; 16]);
        let header = "frame,mode,board,over,p1_character,p1_state";
        let check = |row| check(&program, &format!("{header}\n{row}\n"));
        assert_eq!(check("1,020406,,0,0,0000"), Err("no steps of a fight".into()));
        assert_eq!(
            check("2,02040a,,0,16,0000"),
            Err("frame 2: character 16 is not supported".into())
        );
        assert_eq!(
            check("3,02040a,,0,0,0400"),
            Err("frame 3: player 1 is already doing something".into())
        );
        assert_eq!(check("4,02040a,"), Err("frame 4: no column p1_character".into()));
    }
}
