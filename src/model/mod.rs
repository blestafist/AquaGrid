use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Serializes `BTreeMap<Coord, Coord>` as a JSON array of `{ tank, house }` objects
/// since JSON object keys must be strings.
pub mod links_serde {
    use super::Coord;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;

    #[derive(Serialize, Deserialize)]
    struct LinkEntry {
        tank: Coord,
        house: Coord,
    }

    pub fn serialize<S>(map: &BTreeMap<Coord, Coord>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let entries: Vec<LinkEntry> = map
            .iter()
            .map(|(&tank, &house)| LinkEntry { tank, house })
            .collect();
        entries.serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<BTreeMap<Coord, Coord>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let entries = Vec::<LinkEntry>::deserialize(deserializer)?;
        let mut links = BTreeMap::new();
        for entry in entries {
            if links.insert(entry.tank, entry.house).is_some() {
                return Err(serde::de::Error::custom("Duplicate link for one tank"));
            }
        }
        Ok(links)
    }
}

/// 0-based grid coordinate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coord {
    pub row: usize,
    pub col: usize,
}

impl Coord {
    pub const fn new(row: usize, col: usize) -> Self {
        Self { row, col }
    }

    /// Returns true if `other` is orthogonally adjacent (up, down, left, or right).
    pub fn is_ortho_adjacent(self, other: Coord) -> bool {
        let dr = self.row.abs_diff(other.row);
        let dc = self.col.abs_diff(other.col);
        (dr == 1 && dc == 0) || (dr == 0 && dc == 1)
    }

    /// Returns true if `other` is in the 8-neighborhood (orthogonally or diagonally adjacent).
    pub fn is_king_adjacent(self, other: Coord) -> bool {
        self != other && self.row.abs_diff(other.row) <= 1 && self.col.abs_diff(other.col) <= 1
    }

    /// Returns orthogonally adjacent coordinates within `[0..height) x [0..width)`.
    pub fn ortho_neighbors(self, width: usize, height: usize) -> Vec<Coord> {
        let mut out = Vec::with_capacity(4);
        if self.row > 0 {
            out.push(Coord::new(self.row - 1, self.col));
        }
        if self.row + 1 < height {
            out.push(Coord::new(self.row + 1, self.col));
        }
        if self.col > 0 {
            out.push(Coord::new(self.row, self.col - 1));
        }
        if self.col + 1 < width {
            out.push(Coord::new(self.row, self.col + 1));
        }
        out
    }

    /// Returns all up to 8 surrounding coordinates within `[0..height) x [0..width)`.
    pub fn king_neighbors(self, width: usize, height: usize) -> Vec<Coord> {
        let mut out = Vec::with_capacity(8);
        let r_start = self.row.saturating_sub(1);
        let r_end = (self.row + 1).min(height.saturating_sub(1));
        let c_start = self.col.saturating_sub(1);
        let c_end = (self.col + 1).min(width.saturating_sub(1));
        for r in r_start..=r_end {
            for c in c_start..=c_end {
                if r != self.row || c != self.col {
                    out.push(Coord::new(r, c));
                }
            }
        }
        out
    }
}

/// Static definition of an Architekt (Houses & Tanks) puzzle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PuzzleDef {
    pub id: String,
    pub title: String,
    pub width: usize,
    pub height: usize,
    pub col_clues: Vec<usize>,
    pub row_clues: Vec<usize>,
    pub houses: BTreeSet<Coord>,
}

impl PuzzleDef {
    /// Creates a new puzzle definition and builds its house set.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        width: usize,
        height: usize,
        col_clues: Vec<usize>,
        row_clues: Vec<usize>,
        houses: impl IntoIterator<Item = Coord>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            width,
            height,
            col_clues,
            row_clues,
            houses: houses.into_iter().collect(),
        }
    }

    /// Checks whether `c` lies inside the puzzle grid.
    pub fn in_bounds(&self, c: Coord) -> bool {
        c.row < self.height && c.col < self.width
    }

    /// Converts `Coord` to a linear row-major index.
    pub fn idx(&self, c: Coord) -> usize {
        c.row * self.width + c.col
    }

    /// Converts a linear row-major index to `Coord`.
    pub fn coord(&self, idx: usize) -> Coord {
        Coord::new(idx / self.width, idx % self.width)
    }

    /// Returns true if `c` contains a fixed house.
    pub fn is_house(&self, c: Coord) -> bool {
        self.houses.contains(&c)
    }

    /// Returns orthogonal neighbors inside the grid.
    pub fn ortho_neighbors(&self, c: Coord) -> Vec<Coord> {
        c.ortho_neighbors(self.width, self.height)
    }

    /// Returns 8-neighborhood cells inside the grid.
    pub fn king_neighbors(&self, c: Coord) -> Vec<Coord> {
        c.king_neighbors(self.width, self.height)
    }

    /// Returns true if `house` is a house and `cell` is an in-bounds, non-house cell
    /// orthogonally adjacent to it, i.e. the border between them can be blocked.
    pub fn is_house_side(&self, house: Coord, cell: Coord) -> bool {
        self.is_house(house)
            && self.in_bounds(cell)
            && !self.is_house(cell)
            && house.is_ortho_adjacent(cell)
    }

    /// Validates structural invariants of the puzzle definition.
    pub fn validate(&self) -> Result<(), String> {
        if self.width == 0 || self.height == 0 {
            return Err("Grid width and height must be positive".to_string());
        }
        if self.width > 64 || self.height > 64 {
            return Err("Grid dimensions must be at most 64x64".to_string());
        }
        if self.col_clues.len() != self.width {
            return Err(format!(
                "Expected {} col_clues, got {}",
                self.width,
                self.col_clues.len()
            ));
        }
        if self.row_clues.len() != self.height {
            return Err(format!(
                "Expected {} row_clues, got {}",
                self.height,
                self.row_clues.len()
            ));
        }
        for &c in &self.col_clues {
            if c > self.height {
                return Err(format!(
                    "Column clue {c} exceeds grid height {}",
                    self.height
                ));
            }
        }
        for &r in &self.row_clues {
            if r > self.width {
                return Err(format!("Row clue {r} exceeds grid width {}", self.width));
            }
        }
        for &h in &self.houses {
            if !self.in_bounds(h) {
                return Err(format!("House at ({}, {}) is out of bounds", h.row, h.col));
            }
        }
        let row_sum: usize = self.row_clues.iter().sum();
        let col_sum: usize = self.col_clues.iter().sum();
        if row_sum != col_sum {
            return Err(format!(
                "Sum of row_clues ({row_sum}) does not equal sum of col_clues ({col_sum})"
            ));
        }
        if row_sum != self.houses.len() {
            return Err(format!(
                "Total clues ({row_sum}) does not match house count ({})",
                self.houses.len()
            ));
        }
        Ok(())
    }
}

/// Player mark stored on a non-house cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PlayerCell {
    #[default]
    Empty,
    Tank,
    Excluded,
    Note,
}

/// The border between a house and one orthogonally adjacent non-house cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HouseSide {
    pub house: Coord,
    pub cell: Coord,
}

impl HouseSide {
    pub const fn new(house: Coord, cell: Coord) -> Self {
        Self { house, cell }
    }
}

/// Complete mutable solving state for a puzzle board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoardState {
    pub cells: Vec<PlayerCell>,
    /// Maps a placed tank coordinate to its paired house coordinate.
    #[serde(with = "links_serde")]
    pub links: BTreeMap<Coord, Coord>,
    pub crossed_rows: Vec<bool>,
    pub crossed_cols: Vec<bool>,
    /// Player-blocked house sides: the house's tank is known not to be in that cell.
    /// The cell itself may still hold a tank belonging to a different house.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub blocked_sides: BTreeSet<HouseSide>,
}

impl BoardState {
    /// Creates an empty solving state for `puzzle`.
    pub fn new(puzzle: &PuzzleDef) -> Self {
        Self {
            cells: vec![PlayerCell::Empty; puzzle.width * puzzle.height],
            links: BTreeMap::new(),
            crossed_rows: vec![false; puzzle.height],
            crossed_cols: vec![false; puzzle.width],
            blocked_sides: BTreeSet::new(),
        }
    }

    /// Validates storage invariants, allowing ordinary puzzle conflicts in a player's moves.
    pub fn validate(&self, puzzle: &PuzzleDef) -> Result<(), String> {
        if self.cells.len() != puzzle.width * puzzle.height
            || self.crossed_rows.len() != puzzle.height
            || self.crossed_cols.len() != puzzle.width
        {
            return Err("Board dimensions do not match the puzzle".to_string());
        }
        if puzzle
            .houses
            .iter()
            .any(|&house| self.cells[puzzle.idx(house)] != PlayerCell::Empty)
        {
            return Err("Player mark on a fixed house".to_string());
        }
        let mut linked_houses = BTreeSet::new();
        for (&tank, &house) in &self.links {
            if self.get(puzzle, tank) != PlayerCell::Tank
                || !puzzle.is_house(house)
                || !tank.is_ortho_adjacent(house)
                || !linked_houses.insert(house)
                || self.is_side_blocked(house, tank)
            {
                return Err("Invalid or conflicting tank-to-house link".to_string());
            }
        }
        if self
            .blocked_sides
            .iter()
            .any(|side| !puzzle.is_house_side(side.house, side.cell))
        {
            return Err("Blocked side is not between a house and its neighbor".to_string());
        }
        Ok(())
    }

    /// Returns true if the player blocked the side of `house` facing `cell`.
    pub fn is_side_blocked(&self, house: Coord, cell: Coord) -> bool {
        self.blocked_sides.contains(&HouseSide::new(house, cell))
    }

    /// Blocks or unblocks the side of `house` facing `cell`. Blocking removes a link
    /// between them. Ignores pairs that are not a house and an adjacent non-house cell.
    pub fn set_side_blocked(
        &mut self,
        puzzle: &PuzzleDef,
        house: Coord,
        cell: Coord,
        blocked: bool,
    ) {
        if !puzzle.is_house_side(house, cell) {
            return;
        }
        let side = HouseSide::new(house, cell);
        if blocked {
            self.blocked_sides.insert(side);
            if self.links.get(&cell) == Some(&house) {
                self.links.remove(&cell);
            }
        } else {
            self.blocked_sides.remove(&side);
        }
    }

    /// Reads the player mark at `c` (houses always report `PlayerCell::Empty`).
    pub fn get(&self, puzzle: &PuzzleDef, c: Coord) -> PlayerCell {
        if !puzzle.in_bounds(c) || puzzle.is_house(c) {
            return PlayerCell::Empty;
        }
        self.cells[puzzle.idx(c)]
    }

    /// Sets the player mark at `c`, clearing any stale link if `c` is no longer a tank.
    pub fn set_cell(&mut self, puzzle: &PuzzleDef, c: Coord, mark: PlayerCell) {
        if !puzzle.in_bounds(c) || puzzle.is_house(c) {
            return;
        }
        let idx = puzzle.idx(c);
        self.cells[idx] = mark;
        if mark != PlayerCell::Tank {
            self.links.remove(&c);
        }
    }

    /// Sets or removes the explicit link from `tank` to `house`.
    /// Linking across a blocked side unblocks it, since the latest player choice wins.
    pub fn set_link(&mut self, puzzle: &PuzzleDef, tank: Coord, house: Option<Coord>) {
        match house {
            Some(h)
                if self.get(puzzle, tank) == PlayerCell::Tank
                    && puzzle.is_house(h)
                    && tank.is_ortho_adjacent(h) =>
            {
                // Ensure 1-to-1 invariant for explicit links when reassigning a house.
                self.links
                    .retain(|&t, &mut existing_h| t == tank || existing_h != h);
                self.links.insert(tank, h);
                self.blocked_sides.remove(&HouseSide::new(h, tank));
            }
            _ => {
                self.links.remove(&tank);
            }
        }
    }

    /// Returns the house currently linked to `tank`, if any.
    pub fn tank_linked_house(&self, tank: Coord) -> Option<Coord> {
        self.links.get(&tank).copied()
    }

    /// Returns the tank currently linked to `house`, if any.
    pub fn house_linked_tank(&self, house: Coord) -> Option<Coord> {
        self.links
            .iter()
            .find_map(|(&t, &h)| if h == house { Some(t) } else { None })
    }

    /// Counts tanks in `row`.
    pub fn tanks_in_row(&self, puzzle: &PuzzleDef, row: usize) -> usize {
        (0..puzzle.width)
            .filter(|&col| self.get(puzzle, Coord::new(row, col)) == PlayerCell::Tank)
            .count()
    }

    /// Counts tanks in `col`.
    pub fn tanks_in_col(&self, puzzle: &PuzzleDef, col: usize) -> usize {
        (0..puzzle.height)
            .filter(|&row| self.get(puzzle, Coord::new(row, col)) == PlayerCell::Tank)
            .count()
    }

    /// Returns all coordinates currently marked as `PlayerCell::Tank`.
    pub fn all_tanks(&self, puzzle: &PuzzleDef) -> Vec<Coord> {
        let mut tanks = Vec::new();
        for row in 0..puzzle.height {
            for col in 0..puzzle.width {
                let c = Coord::new(row, col);
                if self.get(puzzle, c) == PlayerCell::Tank {
                    tanks.push(c);
                }
            }
        }
        tanks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_puzzle() -> PuzzleDef {
        PuzzleDef::new(
            "test-4x4",
            "Test 4x4",
            4,
            4,
            vec![1, 0, 1, 1],
            vec![1, 1, 0, 1],
            [Coord::new(0, 1), Coord::new(1, 3), Coord::new(3, 1)],
        )
    }

    #[test]
    fn coord_adjacency_works() {
        let c = Coord::new(1, 1);
        assert!(c.is_ortho_adjacent(Coord::new(0, 1)));
        assert!(c.is_ortho_adjacent(Coord::new(1, 2)));
        assert!(!c.is_ortho_adjacent(Coord::new(0, 0)));
        assert!(c.is_king_adjacent(Coord::new(0, 0)));
        assert!(!c.is_king_adjacent(c));
        assert_eq!(Coord::new(0, 0).king_neighbors(4, 4).len(), 3);
        assert_eq!(c.king_neighbors(4, 4).len(), 8);
    }

    #[test]
    fn puzzle_validation_catches_bad_sums() {
        let mut p = sample_puzzle();
        assert!(p.validate().is_ok());

        p.row_clues[0] = 2;
        assert!(p.validate().is_err());
    }

    #[test]
    fn board_state_maintains_link_invariants() {
        let p = sample_puzzle();
        let mut board = BoardState::new(&p);
        let t1 = Coord::new(0, 0);
        let t2 = Coord::new(0, 2);
        let h = Coord::new(0, 1);

        board.set_cell(&p, t1, PlayerCell::Tank);
        board.set_link(&p, t1, Some(h));
        assert_eq!(board.tank_linked_house(t1), Some(h));
        assert_eq!(board.house_linked_tank(h), Some(t1));

        // Linking a second tank to the same house transfers the link cleanly.
        board.set_cell(&p, t2, PlayerCell::Tank);
        board.set_link(&p, t2, Some(h));
        assert_eq!(board.tank_linked_house(t1), None);
        assert_eq!(board.tank_linked_house(t2), Some(h));

        // Removing tank removes link.
        board.set_cell(&p, t2, PlayerCell::Excluded);
        assert_eq!(board.tank_linked_house(t2), None);
        assert_eq!(board.house_linked_tank(h), None);
    }

    #[test]
    fn board_state_json_roundtrip_with_links() {
        let p = sample_puzzle();
        let mut board = BoardState::new(&p);
        board.set_cell(&p, Coord::new(0, 0), PlayerCell::Tank);
        board.set_link(&p, Coord::new(0, 0), Some(Coord::new(0, 1)));

        let json = serde_json::to_string(&board).expect("BoardState must serialize to JSON");
        assert!(!json.contains("blocked_sides"));
        let parsed: BoardState =
            serde_json::from_str(&json).expect("BoardState must deserialize from JSON");
        assert_eq!(board, parsed);

        board.set_side_blocked(&p, Coord::new(1, 3), Coord::new(0, 3), true);
        let json = serde_json::to_string(&board).unwrap();
        let parsed: BoardState = serde_json::from_str(&json).unwrap();
        assert_eq!(board, parsed);
        parsed.validate(&p).unwrap();
    }

    #[test]
    fn blocked_sides_only_between_house_and_free_neighbor() {
        let p = sample_puzzle();
        let mut board = BoardState::new(&p);
        let house = Coord::new(0, 1);

        board.set_side_blocked(&p, house, Coord::new(0, 0), true);
        assert!(board.is_side_blocked(house, Coord::new(0, 0)));
        // Not adjacent, not a house, and out of bounds are all ignored.
        board.set_side_blocked(&p, house, Coord::new(1, 0), true);
        board.set_side_blocked(&p, Coord::new(0, 0), house, true);
        board.set_side_blocked(&p, Coord::new(3, 1), Coord::new(4, 1), true);
        assert_eq!(board.blocked_sides.len(), 1);
        board.validate(&p).unwrap();

        board.set_side_blocked(&p, house, Coord::new(0, 0), false);
        assert!(board.blocked_sides.is_empty());

        board
            .blocked_sides
            .insert(HouseSide::new(house, Coord::new(2, 2)));
        assert!(board.validate(&p).is_err());
    }

    #[test]
    fn blocking_a_linked_side_unlinks_and_linking_unblocks() {
        let p = sample_puzzle();
        let mut board = BoardState::new(&p);
        let tank = Coord::new(0, 0);
        let house = Coord::new(0, 1);
        board.set_cell(&p, tank, PlayerCell::Tank);
        board.set_link(&p, tank, Some(house));

        board.set_side_blocked(&p, house, tank, true);
        assert_eq!(board.tank_linked_house(tank), None);
        assert_eq!(board.get(&p, tank), PlayerCell::Tank);
        board.validate(&p).unwrap();

        board.set_link(&p, tank, Some(house));
        assert!(!board.is_side_blocked(house, tank));
        assert_eq!(board.tank_linked_house(tank), Some(house));

        // A link across a blocked side is a corrupt state.
        board.blocked_sides.insert(HouseSide::new(house, tank));
        assert!(board.validate(&p).is_err());
    }
}
