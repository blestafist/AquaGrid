pub mod deduce;

pub use deduce::{DeductionStats, Difficulty};

use crate::model::{BoardState, Coord, HouseSide, PlayerCell, PuzzleDef};
use crate::rules::{analyze_conflicts, ConflictReport};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_MAX_NODES: usize = 200_000;

/// Complete valid solution for a puzzle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SolvedBoard {
    pub tanks: BTreeSet<Coord>,
    #[serde(with = "crate::model::links_serde")]
    pub links: BTreeMap<Coord, Coord>,
}

impl SolvedBoard {
    /// Converts the solution into a `BoardState` (with excluded cells filled on remaining spots).
    pub fn to_board_state(&self, puzzle: &PuzzleDef) -> BoardState {
        let mut board = BoardState::new(puzzle);
        for row in 0..puzzle.height {
            for col in 0..puzzle.width {
                let c = Coord::new(row, col);
                if puzzle.is_house(c) {
                    continue;
                }
                if self.tanks.contains(&c) {
                    board.set_cell(puzzle, c, PlayerCell::Tank);
                } else {
                    board.set_cell(puzzle, c, PlayerCell::Excluded);
                }
            }
        }
        for (&t, &h) in &self.links {
            board.set_link(puzzle, t, Some(h));
        }
        board
    }
}

/// Outcome of running the constraint-propagation + backtracking solver.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SolveResult {
    Unique {
        solution: SolvedBoard,
        nodes_explored: usize,
    },
    Multiple {
        first_solution: SolvedBoard,
        found_count: usize,
        nodes_explored: usize,
    },
    Unsolvable {
        nodes_explored: usize,
    },
    Aborted {
        nodes_explored: usize,
    },
}

impl SolveResult {
    pub fn first_solution(&self) -> Option<&SolvedBoard> {
        match self {
            SolveResult::Unique { solution, .. } => Some(solution),
            SolveResult::Multiple { first_solution, .. } => Some(first_solution),
            SolveResult::Unsolvable { .. } | SolveResult::Aborted { .. } => None,
        }
    }
}

/// Result of verifying the player's current board state against full puzzle solvability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifyReport {
    pub is_solvable_from_here: bool,
    pub is_solved: bool,
    pub puzzle_has_unique_solution: Option<bool>,
    pub conflicts: ConflictReport,
    pub wrong_tanks: Vec<Coord>,
    pub wrong_exclusions: Vec<Coord>,
    pub wrong_links: Vec<Coord>,
    /// Blocked house sides where the unique solution places that house's tank.
    #[serde(default)]
    pub wrong_sides: Vec<HouseSide>,
    pub summary: String,
}

/// Suggested next move for the player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HintAction {
    PlaceTank { coord: Coord, house: Coord },
}

/// Hint response returned to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HintResult {
    pub found: bool,
    pub action: Option<HintAction>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CellDomain {
    Unknown,
    Tank,
    Excluded,
}

#[derive(Debug, Clone)]
struct SolverState {
    width: usize,
    height: usize,
    cells: Vec<CellDomain>,
    /// For each house index: `Some(cell_idx)` once assigned.
    house_assigned: Vec<Option<usize>>,
    /// For each cell index: `Some(house_idx)` if cell is a Tank assigned to a house.
    cell_owner: Vec<Option<usize>>,
    /// Candidate cell indices for each house index.
    house_candidates: Vec<Vec<usize>>,
}

impl SolverState {
    fn from_puzzle_and_board(puzzle: &PuzzleDef, board: Option<&BoardState>) -> Result<Self, ()> {
        let total = puzzle.width * puzzle.height;
        let houses: Vec<Coord> = puzzle.houses.iter().copied().collect();
        let mut house_lookup = BTreeMap::new();
        for (idx, &h) in houses.iter().enumerate() {
            house_lookup.insert(h, idx);
        }

        let mut cells = vec![CellDomain::Unknown; total];
        for &h in &houses {
            cells[puzzle.idx(h)] = CellDomain::Excluded;
        }

        let mut house_assigned = vec![None; houses.len()];
        let mut cell_owner = vec![None; total];

        if let Some(b) = board {
            for row in 0..puzzle.height {
                for col in 0..puzzle.width {
                    let c = Coord::new(row, col);
                    if puzzle.is_house(c) {
                        continue;
                    }
                    let idx = puzzle.idx(c);
                    match b.get(puzzle, c) {
                        PlayerCell::Tank => cells[idx] = CellDomain::Tank,
                        PlayerCell::Excluded => cells[idx] = CellDomain::Excluded,
                        PlayerCell::Empty | PlayerCell::Note => {}
                    }
                }
            }
            for (&t, &h) in &b.links {
                if !puzzle.in_bounds(t)
                    || !puzzle.is_house(h)
                    || !t.is_ortho_adjacent(h)
                    || b.is_side_blocked(h, t)
                    || b.get(puzzle, t) != PlayerCell::Tank
                {
                    return Err(());
                }
                let h_idx = *house_lookup.get(&h).ok_or(())?;
                let t_idx = puzzle.idx(t);
                if house_assigned[h_idx].is_some() || cell_owner[t_idx].is_some() {
                    return Err(());
                }
                house_assigned[h_idx] = Some(t_idx);
                cell_owner[t_idx] = Some(h_idx);
            }
        }

        let mut house_candidates = Vec::with_capacity(houses.len());
        for (h_idx, &h) in houses.iter().enumerate() {
            if let Some(t_idx) = house_assigned[h_idx] {
                house_candidates.push(vec![t_idx]);
            } else {
                let cands: Vec<usize> = puzzle
                    .ortho_neighbors(h)
                    .into_iter()
                    .filter(|&n| !puzzle.is_house(n))
                    .filter(|&n| board.is_none_or(|b| !b.is_side_blocked(h, n)))
                    .map(|n| puzzle.idx(n))
                    .filter(|&n_idx| cells[n_idx] != CellDomain::Excluded)
                    .collect();
                if cands.is_empty() {
                    return Err(());
                }
                house_candidates.push(cands);
            }
        }

        Ok(Self {
            width: puzzle.width,
            height: puzzle.height,
            cells,
            house_assigned,
            cell_owner,
            house_candidates,
        })
    }

    fn set_tank(&mut self, puzzle: &PuzzleDef, c_idx: usize) -> Result<bool, ()> {
        match self.cells[c_idx] {
            CellDomain::Excluded => return Err(()),
            CellDomain::Tank => return Ok(false),
            CellDomain::Unknown => {
                self.cells[c_idx] = CellDomain::Tank;
            }
        }
        let c = puzzle.coord(c_idx);
        for n in puzzle.king_neighbors(c) {
            let n_idx = puzzle.idx(n);
            match self.cells[n_idx] {
                CellDomain::Tank => return Err(()),
                CellDomain::Unknown => self.cells[n_idx] = CellDomain::Excluded,
                CellDomain::Excluded => {}
            }
        }
        Ok(true)
    }

    fn assign_house(&mut self, puzzle: &PuzzleDef, h_idx: usize, c_idx: usize) -> Result<bool, ()> {
        if let Some(existing) = self.house_assigned[h_idx] {
            return if existing == c_idx {
                Ok(false)
            } else {
                Err(())
            };
        }
        if let Some(other_h) = self.cell_owner[c_idx] {
            return if other_h == h_idx { Ok(false) } else { Err(()) };
        }
        self.set_tank(puzzle, c_idx)?;
        self.house_assigned[h_idx] = Some(c_idx);
        self.cell_owner[c_idx] = Some(h_idx);
        self.house_candidates[h_idx] = vec![c_idx];
        Ok(true)
    }
}

struct SearchCtx<'a> {
    puzzle: &'a PuzzleDef,
    houses: Vec<Coord>,
    house_lookup: BTreeMap<Coord, usize>,
    solutions: Vec<SolvedBoard>,
    max_solutions: usize,
    nodes_explored: usize,
    max_nodes: usize,
    aborted: bool,
}

/// Solves a puzzle from a blank board, searching up to `max_solutions` solutions
/// (pass `2` to distinguish unique vs multiple solutions).
pub fn solve_puzzle(puzzle: &PuzzleDef, max_solutions: usize) -> SolveResult {
    solve_internal(puzzle, None, max_solutions.max(1), DEFAULT_MAX_NODES)
}

/// Solves a puzzle starting from the player's current board marks & links.
pub fn solve_from_board(
    puzzle: &PuzzleDef,
    board: &BoardState,
    max_solutions: usize,
) -> SolveResult {
    solve_internal(puzzle, Some(board), max_solutions.max(1), DEFAULT_MAX_NODES)
}

/// Verifies the player's current board state against full puzzle rules and solvability.
pub fn verify_board(puzzle: &PuzzleDef, board: &BoardState) -> VerifyReport {
    let conflicts = analyze_conflicts(puzzle, board);
    let is_solved = crate::rules::is_solved(puzzle, board);

    if is_solved {
        return VerifyReport {
            is_solvable_from_here: true,
            is_solved: true,
            puzzle_has_unique_solution: None,
            conflicts,
            wrong_tanks: Vec::new(),
            wrong_exclusions: Vec::new(),
            wrong_links: Vec::new(),
            wrong_sides: Vec::new(),
            summary: "Puzzle solved cleanly with zero errors!".to_string(),
        };
    }

    let from_board = solve_from_board(puzzle, board, 1);
    if from_board.first_solution().is_some() {
        return VerifyReport {
            is_solvable_from_here: true,
            is_solved: false,
            puzzle_has_unique_solution: None,
            conflicts,
            wrong_tanks: Vec::new(),
            wrong_exclusions: Vec::new(),
            wrong_links: Vec::new(),
            wrong_sides: Vec::new(),
            summary: "Current board is consistent and still solvable.".to_string(),
        };
    }

    // Current board is not completable — compare with blank puzzle solution if available.
    let blank_solve = solve_puzzle(puzzle, 2);
    let (unique_flag, wrong_tanks, wrong_exclusions, wrong_links, wrong_sides, summary) =
        match blank_solve {
        SolveResult::Unique { solution, .. } => {
            let mut wt = Vec::new();
            let mut wx = Vec::new();
            let mut wl = Vec::new();
            for row in 0..puzzle.height {
                for col in 0..puzzle.width {
                    let c = Coord::new(row, col);
                    if puzzle.is_house(c) {
                        continue;
                    }
                    match board.get(puzzle, c) {
                        PlayerCell::Tank if !solution.tanks.contains(&c) => wt.push(c),
                        PlayerCell::Excluded if solution.tanks.contains(&c) => wx.push(c),
                        _ => {}
                    }
                }
            }
            for (&t, &h) in &board.links {
                if solution.links.get(&t) != Some(&h) && !wt.contains(&t) {
                    wl.push(t);
                }
            }
            let ws: Vec<HouseSide> = board
                .blocked_sides
                .iter()
                .copied()
                .filter(|side| solution.links.get(&side.cell) == Some(&side.house))
                .collect();
            let total_mistakes = wt.len() + wx.len() + wl.len() + ws.len();
            let msg = if !ws.is_empty() {
                format!(
                    "Board is unsolvable from here: {} wrong tank(s), {} wrong X mark(s), {} wrong link(s), {} wrong blocked side(s).",
                    wt.len(),
                    wx.len(),
                    wl.len(),
                    ws.len()
                )
            } else if total_mistakes > 0 {
                format!(
                    "Board is unsolvable from here: {} wrong tank(s), {} wrong X mark(s), {} wrong link(s).",
                    wt.len(),
                    wx.len(),
                    wl.len()
                )
            } else {
                "Board is unsolvable from the current state.".to_string()
            };
            (Some(true), wt, wx, wl, ws, msg)
        }
        SolveResult::Multiple { .. } => (
            Some(false),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            "Board cannot be completed into any valid solution (puzzle has multiple solutions)."
                .to_string(),
        ),
        SolveResult::Unsolvable { .. } => (
            None,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            "This puzzle definition itself has no valid solution.".to_string(),
        ),
        SolveResult::Aborted { .. } => (
            None,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            "Verification reached solver search limit.".to_string(),
        ),
    };

    VerifyReport {
        is_solvable_from_here: false,
        is_solved: false,
        puzzle_has_unique_solution: unique_flag,
        conflicts,
        wrong_tanks,
        wrong_exclusions,
        wrong_links,
        wrong_sides,
        summary,
    }
}

/// Computes a next tank placement hint consistent with the current board state.
pub fn compute_hint(puzzle: &PuzzleDef, board: &BoardState) -> HintResult {
    if crate::rules::is_solved(puzzle, board) {
        return HintResult {
            found: false,
            action: None,
            message: "Puzzle is already solved!".to_string(),
        };
    }

    let solve = solve_from_board(puzzle, board, 1);
    let Some(solution) = solve.first_solution() else {
        return HintResult {
            found: false,
            action: None,
            message: "Current board has a contradiction — undo or run Verify to spot mistakes."
                .to_string(),
        };
    };

    for &t in &solution.tanks {
        if board.get(puzzle, t) != PlayerCell::Tank {
            if let Some(&house) = solution.links.get(&t) {
                return HintResult {
                    found: true,
                    action: Some(HintAction::PlaceTank { coord: t, house }),
                    message: format!(
                        "Place a tank at ({},{}) connected to house ({},{}).",
                        t.row + 1,
                        t.col + 1,
                        house.row + 1,
                        house.col + 1
                    ),
                };
            }
        }
    }

    HintResult {
        found: false,
        action: None,
        message: "All tanks are placed; check link connections.".to_string(),
    }
}

fn solve_internal(
    puzzle: &PuzzleDef,
    board: Option<&BoardState>,
    max_solutions: usize,
    max_nodes: usize,
) -> SolveResult {
    if puzzle.validate().is_err() {
        return SolveResult::Unsolvable { nodes_explored: 0 };
    }

    let Ok(initial) = SolverState::from_puzzle_and_board(puzzle, board) else {
        return SolveResult::Unsolvable { nodes_explored: 0 };
    };

    let houses: Vec<Coord> = puzzle.houses.iter().copied().collect();
    let mut house_lookup = BTreeMap::new();
    for (idx, &h) in houses.iter().enumerate() {
        house_lookup.insert(h, idx);
    }

    let mut ctx = SearchCtx {
        puzzle,
        houses,
        house_lookup,
        solutions: Vec::new(),
        max_solutions,
        nodes_explored: 0,
        max_nodes,
        aborted: false,
    };

    search(&mut ctx, initial);

    if ctx.aborted && ctx.solutions.len() < 2 {
        return SolveResult::Aborted {
            nodes_explored: ctx.nodes_explored,
        };
    }

    match ctx.solutions.len() {
        0 => SolveResult::Unsolvable {
            nodes_explored: ctx.nodes_explored,
        },
        1 => SolveResult::Unique {
            solution: ctx.solutions.remove(0),
            nodes_explored: ctx.nodes_explored,
        },
        n => SolveResult::Multiple {
            first_solution: ctx.solutions.remove(0),
            found_count: n,
            nodes_explored: ctx.nodes_explored,
        },
    }
}

fn propagate(ctx: &SearchCtx<'_>, state: &mut SolverState) -> Result<(), ()> {
    let puzzle = ctx.puzzle;

    // Enforce existing tanks' 8-neighbor exclusion first.
    let existing_tanks: Vec<usize> = state
        .cells
        .iter()
        .enumerate()
        .filter_map(|(idx, &d)| {
            if d == CellDomain::Tank {
                Some(idx)
            } else {
                None
            }
        })
        .collect();
    for idx in existing_tanks {
        let c = puzzle.coord(idx);
        for n in puzzle.king_neighbors(c) {
            let n_idx = puzzle.idx(n);
            match state.cells[n_idx] {
                CellDomain::Tank => return Err(()),
                CellDomain::Unknown => state.cells[n_idx] = CellDomain::Excluded,
                CellDomain::Excluded => {}
            }
        }
    }

    loop {
        let mut changed = false;

        // 1. Prune house candidates & apply singleton / common-neighbor exclusion.
        for h_idx in 0..ctx.houses.len() {
            if let Some(c_idx) = state.house_assigned[h_idx] {
                if state.cells[c_idx] == CellDomain::Excluded {
                    return Err(());
                }
                continue;
            }
            let prev_len = state.house_candidates[h_idx].len();
            state.house_candidates[h_idx].retain(|&c_idx| {
                state.cells[c_idx] != CellDomain::Excluded && state.cell_owner[c_idx].is_none()
            });
            if state.house_candidates[h_idx].len() != prev_len {
                changed = true;
            }
            if state.house_candidates[h_idx].is_empty() {
                return Err(());
            }
            if state.house_candidates[h_idx].len() == 1 {
                let c_idx = state.house_candidates[h_idx][0];
                if state.assign_house(puzzle, h_idx, c_idx)? {
                    changed = true;
                }
            } else {
                // Any cell in the 8-neighborhood of ALL candidates of house h cannot be a tank.
                let first_coord = puzzle.coord(state.house_candidates[h_idx][0]);
                for n in puzzle.king_neighbors(first_coord) {
                    let n_idx = puzzle.idx(n);
                    if state.cells[n_idx] == CellDomain::Excluded
                        || state.house_candidates[h_idx].contains(&n_idx)
                    {
                        continue;
                    }
                    let blocked_by_all = state.house_candidates[h_idx]
                        .iter()
                        .all(|&cand_idx| puzzle.coord(cand_idx).is_king_adjacent(n));
                    if blocked_by_all {
                        if state.cells[n_idx] == CellDomain::Tank {
                            return Err(());
                        }
                        state.cells[n_idx] = CellDomain::Excluded;
                        changed = true;
                    }
                }
            }
        }

        // 2. Cells that cannot serve any unassigned house cannot be Unknown/unowned Tank.
        let mut cell_has_unassigned_house = vec![false; state.cells.len()];
        for (h_idx, cands) in state.house_candidates.iter().enumerate() {
            if state.house_assigned[h_idx].is_none() {
                for &c_idx in cands {
                    cell_has_unassigned_house[c_idx] = true;
                }
            }
        }

        for c_idx in 0..state.cells.len() {
            match state.cells[c_idx] {
                CellDomain::Unknown if !cell_has_unassigned_house[c_idx] => {
                    state.cells[c_idx] = CellDomain::Excluded;
                    changed = true;
                }
                CellDomain::Tank if state.cell_owner[c_idx].is_none() => {
                    let coord = puzzle.coord(c_idx);
                    let valid_houses: Vec<usize> = puzzle
                        .ortho_neighbors(coord)
                        .into_iter()
                        .filter_map(|n| ctx.house_lookup.get(&n).copied())
                        .filter(|&h_idx| {
                            state.house_assigned[h_idx].is_none()
                                && state.house_candidates[h_idx].contains(&c_idx)
                        })
                        .collect();
                    if valid_houses.is_empty() {
                        return Err(());
                    }
                    if valid_houses.len() == 1
                        && state.assign_house(puzzle, valid_houses[0], c_idx)?
                    {
                        changed = true;
                    }
                }
                _ => {}
            }
        }

        // 3. Row clues propagation.
        for row in 0..state.height {
            let clue = puzzle.row_clues[row];
            let mut tanks = 0usize;
            let mut unknowns = Vec::new();
            for col in 0..state.width {
                let idx = row * state.width + col;
                match state.cells[idx] {
                    CellDomain::Tank => tanks += 1,
                    CellDomain::Unknown => unknowns.push(idx),
                    CellDomain::Excluded => {}
                }
            }
            if tanks > clue || tanks + unknowns.len() < clue {
                return Err(());
            }
            if tanks == clue && !unknowns.is_empty() {
                for idx in unknowns {
                    state.cells[idx] = CellDomain::Excluded;
                }
                changed = true;
            } else if tanks + unknowns.len() == clue && !unknowns.is_empty() {
                for idx in unknowns {
                    if state.set_tank(puzzle, idx)? {
                        changed = true;
                    }
                }
            }
        }

        // 4. Column clues propagation.
        for col in 0..state.width {
            let clue = puzzle.col_clues[col];
            let mut tanks = 0usize;
            let mut unknowns = Vec::new();
            for row in 0..state.height {
                let idx = row * state.width + col;
                match state.cells[idx] {
                    CellDomain::Tank => tanks += 1,
                    CellDomain::Unknown => unknowns.push(idx),
                    CellDomain::Excluded => {}
                }
            }
            if tanks > clue || tanks + unknowns.len() < clue {
                return Err(());
            }
            if tanks == clue && !unknowns.is_empty() {
                for idx in unknowns {
                    state.cells[idx] = CellDomain::Excluded;
                }
                changed = true;
            } else if tanks + unknowns.len() == clue && !unknowns.is_empty() {
                for idx in unknowns {
                    if state.set_tank(puzzle, idx)? {
                        changed = true;
                    }
                }
            }
        }

        if !changed {
            break;
        }
    }

    Ok(())
}

fn search(ctx: &mut SearchCtx<'_>, mut state: SolverState) {
    if ctx.aborted || ctx.solutions.len() >= ctx.max_solutions {
        return;
    }
    ctx.nodes_explored += 1;
    if ctx.nodes_explored > ctx.max_nodes {
        ctx.aborted = true;
        return;
    }

    if propagate(ctx, &mut state).is_err() {
        return;
    }

    // 1. If any placed Tank is still unowned, branch on its valid adjacent houses.
    for c_idx in 0..state.cells.len() {
        if state.cells[c_idx] == CellDomain::Tank && state.cell_owner[c_idx].is_none() {
            let coord = ctx.puzzle.coord(c_idx);
            let choices: Vec<usize> = ctx
                .puzzle
                .ortho_neighbors(coord)
                .into_iter()
                .filter_map(|n| ctx.house_lookup.get(&n).copied())
                .filter(|&h_idx| {
                    state.house_assigned[h_idx].is_none()
                        && state.house_candidates[h_idx].contains(&c_idx)
                })
                .collect();
            for h_idx in choices {
                let mut next = state.clone();
                if next.assign_house(ctx.puzzle, h_idx, c_idx).is_ok() {
                    search(ctx, next);
                    if ctx.aborted || ctx.solutions.len() >= ctx.max_solutions {
                        return;
                    }
                }
            }
            return;
        }
    }

    // 2. Pick unassigned house with minimum remaining candidates (MRV).
    let next_house = (0..ctx.houses.len())
        .filter(|&h_idx| state.house_assigned[h_idx].is_none())
        .min_by_key(|&h_idx| state.house_candidates[h_idx].len());

    let Some(h_idx) = next_house else {
        // All houses assigned! Verify exact row/col sums and no unowned tanks.
        let tanks_match = (0..state.height).all(|r| {
            let count = (0..state.width)
                .filter(|&c| state.cells[r * state.width + c] == CellDomain::Tank)
                .count();
            count == ctx.puzzle.row_clues[r]
        }) && (0..state.width).all(|c| {
            let count = (0..state.height)
                .filter(|&r| state.cells[r * state.width + c] == CellDomain::Tank)
                .count();
            count == ctx.puzzle.col_clues[c]
        });

        if !tanks_match {
            return;
        }

        let mut tanks = BTreeSet::new();
        let mut links = BTreeMap::new();
        for (idx, maybe_c) in state.house_assigned.iter().enumerate() {
            let Some(c_idx) = maybe_c else {
                return;
            };
            let t_coord = ctx.puzzle.coord(*c_idx);
            tanks.insert(t_coord);
            links.insert(t_coord, ctx.houses[idx]);
        }
        ctx.solutions.push(SolvedBoard { tanks, links });
        return;
    };

    let cands = state.house_candidates[h_idx].clone();
    for c_idx in cands {
        let mut next = state.clone();
        if next.assign_house(ctx.puzzle, h_idx, c_idx).is_ok() {
            search(ctx, next);
            if ctx.aborted || ctx.solutions.len() >= ctx.max_solutions {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::is_solved;

    fn example_6x6() -> PuzzleDef {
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
    fn solver_finds_unique_solution_for_example_6x6() {
        let p = example_6x6();
        let res = solve_puzzle(&p, 2);
        match res {
            SolveResult::Unique { solution, .. } => {
                let board = solution.to_board_state(&p);
                assert!(is_solved(&p, &board));
            }
            other => panic!("Expected Unique solution, got {other:?}"),
        }
    }

    #[test]
    fn one_solution_found_before_search_limit_does_not_prove_uniqueness() {
        // The tanks are forced into the corners, but there are two ways to link them.
        let puzzle = PuzzleDef::new(
            "ring",
            "Ring",
            3,
            3,
            vec![2, 0, 2],
            vec![2, 0, 2],
            [
                Coord::new(0, 1),
                Coord::new(1, 0),
                Coord::new(1, 2),
                Coord::new(2, 1),
            ],
        );
        let first = solve_internal(&puzzle, None, 1, 2);
        assert!(first.first_solution().is_some());
        assert!(matches!(
            solve_internal(&puzzle, None, 2, 2),
            SolveResult::Aborted { .. }
        ));
        assert!(matches!(
            solve_puzzle(&puzzle, 2),
            SolveResult::Multiple { .. }
        ));
    }

    #[test]
    fn solver_detects_unsolvable_puzzle() {
        // Sums match house count, but row 2 has no house adjacent to column 1.
        let p = PuzzleDef::new(
            "impossible",
            "Impossible",
            3,
            3,
            vec![0, 2, 0],
            vec![1, 0, 1],
            [Coord::new(0, 0), Coord::new(1, 2)],
        );
        p.validate().expect("structural sums match");
        let res = solve_puzzle(&p, 2);
        assert!(matches!(res, SolveResult::Unsolvable { .. }));
    }

    #[test]
    fn verify_board_flags_wrong_tank_and_wrong_x() {
        let p = example_6x6();
        let mut board = BoardState::new(&p);
        // Correct solution has tank at (0, 2) and NOT at (0, 0).
        board.set_cell(&p, Coord::new(0, 0), PlayerCell::Tank);
        board.set_cell(&p, Coord::new(2, 2), PlayerCell::Excluded);

        let report = verify_board(&p, &board);
        assert!(!report.is_solvable_from_here);
        assert!(report.wrong_tanks.contains(&Coord::new(0, 0)));
        assert!(report.wrong_exclusions.contains(&Coord::new(2, 2)));
    }

    #[test]
    fn solver_respects_blocked_sides_and_verify_flags_wrong_ones() {
        let p = example_6x6();
        let house = Coord::new(0, 1);
        let solution_cell = Coord::new(0, 2);

        // Blocking a wrong side keeps the board solvable and pins the house to the rest.
        let mut board = BoardState::new(&p);
        board.set_side_blocked(&p, house, Coord::new(0, 0), true);
        board.set_side_blocked(&p, house, Coord::new(1, 1), true);
        let solved = solve_from_board(&p, &board, 2);
        let solution = solved.first_solution().expect("still solvable");
        assert_eq!(solution.links.get(&solution_cell), Some(&house));
        assert!(verify_board(&p, &board).is_solvable_from_here);

        // Blocking the side the unique solution uses is reported as a wrong blocked side.
        let mut board = BoardState::new(&p);
        board.set_side_blocked(&p, house, solution_cell, true);
        assert!(solve_from_board(&p, &board, 1).first_solution().is_none());
        let report = verify_board(&p, &board);
        assert!(!report.is_solvable_from_here);
        assert_eq!(
            report.wrong_sides,
            vec![HouseSide::new(house, solution_cell)]
        );
        assert!(report.summary.contains("1 wrong blocked side(s)"));
    }

    #[test]
    fn hint_provides_valid_next_tank() {
        let p = example_6x6();
        let board = BoardState::new(&p);
        let hint = compute_hint(&p, &board);
        assert!(hint.found);
        assert!(matches!(hint.action, Some(HintAction::PlaceTank { .. })));
    }

    #[test]
    fn solver_solves_8x8_puzzle_quickly() {
        // Constructed 8x8 puzzle from non-touching tanks & paired houses.
        let tanks = [
            Coord::new(0, 0),
            Coord::new(0, 3),
            Coord::new(0, 6),
            Coord::new(2, 1),
            Coord::new(2, 5),
            Coord::new(4, 2),
            Coord::new(4, 7),
            Coord::new(6, 0),
            Coord::new(6, 4),
            Coord::new(7, 6),
        ];
        let houses = [
            Coord::new(1, 0),
            Coord::new(0, 4),
            Coord::new(1, 6),
            Coord::new(3, 1),
            Coord::new(2, 4),
            Coord::new(5, 2),
            Coord::new(3, 7),
            Coord::new(7, 0),
            Coord::new(5, 4),
            Coord::new(7, 5),
        ];
        let mut row_clues = vec![0; 8];
        let mut col_clues = vec![0; 8];
        for t in tanks {
            row_clues[t.row] += 1;
            col_clues[t.col] += 1;
        }
        let p = PuzzleDef::new("grid-8x8", "Grid 8x8", 8, 8, col_clues, row_clues, houses);
        let res = solve_puzzle(&p, 2);
        let sol = res.first_solution().expect("8x8 puzzle must be solvable");
        assert!(is_solved(&p, &sol.to_board_state(&p)));
    }
}
