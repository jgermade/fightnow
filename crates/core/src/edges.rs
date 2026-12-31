//! Where the players have to stop, which is what the original shows, or more than that if it is asked for.

/// Columns of the stage: the first one, and the one after the last. The rules of the original are written for a screen of
/// [`WIDTH`](Self::WIDTH) columns, so they are asked with the places of such a screen: near an edge, as far from it as there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Edges {
    pub left: i16,
    pub right: i16,
}

impl Edges {
    /// What the original shows.
    pub const WIDTH: i16 = 384;
    /// What a wide view shows.
    pub const WIDE: i16 = 512;
    const HALF: i16 = Self::WIDTH / 2;

    /// Those of the original, which shows from `x` on.
    pub fn original(x: i16) -> Self {
        Self { left: x, right: x + Self::WIDTH }
    }

    /// Those of a wide view.
    pub fn wide(left: i16) -> Self {
        Self { left, right: left + Self::WIDE }
    }

    /// The place in the screen of the original for a column of the stage. All that there is of more is in the middle.
    pub fn place(self, column: i16) -> i16 {
        let [after, before] = [column.wrapping_sub(self.left), self.right.wrapping_sub(column)];
        if after < Self::HALF {
            after
        } else if before <= Self::HALF {
            Self::WIDTH - before
        } else {
            Self::HALF + if after < before { -1 } else { 1 }
        }
    }

    /// The column of the stage for a place in the screen of the original.
    pub fn column(self, place: i16) -> i16 {
        if place < Self::HALF { self.left + place } else { self.right - Self::WIDTH + place }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_places_of_the_original_are_its_columns() {
        let edges = Edges::original(300);
        for place in -500..1000 {
            assert_eq!((edges.place(300 + place), edges.column(place)), (place, 300 + place));
        }
    }

    #[test]
    fn a_wide_view_has_more_in_the_middle() {
        let edges = Edges::wide(384);
        assert_eq!((edges.left, edges.right), (384, 896));
        let places = [320, 384, 575, 576, 639, 641, 704, 896, 960].map(|x| edges.place(x));
        assert_eq!(places, [-64, 0, 191, 191, 191, 193, 192, 384, 448]);
        assert_eq!([-64, 0, 191, 192, 384].map(|x| edges.column(x)), [320, 384, 575, 704, 896]);
    }
}
