use crate::model::{BoardState, Coord, PlayerCell, PuzzleDef};
use crate::rules::{auto_link_candidate, compute_lazy_exclusions};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

mod merge;
pub(crate) use merge::MergeBase;

/// A single recorded board state in a branch timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryEntry {
    pub description: String,
    pub board: BoardState,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) merges: Vec<MergeBase>,
}

/// An independent solving worktree/branch with its own Undo/Redo timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Branch {
    pub id: String,
    pub name: String,
    pub parent_branch_id: Option<String>,
    pub parent_step_index: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) fork_board: Option<BoardState>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
    pub timeline: Vec<HistoryEntry>,
    pub cursor: usize,
}

impl Branch {
    pub fn current_board(&self) -> &BoardState {
        &self.timeline[self.cursor].board
    }

    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_redo(&self) -> bool {
        self.cursor + 1 < self.timeline.len()
    }
}

/// A named snapshot / bookmark pointing to a specific branch and step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub id: String,
    pub name: String,
    pub branch_id: String,
    pub step_index: usize,
    pub board: BoardState,
    pub note: String,
}

/// All deterministic actions that mutate a puzzle board through the history pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BoardAction {
    SetCell {
        coord: Coord,
        mark: PlayerCell,
    },
    PaintCells {
        coords: Vec<Coord>,
        mark: PlayerCell,
    },
    SetLink {
        tank: Coord,
        house: Option<Coord>,
    },
    /// Blocks or unblocks the side of `house` facing the adjacent `cell`.
    SetSideBlocked {
        house: Coord,
        cell: Coord,
        blocked: bool,
    },
    ToggleRowCrossed {
        row: usize,
    },
    ToggleColCrossed {
        col: usize,
    },
    ApplyLazyAutoX,
    ApplySnapshot {
        description: String,
        board: BoardState,
    },
    ResetBoard,
}

/// Full solving session for a puzzle, including worktree branches and checkpoints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PuzzleSession {
    pub id: String,
    pub puzzle: PuzzleDef,
    pub lazy_mode: bool,
    pub conflict_mode: bool,
    pub branches: Vec<Branch>,
    pub active_branch_id: String,
    pub checkpoints: Vec<Checkpoint>,
    next_seq: usize,
}

impl PuzzleSession {
    /// Creates a new solving session with a single `main` branch.
    pub fn new(id: impl Into<String>, puzzle: PuzzleDef) -> Self {
        let initial = BoardState::new(&puzzle);
        let main_branch = Branch {
            id: "main".to_string(),
            name: "main".to_string(),
            parent_branch_id: None,
            parent_step_index: None,
            fork_board: None,
            archived: false,
            timeline: vec![HistoryEntry {
                description: "Blank board".to_string(),
                board: initial,
                merges: Vec::new(),
            }],
            cursor: 0,
        };
        Self {
            id: id.into(),
            puzzle,
            lazy_mode: false,
            conflict_mode: true,
            branches: vec![main_branch],
            active_branch_id: "main".to_string(),
            checkpoints: Vec::new(),
            next_seq: 1,
        }
    }

    /// Reconstructs a solving session from imported branches and checkpoints.
    pub fn from_restored(
        id: impl Into<String>,
        puzzle: PuzzleDef,
        lazy_mode: bool,
        conflict_mode: bool,
        branches: Vec<Branch>,
        active_branch_id: String,
        checkpoints: Vec<Checkpoint>,
    ) -> Self {
        if branches.is_empty() {
            let mut session = Self::new(id, puzzle);
            session.lazy_mode = lazy_mode;
            session.conflict_mode = conflict_mode;
            return session;
        }
        let next_seq = branches.len() + checkpoints.len() + 1;
        let resolved_active = if branches.iter().any(|b| b.id == active_branch_id) {
            active_branch_id
        } else {
            branches[0].id.clone()
        };
        Self {
            id: id.into(),
            puzzle,
            lazy_mode,
            conflict_mode,
            branches,
            active_branch_id: resolved_active,
            checkpoints,
            next_seq,
        }
    }

    /// Validates every board in a session, including history beyond the current cursor.
    pub fn validate(&self) -> Result<(), String> {
        self.puzzle.validate()?;
        if self.next_seq == 0 || self.next_seq > u32::MAX as usize {
            return Err("Invalid branch/checkpoint ID sequence".to_string());
        }
        let mut branch_ids = BTreeSet::new();
        for branch in &self.branches {
            if branch.id.is_empty() || !branch_ids.insert(branch.id.as_str()) {
                return Err("Empty or duplicate branch ID".to_string());
            }
            if branch.cursor >= branch.timeline.len() {
                return Err("Branch cursor lies outside its timeline".to_string());
            }
            // Fork and checkpoint references may point to deleted or truncated history.
            if branch.parent_branch_id.as_deref() == Some(branch.id.as_str())
                || branch
                    .parent_step_index
                    .is_some_and(|step| step > u32::MAX as usize)
            {
                return Err("Invalid branch parent reference".to_string());
            }
            for entry in &branch.timeline {
                entry.board.validate(&self.puzzle)?;
                for merge in &entry.merges {
                    merge.board.validate(&self.puzzle)?;
                }
            }
            if let Some(board) = &branch.fork_board {
                board.validate(&self.puzzle)?;
            }
        }
        if !branch_ids.contains(self.active_branch_id.as_str()) {
            return Err("Active branch does not exist".to_string());
        }
        let mut checkpoint_ids = BTreeSet::new();
        for checkpoint in &self.checkpoints {
            if checkpoint.id.is_empty()
                || !checkpoint_ids.insert(checkpoint.id.as_str())
                || checkpoint.branch_id.is_empty()
                || checkpoint.step_index > u32::MAX as usize
            {
                return Err("Invalid checkpoint ID or branch reference".to_string());
            }
            checkpoint.board.validate(&self.puzzle)?;
        }
        Ok(())
    }

    fn alloc_id(&mut self, prefix: &str) -> String {
        loop {
            let id = format!("{prefix}-{}", self.next_seq);
            self.next_seq = self.next_seq % u32::MAX as usize + 1;
            if !self.branches.iter().any(|b| b.id == id)
                && !self.checkpoints.iter().any(|cp| cp.id == id)
                && !self
                    .branches
                    .iter()
                    .any(|b| b.parent_branch_id.as_ref() == Some(&id))
                && !self.checkpoints.iter().any(|cp| cp.branch_id == id)
            {
                return id;
            }
        }
    }

    /// Returns a reference to the active branch.
    pub fn active_branch(&self) -> &Branch {
        self.branches
            .iter()
            .find(|b| b.id == self.active_branch_id)
            .unwrap_or(&self.branches[0])
    }

    fn active_branch_mut(&mut self) -> &mut Branch {
        let active_id = self.active_branch_id.clone();
        self.branches
            .iter_mut()
            .find(|b| b.id == active_id)
            .expect("active branch must exist")
    }

    /// Returns the currently displayed board state.
    pub fn current_board(&self) -> &BoardState {
        self.active_branch().current_board()
    }

    /// Applies an action to the active branch, pushing a new undoable entry if the board changed.
    pub fn apply_action(&mut self, action: BoardAction) -> bool {
        let puzzle = self.puzzle.clone();
        let lazy_mode = self.lazy_mode;
        let current = self.current_board().clone();
        let mut next = current.clone();

        let description = match action {
            BoardAction::SetCell { coord, mark } => {
                if !puzzle.in_bounds(coord) || puzzle.is_house(coord) {
                    return false;
                }
                next.set_cell(&puzzle, coord, mark);
                if mark == PlayerCell::Tank {
                    if let Some(house) = auto_link_candidate(&puzzle, &next, coord) {
                        next.set_link(&puzzle, coord, Some(house));
                    }
                    if lazy_mode {
                        for ex in compute_lazy_exclusions(&puzzle, &next) {
                            next.set_cell(&puzzle, ex, PlayerCell::Excluded);
                        }
                    }
                }
                format!("{mark:?} at ({},{})", coord.row + 1, coord.col + 1)
            }
            BoardAction::PaintCells { coords, mark } => {
                if mark == PlayerCell::Tank {
                    for &coord in &coords {
                        if puzzle.in_bounds(coord) && !puzzle.is_house(coord) {
                            next.set_cell(&puzzle, coord, PlayerCell::Tank);
                            if let Some(house) = auto_link_candidate(&puzzle, &next, coord) {
                                next.set_link(&puzzle, coord, Some(house));
                            }
                        }
                    }
                    if lazy_mode {
                        for ex in compute_lazy_exclusions(&puzzle, &next) {
                            next.set_cell(&puzzle, ex, PlayerCell::Excluded);
                        }
                    }
                } else {
                    for &coord in &coords {
                        if puzzle.in_bounds(coord) && !puzzle.is_house(coord) {
                            next.set_cell(&puzzle, coord, mark);
                        }
                    }
                }
                format!("Paint {} cell(s) as {mark:?}", coords.len())
            }
            BoardAction::SetLink { tank, house } => {
                if next.get(&puzzle, tank) != PlayerCell::Tank
                    || house.is_some_and(|h| !puzzle.is_house(h) || !tank.is_ortho_adjacent(h))
                {
                    return false;
                }
                next.set_link(&puzzle, tank, house);
                if lazy_mode && house.is_some() {
                    for ex in compute_lazy_exclusions(&puzzle, &next) {
                        next.set_cell(&puzzle, ex, PlayerCell::Excluded);
                    }
                }
                match house {
                    Some(h) => format!(
                        "Link ({},{}) -> ({},{})",
                        tank.row + 1,
                        tank.col + 1,
                        h.row + 1,
                        h.col + 1
                    ),
                    None => format!("Unlink ({},{})", tank.row + 1, tank.col + 1),
                }
            }
            BoardAction::SetSideBlocked {
                house,
                cell,
                blocked,
            } => {
                if !puzzle.is_house_side(house, cell) {
                    return false;
                }
                next.set_side_blocked(&puzzle, house, cell, blocked);
                if lazy_mode && blocked {
                    for ex in compute_lazy_exclusions(&puzzle, &next) {
                        next.set_cell(&puzzle, ex, PlayerCell::Excluded);
                    }
                }
                format!(
                    "{} side ({},{}) -> ({},{})",
                    if blocked { "Block" } else { "Unblock" },
                    house.row + 1,
                    house.col + 1,
                    cell.row + 1,
                    cell.col + 1
                )
            }
            BoardAction::ToggleRowCrossed { row } => {
                if row >= puzzle.height {
                    return false;
                }
                next.crossed_rows[row] = !next.crossed_rows[row];
                format!("Toggle row {} mark", row + 1)
            }
            BoardAction::ToggleColCrossed { col } => {
                if col >= puzzle.width {
                    return false;
                }
                next.crossed_cols[col] = !next.crossed_cols[col];
                format!("Toggle col {} mark", col + 1)
            }
            BoardAction::ApplyLazyAutoX => {
                let exclusions = compute_lazy_exclusions(&puzzle, &next);
                if exclusions.is_empty() {
                    return false;
                }
                for ex in &exclusions {
                    next.set_cell(&puzzle, *ex, PlayerCell::Excluded);
                }
                format!("Lazy auto-X ({} cells)", exclusions.len())
            }
            BoardAction::ApplySnapshot { description, board } => {
                next = board;
                description
            }
            BoardAction::ResetBoard => {
                next = BoardState::new(&puzzle);
                "Reset board".to_string()
            }
        };

        if next == current {
            return false;
        }

        let branch = self.active_branch_mut();
        branch.timeline.truncate(branch.cursor + 1);
        branch.timeline.push(HistoryEntry {
            description,
            board: next,
            merges: Vec::new(),
        });
        branch.cursor = branch.timeline.len() - 1;
        true
    }

    /// Toggles Lazy Mode and immediately applies auto-X if turning it on.
    pub fn set_lazy_mode(&mut self, enabled: bool) {
        self.lazy_mode = enabled;
        if enabled {
            self.apply_action(BoardAction::ApplyLazyAutoX);
        }
    }

    /// Steps one move backward on the active branch.
    pub fn undo(&mut self) -> bool {
        let branch = self.active_branch_mut();
        if branch.cursor > 0 {
            branch.cursor -= 1;
            true
        } else {
            false
        }
    }

    /// Steps one move forward on the active branch.
    pub fn redo(&mut self) -> bool {
        let branch = self.active_branch_mut();
        if branch.cursor + 1 < branch.timeline.len() {
            branch.cursor += 1;
            true
        } else {
            false
        }
    }

    /// Jumps directly to a specific historical move index on the active branch.
    pub fn jump_to_step(&mut self, step_index: usize) -> Result<(), String> {
        let branch = self.active_branch_mut();
        if step_index >= branch.timeline.len() {
            return Err(format!("Step index {step_index} out of range"));
        }
        branch.cursor = step_index;
        Ok(())
    }

    /// Creates a named checkpoint bookmark at the active branch's current cursor.
    pub fn create_checkpoint(&mut self, name: Option<String>, note: Option<String>) -> Checkpoint {
        let branch = self.active_branch().clone();
        let cp_id = self.alloc_id("cp");
        let label = name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("{} @ step {}", branch.name, branch.cursor));
        let board = branch.current_board().clone();
        let cp = Checkpoint {
            id: cp_id,
            name: label,
            branch_id: branch.id,
            step_index: branch.cursor,
            board,
            note: note.unwrap_or_default(),
        };
        self.checkpoints.push(cp.clone());
        cp
    }

    /// Restores a checkpoint. If `as_new_branch` is true, creates a new worktree branch from
    /// that checkpoint; otherwise switches to the checkpoint's branch and rewinds to its step
    /// (or applies the snapshot if that branch/step was overwritten).
    pub fn restore_checkpoint(
        &mut self,
        checkpoint_id: &str,
        as_new_branch: bool,
        branch_name: Option<String>,
    ) -> Result<(), String> {
        let cp = self
            .checkpoints
            .iter()
            .find(|c| c.id == checkpoint_id)
            .cloned()
            .ok_or_else(|| format!("Checkpoint '{checkpoint_id}' not found"))?;

        if as_new_branch {
            let b_id = self.alloc_id("wt");
            let name = branch_name
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("worktree/{}", cp.name));
            let branch = Branch {
                id: b_id.clone(),
                name,
                parent_branch_id: Some(cp.branch_id),
                parent_step_index: Some(cp.step_index),
                fork_board: Some(cp.board.clone()),
                archived: false,
                timeline: vec![HistoryEntry {
                    description: format!("From checkpoint '{}'", cp.name),
                    board: cp.board,
                    merges: Vec::new(),
                }],
                cursor: 0,
            };
            self.branches.push(branch);
            self.active_branch_id = b_id;
            return Ok(());
        }

        if let Some(branch) = self.branches.iter_mut().find(|b| b.id == cp.branch_id) {
            if cp.step_index < branch.timeline.len()
                && branch.timeline[cp.step_index].board == cp.board
            {
                branch.cursor = cp.step_index;
                branch.archived = false;
                self.active_branch_id = cp.branch_id;
                return Ok(());
            }
        }

        // Fallback if branch timeline diverged or was deleted: restore snapshot onto active branch.
        self.apply_action(BoardAction::ApplySnapshot {
            description: format!("Restore checkpoint '{}'", cp.name),
            board: cp.board,
        });
        Ok(())
    }

    /// Hard-resets a branch back to `step_index`, discarding all later steps and future
    /// checkpoints on that branch while keeping child branches safe and independent.
    pub fn reset_branch_to_step(
        &mut self,
        branch_id: &str,
        step_index: usize,
    ) -> Result<(), String> {
        let len = self
            .branches
            .iter()
            .find(|b| b.id == branch_id)
            .ok_or_else(|| format!("Branch '{branch_id}' not found"))?
            .timeline
            .len();
        if step_index >= len {
            return Err(format!(
                "Step {step_index} out of range on branch '{branch_id}'"
            ));
        }

        if let Some(branch) = self.branches.iter_mut().find(|b| b.id == branch_id) {
            branch.timeline.truncate(step_index + 1);
            branch.cursor = step_index;
            branch.archived = false;
        }
        self.active_branch_id = branch_id.to_string();
        self.checkpoints
            .retain(|cp| cp.branch_id != branch_id || cp.step_index <= step_index);

        for other in &mut self.branches {
            if other.parent_branch_id.as_deref() == Some(branch_id)
                && other.parent_step_index.is_some_and(|p| p > step_index)
            {
                other.parent_step_index = None;
            }
        }
        Ok(())
    }

    /// Hard-resets history back to a saved checkpoint, discarding all moves after it.
    pub fn reset_to_checkpoint(&mut self, checkpoint_id: &str) -> Result<(), String> {
        let cp = self
            .checkpoints
            .iter()
            .find(|c| c.id == checkpoint_id)
            .cloned()
            .ok_or_else(|| format!("Checkpoint '{checkpoint_id}' not found"))?;

        if let Some(branch) = self.branches.iter().find(|b| b.id == cp.branch_id) {
            if cp.step_index < branch.timeline.len()
                && branch.timeline[cp.step_index].board == cp.board
            {
                return self.reset_branch_to_step(&cp.branch_id, cp.step_index);
            }
        }

        self.apply_action(BoardAction::ApplySnapshot {
            description: format!("Restore checkpoint '{}'", cp.name),
            board: cp.board,
        });
        Ok(())
    }

    /// Deletes a checkpoint bookmark.
    pub fn delete_checkpoint(&mut self, checkpoint_id: &str) -> Result<(), String> {
        let prev_len = self.checkpoints.len();
        self.checkpoints.retain(|c| c.id != checkpoint_id);
        if self.checkpoints.len() == prev_len {
            return Err(format!("Checkpoint '{checkpoint_id}' not found"));
        }
        Ok(())
    }

    /// Creates a new git-worktree-style branch from the given branch/step (defaults to active).
    pub fn fork_branch(
        &mut self,
        name: Option<String>,
        from_branch_id: Option<&str>,
        from_step: Option<usize>,
    ) -> Result<Branch, String> {
        let src_id = from_branch_id.unwrap_or(&self.active_branch_id).to_string();
        let src = self
            .branches
            .iter()
            .find(|b| b.id == src_id)
            .cloned()
            .ok_or_else(|| format!("Source branch '{src_id}' not found"))?;
        let step_idx = from_step.unwrap_or(src.cursor);
        if step_idx >= src.timeline.len() {
            return Err(format!("Step {step_idx} out of range on branch '{src_id}'"));
        }

        let b_id = self.alloc_id("wt");
        let label = name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("hypothesis-{}", self.branches.len()));

        let new_branch = Branch {
            id: b_id.clone(),
            name: label,
            parent_branch_id: Some(src.id),
            parent_step_index: Some(step_idx),
            fork_board: Some(src.timeline[step_idx].board.clone()),
            archived: false,
            timeline: vec![HistoryEntry {
                description: format!("Branched from {} @ step {}", src.name, step_idx),
                board: src.timeline[step_idx].board.clone(),
                merges: Vec::new(),
            }],
            cursor: 0,
        };
        self.branches.push(new_branch.clone());
        self.active_branch_id = b_id;
        Ok(new_branch)
    }

    /// Switches active worktree branch (automatically unarchiving it if archived).
    pub fn switch_branch(&mut self, branch_id: &str) -> Result<(), String> {
        let Some(branch) = self.branches.iter_mut().find(|b| b.id == branch_id) else {
            return Err(format!("Branch '{branch_id}' not found"));
        };
        branch.archived = false;
        self.active_branch_id = branch_id.to_string();
        Ok(())
    }

    /// Archives or restores a non-main branch without losing its history.
    pub fn set_branch_archived(&mut self, branch_id: &str, archived: bool) -> Result<(), String> {
        if archived && branch_id == "main" {
            return Err("Cannot archive the main branch".to_string());
        }
        let Some(branch) = self.branches.iter_mut().find(|b| b.id == branch_id) else {
            return Err(format!("Branch '{branch_id}' not found"));
        };
        branch.archived = archived;
        if archived && self.active_branch_id == branch_id {
            self.active_branch_id = self
                .branches
                .iter()
                .find(|b| !b.archived && b.id == "main")
                .or_else(|| self.branches.iter().find(|b| !b.archived))
                .unwrap_or(&self.branches[0])
                .id
                .clone();
        }
        Ok(())
    }

    /// Deletes a non-main branch (switching back to `main` if it was active).
    pub fn delete_branch(&mut self, branch_id: &str) -> Result<(), String> {
        if branch_id == "main" || self.branches.len() <= 1 {
            return Err("Cannot delete the main branch".to_string());
        }
        let prev_len = self.branches.len();
        self.branches.retain(|b| b.id != branch_id);
        if self.branches.len() == prev_len {
            return Err(format!("Branch '{branch_id}' not found"));
        }
        if self.active_branch_id == branch_id {
            self.active_branch_id = self
                .branches
                .iter()
                .find(|b| b.id == "main")
                .unwrap_or(&self.branches[0])
                .id
                .clone();
        }
        Ok(())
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
    fn snapshot_validation_checks_redo_and_checkpoint_boards() {
        let puzzle = sample_puzzle();
        let mut session = PuzzleSession::new("s1", puzzle.clone());
        let tank = Coord::new(0, 0);
        session.apply_action(BoardAction::SetCell {
            coord: tank,
            mark: PlayerCell::Tank,
        });
        session.create_checkpoint(None, None);
        assert!(session.undo());

        let mut snapshot: PuzzleSession =
            serde_json::from_slice(&serde_json::to_vec(&session).unwrap()).unwrap();
        snapshot.validate().unwrap();
        assert!(snapshot.redo());
        assert_eq!(
            snapshot.current_board().get(&puzzle, tank),
            PlayerCell::Tank
        );
        assert!(snapshot.undo());

        snapshot.branches[0].timeline[1].board.cells.pop();
        assert!(snapshot.validate().is_err());
        snapshot.branches[0].timeline[1].board = session.branches[0].timeline[1].board.clone();
        snapshot.checkpoints[0].board.crossed_cols.clear();
        assert!(snapshot.validate().is_err());
    }

    #[test]
    fn undo_redo_and_branch_worktree_isolation() {
        let p = sample_puzzle();
        let mut session = PuzzleSession::new("s1", p.clone());

        assert!(session.apply_action(BoardAction::SetCell {
            coord: Coord::new(0, 0),
            mark: PlayerCell::Tank,
        }));
        assert_eq!(
            session.current_board().get(&p, Coord::new(0, 0)),
            PlayerCell::Tank
        );

        let cp = session.create_checkpoint(Some("before-guess".to_string()), None);

        // Fork worktree branch A
        let b_a = session
            .fork_branch(Some("guess-a".to_string()), None, None)
            .unwrap();
        assert_eq!(session.active_branch_id, b_a.id);
        session.apply_action(BoardAction::SetCell {
            coord: Coord::new(1, 2),
            mark: PlayerCell::Tank,
        });

        // Switch back to main -> guess-a's move is NOT on main
        session.switch_branch("main").unwrap();
        assert_eq!(
            session.current_board().get(&p, Coord::new(1, 2)),
            PlayerCell::Empty
        );

        // Undo on main
        assert!(session.undo());
        assert_eq!(
            session.current_board().get(&p, Coord::new(0, 0)),
            PlayerCell::Empty
        );

        // Restore checkpoint -> jumps back to step 1 on main
        session.restore_checkpoint(&cp.id, false, None).unwrap();
        assert_eq!(
            session.current_board().get(&p, Coord::new(0, 0)),
            PlayerCell::Tank
        );

        // Switch back to guess-a -> its progress is still preserved
        session.switch_branch(&b_a.id).unwrap();
        assert_eq!(
            session.current_board().get(&p, Coord::new(1, 2)),
            PlayerCell::Tank
        );
    }

    #[test]
    fn lazy_mode_auto_x_reverts_atomically_on_undo() {
        let p = sample_puzzle();
        let mut session = PuzzleSession::new("s2", p.clone());
        session.lazy_mode = true;

        session.apply_action(BoardAction::SetCell {
            coord: Coord::new(0, 0),
            mark: PlayerCell::Tank,
        });
        // Row 0 is satisfied & (1,0) neighbors (0,0) -> Lazy Mode marked (1,0) as Excluded.
        assert_eq!(
            session.current_board().get(&p, Coord::new(1, 0)),
            PlayerCell::Excluded
        );

        // Single undo reverts both the tank and the auto-X exclusions.
        assert!(session.undo());
        assert_eq!(
            session.current_board().get(&p, Coord::new(0, 0)),
            PlayerCell::Empty
        );
        assert_eq!(
            session.current_board().get(&p, Coord::new(1, 0)),
            PlayerCell::Empty
        );
    }

    #[test]
    fn blocked_side_is_undoable_and_feeds_lazy_mode() {
        let p = sample_puzzle();
        let mut session = PuzzleSession::new("s4", p.clone());
        let house = Coord::new(0, 1);
        let cell = Coord::new(0, 0);

        // Non-adjacent, non-house, and house-to-house sides are rejected without a step.
        for (h, c) in [
            (house, Coord::new(1, 0)),
            (cell, house),
            (Coord::new(4, 4), Coord::new(4, 3)),
        ] {
            assert!(!session.apply_action(BoardAction::SetSideBlocked {
                house: h,
                cell: c,
                blocked: true,
            }));
        }
        assert_eq!(session.active_branch().timeline.len(), 1);

        session.lazy_mode = true;
        assert!(session.apply_action(BoardAction::SetSideBlocked {
            house,
            cell,
            blocked: true,
        }));
        // (0,0) only neighbors house (0,1), so Lazy Mode now marks it X in the same step.
        assert!(session.current_board().is_side_blocked(house, cell));
        assert_eq!(session.current_board().get(&p, cell), PlayerCell::Excluded);
        // Repeating the same block is a no-op.
        assert!(!session.apply_action(BoardAction::SetSideBlocked {
            house,
            cell,
            blocked: true,
        }));

        assert!(session.undo());
        assert!(!session.current_board().is_side_blocked(house, cell));
        assert_eq!(session.current_board().get(&p, cell), PlayerCell::Empty);
        assert!(session.redo());
        assert!(session.current_board().is_side_blocked(house, cell));
    }

    #[test]
    fn archive_branch_and_hard_reset_checkpoint_preserve_safe_branches() {
        let p = sample_puzzle();
        let mut session = PuzzleSession::new("s3", p.clone());

        session.apply_action(BoardAction::SetCell {
            coord: Coord::new(0, 0),
            mark: PlayerCell::Tank,
        });
        let cp = session.create_checkpoint(Some("safe".to_string()), None);

        // Move forward on main, fork a side branch, then archive it
        session.apply_action(BoardAction::SetCell {
            coord: Coord::new(2, 0),
            mark: PlayerCell::Excluded,
        });
        let side = session
            .fork_branch(Some("side".to_string()), None, None)
            .unwrap();
        session.apply_action(BoardAction::SetCell {
            coord: Coord::new(1, 2),
            mark: PlayerCell::Tank,
        });

        assert!(session.set_branch_archived("main", true).is_err());
        session.set_branch_archived(&side.id, true).unwrap();
        assert_eq!(session.active_branch_id, "main");
        assert!(
            session
                .branches
                .iter()
                .find(|b| b.id == side.id)
                .unwrap()
                .archived
        );

        // Hard reset main to checkpoint: removes step after cp on main, detaches side's step index
        session.reset_to_checkpoint(&cp.id).unwrap();
        let main = session.branches.iter().find(|b| b.id == "main").unwrap();
        assert_eq!(main.timeline.len(), 2);
        assert_eq!(main.cursor, 1);
        assert_eq!(
            session.current_board().get(&p, Coord::new(2, 0)),
            PlayerCell::Empty
        );

        let preserved_side = session.branches.iter().find(|b| b.id == side.id).unwrap();
        assert_eq!(preserved_side.parent_branch_id.as_deref(), Some("main"));
        assert_eq!(preserved_side.parent_step_index, None);
        // Side branch can still be merged into main without conflict
        assert!(session.merge_into_main(&side.id).unwrap());
        assert_eq!(
            session.current_board().get(&p, Coord::new(1, 2)),
            PlayerCell::Tank
        );
    }
}
