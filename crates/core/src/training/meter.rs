//! What the last blow was like: how long each part of it took, and what it did.

use super::Seen;
use alloc::{format, string::String, vec::Vec};

/// A combo ends when who takes it has been free for these steps, as the health can go down before they move.
const REST: u8 = 2;

/// A blow, from its start.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Blow {
    steps: u16,
    /// When it could hit for the first time and for the last one, by itself.
    first: Option<u16>,
    last: Option<u16>,
    /// When something that it throws could, for the first time.
    thrown: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Side {
    was_free: bool,
    was_attacking: bool,
    was_struck: bool,
    /// The step in which they could do something again.
    free_at: u32,
    health: Option<i16>,
    /// Steps in which they have been free since the last blow that they took, up to [`REST`].
    rest: u8,
    /// How many there have been in the combo, and what they have done.
    hits: u16,
    total: i16,
    blow: Blow,
}

impl Default for Side {
    fn default() -> Self {
        Self {
            was_free: true,
            was_attacking: false,
            was_struck: false,
            free_at: 0,
            health: None,
            rest: REST,
            hits: 0,
            total: 0,
            blow: Blow::default(),
        }
    }
}

impl Side {
    /// If the last combo has ended, the next one starts.
    fn end_combo(&mut self) {
        if self.rest == REST {
            (self.hits, self.total) = (0, 0);
        }
    }
}

/// What is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Report {
    /// Who did it.
    by: usize,
    startup: Option<u16>,
    active: Option<u16>,
    recovery: Option<u16>,
    /// How much sooner than the other one they can do something.
    advantage: Option<i32>,
    damage: i16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Meter {
    now: u32,
    sides: [Side; 2],
    /// Who has hit the other one, until both are free.
    contact: Option<usize>,
    report: Option<Report>,
}

impl Meter {
    /// After a step.
    pub fn watch(&mut self, seen: &[Seen; 2]) {
        self.now += 1;
        for (side, one) in seen.iter().enumerate() {
            self.follow_blow(side, one);
        }
        for (side, one) in seen.iter().enumerate() {
            self.follow_harm(side, one);
            let own = &mut self.sides[side];
            if one.is_free() && !own.was_free {
                own.free_at = self.now;
            }
            own.was_free = one.is_free();
        }
        if let Some(by) = self.contact.filter(|_| seen.iter().all(Seen::is_free)) {
            self.contact = None;
            let [own, other] = [by, 1 - by].map(|side| i64::from(self.sides[side].free_at));
            if let Some(report) = self.report.as_mut().filter(|one| one.by == by) {
                report.advantage = Some((other - own) as i32);
            }
        }
    }

    /// The health that they have now is not because of a blow.
    pub fn settle(&mut self, side: usize, health: i16) {
        self.sides[side].health = Some(health);
    }

    fn follow_blow(&mut self, by: usize, seen: &Seen) {
        let side = &mut self.sides[by];
        if !seen.is_attacking {
            if core::mem::take(&mut side.was_attacking)
                && let Some(report) = self.report.as_mut().filter(|one| one.by == by)
                && let Some(last) = side.blow.last.or(side.blow.thrown)
            {
                report.recovery = Some(side.blow.steps - last);
            }
            return;
        }
        if !side.was_attacking {
            side.was_attacking = true;
            side.blow = Blow::default();
            self.report = Some(Report { by, ..Report::default() });
            self.sides[1 - by].end_combo();
        }
        if seen.is_stopped {
            return;
        }
        let blow = &mut self.sides[by].blow;
        blow.steps = blow.steps.saturating_add(1);
        if seen.has_blow {
            blow.first.get_or_insert(blow.steps);
            blow.last = Some(blow.steps);
        }
        if seen.has_shot {
            blow.thrown.get_or_insert(blow.steps);
        }
        if let Some(report) = self.report.as_mut().filter(|one| one.by == by) {
            report.startup = blow.first.or(blow.thrown);
            report.active = blow.first.zip(blow.last).map(|(first, last)| last - first + 1);
        }
    }

    fn follow_harm(&mut self, side: usize, seen: &Seen) {
        let own = &mut self.sides[side];
        let lost = own.health.map_or(0, |health| (health - seen.health).max(0));
        let is_struck = seen.is_hurt || seen.is_guarding;
        let is_new = is_struck && !core::mem::replace(&mut own.was_struck, is_struck);
        if is_new {
            self.contact = Some(1 - side);
        }
        if lost > 0 {
            own.end_combo();
            own.hits += u16::from(!seen.is_guarding);
            own.total += lost;
            if let Some(report) = self.report.as_mut().filter(|one| one.by != side) {
                report.damage = lost;
            }
        }
        own.rest = if lost > 0 || is_struck { 0 } else { (own.rest + 1).min(REST) };
    }

    /// The last one, in the order in which it is read.
    pub fn lines(&self) -> Vec<String> {
        let Some(report) = self.report else { return Vec::new() };
        let number = |one: Option<u16>| one.map_or_else(|| "-".into(), |one| format!("{one}"));
        let Side { hits, total, .. } = self.sides[1 - report.by];
        let advantage = report.advantage.map_or_else(|| "-".into(), |one| format!("{one:+}"));
        [
            format!("PLAYER    {}", report.by + 1),
            format!("STARTUP   {}", number(report.startup)),
            format!("ACTIVE    {}", number(report.active)),
            format!("RECOVERY  {}", number(report.recovery)),
            format!("ADVANTAGE {advantage}"),
            format!("DAMAGE    {}", report.damage),
            format!("COMBO     {hits} HITS {total}"),
        ]
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FREE: Seen = Seen {
        opponent_at_right: false,
        is_hurt: false,
        is_guarding: false,
        is_in_air: false,
        is_attacking: false,
        has_blow: false,
        has_shot: false,
        is_stopped: false,
        health: 100,
        threat: None,
    };
    const BLOW: Seen = Seen { is_attacking: true, ..FREE };
    const HITS: Seen = Seen { has_blow: true, ..BLOW };

    fn hurt(health: i16) -> Seen {
        Seen { is_hurt: true, health, ..FREE }
    }

    fn watch(meter: &mut Meter, steps: usize, seen: [Seen; 2]) {
        for _ in 0..steps {
            meter.watch(&seen);
            (0..2).for_each(|side| meter.settle(side, seen[side].health));
        }
    }

    #[test]
    fn the_parts_of_a_blow_are_measured() {
        let mut meter = Meter::default();
        assert!(meter.lines().is_empty());
        watch(&mut meter, 3, [FREE; 2]);
        watch(&mut meter, 4, [BLOW, FREE]);
        watch(&mut meter, 1, [HITS, FREE]);
        // Both are still, which does not count.
        let still = [Seen { is_stopped: true, ..HITS }, Seen { is_stopped: true, ..hurt(90) }];
        watch(&mut meter, 10, still);
        watch(&mut meter, 2, [HITS, hurt(90)]);
        watch(&mut meter, 7, [BLOW, hurt(90)]);
        watch(&mut meter, 4, [FREE, hurt(90)]);
        watch(&mut meter, 2, [FREE; 2]);
        let expected = Report {
            by: 0,
            startup: Some(5),
            active: Some(3),
            recovery: Some(7),
            advantage: Some(4),
            damage: 10,
        };
        assert_eq!(meter.report, Some(expected));
        assert_eq!(meter.lines()[4..], ["ADVANTAGE +4", "DAMAGE    10", "COMBO     1 HITS 10"]);
    }

    #[test]
    fn a_combo_goes_on_until_who_takes_it_is_free() {
        let mut meter = Meter::default();
        watch(&mut meter, 1, [FREE; 2]);
        watch(&mut meter, 3, [HITS, hurt(90)]);
        watch(&mut meter, 2, [FREE, hurt(90)]);
        watch(&mut meter, 3, [HITS, hurt(70)]);
        assert_eq!((meter.sides[1].hits, meter.sides[1].total), (2, 30));
        watch(&mut meter, 5, [FREE; 2]);
        // It is still seen, until the next one.
        assert_eq!((meter.sides[1].hits, meter.sides[1].total), (2, 30));
        watch(&mut meter, 1, [BLOW, FREE]);
        assert_eq!((meter.sides[1].hits, meter.sides[1].total), (0, 0));
        watch(&mut meter, 3, [HITS, hurt(95)]);
        assert_eq!((meter.sides[1].hits, meter.sides[1].total), (1, 5));
    }

    #[test]
    fn who_guards_can_be_the_first_one_to_move() {
        let mut meter = Meter::default();
        watch(&mut meter, 1, [FREE; 2]);
        watch(&mut meter, 2, [HITS, Seen { is_guarding: true, ..FREE }]);
        watch(&mut meter, 6, [BLOW, FREE]);
        watch(&mut meter, 1, [FREE; 2]);
        let report = meter.report.unwrap();
        assert_eq!((report.advantage, report.damage, meter.sides[1].hits), (Some(-6), 0, 0));
    }

    #[test]
    fn something_thrown_has_only_a_start() {
        let mut meter = Meter::default();
        watch(&mut meter, 9, [BLOW, FREE]);
        watch(&mut meter, 5, [Seen { has_shot: true, ..BLOW }, FREE]);
        watch(&mut meter, 1, [Seen { has_shot: true, ..FREE }, FREE]);
        let report = meter.report.unwrap();
        assert_eq!((report.startup, report.active, report.recovery), (Some(10), None, Some(4)));
    }
}
