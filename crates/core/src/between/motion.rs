//! Where each part of a drawing goes in the next one, and how both are half of the way.
//!
//! The drawings are cut in blocks. Each one looks for the place of the other drawing that is more like it, not far from where
//! those around go. It is done from each drawing to the other, and they have to agree: who goes to a place comes back from it.
//! Then the points of the nearest drawing are moved. Two colors are never mixed.

use super::art::{Art, FINE, LARGER, NOTHING};
use crate::palette::Rgb;
use alloc::{vec, vec::Vec};

/// Side of a block, in points.
const BLOCK: usize = 4;
/// How far things are looked for, in pairs of points.
const FAR: i32 = 9;
/// The same when the place is nearly known, in points.
const NEAR: i32 = 2;
/// The points around the middle of a block that are compared, to each side.
const AROUND: i32 = 3;
/// What all is counted in: a level of color is 16.
const UNIT: i32 = 16;
/// The most that two colors are different.
const APART: i32 = 60;
/// A point that finds nothing in its place, and nothing that finds a point.
const LOST: i32 = 70;
const FOUND: i32 = 35;
/// Blocks that move differently by more points than these are of different things.
const TEAR: i32 = 7 * FINE;
/// The same to give all of a thing the same move.
const ALIKE: i32 = 3 * FINE;
/// How often the blocks look at those around, at most, and how often both drawings ask each other.
const LOOKS: usize = 8;
const ROUNDS: usize = 3;
/// Two ways to the middle are good if what differs is one of these parts of the drawing at most.
const GOOD: usize = 150;
/// What a difference between the moves of two blocks costs, for each point, and the most that is counted.
const WEIGHT: i32 = 2;
const MOST: i32 = 6 * UNIT;

type Move = [i32; 2];

/// How long a move is, in units.
fn length(x: i32, y: i32) -> i32 {
    ((x * x + y * y) * UNIT * UNIT).isqrt()
}

/// The colors of a drawing, with nothing around it.
struct Points {
    width: i32,
    height: i32,
    colors: Vec<Option<[i16; 3]>>,
}

impl Points {
    fn new(art: &Art, colors: &[Rgb]) -> Self {
        let point = |dot: &u16| colors.get(usize::from(*dot)).map(|color| color.map(i16::from));
        Self {
            width: art.width as i32,
            height: art.height as i32,
            colors: art.dots.iter().map(point).collect(),
        }
    }

    fn get(&self, x: i32, y: i32) -> Option<[i16; 3]> {
        let is_in = (0..self.width).contains(&x) && (0..self.height).contains(&y);
        is_in.then(|| self.colors[(y * self.width + x) as usize]).flatten()
    }

    /// With half as many points to each side.
    fn half(&self) -> Self {
        let (width, height) = (self.width / 2, self.height / 2);
        let point = |i: i32| {
            let (x, y) = (2 * (i % width), 2 * (i / width));
            let (mut sum, mut count) = ([0; 3], 0);
            for color in
                [(0, 0), (1, 0), (0, 1), (1, 1)].iter().filter_map(|(i, j)| self.get(x + i, y + j))
            {
                count += 1;
                (0..3).for_each(|i| sum[i] += color[i]);
            }
            (count >= 2).then(|| sum.map(|sum| sum / count))
        };
        Self { width, height, colors: (0..width * height).map(point).collect() }
    }
}

/// The same points in rows with room at the sides, which are faster to compare.
struct Rows {
    /// How many points a row has, and how many of them are out at each side.
    stride: usize,
    room: i32,
    /// Red, green, blue, and all the bits if there is something.
    colors: [Vec<i16>; 4],
}

impl Rows {
    fn new(points: &Points, room: i32) -> Self {
        let stride = (points.width + 2 * room) as usize;
        let count = stride * (points.height + 2 * room) as usize;
        let mut colors = [0; 4].map(|_: i32| vec![0; count]);
        for (i, color) in points.colors.iter().enumerate() {
            let Some([red, green, blue]) = *color else { continue };
            let i = i as i32;
            let (x, y) = (i % points.width + room, i / points.width + room);
            let place = y as usize * stride + x as usize;
            (0..4).for_each(|i| colors[i][place] = [red, green, blue, -1][i]);
        }
        Self { stride, room, colors }
    }

    /// Some points of a row, which can be out.
    fn row(&self, x: i32, y: i32, count: usize) -> [&[i16]; 4] {
        let start = (y + self.room) as usize * self.stride + (x + self.room) as usize;
        self.colors.each_ref().map(|color| &color[start..start + count])
    }
}

/// How different the points of two rows are.
fn compare(one: [&[i16]; 4], other: [&[i16]; 4], out: &mut [i32]) {
    let count = out.len();
    let ([r, g, b, is], [r2, g2, b2, is2]) =
        (one.map(|one| &one[..count]), other.map(|other| &other[..count]));
    for i in 0..count {
        let sum = (r[i] - r2[i]).abs() + (g[i] - g2[i]).abs() + (b[i] - b2[i]).abs();
        // A third of it.
        let apart = ((i32::from(sum) * 21846) >> 16).min(APART);
        let (is, is2) = (i32::from(is[i]), i32::from(is2[i]));
        out[i] = apart & is & is2 | LOST & is & !is2 | FOUND & !is & is2;
    }
}

/// What each move costs to each block.
struct Costs {
    columns: usize,
    rows: usize,
    /// How far the moves go to each side.
    reach: i32,
    /// For each block, those of all the moves, row by row.
    all: Vec<i32>,
}

impl Costs {
    fn count(&self) -> usize {
        side(self.reach) * side(self.reach)
    }

    fn of(&self, block: usize) -> &[i32] {
        &self.all[block * self.count()..][..self.count()]
    }

    fn take(&self, which: usize) -> Move {
        let side = side(self.reach);
        [(which % side) as i32 - self.reach, (which / side) as i32 - self.reach]
    }

    /// The blocks at the four sides of one.
    fn sides(&self, block: usize) -> impl Iterator<Item = usize> + use<> {
        let (columns, last) = (self.columns, self.columns * (self.rows - 1));
        let x = block % columns;
        [
            (x + 1 < columns).then_some(block + 1),
            x.checked_sub(1).map(|_| block - 1),
            (block < last).then_some(block + columns),
            block.checked_sub(columns),
        ]
        .into_iter()
        .flatten()
    }

    /// Compares two drawings with all the moves. `step` is the side of the blocks in their points.
    fn new(from: &Points, to: &Points, step: i32) -> Self {
        const WINDOW: usize = 2 * AROUND as usize + 1;
        let (width, height) = (from.width, from.height);
        let (columns, rows) = ((width / step) as usize, (height / step) as usize);
        let mut costs = Self { columns, rows, reach: FAR, all: Vec::new() };
        let count = costs.count();
        costs.all = vec![0; columns * rows * count];
        let (from, to) = (Rows::new(from, AROUND), Rows::new(to, AROUND + FAR));
        // For each row, and with all of those over it, the sums of all that is at the left of each point.
        let stride = width as usize + WINDOW;
        let mut sums = vec![0; stride * (height as usize + WINDOW)];
        let mut line = vec![0; stride - 1];
        for which in 0..count {
            let [dx, dy] = costs.take(which);
            for (y, two) in (-AROUND..).zip(0..height as usize + WINDOW - 1) {
                let own = from.row(-AROUND, y, stride - 1);
                compare(own, to.row(dx - AROUND, y + dy, stride - 1), &mut line);
                let (before, after) = sums[two * stride..].split_at_mut(stride);
                let mut sum = 0;
                for ((after, before), one) in after[1..].iter_mut().zip(&before[1..]).zip(&line) {
                    sum += one;
                    *after = before + sum;
                }
            }
            let far = length(dx, dy) * 3 / 20;
            for row in 0..rows {
                let middle = |at: usize| at * step as usize + step as usize / 2;
                let top = &sums[middle(row) * stride..][..stride];
                let bottom = &sums[(middle(row) + WINDOW) * stride..][..stride];
                for column in 0..columns {
                    let (x, last) = (middle(column), middle(column) + WINDOW);
                    let sum = bottom[last] - bottom[x] - top[last] + top[x];
                    costs.all[(row * columns + column) * count + which] =
                        sum * UNIT / (WINDOW * WINDOW) as i32 + far;
                }
            }
        }
        costs
    }

    /// The best move of each block, not far from those at its sides: each unit of difference costs `weight`, up to `most`.
    /// `base` is what each one has moved before.
    fn smooth(
        &self,
        base: Option<&[Move]>,
        weight: i32,
        most: i32,
        start: Option<Vec<usize>>,
    ) -> Vec<usize> {
        let blocks = self.columns * self.rows;
        let best = |costs: &[i32]| {
            let least = costs.iter().copied().fold(i32::MAX, i32::min);
            costs.iter().position(|cost| *cost == least).unwrap_or(0)
        };
        let mut chosen =
            start.unwrap_or_else(|| (0..blocks).map(|block| best(self.of(block))).collect());
        // What a difference between two moves costs less than the largest one that matters.
        let widest = most / UNIT + 1;
        let table: Vec<i32> = (0..side(widest) * side(widest))
            .map(|i| {
                let (x, y) =
                    ((i % side(widest)) as i32 - widest, (i / side(widest)) as i32 - widest);
                (length(x, y).min(most) - most) * weight
            })
            .collect();
        let before = |block: usize| base.map_or([0; 2], |base| base[block]);
        let mut costs = vec![0; self.count()];
        let row = side(self.reach);
        // Those whose sides have changed since they were looked at.
        let mut is_old = vec![true; blocks];
        for look in 0..2 * LOOKS {
            for block in 0..blocks {
                let is_turn = (block / self.columns + block % self.columns) % 2 == look % 2;
                if !is_turn || !core::mem::take(&mut is_old[block]) {
                    continue;
                }
                costs.copy_from_slice(self.of(block));
                let own = before(block);
                for other in self.sides(block) {
                    let (step, from) = (self.take(chosen[other]), before(other));
                    // From where they go to where the first of the moves of this one goes.
                    let x = own[0] - self.reach - from[0] - step[0];
                    let y = own[1] - self.reach - from[1] - step[1];
                    let range = |start: i32| {
                        let first = (-widest - start).clamp(0, row as i32);
                        first..(widest + 1 - start).clamp(first, row as i32)
                    };
                    let columns = range(x);
                    if columns.is_empty() {
                        continue;
                    }
                    for j in range(y) {
                        let start = (y + j + widest) * side(widest) as i32 + x + widest;
                        let line = &table[(start + columns.start) as usize..];
                        let at = j as usize * row;
                        let costs =
                            &mut costs[at + columns.start as usize..at + columns.end as usize];
                        costs.iter_mut().zip(line).for_each(|(cost, less)| *cost += less);
                    }
                }
                let one = best(&costs);
                if one != chosen[block] {
                    chosen[block] = one;
                    self.sides(block).for_each(|other| is_old[other] = true);
                }
            }
        }
        chosen
    }

    /// The same costs, with what it costs not to come back from where each move goes.
    fn agreeing(&self, back: &[usize]) -> Self {
        let mut all = self.all.clone();
        // What each distance costs.
        const WIDEST: i32 = 2 * FAR;
        let price = |i: usize| {
            let (x, y) = ((i % side(WIDEST)) as i32 - WIDEST, (i / side(WIDEST)) as i32 - WIDEST);
            length(x, y).min(6 * UNIT) * 3 / 2
        };
        let prices: Vec<i32> = (0..side(WIDEST) * side(WIDEST)).map(price).collect();
        for (block, costs) in all.chunks_exact_mut(self.count()).enumerate() {
            let (x, y) = ((block % self.columns) as i32, (block / self.columns) as i32);
            for (which, cost) in costs.iter_mut().enumerate() {
                let [dx, dy] = self.take(which);
                // A block is two of these points.
                let at = |at: i32, by: i32, count: usize| {
                    (at + (by + 1).div_euclid(2)).clamp(0, count as i32 - 1) as usize
                };
                let other = at(y, dy, self.rows) * self.columns + at(x, dx, self.columns);
                let [bx, by] = self.take(back[other]);
                let row = (by + dy + WIDEST) as usize * side(WIDEST);
                *cost += prices[row + (bx + dx + WIDEST) as usize];
            }
        }
        Self { all, ..*self }
    }
}

const fn side(reach: i32) -> usize {
    (2 * reach + 1) as usize
}

/// Where the blocks of a drawing go in the other one, in parts of a point, and what each one costs there.
struct Flow {
    columns: usize,
    rows: usize,
    moves: Vec<Move>,
    costs: Vec<i32>,
}

impl Flow {
    /// Looks around where each block goes with all the points.
    fn fine(from: &Points, to: &Points, base: Vec<Move>) -> Self {
        let (columns, rows) = (from.width as usize / BLOCK, from.height as usize / BLOCK);
        let mut costs = Costs { columns, rows, reach: NEAR, all: Vec::new() };
        const WINDOW: usize = 2 * AROUND as usize + 1;
        let (from, to) = (Rows::new(from, AROUND), Rows::new(to, AROUND + 2 * FAR + NEAR));
        let mut line = [0; WINDOW];
        for (block, base) in base.iter().enumerate() {
            let middle = |at: usize| (at * BLOCK + BLOCK / 2) as i32 - AROUND;
            let (x, y) = (middle(block % columns), middle(block / columns));
            for which in 0..costs.count() {
                let step = costs.take(which);
                let mut sum = 0;
                for y in y..y + WINDOW as i32 {
                    let there = to.row(x + base[0] + step[0], y + base[1] + step[1], WINDOW);
                    compare(from.row(x, y, WINDOW), there, &mut line);
                    sum += line.iter().sum::<i32>();
                }
                costs.all.push(sum * UNIT / (WINDOW * WINDOW) as i32);
            }
        }
        let chosen = costs.smooth(Some(&base), 1, 12 * UNIT, None);
        let moves = base.iter().zip(&chosen).map(|(base, which)| {
            let step = costs.take(*which);
            [base[0] + step[0], base[1] + step[1]].map(|one| one * FINE)
        });
        let paid = chosen.iter().enumerate().map(|(block, which)| costs.of(block)[*which]);
        let flow = Self { columns, rows, moves: moves.collect(), costs: paid.collect() };
        flow.soft().soft()
    }

    /// Each block moves more like those around it that are of the same thing.
    fn soft(self) -> Self {
        let near = |one: Move, other: Move| (0..2).all(|i| (one[i] - other[i]).abs() <= ALIKE);
        let soft = |(block, own): (usize, &Move)| {
            let (x, y) = ((block % self.columns) as i32, (block / self.columns) as i32);
            let (mut sum, mut all) = (own.map(|one| 20 * one), 20);
            for i in (0..9).filter(|i| *i != 4) {
                let clamped = |at: i32, count: usize| at.clamp(0, count as i32 - 1) as usize;
                let place = clamped(y + i / 3 - 1, self.rows) * self.columns
                    + clamped(x + i % 3 - 1, self.columns);
                let other = self.moves[place];
                if near(*own, other) {
                    let part = if i % 2 == 1 { 10 } else { 7 };
                    (0..2).for_each(|i| sum[i] += part * other[i]);
                    all += part;
                }
            }
            sum.map(|sum| sum / all)
        };
        Self { moves: self.moves.iter().enumerate().map(soft).collect(), ..self }
    }

    /// The move of a point: something between those of the blocks around, unless they are of different things.
    fn at(&self, x: usize, y: usize) -> Move {
        // In parts of eight, from the middle of a block to that of the next one.
        const WHOLE: i32 = 2 * BLOCK as i32;
        let between = |at: usize| {
            let at = 2 * at as i32 + 1 - BLOCK as i32;
            (at.div_euclid(WHOLE), at.rem_euclid(WHOLE))
        };
        let ((column, right), (row, down)) = (between(x), between(y));
        let around = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| {
            let clamped = |at: i32, count: usize| at.clamp(0, count as i32 - 1) as usize;
            let block =
                clamped(row + j, self.rows) * self.columns + clamped(column + i, self.columns);
            let part = |by: i32, is_next: i32| if is_next == 1 { by } else { WHOLE - by };
            (self.moves[block], part(right, i) * part(down, j))
        });
        let nearest = around.iter().rev().max_by_key(|(_, part)| *part).map_or([0; 2], |one| one.0);
        let is_same = |one: &Move| (0..2).all(|i| (one[i] - nearest[i]).abs() <= TEAR);
        let [x, y, all] =
            around.iter().filter(|(one, _)| is_same(one)).fold([0; 3], |sum, (one, part)| {
                [sum[0] + one[0] * part, sum[1] + one[1] * part, sum[2] + part]
            });
        [x / all, y / all]
    }

    /// How each point of the new drawing has moved from the old one, after a part of the way. There is nothing where nobody
    /// goes near.
    fn arrivals(&self, art: &Art, (part, all): (i32, i32)) -> Vec<Option<Move>> {
        /// How far from a point it can be to go there.
        const REACH: i32 = FINE * 19 / 20;
        let width = art.width;
        let mut best: Vec<(i32, Move)> = vec![(i32::MAX, [0; 2]); art.dots.len()];
        for place in (0..art.dots.len()).filter(|place| art.dots[*place] != NOTHING) {
            let (x, y) = (place % width, place / width);
            let step = self.at(x, y).map(|one| one * part / all);
            let to = [x as i32 * FINE + step[0], y as i32 * FINE + step[1]];
            let cost = self.costs[y / BLOCK * self.columns + x / BLOCK] * 3 / 25;
            for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (x, y) = (to[0].div_euclid(FINE) + i, to[1].div_euclid(FINE) + j);
                let is_in = (0..width as i32).contains(&x) && (0..art.height as i32).contains(&y);
                let (dx, dy) = (x * FINE - to[0], y * FINE - to[1]);
                let far = (dx * dx + dy * dy).isqrt();
                // Of those that go to the same place, the one that is surer.
                if is_in && far < REACH {
                    let best = &mut best[y as usize * width + x as usize];
                    if far + cost < best.0 {
                        *best = (far + cost, step);
                    }
                }
            }
        }
        // Those that have nobody go as the nearest ones, so that they can be seen up to their edges.
        for _ in 0..5 {
            let new: Vec<(usize, (i32, Move))> = (0..best.len())
                .filter(|place| best[*place].0 == i32::MAX)
                .filter_map(|place| {
                    let far = |at: usize| {
                        if at % width == place % width || at / width == place / width {
                            1
                        } else {
                            2
                        }
                    };
                    let near =
                        around(place, width, best.len()).filter(|at| best[*at].0 != i32::MAX);
                    let one = near
                        .map(|at| (best[at].0 + far(at) * FINE, best[at].1))
                        .min_by_key(|one| one.0);
                    one.map(|one| (place, one))
                })
                .collect();
            new.into_iter().for_each(|(place, one)| best[place] = one);
        }
        let mut moves: Vec<Option<Move>> =
            best.into_iter().map(|(cost, step)| (cost != i32::MAX).then_some(step)).collect();
        // And together with those around.
        for _ in 0..2 {
            let soft = |place: usize| {
                let own = moves[place]?;
                let (mut sum, mut all) = (own.map(|one| 4 * one), 4);
                for at in around(place, width, moves.len()) {
                    let Some(other) = moves[at] else { continue };
                    if (0..2).all(|i| (own[i] - other[i]).abs() <= 2 * FINE) {
                        let is_side = at % width == place % width || at / width == place / width;
                        let part = if is_side { 2 } else { 1 };
                        (0..2).for_each(|i| sum[i] += part * other[i]);
                        all += part;
                    }
                }
                Some(sum.map(|sum| sum / all))
            };
            moves = (0..moves.len()).map(soft).collect();
        }
        moves
    }

    /// Moves the points of a drawing a part of the way.
    fn moved(&self, art: &Art, way: (i32, i32)) -> Vec<u16> {
        const HALF: i32 = FINE / LARGER as i32 / 2;
        let moves = self.arrivals(art, way);
        art.sampled(&art.larger(), |place| {
            let step = moves[place]?;
            let from = |at: usize, step: i32| at as i32 * FINE + HALF - step;
            Some([from(place % art.width, step[0]), from(place / art.width, step[1]), 0])
        })
    }
}

/// The way from a drawing to another one.
pub(super) struct Way {
    drawings: [Art; 2],
    flows: [Flow; 2],
}

/// Finds the way between two drawings, a part of it each time, because all of it takes longer than a picture.
pub(super) struct Work {
    drawings: [Art; 2],
    points: [Points; 2],
    colors: Vec<Rgb>,
    done: usize,
    /// For each side, with half of the points.
    costs: Vec<Costs>,
    chosen: Vec<Vec<usize>>,
    flows: Vec<Flow>,
}

impl Work {
    /// Both drawings are [together](Art::together). `colors` has that of each dot.
    pub(super) fn new(drawings: [Art; 2], colors: Vec<Rgb>) -> Self {
        let points = [0, 1].map(|i| Points::new(&drawings[i], &colors));
        let (costs, chosen, flows) = Default::default();
        Self { drawings, points, colors, done: 0, costs, chosen, flows }
    }

    /// Does the next part. Returns whether that was all.
    pub(super) fn step(&mut self) -> bool {
        const FIRST: usize = 4;
        const AGREED: usize = FIRST + 2 * ROUNDS;
        const LAST: usize = AGREED + 2;
        let side = self.done % 2;
        match self.done {
            0..2 => {
                let halves = [self.points[side].half(), self.points[1 - side].half()];
                self.costs.push(Costs::new(&halves[0], &halves[1], BLOCK as i32 / 2));
            }
            2..FIRST => self.chosen.push(self.costs[side].smooth(None, WEIGHT, MOST, None)),
            FIRST..AGREED => {
                // Each one asks the other for what it had chosen before.
                let start = self.chosen[self.chosen.len() - 2].clone();
                let back = &self.chosen[self.chosen.len() - 1 - 2 * side];
                let new = self.costs[side].agreeing(back).smooth(None, WEIGHT, MOST, Some(start));
                self.chosen.push(new);
            }
            AGREED..LAST => {
                let costs = &self.costs[side];
                let chosen = &self.chosen[self.chosen.len() - 2 + side];
                let base = chosen.iter().map(|which| costs.take(*which).map(|one| 2 * one));
                let flow = Flow::fine(&self.points[side], &self.points[1 - side], base.collect());
                self.flows.push(flow);
            }
            // To finish is as much as another part.
            _ => return true,
        }
        self.done += 1;
        false
    }

    /// The way, once it is known, and whether what there is in it can be seen.
    pub(super) fn finish(self) -> Option<(Way, bool)> {
        let flows = self.flows.try_into().ok()?;
        let way = Way { drawings: self.drawings, flows };
        let is_good = way.is_good(&self.colors);
        Some((way, is_good))
    }
}

impl Way {
    fn both(&self, (part, all): (i32, i32)) -> [Vec<u16>; 2] {
        let [first, second] = &self.drawings;
        [self.flows[0].moved(first, (part, all)), self.flows[1].moved(second, (all - part, all))]
    }

    /// Whether what is between them can be seen: both ways to the middle are nearly the same.
    fn is_good(&self, colors: &[Rgb]) -> bool {
        let [first, second] = self.both((1, 2));
        let count = |art: &Art| art.dots.iter().filter(|dot| **dot != NOTHING).count();
        let points = self.drawings.iter().map(count).sum::<usize>() / 2;
        differences(&first, &second, self.drawings[0].width, colors) * GOOD <= points
    }

    /// The drawing that is nearer after a part of the way.
    pub(super) fn nearest(&self, (part, all): (i32, i32)) -> Art {
        self.drawings[usize::from(2 * part > all)].clone()
    }

    /// What there is after a part of the way.
    pub(super) fn at(&self, (part, all): (i32, i32)) -> Art {
        // That of the nearest drawing.
        let nearest = usize::from(2 * part > all);
        let moved = |which: usize| {
            let part = if which == 0 { part } else { all - part };
            self.flows[which].moved(&self.drawings[which], (part, all))
        };
        let like = &self.drawings[0];
        let dots = tidy(moved(nearest), like.width, || moved(1 - nearest));
        Art { dots, ..*like }
    }
}

/// The eight places around one, inside.
pub(super) fn around(place: usize, width: usize, count: usize) -> impl Iterator<Item = usize> {
    let (x, y) = ((place % width) as i32, (place / width) as i32);
    let height = (count / width) as i32;
    (0..9).filter(|i| *i != 4).filter_map(move |i| {
        let (x, y) = (x + i % 3 - 1, y + i / 3 - 1);
        ((0..width as i32).contains(&x) && (0..height).contains(&y))
            .then(|| y as usize * width + x as usize)
    })
}

/// How many points are of something thick that is only in one of them, or that has other colors.
fn differences(one: &[u16], other: &[u16], width: usize, colors: &[Rgb]) -> usize {
    const OTHER_COLOR: i32 = 30;
    let count = one.len();
    let is_there = |dot: u16| dot != NOTHING;
    let alone: Vec<bool> =
        one.iter().zip(other).map(|(a, b)| is_there(*a) != is_there(*b)).collect();
    let apart = |a: u16, b: u16| {
        let (a, b) = (colors[usize::from(a)], colors[usize::from(b)]);
        (0..3).map(|i| i32::from(a[i].abs_diff(b[i]))).sum::<i32>() / 3
    };
    let has_other = |place: usize| {
        let same = |at: usize| is_there(other[at]) && apart(one[place], other[at]) <= OTHER_COLOR;
        is_there(one[place])
            && is_there(other[place])
            && !same(place)
            && !around(place, width, count).any(same)
    };
    let others: Vec<bool> = (0..count).map(has_other).collect();
    let thick = |points: &[bool], most: usize| {
        let around = |place: usize| around(place, width, count).filter(|at| points[*at]).count();
        (0..count).filter(|place| around(*place) + usize::from(points[*place]) >= most).count()
    };
    thick(&alone, 8) + thick(&others, 7)
}

/// Fills what has been left between things that go to different sides with what the other drawing has there, and takes away
/// what is alone.
fn tidy(mut dots: Vec<u16>, width: usize, other: impl FnOnce() -> Vec<u16>) -> Vec<u16> {
    /// Gaps as wide as twice this are filled.
    const GAP: usize = 3;
    const LEAST: usize = 25;
    let count = dots.len();
    let is_there: Vec<bool> = dots.iter().map(|dot| *dot != NOTHING).collect();
    let closed = closed(&is_there, width, GAP);
    if closed != is_there {
        let other = other();
        for place in (0..count).filter(|place| closed[*place] && !is_there[*place]) {
            dots[place] = other[place];
        }
    }
    let mut left: Vec<bool> = dots.iter().map(|dot| *dot != NOTHING).collect();
    for start in 0..count {
        if !core::mem::take(&mut left[start]) {
            continue;
        }
        let mut piece = vec![start];
        let mut next = 0;
        while let Some(place) = piece.get(next).copied() {
            next += 1;
            for at in around(place, width, count) {
                if core::mem::take(&mut left[at]) {
                    piece.push(at);
                }
            }
        }
        if piece.len() < LEAST {
            piece.into_iter().for_each(|place| dots[place] = NOTHING);
        }
    }
    dots
}

/// The same without the gaps that are not wider than twice the size.
fn closed(points: &[bool], width: usize, size: usize) -> Vec<bool> {
    let count = points.len();
    let grown = |points: &[bool]| -> Vec<bool> {
        (0..count)
            .map(|place| {
                let x = place % width;
                points[place]
                    || x > 0 && points[place - 1]
                    || x + 1 < width && points[place + 1]
                    || place >= width && points[place - width]
                    || place + width < count && points[place + width]
            })
            .collect()
    };
    let grow = |points: Vec<bool>| (0..size).fold(points, |points, _| grown(&points));
    let empty: Vec<bool> = grow(points.to_vec()).iter().map(|point| !point).collect();
    grow(empty).iter().map(|point| !point).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: usize = 64;

    fn colors() -> Vec<Rgb> {
        (0..512)
            .map(|dot: usize| [dot * 53 % 256, dot * 91 % 256, dot * 17 % 256].map(|one| one as u8))
            .collect()
    }

    /// A square of 32 points with something in it, whose left top corner is in a place.
    fn square(left: usize, top: usize, first: u16) -> Art {
        let dot = |i: usize| {
            let (x, y) = (i % SIDE, i / SIDE);
            let is_in = (left..left + 32).contains(&x) && (top..top + 32).contains(&y);
            let (x, y) = (x.wrapping_sub(left) / 5, y.wrapping_sub(top) / 7);
            if is_in { first + (x * 3 + y) as u16 % 14 } else { NOTHING }
        };
        Art {
            left: 0,
            top: 0,
            width: SIDE,
            height: SIDE,
            dots: (0..SIDE * SIDE).map(dot).collect(),
        }
    }

    fn way(drawings: [Art; 2]) -> (Way, bool) {
        let mut work = Work::new(drawings, colors());
        assert!((0..20).any(|_| work.step()));
        work.finish().unwrap()
    }

    #[test]
    fn what_moves_is_half_of_the_way_in_the_middle() {
        let (way, is_good) = way([square(12, 16, 0), square(20, 12, 0)]);
        assert!(is_good);
        for (part, left, top) in [(1, 14, 15), (2, 16, 14), (3, 18, 13)] {
            let (own, moved) = (way.at((part, 4)), square(left, top, 0));
            let others = own.dots.iter().zip(&moved.dots).filter(|(a, b)| a != b).count();
            // Only some corners.
            assert!(others < 40, "{part}: {others} of 1024");
        }
    }

    #[test]
    fn what_is_something_else_is_not_good() {
        assert!(!way([square(16, 16, 0), square(16, 16, 100)]).1);
        assert!(!way([square(0, 0, 0), square(32, 32, 0)]).1);
    }
}
