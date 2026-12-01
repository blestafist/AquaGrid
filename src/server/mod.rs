use crate::history::{BoardAction, PuzzleSession};
use crate::io::{
    export_game_json, export_puzzle_json, is_saved_game_json, llm_prompt_template, parse_game_json,
    parse_puzzle_json, AppPersistedState, StateStore,
};
use crate::model::{BoardState, Coord, PuzzleDef};
use crate::rules::{analyze_conflicts, is_solved, ConflictReport};
use crate::solver::{
    compute_hint, solve_from_board, solve_puzzle, verify_board, HintResult, SolveResult,
    VerifyReport,
};
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

const INDEX_HTML: &str = include_str!("../../web/index.html");
const STYLES_CSS: &str = include_str!("../../web/styles.css");
const APP_JS: &str = include_str!("../../web/app.js");

/// Shared server runtime containing persisted application state.
pub struct AppRuntime {
    pub store: StateStore,
    pub persisted: AppPersistedState,
}

impl AppRuntime {
    pub fn new(store: StateStore) -> Self {
        let persisted = store.load_or_init();
        Self { store, persisted }
    }

    fn active_session(&self) -> &PuzzleSession {
        self.persisted
            .sessions
            .iter()
            .find(|s| s.id == self.persisted.active_session_id)
            .unwrap_or(&self.persisted.sessions[0])
    }

    fn active_session_mut(&mut self) -> &mut PuzzleSession {
        let active_id = self.persisted.active_session_id.clone();
        if let Some(pos) = self
            .persisted
            .sessions
            .iter()
            .position(|s| s.id == active_id)
        {
            &mut self.persisted.sessions[pos]
        } else {
            &mut self.persisted.sessions[0]
        }
    }

    fn alloc_session_id(&mut self) -> String {
        let id = format!("puzzle-{}", self.persisted.next_puzzle_seq);
        self.persisted.next_puzzle_seq += 1;
        id
    }

    fn save(&self) -> Result<(), ApiError> {
        self.store
            .save(&self.persisted)
            .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e))
    }

    pub fn build_view(&self) -> SessionView {
        let sessions = self
            .persisted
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

        let active = self.active_session();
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
                steps: b
                    .timeline
                    .iter()
                    .enumerate()
                    .map(|(idx, entry)| StepSummary {
                        index: idx,
                        description: entry.description.clone(),
                        tanks_count: entry.board.all_tanks(&active.puzzle).len(),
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

        SessionView {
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

pub type SharedState = Arc<Mutex<AppRuntime>>;

#[derive(Debug)]
struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = serde_json::json!({ "error": self.1 });
        (self.0, Json(body)).into_response()
    }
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
}

#[derive(Debug, Serialize)]
pub struct BranchSummary {
    pub id: String,
    pub name: String,
    pub parent_branch_id: Option<String>,
    pub parent_step_index: Option<usize>,
    pub cursor: usize,
    pub total_steps: usize,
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

#[derive(Debug, Deserialize)]
struct SelectSessionReq {
    session_id: String,
}

#[derive(Debug, Deserialize)]
struct JumpStepReq {
    step_index: usize,
}

#[derive(Debug, Deserialize)]
struct ModesReq {
    lazy_mode: Option<bool>,
    conflict_mode: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct ForkBranchReq {
    name: Option<String>,
    from_branch_id: Option<String>,
    from_step: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct SwitchBranchReq {
    branch_id: String,
}

#[derive(Debug, Deserialize)]
struct CreateCheckpointReq {
    name: Option<String>,
    note: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RestoreCheckpointReq {
    as_new_branch: bool,
    branch_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ImportJsonReq {
    json: String,
}

#[derive(Debug, Serialize)]
struct ImportApiResp {
    kind: String,
    warnings: Vec<String>,
    unique_solution: Option<bool>,
    view: SessionView,
}

#[derive(Debug, Deserialize)]
struct SolveReq {
    #[serde(default)]
    from_blank: bool,
}

#[derive(Debug, Serialize)]
struct SolveApiResp {
    solved: bool,
    message: String,
    view: SessionView,
}

#[derive(Debug, Deserialize)]
struct EditorCreateReq {
    title: String,
    width: usize,
    height: usize,
    col_clues: Vec<usize>,
    row_clues: Vec<usize>,
    houses: Vec<Coord>,
}

#[derive(Debug, Serialize)]
struct ExportApiResp {
    filename: String,
    json: String,
}

/// Builds the Axum router for AquaGrid.
pub fn build_router(state: SharedState) -> Router {
    Router::new()
        .route("/", get(serve_index))
        .route("/styles.css", get(serve_css))
        .route("/app.js", get(serve_js))
        .route("/api/state", get(get_state))
        .route("/api/sessions/select", post(select_session))
        .route("/api/sessions/{id}", delete(delete_session))
        .route("/api/action", post(apply_action))
        .route("/api/undo", post(undo_move))
        .route("/api/redo", post(redo_move))
        .route("/api/jump", post(jump_step))
        .route("/api/modes", post(update_modes))
        .route("/api/branches/fork", post(fork_branch))
        .route("/api/branches/switch", post(switch_branch))
        .route("/api/branches/{id}", delete(delete_branch))
        .route("/api/checkpoints", post(create_checkpoint))
        .route("/api/checkpoints/{id}/restore", post(restore_checkpoint))
        .route("/api/checkpoints/{id}", delete(delete_checkpoint))
        .route("/api/verify", post(verify_current_board))
        .route("/api/hint", post(hint_current_board))
        .route("/api/solve", post(solve_current_board))
        .route("/api/import", post(import_puzzle))
        .route("/api/export", get(export_active_puzzle))
        .route("/api/export/game", get(export_active_game))
        .route("/api/editor/create", post(create_from_editor))
        .with_state(state)
}

fn lock_state(state: &SharedState) -> Result<std::sync::MutexGuard<'_, AppRuntime>, ApiError> {
    state.lock().map_err(|_| {
        ApiError(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Lock poisoned".to_string(),
        )
    })
}

async fn serve_index() -> Html<&'static str> {
    Html(INDEX_HTML)
}

async fn serve_css() -> Response {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        STYLES_CSS,
    )
        .into_response()
}

async fn serve_js() -> Response {
    (
        [(
            header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        APP_JS,
    )
        .into_response()
}

async fn get_state(State(state): State<SharedState>) -> Result<Json<SessionView>, ApiError> {
    let guard = lock_state(&state)?;
    Ok(Json(guard.build_view()))
}

async fn select_session(
    State(state): State<SharedState>,
    Json(req): Json<SelectSessionReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    if !guard
        .persisted
        .sessions
        .iter()
        .any(|s| s.id == req.session_id)
    {
        return Err(ApiError(
            StatusCode::NOT_FOUND,
            format!("Puzzle session '{}' not found", req.session_id),
        ));
    }
    guard.persisted.active_session_id = req.session_id;
    guard.save()?;
    Ok(Json(guard.build_view()))
}

async fn delete_session(
    State(state): State<SharedState>,
    Path(id): Path<String>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    if guard.persisted.sessions.len() <= 1 {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "Cannot delete the last remaining puzzle".to_string(),
        ));
    }
    let prev_len = guard.persisted.sessions.len();
    guard.persisted.sessions.retain(|s| s.id != id);
    if guard.persisted.sessions.len() == prev_len {
        return Err(ApiError(
            StatusCode::NOT_FOUND,
            format!("Puzzle session '{id}' not found"),
        ));
    }
    if guard.persisted.active_session_id == id {
        guard.persisted.active_session_id = guard.persisted.sessions[0].id.clone();
    }
    guard.save()?;
    Ok(Json(guard.build_view()))
}

async fn apply_action(
    State(state): State<SharedState>,
    Json(action): Json<BoardAction>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    guard.active_session_mut().apply_action(action);
    guard.save()?;
    Ok(Json(guard.build_view()))
}

async fn undo_move(State(state): State<SharedState>) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    guard.active_session_mut().undo();
    guard.save()?;
    Ok(Json(guard.build_view()))
}

async fn redo_move(State(state): State<SharedState>) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    guard.active_session_mut().redo();
    guard.save()?;
    Ok(Json(guard.build_view()))
}

async fn jump_step(
    State(state): State<SharedState>,
    Json(req): Json<JumpStepReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    guard
        .active_session_mut()
        .jump_to_step(req.step_index)
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e))?;
    guard.save()?;
    Ok(Json(guard.build_view()))
}

async fn update_modes(
    State(state): State<SharedState>,
    Json(req): Json<ModesReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    let session = guard.active_session_mut();
    if let Some(lazy) = req.lazy_mode {
        session.set_lazy_mode(lazy);
    }
    if let Some(conflict) = req.conflict_mode {
        session.conflict_mode = conflict;
    }
    guard.save()?;
    Ok(Json(guard.build_view()))
}

async fn fork_branch(
    State(state): State<SharedState>,
    Json(req): Json<ForkBranchReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    guard
        .active_session_mut()
        .fork_branch(req.name, req.from_branch_id.as_deref(), req.from_step)
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e))?;
    guard.save()?;
    Ok(Json(guard.build_view()))
}

async fn switch_branch(
    State(state): State<SharedState>,
    Json(req): Json<SwitchBranchReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    guard
        .active_session_mut()
        .switch_branch(&req.branch_id)
        .map_err(|e| ApiError(StatusCode::NOT_FOUND, e))?;
    guard.save()?;
    Ok(Json(guard.build_view()))
}

async fn delete_branch(
    State(state): State<SharedState>,
    Path(id): Path<String>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    guard
        .active_session_mut()
        .delete_branch(&id)
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e))?;
    guard.save()?;
    Ok(Json(guard.build_view()))
}

async fn create_checkpoint(
    State(state): State<SharedState>,
    Json(req): Json<CreateCheckpointReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    guard
        .active_session_mut()
        .create_checkpoint(req.name, req.note);
    guard.save()?;
    Ok(Json(guard.build_view()))
}

async fn restore_checkpoint(
    State(state): State<SharedState>,
    Path(id): Path<String>,
    Json(req): Json<RestoreCheckpointReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    guard
        .active_session_mut()
        .restore_checkpoint(&id, req.as_new_branch, req.branch_name)
        .map_err(|e| ApiError(StatusCode::NOT_FOUND, e))?;
    guard.save()?;
    Ok(Json(guard.build_view()))
}

async fn delete_checkpoint(
    State(state): State<SharedState>,
    Path(id): Path<String>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    guard
        .active_session_mut()
        .delete_checkpoint(&id)
        .map_err(|e| ApiError(StatusCode::NOT_FOUND, e))?;
    guard.save()?;
    Ok(Json(guard.build_view()))
}

async fn verify_current_board(
    State(state): State<SharedState>,
) -> Result<Json<VerifyReport>, ApiError> {
    let (puzzle, board) = {
        let guard = lock_state(&state)?;
        let active = guard.active_session();
        (active.puzzle.clone(), active.current_board().clone())
    };
    Ok(Json(verify_board(&puzzle, &board)))
}

async fn hint_current_board(
    State(state): State<SharedState>,
) -> Result<Json<HintResult>, ApiError> {
    let (puzzle, board) = {
        let guard = lock_state(&state)?;
        let active = guard.active_session();
        (active.puzzle.clone(), active.current_board().clone())
    };
    Ok(Json(compute_hint(&puzzle, &board)))
}

async fn solve_current_board(
    State(state): State<SharedState>,
    Json(req): Json<SolveReq>,
) -> Result<Json<SolveApiResp>, ApiError> {
    let (session_id, puzzle, board) = {
        let guard = lock_state(&state)?;
        let active = guard.active_session();
        (
            active.id.clone(),
            active.puzzle.clone(),
            active.current_board().clone(),
        )
    };

    let solve_res = if req.from_blank {
        solve_puzzle(&puzzle, 2)
    } else {
        solve_from_board(&puzzle, &board, 2)
    };

    let Some(solution) = solve_res.first_solution().cloned() else {
        let guard = lock_state(&state)?;
        let msg = match solve_res {
            SolveResult::Unsolvable { .. } => {
                if req.from_blank {
                    "This puzzle has no valid solution.".to_string()
                } else {
                    "Current board has a contradiction — undo mistakes or run Solve from Blank."
                        .to_string()
                }
            }
            SolveResult::Aborted { .. } => "Solver reached search node limit.".to_string(),
            _ => "Unable to solve.".to_string(),
        };
        return Ok(Json(SolveApiResp {
            solved: false,
            message: msg,
            view: guard.build_view(),
        }));
    };

    let mut guard = lock_state(&state)?;
    if guard.active_session().id == session_id {
        let solved_board = solution.to_board_state(&puzzle);
        let desc = if req.from_blank {
            "Auto-solve (from blank)".to_string()
        } else {
            "Auto-solve (from current)".to_string()
        };
        guard
            .active_session_mut()
            .apply_action(BoardAction::ApplySnapshot {
                description: desc,
                board: solved_board,
            });
        guard.save()?;
    }

    let message = match solve_res {
        SolveResult::Unique { nodes_explored, .. } => {
            format!("Solved uniquely in {nodes_explored} node(s).")
        }
        SolveResult::Multiple {
            found_count,
            nodes_explored,
            ..
        } => {
            format!("Solved ({found_count}+ solutions exist, {nodes_explored} node(s)).")
        }
        _ => "Solved.".to_string(),
    };

    Ok(Json(SolveApiResp {
        solved: true,
        message,
        view: guard.build_view(),
    }))
}

async fn import_puzzle(
    State(state): State<SharedState>,
    Json(req): Json<ImportJsonReq>,
) -> Result<Json<ImportApiResp>, ApiError> {
    let mut guard = lock_state(&state)?;
    let id = guard.alloc_session_id();

    if is_saved_game_json(&req.json) {
        let session =
            parse_game_json(&req.json, &id).map_err(|e| ApiError(StatusCode::BAD_REQUEST, e))?;
        guard.persisted.sessions.push(session);
        guard.persisted.active_session_id = id;
        guard.save()?;
        return Ok(Json(ImportApiResp {
            kind: "game".to_string(),
            warnings: Vec::new(),
            unique_solution: None,
            view: guard.build_view(),
        }));
    }

    let imported =
        parse_puzzle_json(&req.json, &id).map_err(|e| ApiError(StatusCode::BAD_REQUEST, e))?;

    let session = PuzzleSession::new(id.clone(), imported.puzzle);
    guard.persisted.sessions.push(session);
    guard.persisted.active_session_id = id;
    guard.save()?;

    Ok(Json(ImportApiResp {
        kind: "blank".to_string(),
        warnings: imported.warnings,
        unique_solution: imported.unique_solution,
        view: guard.build_view(),
    }))
}

fn slugify_filename(title: &str) -> String {
    let mut slug: String = title
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() {
        "puzzle".to_string()
    } else {
        trimmed.to_string()
    }
}

async fn export_active_puzzle(
    State(state): State<SharedState>,
) -> Result<Json<ExportApiResp>, ApiError> {
    let guard = lock_state(&state)?;
    let puzzle = &guard.active_session().puzzle;
    let json = export_puzzle_json(puzzle);
    let filename = format!("{}-blank.json", slugify_filename(&puzzle.title));
    Ok(Json(ExportApiResp { filename, json }))
}

async fn export_active_game(
    State(state): State<SharedState>,
) -> Result<Json<ExportApiResp>, ApiError> {
    let guard = lock_state(&state)?;
    let session = guard.active_session();
    let json = export_game_json(session);
    let filename = format!("{}-save.aquagrid.json", slugify_filename(&session.puzzle.title));
    Ok(Json(ExportApiResp { filename, json }))
}

async fn create_from_editor(
    State(state): State<SharedState>,
    Json(req): Json<EditorCreateReq>,
) -> Result<Json<ImportApiResp>, ApiError> {
    let mut guard = lock_state(&state)?;
    let id = guard.alloc_session_id();
    let title = if req.title.trim().is_empty() {
        format!("Custom {}x{}", req.width, req.height)
    } else {
        req.title.trim().to_string()
    };

    let puzzle = PuzzleDef::new(
        id.clone(),
        title,
        req.width,
        req.height,
        req.col_clues,
        req.row_clues,
        req.houses,
    );
    puzzle
        .validate()
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e))?;

    let mut warnings = Vec::new();
    let unique_solution = match solve_puzzle(&puzzle, 2) {
        SolveResult::Unique { .. } => Some(true),
        SolveResult::Multiple { .. } => {
            warnings.push("Puzzle is solvable but has multiple solutions.".to_string());
            Some(false)
        }
        SolveResult::Unsolvable { .. } => {
            warnings.push("Puzzle sums match, but solver found no valid solution.".to_string());
            None
        }
        SolveResult::Aborted { .. } => None,
    };

    let session = PuzzleSession::new(id.clone(), puzzle);
    guard.persisted.sessions.push(session);
    guard.persisted.active_session_id = id;
    guard.save()?;

    Ok(Json(ImportApiResp {
        kind: "blank".to_string(),
        warnings,
        unique_solution,
        view: guard.build_view(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_initializes_with_builtin_puzzles() {
        let dir = std::env::temp_dir().join("aquagrid_test_runtime");
        let _ = std::fs::remove_dir_all(&dir);
        let runtime = AppRuntime::new(StateStore::new(&dir));
        let view = runtime.build_view();
        assert_eq!(view.sessions.len(), 3);
        assert_eq!(view.puzzle.width, 6);
        assert!(view.conflict_mode);
        assert!(!view.lazy_mode);
    }
}
