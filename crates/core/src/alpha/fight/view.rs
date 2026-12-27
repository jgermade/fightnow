//! What is seen of the stage, which follows the players (`0x17DDA`).

use super::player::Player;

/// The size of the picture that the original shows.
const WIDTH: i16 = 0x180;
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
}

impl Default for View {
    fn default() -> Self {
        Self { x: 0x1C0, y: 0, pictures: 0, all_pictures: 0, steps: 0 }
    }
}

impl View {
    /// How wide it is.
    pub const WIDTH: i16 = WIDTH;
    /// Where it can be, which is the same in every stage (`0x18E20`).
    pub const LEFT: i16 = 0x100;
    /// See [`LEFT`](Self::LEFT).
    pub const RIGHT: i16 = 0x280;

    /// Follows the players for a step.
    pub(super) fn follow(&mut self, players: &[Player; 2]) {
        if players.iter().any(|one| one.harm.holds_view) {
            return;
        }
        // Who is held does not count.
        let is_held = |player: &Player| player.hold.is_left_out;
        let [a, b] = match players {
            [held, other] if is_held(held) => [other, other],
            [other, held] if is_held(held) => [other, other],
            [a, b] => [a, b],
        };
        let left = (a.column() - a.half_width).min(b.column() - b.half_width);
        let right = (a.column() + a.half_width).max(b.column() + b.half_width);
        let [fastest, fastest_up] = FASTEST;
        let wanted = if (right - left) as u16 >= APART {
            (left + right) / 2 - WIDTH / 2 - self.x
        } else {
            let after = right - self.x - (WIDTH - MARGIN);
            if after >= 0 { after } else { (left - self.x - MARGIN).min(0) }
        };
        self.x = (self.x + wanted.clamp(-fastest, fastest)).clamp(Self::LEFT, Self::RIGHT);

        let highest = a.row().max(b.row());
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
        view.follow(&at([0x1E0, 0x320]));
        assert_eq!(view.x, 0x1C0, "in the middle of both");
        // Both are together at the right.
        view.follow(&at([0x320, 0x340]));
        assert_eq!(view.x, 0x1C5);
        for _ in 0..100 {
            view.follow(&at([0x3E0, 0x3E8]));
        }
        assert_eq!(view.x, View::RIGHT);
        for _ in 0..100 {
            view.follow(&at([0x120, 0x130]));
        }
        assert_eq!(view.x, View::LEFT);
    }
}
