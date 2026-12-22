//! Compares our simulation with the steps of a fight in MAME, made with `FN_STEPS=1` and
//! `tools/mame/dump.sh`.

use fightnow_core::{
    fight::{Camera, Fight, Fighter, JumpPhase, KEN, RYU, State},
    rng::Rng,
    rom::Program,
};
use std::{collections::HashMap, str::FromStr};

/// Mode from the moment the players get control to the end of the round.
const FIGHT: &str = "02040a";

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
        fighter.resume(program, pose, timer, still).map_err(|e| e.to_string())?;
        Ok(fighter)
    };
    Ok(Fight {
        fighters: [fighter(1)?, fighter(2)?],
        camera: Camera {
            x: row.number("camera_x")?,
            y: row.number("camera_y")?,
            x_range: (row.number("camera_left")?, row.number("camera_right")?),
            y_range: (row.number("camera_bottom")?, row.number("camera_top")?),
        },
        rng: Rng::from_state(row.hex("rng")? as u16),
    })
}

/// The number that the original uses for a state.
fn state_number(state: State) -> u32 {
    match state {
        State::Ready => 0x0000,
        State::Stand => 0x0002,
        State::Crouch { rising } => 0x0200 + 2 * u32::from(rising),
        State::Jump(JumpPhase::Start) => 0x0400,
        State::Jump(JumpPhase::Air) => 0x0402,
        State::Jump(JumpPhase::Landing(_)) => 0x0404,
        State::Turn { crouching } => 0x0600 + 2 * u32::from(crouching),
    }
}

/// Lists what is different between our fight and a row.
fn differences(fight: &Fight, row: &Row) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    let mut check = |name: String, ours: i64, theirs: i64| {
        if ours != theirs {
            found.push(format!("{name} is {ours:#x}, expected {theirs:#x}"));
        }
    };
    check("rng".into(), fight.rng.state().into(), row.hex("rng")?.into());
    check("camera x".into(), fight.camera.x.into(), row.number("camera_x")?);
    check("camera y".into(), fight.camera.y.into(), row.number("camera_y")?);
    for (fighter, player) in fight.fighters.iter().zip(1..) {
        let name = |field| format!("p{player}_{field}");
        check(name("x"), fighter.x.into(), row.position(player, "x")?.into());
        check(name("y"), fighter.y.into(), row.position(player, "y")?.into());
        check(name("facing"), fighter.faces_right.into(), row.number(&name("facing"))?);
        check(name("state"), state_number(fighter.state).into(), row.hex(&name("state"))?.into());
        check(name("pose"), fighter.pose.address.into(), row.hex(&name("pose"))?.into());
        check(name("pose_timer"), fighter.timer.into(), row.number(&name("pose_timer"))?);
    }
    Ok(found)
}

/// Plays the first round of a dump, until somebody wins or the time ends. Returns a summary, or the first step that is different.
pub fn check(program: &Program, dump: &str) -> Result<String, String> {
    let mut lines = dump.lines();
    let columns: HashMap<_, _> =
        lines.next().unwrap_or_default().split(',').enumerate().map(|(i, c)| (c, i)).collect();
    let mut fight: Option<Fight> = None;
    let mut steps = 0;
    let mut states = [0; 4];
    for line in lines {
        let row = Row { columns: &columns, fields: line.split(',').collect() };
        if row.text("mode")? != FIGHT || row.text("over")? != "0" {
            if fight.is_some() {
                break;
            }
            continue;
        }
        let at = |message| format!("frame {}: {message}", row.text("frame").unwrap_or("?"));
        // Each row is the state before its step, so it is also the result of the last one.
        let fight = match &mut fight {
            Some(fight) => {
                let found = differences(fight, &row).map_err(at)?;
                if !found.is_empty() {
                    return Err(at(format!("after {steps} equal steps, {}", found.join("; "))));
                }
                steps += 1;
                fight
            }
            None => fight.insert(start(program, &row).map_err(at)?),
        };
        for fighter in &fight.fighters {
            states[match fighter.state {
                State::Ready | State::Stand => 0,
                State::Crouch { .. } => 1,
                State::Jump(_) => 2,
                State::Turn { .. } => 3,
            }] += 1;
        }
        let inputs = [row.hex("in1").map_err(at)? as u16, row.hex("in2").map_err(at)? as u16];
        fight.step(program, inputs).map_err(|e| at(e.to_string()))?;
    }
    if steps == 0 {
        return Err("no steps of a fight".into());
    }
    let [stand, crouch, jump, turn] = states;
    Ok(format!(
        "{steps} steps equal (both players: {stand} standing or walking, {crouch} crouching, \
         {jump} jumping, {turn} turning)"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_a_fight_that_it_can_follow() {
        let program = Program::new(vec![0; 16]);
        let header = "frame,mode,over,p1_character,p1_state";
        let check = |row| check(&program, &format!("{header}\n{row}\n"));
        assert_eq!(check("1,020408,0,0,0000"), Err("no steps of a fight".into()));
        assert_eq!(check("2,02040a,0,3,0000"), Err("frame 2: character 3 is not supported".into()));
        assert_eq!(
            check("3,02040a,0,0,0400"),
            Err("frame 3: player 1 is already doing something".into())
        );
        assert_eq!(check("4,02040a"), Err("no column over".into()));
    }
}
