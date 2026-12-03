use crate::io::{llm_prompt_template, WorkspaceState};
use crate::model::{BoardState, Coord};
use crate::rules::{analyze_conflicts, is_solved, ConflictReport};
use serde::Serialize;

impl SessionView {
    pub(crate) fn new(ws: &WorkspaceState, workspace_id: &str) -> Self {
        let sessions = ws
            .sessions
            .iter()
            .map(|s| {
                let board = s.current_board();
                SessionSummary {
                    id: s.id.clone(),
                    title: s.puzzle.title.clone(),
                    width: s.puzzle.width,
                    height: s.puzzle.height,
                    is_solved: is_solved(&s.puzzle, board),
                    tanks_placed: board.all_tanks(&s.puzzle).len(),
                    total_houses: s.puzzle.houses.len(),
                }
            })
            .collect();

        let active = ws.active_session();
        let board = active.current_board();
        let conflicts = analyze_conflicts(&active.puzzle, board);
        let solved = is_solved(&active.puzzle, board);

        let row_tank_counts = (0..active.puzzle.height)
            .map(|r| board.tanks_in_row(&active.puzzle, r))
            .collect();
        let col_tank_counts = (0..active.puzzle.width)
            .map(|c| board.tanks_in_col(&active.puzzle, c))
            .collect();

        let branches = active
            .branches
            .iter()
            .map(|b| BranchSummary {
                id: b.id.clone(),
                name: b.name.clone(),
                parent_branch_id: b.parent_branch_id.clone(),
                parent_step_index: b.parent_step_index,
                cursor: b.cursor,
                total_steps: b.timeline.len(),
                archived: b.archived,
                steps: b
                    .timeline
                    .iter()
                    .enumerate()
                    .map(|(idx, entry)| StepSummary {
                        index: idx,
                        description: entry.description.clone(),
                        tanks_count: entry.board.all_tanks(&active.puzzle).len(),
                        merged_from: entry
                            .merges
                            .iter()
                            .map(|merge| merge.source_id.clone())
                            .collect(),
                    })
                    .collect(),
            })
            .collect();

        let checkpoints = active
            .checkpoints
            .iter()
            .map(|cp| CheckpointSummary {
                id: cp.id.clone(),
                name: cp.name.clone(),
                branch_id: cp.branch_id.clone(),
                step_index: cp.step_index,
                note: cp.note.clone(),
                tanks_count: cp.board.all_tanks(&active.puzzle).len(),
            })
            .collect();

        let active_branch = active.active_branch();

        Self {
            workspace_id: workspace_id.to_string(),
            available_workspaces: vec![WorkspaceSummary {
                id: workspace_id.to_string(),
                active_title: active.puzzle.title.clone(),
                tanks_placed: board.all_tanks(&active.puzzle).len(),
                total_houses: active.puzzle.houses.len(),
                sessions_count: ws.sessions.len(),
            }],
            shared_presets: Vec::new(),
            sessions,
            active_session_id: active.id.clone(),
            puzzle: PuzzleView {
                id: active.puzzle.id.clone(),
                title: active.puzzle.title.clone(),
                width: active.puzzle.width,
                height: active.puzzle.height,
                col_clues: active.puzzle.col_clues.clone(),
                row_clues: active.puzzle.row_clues.clone(),
                houses: active.puzzle.houses.iter().copied().collect(),
            },
            board: board.clone(),
            lazy_mode: active.lazy_mode,
            conflict_mode: active.conflict_mode,
            conflicts,
            is_solved: solved,
            row_tank_counts,
            col_tank_counts,
            branches,
            active_branch_id: active.active_branch_id.clone(),
            can_undo: active_branch.can_undo(),
            can_redo: active_branch.can_redo(),
            checkpoints,
            llm_prompt: llm_prompt_template().to_string(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct WorkspaceSummary {
    pub id: String,
    pub active_title: String,
    pub tanks_placed: usize,
    pub total_houses: usize,
    pub sessions_count: usize,
}

#[derive(Debug, Serialize)]
pub struct PresetSummary {
    pub id: String,
    pub title: String,
    pub width: usize,
    pub height: usize,
    pub houses_count: usize,
    pub is_builtin: bool,
}

#[derive(Debug, Serialize)]
pub struct SessionSummary {
    pub id: String,
    pub title: String,
    pub width: usize,
    pub height: usize,
    pub is_solved: bool,
    pub tanks_placed: usize,
    pub total_houses: usize,
}

#[derive(Debug, Serialize)]
pub struct PuzzleView {
    pub id: String,
    pub title: String,
    pub width: usize,
    pub height: usize,
    pub col_clues: Vec<usize>,
    pub row_clues: Vec<usize>,
    pub houses: Vec<Coord>,
}

#[derive(Debug, Serialize)]
pub struct StepSummary {
    pub index: usize,
    pub description: String,
    pub tanks_count: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub merged_from: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct BranchSummary {
    pub id: String,
    pub name: String,
    pub parent_branch_id: Option<String>,
    pub parent_step_index: Option<usize>,
    pub cursor: usize,
    pub total_steps: usize,
    pub archived: bool,
    pub steps: Vec<StepSummary>,
}

#[derive(Debug, Serialize)]
pub struct CheckpointSummary {
    pub id: String,
    pub name: String,
    pub branch_id: String,
    pub step_index: usize,
    pub note: String,
    pub tanks_count: usize,
}

#[derive(Debug, Serialize)]
pub struct SessionView {
    pub workspace_id: String,
    pub available_workspaces: Vec<WorkspaceSummary>,
    pub shared_presets: Vec<PresetSummary>,
    pub sessions: Vec<SessionSummary>,
    pub active_session_id: String,
    pub puzzle: PuzzleView,
    pub board: BoardState,
    pub lazy_mode: bool,
    pub conflict_mode: bool,
    pub conflicts: ConflictReport,
    pub is_solved: bool,
    pub row_tank_counts: Vec<usize>,
    pub col_tank_counts: Vec<usize>,
    pub branches: Vec<BranchSummary>,
    pub active_branch_id: String,
    pub can_undo: bool,
    pub can_redo: bool,
    pub checkpoints: Vec<CheckpointSummary>,
    pub llm_prompt: String,
}
