//! Who is in a fight. Before the last one of some stories, *Juni* and *Juli* come at once.

use super::{Player, hold::Link};
use alloc::boxed::Box;
use core::ops::{Deref, DerefMut, Index, IndexMut};

/// The two players, and maybe a third one who goes with one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Players {
    pair: [Player; 2],
    /// The third one, whose number is 2.
    pub third: Option<Box<Player>>,
    /// Who of the first two is alone, and whom both of the others fight against.
    alone: usize,
    /// Which of the other two they look at (`$38`).
    pub target: usize,
    /// For how long, if both of them can still fight (`$25E`).
    pub keeps_target: u8,
    /// What who is alone keeps of the third one while they are with the other one.
    apart: Apart,
    /// Who plays goes with the third one, and it is the opponent who is alone (`$138` is 6).
    pub(super) are_friends: bool,
    /// The number of who has given the last blow (`$144`).
    pub(in crate::alpha) decided_by: u8,
}

/// What is not the same with each of the other two.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Apart {
    last_hit: u8,
    /// That of the other two.
    meter: u8,
}

impl From<[Player; 2]> for Players {
    fn from(pair: [Player; 2]) -> Self {
        Self {
            pair,
            third: None,
            alone: 0,
            target: 1,
            keeps_target: 0,
            apart: Apart::default(),
            are_friends: false,
            decided_by: 0,
        }
    }
}

impl Deref for Players {
    type Target = [Player; 2];

    fn deref(&self) -> &Self::Target {
        &self.pair
    }
}

impl DerefMut for Players {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.pair
    }
}

/// By their number.
impl Index<usize> for Players {
    type Output = Player;

    fn index(&self, number: usize) -> &Player {
        match &self.third {
            Some(third) if self.is_apart(number) => third,
            _ => &self.pair[self.place(number)],
        }
    }
}

impl IndexMut<usize> for Players {
    fn index_mut(&mut self, number: usize) -> &mut Player {
        let (is_apart, place) = (self.is_apart(number), self.place(number));
        match &mut self.third {
            Some(third) if is_apart => third,
            _ => &mut self.pair[place],
        }
    }
}

impl Players {
    /// Somebody else fights against one of the first two.
    pub(super) fn join(&mut self, alone: usize, third: Player) {
        [self.alone, self.target] = [alone, 1 - alone];
        self.third = Some(third.into());
    }

    /// Who is alone, if there are three.
    pub fn alone(&self) -> usize {
        self.alone
    }

    /// The numbers of the others. With a friend, the third one can go before.
    pub fn foes(&self) -> impl Iterator<Item = usize> + Clone + use<> {
        let second = 1 - self.alone;
        let [first, last] = if self.third.is_none() {
            [second, second]
        } else if self.are_friends && second == 1 {
            [2, second]
        } else {
            [second, 2]
        };
        core::iter::once(first).chain((last != first).then_some(last))
    }

    /// Who is the second player of the original, if they are there.
    pub(super) fn second(&self) -> Option<usize> {
        match (self.are_friends, self.alone) {
            (true, 1) => Some(2),
            (_, alone) => (alone == 1 || self.are_friends).then_some(1),
        }
    }

    /// The side of somebody, who can be the third one.
    pub fn side_of(&self, number: usize) -> usize {
        if number == 2 { 1 - self.alone } else { number }
    }

    /// Whether it is the one who is not in the pair now.
    fn is_apart(&self, number: usize) -> bool {
        number != self.alone && usize::from(self.pair[1 - self.alone].side) != number
    }

    /// Where in the pair the others are.
    fn place(&self, number: usize) -> usize {
        if number == self.alone { self.alone } else { 1 - self.alone }
    }

    /// All of them, in order.
    pub fn all(&self) -> impl DoubleEndedIterator<Item = &Player> {
        self.pair.iter().chain(self.third.as_deref())
    }

    /// All of them, in order, to change them.
    pub fn all_mut(&mut self) -> impl DoubleEndedIterator<Item = &mut Player> {
        self.pair.iter_mut().chain(self.third.as_deref_mut())
    }

    /// How many there are.
    pub fn count(&self) -> usize {
        2 + usize::from(self.third.is_some())
    }

    /// Who somebody looks at.
    pub(super) fn other_of(&self, number: usize) -> usize {
        if number == self.alone { self.target } else { self.alone }
    }

    /// The same, for what belongs to a side.
    pub(super) fn against(&self, side: u8) -> &Player {
        &self[self.other_of(side.into())]
    }

    /// Somebody, and who they look at.
    pub(super) fn couple(&mut self, number: usize) -> [&mut Player; 2] {
        let is_third = self.other_of(number).max(number) == 2;
        let alone = self.alone;
        let [first, second] = &mut self.pair;
        let [first, second] = if alone == 0 { [first, second] } else { [second, first] };
        let second = match &mut self.third {
            Some(third) if is_third && second.side != 2 => &mut **third,
            _ => second,
        };
        if number == alone { [first, second] } else { [second, first] }
    }

    /// The pair, with who is alone before the other one.
    pub(super) fn lone_first(&mut self) -> [&mut Player; 2] {
        let [first, second] = &mut self.pair;
        if self.alone == 0 { [first, second] } else { [second, first] }
    }

    /// Puts the third one in the place of the second, or back.
    pub(super) fn swap(&mut self) {
        if let Some(third) = &mut self.third {
            core::mem::swap(&mut self.pair[1 - self.alone], third);
            core::mem::swap(&mut self.pair[self.alone].last_hit, &mut self.apart.last_hit);
        }
    }

    /// Only the last blow that the third one has hit who is alone with takes its place, or goes back.
    pub(super) fn swap_hits_for(&mut self, foe: usize) {
        if foe == 2 {
            core::mem::swap(&mut self.pair[self.alone].last_hit, &mut self.apart.last_hit);
        }
    }

    /// The same, if it is about the third one.
    pub(super) fn swap_for(&mut self, foe: usize) {
        if foe == 2 {
            self.swap();
        }
    }

    /// Who is alone, and one of the others.
    pub(super) fn with(&mut self, foe: usize) -> [&mut Player; 2] {
        let alone = self.alone;
        let [first, second] = &mut self.pair;
        let [first, second] = if alone == 0 { [first, second] } else { [second, first] };
        match &mut self.third {
            Some(third) if foe == 2 => [first, third],
            _ => [first, second],
        }
    }

    /// *Juni* and *Juli* know each other while this one moves, or not any more (`0x6B760` and `0x6F15C`).
    pub(super) fn meet_partner(&mut self, number: usize) {
        const THEM: [u8; 2] = [30, 31];
        let is_one = |one: &Player| THEM.contains(&one.character.index);
        if number != self.alone
            && self.third.as_deref().is_some_and(is_one)
            && is_one(&self.pair[1 - self.alone])
        {
            self.swap_for(number);
            self.pair[1 - self.alone].partner = self.third.take();
        }
    }
    pub(super) fn leave_partner(&mut self, number: usize) {
        if let Some(partner) = self.pair[1 - self.alone].partner.take() {
            self.third = Some(partner);
            self.swap_for(number);
        }
    }

    /// The other two have the same meter: that of who has just got or used some (`0x2F004`).
    pub fn share_meter(&mut self) {
        let Some(third) = &mut self.third else { return };
        let second = &mut self.pair[1 - self.alone];
        let meter = &mut self.apart.meter;
        // When style V of the second of two friends is over, the first one still has what was left (`0x27D12`).
        for one in [&mut *second, &mut **third] {
            if core::mem::take(&mut one.has_run_out) && self.are_friends && one.number == 1 {
                one.meter = *meter;
            }
        }
        *meter = if second.meter == *meter { third.meter } else { second.meter };
        [second.meter, third.meter] = [*meter; 2];
    }

    /// The computer looks at how far the blows of somebody go in two tables, and all but the first player share the second one.
    /// It has the blows of the last of them (`0x2F15C`).
    pub(super) fn share_reach(&mut self, shares: impl Fn(u8) -> bool) {
        let last = self.all().max_by_key(|one| one.number).map(|one| one.character);
        for player in self.all_mut() {
            player.reaches_as = last.filter(|_| shares(player.number));
        }
    }

    /// *Balrog* does it to all of his foes, but not if they are two friends, as then he would do it to himself (`0x2FCF8`).
    pub(super) fn stagger(&mut self, number: usize) {
        if !core::mem::take(&mut self[number].staggers) {
            return;
        }
        if number != self.alone {
            let alone = self.alone;
            self[alone].stagger();
        } else if !self.are_friends {
            for foe in self.foes() {
                self[foe].stagger();
            }
        }
    }

    /// Everybody knows whether there is somebody else of their side who can still fight.
    pub(super) fn tell_company(&mut self) {
        let able = [0, 1]
            .map(|side| self.all().filter(|one| one.team == side && !one.is_beaten()).count());
        for player in self.all_mut() {
            let own = usize::from(!player.is_beaten());
            player.has_company = able[usize::from(player.team)] > own;
        }
        let are_alive =
            [0, 1].map(|side| self.all().filter(|one| one.team == side && !one.is_dead()).count());
        for player in self.all_mut() {
            let own = usize::from(!player.is_dead());
            player.is_company_dead = are_alive[usize::from(player.team)] == own;
        }
    }

    /// Who has won the round has done it for all those of their side (`$148`).
    pub(super) fn share_victory(&mut self) {
        let mut won = [None; 2];
        let mut decided_by = self.decided_by;
        for player in self.all_mut() {
            if core::mem::take(&mut player.has_decided) {
                decided_by = player.number;
                won[usize::from(player.team)] = Some(player.victory);
            }
        }
        for player in self.all_mut() {
            player.victory = won[usize::from(player.team)].unwrap_or(player.victory);
        }
        self.decided_by = decided_by;
    }

    /// Whether each side is beaten.
    pub(super) fn beaten(&self) -> [bool; 2] {
        self.are_sides(Player::is_beaten)
    }

    /// Whether something is true for all of those of each side.
    pub(super) fn are_sides(&self, is_so: impl Fn(&Player) -> bool) -> [bool; 2] {
        [0, 1].map(|side| self.all().filter(|one| one.team == side).all(&is_so))
    }

    /// Who is alone looks at once at the one who holds them (`0x2E4FE`).
    pub(super) fn look_at_holder(&mut self, index: usize) {
        if self.third.is_some()
            && index != self.alone
            && self[index].hold.link == Link::Holds
            && self[self.alone].hold.link == Link::IsHeld
        {
            self.target = index;
        }
    }

    /// Who is alone looks at the nearest of the other two from time to time (`0x279F8`).
    pub(super) fn choose_target(&mut self) {
        let keeps = if self.are_friends { 0x3C } else { 0x1E };
        let Some(third) = &self.third else { return };
        let near = 1 - self.alone;
        let [first, second] = [self.alone, near].map(|place| &self.pair[place]);
        if first.hold.link != Link::None {
            self.target = if second.hold.link != Link::None { near } else { 2 };
            return;
        }
        let is_beaten = [second.is_beaten(), third.is_beaten()];
        if is_beaten == [false; 2] && self.keeps_target != 0 {
            self.keeps_target -= 1;
            return;
        }
        self.keeps_target = keeps;
        let apart = |one: &Player| one.column().wrapping_sub(first.column()).wrapping_abs();
        let is_second_near = apart(third) >= apart(second);
        match is_beaten {
            [false, true] => self.target = near,
            [true, false] => self.target = 2,
            [false, false] => self.target = if is_second_near { near } else { 2 },
            [true, true] => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests;
    use crate::alpha::{
        character::{Character, Style, Way},
        fight::{
            Fight,
            hurt::{End, Hurt},
            player::{Action, Shadows},
        },
        hud::won,
    };

    /// Three of them, where the second one of the pair is a friend of the third, or a foe of who is alone.
    fn three(are_friends: bool) -> Fight {
        let program = tests::program();
        let mut fight = tests::start(&program);
        let character = Character { index: 0, style: Style::A, is_bare: false };
        if are_friends {
            fight.join_friend(&program, 1, character).unwrap();
        } else {
            fight.join(&program, 0, character).unwrap();
        }
        fight
    }

    #[test]
    fn nobody_has_jumped_before_a_fight() {
        let fight = three(false);
        assert_eq!(
            fight.players.all().map(|one| one.way).collect::<alloc::vec::Vec<_>>(),
            [Way::Unknown, Way::Unknown, Way::None]
        );
    }

    #[test]
    fn a_side_has_company_while_another_one_can_fight() {
        let mut fight = three(true);
        fight.players.tell_company();
        assert!(fight.players[0].has_company && fight.players[2].has_company);
        assert!(!fight.players[1].has_company);
        fight.players[2].health = -1;
        fight.players.tell_company();
        assert!(!fight.players[0].has_company && fight.players[2].has_company);
    }

    #[test]
    fn the_victory_is_of_all_the_side() {
        let mut fight = three(true);
        for player in fight.players.all_mut() {
            player.victory = won::PERFECT;
        }
        (fight.players[2].victory, fight.players[2].has_decided) = (won::BY_TIME, true);
        fight.players.share_victory();
        // The third one is the second of two friends, who are counted from the first side.
        assert_eq!(fight.players.decided_by, fight.players[2].number);
        assert_eq!(
            [0, 1, 2].map(|one| fight.players[one].victory),
            [won::BY_TIME, won::PERFECT, won::BY_TIME]
        );
    }

    #[test]
    fn nobody_comes_in_when_there_are_two_friends() {
        let program = tests::program();
        for are_friends in [false, true] {
            let mut fight = three(are_friends);
            let _ = fight.open(&program, 0);
            assert_eq!(fight.waits_for.is_none(), are_friends);
        }
    }

    #[test]
    fn those_together_share_the_meter() {
        let mut fight = three(true);
        for player in fight.players.all_mut() {
            player.meter = 5;
        }
        fight.players.share_meter();
        fight.players[2].meter = 9;
        fight.players.share_meter();
        assert_eq!([0, 1, 2].map(|one| fight.players[one].meter), [9, 5, 9]);
        // The end of style V of the second one does not take what was left.
        assert_eq!(fight.players[2].number, 1);
        (fight.players[2].meter, fight.players[2].has_run_out) = (0, true);
        fight.players.share_meter();
        assert_eq!([0, 1, 2].map(|one| fight.players[one].meter), [9, 5, 9]);
        (fight.players[0].meter, fight.players[0].has_run_out) = (0, true);
        fight.players.share_meter();
        assert_eq!([0, 1, 2].map(|one| fight.players[one].meter), [0, 5, 0]);
    }

    #[test]
    fn style_v_says_when_it_runs_out() {
        let program = tests::program();
        let mut fight = tests::start(&program);
        fight.players[0].meter = 1;
        fight.players[0].shadows = Some(Shadows::new(1));
        for left in [true, true, false] {
            assert!(!fight.players[0].has_run_out);
            fight.step(&program, Default::default()).unwrap();
            assert_eq!(fight.players[0].shadows.is_some(), left);
        }
        assert!(fight.players[0].has_run_out);
    }

    #[test]
    fn only_juni_and_juli_know_each_other() {
        let mut fight = three(false);
        fight.players.meet_partner(1);
        assert!(fight.players[1].partner.is_none());
        fight.players[1].character.index = 30;
        fight.players[2].character.index = 31;
        fight.players.meet_partner(1);
        assert!(fight.players[1].partner.is_some());
        fight.players.leave_partner(1);
        assert!(fight.players.third.is_some());
    }

    #[test]
    fn a_run_staggers_all_the_foes_but_not_two_friends() {
        for are_friends in [false, true] {
            let mut fight = three(are_friends);
            let alone = fight.players.alone();
            fight.players[alone].staggers = true;
            for foe in fight.players.foes() {
                fight.players[foe].action = Action::Hurt(Hurt::End(End::Slide, 2));
                fight.players[foe].animation.steps = 0xC;
            }
            fight.players.stagger(alone);
            for foe in fight.players.foes() {
                let steps = fight.players[foe].animation.steps;
                assert_eq!(steps, if are_friends { 0xC } else { 0x1E });
            }
        }
    }

    #[test]
    fn each_foe_has_the_last_blow_that_hit() {
        let mut fight = three(false);
        fight.players[0].last_hit = 3;
        fight.players.swap_hits_for(2);
        assert_eq!(fight.players[0].last_hit, 0);
        fight.players[0].last_hit = 7;
        fight.players.swap_hits_for(2);
        assert_eq!(fight.players[0].last_hit, 3);
        fight.players.swap_hits_for(1);
        assert_eq!(fight.players[0].last_hit, 3);
    }
}
