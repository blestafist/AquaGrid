use crate::model::{BoardState, Coord, PlayerCell, PuzzleDef};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Categorized rule violation detected on the current board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConflictKind {
    TouchingTanks {
        a: Coord,
        b: Coord,
    },
    RowOverCount {
        row: usize,
        actual: usize,
        clue: usize,
    },
    ColOverCount {
        col: usize,
        actual: usize,
        clue: usize,
    },
    RowInsufficientSpace {
        row: usize,
        max_possible: usize,
        clue: usize,
    },
    ColInsufficientSpace {
        col: usize,
        max_possible: usize,
        clue: usize,
    },
    TankWithoutHouse {
        tank: Coord,
    },
    /// Every house next to the tank has its side facing the tank blocked.
    TankAllSidesBlocked {
        tank: Coord,
    },
    InvalidLink {
        tank: Coord,
        house: Coord,
    },
    HouseMultipleTanks {
        house: Coord,
    },
    HouseBlocked {
        house: Coord,
    },
    PairingConflict,
}

/// Complete conflict analysis for UI highlighting and status reporting.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictReport {
    pub has_conflicts: bool,
    pub conflict_cells: BTreeSet<Coord>,
    pub conflict_rows: BTreeSet<usize>,
    pub conflict_cols: BTreeSet<usize>,
    pub items: Vec<ConflictKind>,
    pub messages: Vec<String>,
}

impl ConflictReport {
    fn push_cell(&mut self, c: Coord) {
        self.conflict_cells.insert(c);
        self.has_conflicts = true;
    }

    fn push_row(&mut self, row: usize) {
        self.conflict_rows.insert(row);
        self.has_conflicts = true;
    }

    fn push_col(&mut self, col: usize) {
        self.conflict_cols.insert(col);
        self.has_conflicts = true;
    }
}

/// Returns the orthogonally adjacent houses whose side facing `cell` is not blocked.
pub fn open_adjacent_houses(puzzle: &PuzzleDef, board: &BoardState, cell: Coord) -> Vec<Coord> {
    puzzle
        .ortho_neighbors(cell)
        .into_iter()
        .filter(|&h| puzzle.is_house(h) && !board.is_side_blocked(h, cell))
        .collect()
}

/// Returns true if `c` is a non-house `Empty`/`Note` cell not touching any placed tank.
fn is_viable_candidate(puzzle: &PuzzleDef, board: &BoardState, c: Coord) -> bool {
    if !puzzle.in_bounds(c) || puzzle.is_house(c) {
        return false;
    }
    match board.get(puzzle, c) {
        PlayerCell::Empty | PlayerCell::Note => {
            let touches_tank = puzzle
                .king_neighbors(c)
                .into_iter()
                .any(|n| board.get(puzzle, n) == PlayerCell::Tank);
            !touches_tank && !open_adjacent_houses(puzzle, board, c).is_empty()
        }
        PlayerCell::Tank | PlayerCell::Excluded => false,
    }
}

/// Analyzes the board for local Architekt rule conflicts.
pub fn analyze_conflicts(puzzle: &PuzzleDef, board: &BoardState) -> ConflictReport {
    let mut report = ConflictReport::default();
    let tanks = board.all_tanks(puzzle);

    // 1. 8-neighborhood touching tanks.
    for (i, &t1) in tanks.iter().enumerate() {
        for &t2 in tanks.iter().skip(i + 1) {
            if t1.is_king_adjacent(t2) {
                report.push_cell(t1);
                report.push_cell(t2);
                report
                    .items
                    .push(ConflictKind::TouchingTanks { a: t1, b: t2 });
                report.messages.push(format!(
                    "Tanks at ({},{}) and ({},{}) touch each other",
                    t1.row + 1,
                    t1.col + 1,
                    t2.row + 1,
                    t2.col + 1
                ));
            }
        }
    }

    // 2. Row sums (over-count & insufficient space).
    for row in 0..puzzle.height {
        let clue = puzzle.row_clues[row];
        let mut placed = 0usize;
        let mut viable = 0usize;
        for col in 0..puzzle.width {
            let c = Coord::new(row, col);
            if board.get(puzzle, c) == PlayerCell::Tank {
                placed += 1;
            } else if is_viable_candidate(puzzle, board, c) {
                viable += 1;
            }
        }
        if placed > clue {
            report.push_row(row);
            for col in 0..puzzle.width {
                let c = Coord::new(row, col);
                if board.get(puzzle, c) == PlayerCell::Tank {
                    report.push_cell(c);
                }
            }
            report.items.push(ConflictKind::RowOverCount {
                row,
                actual: placed,
                clue,
            });
            report.messages.push(format!(
                "Row {} has {placed} tanks (clue is {clue})",
                row + 1
            ));
        } else if placed + viable < clue {
            report.push_row(row);
            report.items.push(ConflictKind::RowInsufficientSpace {
                row,
                max_possible: placed + viable,
                clue,
            });
            report.messages.push(format!(
                "Row {} can fit at most {} tanks (clue is {clue})",
                row + 1,
                placed + viable
            ));
        }
    }

    // 3. Column sums (over-count & insufficient space).
    for col in 0..puzzle.width {
        let clue = puzzle.col_clues[col];
        let mut placed = 0usize;
        let mut viable = 0usize;
        for row in 0..puzzle.height {
            let c = Coord::new(row, col);
            if board.get(puzzle, c) == PlayerCell::Tank {
                placed += 1;
            } else if is_viable_candidate(puzzle, board, c) {
                viable += 1;
            }
        }
        if placed > clue {
            report.push_col(col);
            for row in 0..puzzle.height {
                let c = Coord::new(row, col);
                if board.get(puzzle, c) == PlayerCell::Tank {
                    report.push_cell(c);
                }
            }
            report.items.push(ConflictKind::ColOverCount {
                col,
                actual: placed,
                clue,
            });
            report.messages.push(format!(
                "Column {} has {placed} tanks (clue is {clue})",
                col + 1
            ));
        } else if placed + viable < clue {
            report.push_col(col);
            report.items.push(ConflictKind::ColInsufficientSpace {
                col,
                max_possible: placed + viable,
                clue,
            });
            report.messages.push(format!(
                "Column {} can fit at most {} tanks (clue is {clue})",
                col + 1,
                placed + viable
            ));
        }
    }

    // 4. Tank adjacency & link validity.
    let mut house_link_counts: BTreeMap<Coord, Vec<Coord>> = BTreeMap::new();
    for (&t, &h) in &board.links {
        let valid = board.get(puzzle, t) == PlayerCell::Tank
            && puzzle.is_house(h)
            && t.is_ortho_adjacent(h)
            && !board.is_side_blocked(h, t);
        if !valid {
            report.push_cell(t);
            report
                .items
                .push(ConflictKind::InvalidLink { tank: t, house: h });
            report.messages.push(format!(
                "Invalid link between ({},{}) and ({},{})",
                t.row + 1,
                t.col + 1,
                h.row + 1,
                h.col + 1
            ));
        } else {
            house_link_counts.entry(h).or_default().push(t);
        }
    }

    for (h, linked_tanks) in &house_link_counts {
        if linked_tanks.len() > 1 {
            report.push_cell(*h);
            for &t in linked_tanks {
                report.push_cell(t);
            }
            report
                .items
                .push(ConflictKind::HouseMultipleTanks { house: *h });
            report.messages.push(format!(
                "House at ({},{}) is linked to {} tanks",
                h.row + 1,
                h.col + 1,
                linked_tanks.len()
            ));
        }
    }

    for &t in &tanks {
        let adj_houses: Vec<Coord> = puzzle
            .ortho_neighbors(t)
            .into_iter()
            .filter(|n| puzzle.is_house(*n))
            .collect();
        if adj_houses.is_empty() {
            report.push_cell(t);
            report
                .items
                .push(ConflictKind::TankWithoutHouse { tank: t });
            report.messages.push(format!(
                "Tank at ({},{}) has no adjacent house",
                t.row + 1,
                t.col + 1
            ));
        } else if open_adjacent_houses(puzzle, board, t).is_empty() {
            report.push_cell(t);
            report
                .items
                .push(ConflictKind::TankAllSidesBlocked { tank: t });
            report.messages.push(format!(
                "Tank at ({},{}) faces only blocked house sides",
                t.row + 1,
                t.col + 1
            ));
        }
    }

    // 5. Houses with no available orthogonal cell left.
    for &h in &puzzle.houses {
        if board.house_linked_tank(h).is_some() {
            continue;
        }
        let has_possible = puzzle.ortho_neighbors(h).into_iter().any(|n| {
            !puzzle.is_house(n)
                && !board.is_side_blocked(h, n)
                && match board.get(puzzle, n) {
                    PlayerCell::Tank => board.tank_linked_house(n).is_none(),
                    PlayerCell::Empty | PlayerCell::Note => !puzzle
                        .king_neighbors(n)
                        .into_iter()
                        .any(|kn| board.get(puzzle, kn) == PlayerCell::Tank),
                    PlayerCell::Excluded => false,
                }
        });
        if !has_possible {
            report.push_cell(h);
            report.items.push(ConflictKind::HouseBlocked { house: h });
            report.messages.push(format!(
                "House at ({},{}) has no available cell for a tank",
                h.row + 1,
                h.col + 1
            ));
        }
    }

    // 6. Bipartite matching check for all placed unlinked tanks against available unlinked houses.
    if !can_match_placed_tanks(puzzle, board) {
        report.has_conflicts = true;
        report.items.push(ConflictKind::PairingConflict);
        report.messages.push(
            "Placed tanks cannot form a valid 1-to-1 pairing with adjacent houses".to_string(),
        );
    }

    report
}

/// Checks whether all placed tanks can be matched 1-to-1 to orthogonal houses while respecting
/// all explicit valid links in `board.links`.
pub fn can_match_placed_tanks(puzzle: &PuzzleDef, board: &BoardState) -> bool {
    let mut used_houses: BTreeSet<Coord> = BTreeSet::new();
    let mut unlinked_tanks: Vec<Coord> = Vec::new();

    for t in board.all_tanks(puzzle) {
        if let Some(h) = board.tank_linked_house(t) {
            if !puzzle.is_house(h)
                || !t.is_ortho_adjacent(h)
                || board.is_side_blocked(h, t)
                || !used_houses.insert(h)
            {
                return false;
            }
        } else {
            unlinked_tanks.push(t);
        }
    }

    let available_houses: Vec<Coord> = puzzle
        .houses
        .iter()
        .copied()
        .filter(|h| !used_houses.contains(h))
        .collect();

    let house_index: BTreeMap<Coord, usize> = available_houses
        .iter()
        .enumerate()
        .map(|(idx, &h)| (h, idx))
        .collect();

    let adj: Vec<Vec<usize>> = unlinked_tanks
        .iter()
        .map(|&t| {
            open_adjacent_houses(puzzle, board, t)
                .into_iter()
                .filter_map(|n| house_index.get(&n).copied())
                .collect()
        })
        .collect();

    let mut match_house = vec![None; available_houses.len()];
    for t_idx in 0..unlinked_tanks.len() {
        let mut seen = vec![false; available_houses.len()];
        if !augment_matching(t_idx, &adj, &mut seen, &mut match_house) {
            return false;
        }
    }
    true
}

/// Finds a complete 1-to-1 matching between all placed tanks and all houses if one exists,
/// returning the full `tank -> house` map.
pub fn find_complete_matching(
    puzzle: &PuzzleDef,
    board: &BoardState,
) -> Option<BTreeMap<Coord, Coord>> {
    let tanks = board.all_tanks(puzzle);
    if tanks.len() != puzzle.houses.len() {
        return None;
    }

    let mut result = BTreeMap::new();
    let mut used_houses = BTreeSet::new();
    let mut unlinked_tanks = Vec::new();

    for &t in &tanks {
        if let Some(h) = board.tank_linked_house(t) {
            if !puzzle.is_house(h)
                || !t.is_ortho_adjacent(h)
                || board.is_side_blocked(h, t)
                || !used_houses.insert(h)
            {
                return None;
            }
            result.insert(t, h);
        } else {
            unlinked_tanks.push(t);
        }
    }

    let available_houses: Vec<Coord> = puzzle
        .houses
        .iter()
        .copied()
        .filter(|h| !used_houses.contains(h))
        .collect();
    if available_houses.len() != unlinked_tanks.len() {
        return None;
    }

    let house_index: BTreeMap<Coord, usize> = available_houses
        .iter()
        .enumerate()
        .map(|(idx, &h)| (h, idx))
        .collect();
    let adj: Vec<Vec<usize>> = unlinked_tanks
        .iter()
        .map(|&t| {
            open_adjacent_houses(puzzle, board, t)
                .into_iter()
                .filter_map(|n| house_index.get(&n).copied())
                .collect()
        })
        .collect();

    let mut match_house = vec![None; available_houses.len()];
    for t_idx in 0..unlinked_tanks.len() {
        let mut seen = vec![false; available_houses.len()];
        if !augment_matching(t_idx, &adj, &mut seen, &mut match_house) {
            return None;
        }
    }

    for (h_idx, maybe_t_idx) in match_house.into_iter().enumerate() {
        let t_idx = maybe_t_idx?;
        result.insert(unlinked_tanks[t_idx], available_houses[h_idx]);
    }
    Some(result)
}

fn augment_matching(
    u: usize,
    adj: &[Vec<usize>],
    seen: &mut [bool],
    match_right: &mut [Option<usize>],
) -> bool {
    for &v in &adj[u] {
        if seen[v] {
            continue;
        }
        seen[v] = true;
        let can_assign = match match_right[v] {
            None => true,
            Some(prev) => augment_matching(prev, adj, seen, match_right),
        };
        if can_assign {
            match_right[v] = Some(u);
            return true;
        }
    }
    false
}

/// Checks whether the current board satisfies every Architekt rule completely.
pub fn is_solved(puzzle: &PuzzleDef, board: &BoardState) -> bool {
    let tanks = board.all_tanks(puzzle);
    if tanks.len() != puzzle.houses.len() {
        return false;
    }

    // No touching tanks.
    for (i, &t1) in tanks.iter().enumerate() {
        for &t2 in tanks.iter().skip(i + 1) {
            if t1.is_king_adjacent(t2) {
                return false;
            }
        }
    }

    // Row and column clues match.
    for row in 0..puzzle.height {
        if board.tanks_in_row(puzzle, row) != puzzle.row_clues[row] {
            return false;
        }
    }
    for col in 0..puzzle.width {
        if board.tanks_in_col(puzzle, col) != puzzle.col_clues[col] {
            return false;
        }
    }

    // Valid 1-to-1 matching covering every house and tank.
    find_complete_matching(puzzle, board).is_some()
}

/// Computes cells that cannot hold a tank based on current placements and clues (Lazy Mode).
/// Returns coordinates in deterministic row-major order.
pub fn compute_lazy_exclusions(puzzle: &PuzzleDef, board: &BoardState) -> Vec<Coord> {
    let row_counts: Vec<usize> = (0..puzzle.height)
        .map(|r| board.tanks_in_row(puzzle, r))
        .collect();
    let col_counts: Vec<usize> = (0..puzzle.width)
        .map(|c| board.tanks_in_col(puzzle, c))
        .collect();

    let mut near_tank = vec![false; puzzle.width * puzzle.height];
    for t in board.all_tanks(puzzle) {
        for n in puzzle.king_neighbors(t) {
            near_tank[puzzle.idx(n)] = true;
        }
    }

    let mut excluded = Vec::new();
    for row in 0..puzzle.height {
        for col in 0..puzzle.width {
            let c = Coord::new(row, col);
            if puzzle.is_house(c) {
                continue;
            }
            match board.get(puzzle, c) {
                PlayerCell::Empty | PlayerCell::Note => {}
                PlayerCell::Tank | PlayerCell::Excluded => continue,
            }

            let row_done = puzzle.row_clues[row] == 0 || row_counts[row] >= puzzle.row_clues[row];
            let col_done = puzzle.col_clues[col] == 0 || col_counts[col] >= puzzle.col_clues[col];
            let touches_tank = near_tank[puzzle.idx(c)];

            // Houses whose side facing `c` is blocked cannot own a tank here.
            let adj_houses = open_adjacent_houses(puzzle, board, c);
            let no_adj_house = adj_houses.is_empty();
            let all_adj_houses_settled = !adj_houses.is_empty()
                && adj_houses
                    .iter()
                    .all(|&h| board.house_linked_tank(h).is_some());

            if row_done || col_done || touches_tank || no_adj_house || all_adj_houses_settled {
                excluded.push(c);
            }
        }
    }
    excluded
}

/// Picks an unambiguous orthogonal house to auto-link when placing a tank at `tank`,
/// skipping houses whose side facing `tank` is blocked.
pub fn auto_link_candidate(puzzle: &PuzzleDef, board: &BoardState, tank: Coord) -> Option<Coord> {
    let unlinked_adj: Vec<Coord> = open_adjacent_houses(puzzle, board, tank)
        .into_iter()
        .filter(|&n| board.house_linked_tank(n).is_none())
        .collect();
    if unlinked_adj.len() == 1 {
        Some(unlinked_adj[0])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example_6x6() -> PuzzleDef {
        // Przyklad 6x6 from sheet
        PuzzleDef::new(
            "przyklad-6x6",
            "Przyklad 6x6",
            6,
            6,
            vec![1, 1, 2, 1, 1, 1],
            vec![1, 0, 2, 1, 2, 1],
            [
                Coord::new(0, 1),
                Coord::new(3, 2),
                Coord::new(3, 4),
                Coord::new(4, 0),
                Coord::new(4, 4),
                Coord::new(5, 2),
                Coord::new(5, 5),
            ],
        )
    }

    #[test]
    fn detects_touching_tanks_and_overcount() {
        let p = example_6x6();
        let mut board = BoardState::new(&p);
        board.set_cell(&p, Coord::new(0, 0), PlayerCell::Tank);
        board.set_cell(&p, Coord::new(1, 1), PlayerCell::Tank);

        let report = analyze_conflicts(&p, &board);
        assert!(report.has_conflicts);
        assert!(report.conflict_cells.contains(&Coord::new(0, 0)));
        assert!(report.conflict_cells.contains(&Coord::new(1, 1)));
        assert!(report.conflict_rows.contains(&1)); // row 1 clue is 0
    }

    #[test]
    fn detects_bipartite_pairing_conflict() {
        // Two tanks both only adjacent to the single house at (1, 1).
        let p = PuzzleDef::new(
            "pair-test",
            "Pair Test",
            4,
            4,
            vec![0, 2, 0, 0],
            vec![1, 0, 1, 0],
            [Coord::new(1, 1), Coord::new(3, 3)],
        );
        let mut board = BoardState::new(&p);
        board.set_cell(&p, Coord::new(0, 1), PlayerCell::Tank);
        board.set_cell(&p, Coord::new(2, 1), PlayerCell::Tank);

        assert!(!can_match_placed_tanks(&p, &board));
        let report = analyze_conflicts(&p, &board);
        assert!(report
            .items
            .iter()
            .any(|item| matches!(item, ConflictKind::PairingConflict)));
    }

    #[test]
    fn lazy_exclusions_cover_zeros_neighbors_and_no_house_cells() {
        let p = example_6x6();
        let mut board = BoardState::new(&p);
        board.set_cell(&p, Coord::new(0, 2), PlayerCell::Tank);
        board.set_link(&p, Coord::new(0, 2), Some(Coord::new(0, 1)));

        let excluded = compute_lazy_exclusions(&p, &board);
        // Row 0 is satisfied (clue 1), Row 1 has clue 0, (1,3) touches (0,2), (2,0) has no house.
        assert!(excluded.contains(&Coord::new(0, 0)));
        assert!(excluded.contains(&Coord::new(1, 3)));
        assert!(excluded.contains(&Coord::new(2, 0)));
        // (2, 2) is adjacent to house (3,2) and row 2 / col 2 still need tanks, and doesn't touch (0,2).
        assert!(!excluded.contains(&Coord::new(2, 2)));
    }

    #[test]
    fn blocked_sides_feed_lazy_x_conflicts_and_auto_link() {
        let p = example_6x6();
        let house = Coord::new(0, 1);
        let right = Coord::new(0, 2);
        let mut board = BoardState::new(&p);
        assert!(!compute_lazy_exclusions(&p, &board).contains(&right));

        // (0,2) only touches house (0,1); blocking that side leaves it without a house.
        board.set_side_blocked(&p, house, right, true);
        assert!(compute_lazy_exclusions(&p, &board).contains(&right));
        assert!(open_adjacent_houses(&p, &board, right).is_empty());

        // A tank behind a blocked side is not auto-linked and is flagged.
        board.set_cell(&p, right, PlayerCell::Tank);
        assert_eq!(auto_link_candidate(&p, &board, right), None);
        assert!(!can_match_placed_tanks(&p, &board));
        let report = analyze_conflicts(&p, &board);
        assert!(report
            .items
            .contains(&ConflictKind::TankAllSidesBlocked { tank: right }));

        // Blocking every side of a house is reported as a blocked house.
        let mut board = BoardState::new(&p);
        for cell in p.ortho_neighbors(house) {
            board.set_side_blocked(&p, house, cell, true);
        }
        let report = analyze_conflicts(&p, &board);
        assert!(report.items.contains(&ConflictKind::HouseBlocked { house }));
    }

    #[test]
    fn blocked_side_still_allows_tank_for_another_house() {
        // (3,3) sits between houses (3,2) and (3,4); blocking one side keeps the other open.
        let p = example_6x6();
        let cell = Coord::new(3, 3);
        let mut board = BoardState::new(&p);
        board.set_side_blocked(&p, Coord::new(3, 2), cell, true);
        assert_eq!(
            open_adjacent_houses(&p, &board, cell),
            vec![Coord::new(3, 4)]
        );
        board.set_cell(&p, cell, PlayerCell::Tank);
        assert_eq!(
            auto_link_candidate(&p, &board, cell),
            Some(Coord::new(3, 4))
        );
    }

    #[test]
    fn example_6x6_solution_validates() {
        let p = example_6x6();
        let mut board = BoardState::new(&p);
        let solution = [
            (Coord::new(0, 2), Coord::new(0, 1)),
            (Coord::new(2, 2), Coord::new(3, 2)),
            (Coord::new(2, 4), Coord::new(3, 4)),
            (Coord::new(3, 0), Coord::new(4, 0)),
            (Coord::new(4, 3), Coord::new(4, 4)),
            (Coord::new(4, 5), Coord::new(5, 5)),
            (Coord::new(5, 1), Coord::new(5, 2)),
        ];
        for (t, h) in solution {
            board.set_cell(&p, t, PlayerCell::Tank);
            board.set_link(&p, t, Some(h));
        }

        let report = analyze_conflicts(&p, &board);
        assert!(
            !report.has_conflicts,
            "Unexpected conflicts: {:?}",
            report.messages
        );
        assert!(is_solved(&p, &board));
    }
}
