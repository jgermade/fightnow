//! What is seen of the stage, which follows the players (`0x17DDA`).

use super::{Players, player::Player};
use crate::edges::Edges;

/// The size of the picture that the original shows.
const WIDTH: i16 = Edges::WIDTH;
/// The view moves when somebody is nearer than this to an edge.
const MARGIN: i16 = 0x60;
/// Apart like this, it stays in the middle of both.
const APART: u16 = 0xC0;
/// How much it moves in a step at most.
const FASTEST: [i16; 2] = [5, 1];
const TOP: i16 = 0x10;

/// What is seen of the stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    /// The first column that is seen.
    pub x: i16,
    /// How far up it is.
    pub y: i16,
    /// How many pictures have been shown, which whoever shows them has to count.
    /// There are more steps than pictures.
    pub pictures: u8,
    /// The same, also when nothing moves.
    pub all_pictures: u8,
    /// And how many steps, which the fight counts.
    pub steps: u8,
    /// The players can go as far as a wide view shows. See [`AnyGame::widen_walls`](crate::any::AnyGame::widen_walls).
    pub is_wide: bool,
}

impl Default for View {
    fn default() -> Self {
        Self { x: 0x1C0, y: 0, pictures: 0, all_pictures: 0, steps: 0, is_wide: false }
    }
}

impl View {
    /// How wide it is.
    pub const WIDTH: i16 = WIDTH;
    /// Where it can be, which is the same in every stage (`0x18E20`).
    pub const LEFT: i16 = 0x100;
    /// See [`LEFT`](Self::LEFT).
    pub const RIGHT: i16 = 0x280;

    /// Where the players have to stop.
    pub(super) fn edges(&self) -> Edges {
        if self.is_wide { self.wide_edges() } else { Edges::original(self.x) }
    }

    /// What a wide view shows.
    pub(in crate::alpha) fn wide_edges(&self) -> Edges {
        // At the ends of the stage there is nothing more to show.
        let last = Self::RIGHT + WIDTH - Edges::WIDE;
        Edges::wide((self.x - (Edges::WIDE - WIDTH) / 2).min(last).max(Self::LEFT))
    }

    /// The place in the picture of the original for a column of the stage. See [`Edges::place`].
    pub(in crate::alpha) fn place(&self, column: i16) -> i16 {
        self.edges().place(column)
    }

    /// The column of the stage for a place in the picture of the original.
    pub(in crate::alpha) fn column(&self, place: i16) -> i16 {
        self.edges().column(place)
    }

    /// Follows the players for a step.
    pub(super) fn follow(&mut self, players: &Players) {
        if players.all().any(|one| one.harm.holds_view) {
            return;
        }
        // Who is held does not count.
        let is_held = |player: &Player| player.hold.is_left_out;
        let seen = || players.all().filter(|one| !is_held(one));
        let left = seen().map(|one| one.column() - one.half_width).min();
        let right = seen().map(|one| one.column() + one.half_width).max();
        let highest = seen().map(Player::row).max();
        let (Some(left), Some(right), Some(highest)) = (left, right, highest) else { return };
        let [fastest, fastest_up] = FASTEST;
        let wanted = if (right - left) as u16 >= APART {
            (left + right) / 2 - WIDTH / 2 - self.x
        } else {
            let after = right - self.x - (WIDTH - MARGIN);
            if after >= 0 { after } else { (left - self.x - MARGIN).min(0) }
        };
        self.x = (self.x + wanted.clamp(-fastest, fastest)).clamp(Self::LEFT, Self::RIGHT);

        let wanted = highest - self.y - MARGIN;
        self.y = (self.y + wanted.clamp(-fastest_up, fastest_up)).clamp(0, TOP);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(places: [i32; 2]) -> [Player; 2] {
        places.map(|x| Player { x: x << 16, half_width: 24, ..Player::default() })
    }

    #[test]
    fn the_view_follows_who_is_near_an_edge() {
        let mut view = View::default();
        view.follow(&at([0x1E0, 0x320]).into());
        assert_eq!(view.x, 0x1C0, "in the middle of both");
        // Both are together at the right.
        view.follow(&at([0x320, 0x340]).into());
        assert_eq!(view.x, 0x1C5);
        for _ in 0..100 {
            view.follow(&at([0x3E0, 0x3E8]).into());
        }
        assert_eq!(view.x, View::RIGHT);
        for _ in 0..100 {
            view.follow(&at([0x120, 0x130]).into());
        }
        assert_eq!(view.x, View::LEFT);
    }
}
