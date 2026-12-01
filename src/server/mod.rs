use crate::history::{BoardAction, PuzzleSession};
use crate::io::{
    builtin_puzzles, export_game_json, export_puzzle_json, is_saved_game_json,
    llm_prompt_template, parse_game_json, parse_puzzle_json, AppPersistedState, StateStore,
    WorkspaceState,
};
use crate::model::{BoardState, Coord, PuzzleDef};
use crate::rules::{analyze_conflicts, is_solved, ConflictReport};
use crate::solver::{
    compute_hint, solve_from_board, solve_puzzle, verify_board, HintResult, SolveResult,
    VerifyReport,
};
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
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

    fn workspace_mut(&mut self, workspace_id: &str) -> &mut WorkspaceState {
        self.persisted.ensure_workspace_mut(workspace_id)
    }

    fn active_session(ws: &WorkspaceState) -> &PuzzleSession {
        ws.sessions
            .iter()
            .find(|s| s.id == ws.active_session_id)
            .unwrap_or(&ws.sessions[0])
    }

    fn active_session_mut(ws: &mut WorkspaceState) -> &mut PuzzleSession {
        let active_id = ws.active_session_id.clone();
        if let Some(pos) = ws.sessions.iter().position(|s| s.id == active_id) {
            &mut ws.sessions[pos]
        } else {
            &mut ws.sessions[0]
        }
    }

    fn alloc_session_id(ws: &mut WorkspaceState) -> String {
        let id = format!("puzzle-{}", ws.next_puzzle_seq);
        ws.next_puzzle_seq += 1;
        id
    }

    fn save(&self) -> Result<(), ApiError> {
        self.store
            .save(&self.persisted)
            .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e))
    }

    pub fn build_view(&mut self, workspace_id: &str) -> SessionView {
        let builtin_ids: BTreeSet<String> = builtin_puzzles().into_iter().map(|p| p.id).collect();
        let shared_presets: Vec<PresetSummary> = self
            .persisted
            .shared_presets
            .iter()
            .map(|p| PresetSummary {
                id: p.id.clone(),
                title: p.title.clone(),
                width: p.width,
                height: p.height,
                houses_count: p.houses.len(),
                is_builtin: builtin_ids.contains(&p.id),
            })
            .collect();

        self.workspace_mut(workspace_id);
        let available_workspaces: Vec<WorkspaceSummary> = self
            .persisted
            .workspaces
            .iter()
            .map(|(id, w)| {
                let act = Self::active_session(w);
                let board = act.current_board();
                WorkspaceSummary {
                    id: id.clone(),
                    active_title: act.puzzle.title.clone(),
                    tanks_placed: board.all_tanks(&act.puzzle).len(),
                    total_houses: act.puzzle.houses.len(),
                    sessions_count: w.sessions.len(),
                }
            })
            .collect();

        let ws = self.workspace_mut(workspace_id);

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

        let active = Self::active_session(ws);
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
            workspace_id: workspace_id.to_string(),
            available_workspaces,
            shared_presets,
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

#[derive(Debug, Deserialize)]
struct SelectSessionReq {
    session_id: String,
}

#[derive(Debug, Deserialize)]
struct StartPresetReq {
    preset_id: String,
    #[serde(default)]
    fresh: bool,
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
    #[serde(default)]
    share_as_preset: bool,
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
    #[serde(default)]
    share_as_preset: bool,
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
        .route("/api/presets/start", post(start_shared_preset))
        .route("/api/presets/publish", post(publish_active_preset))
        .route("/api/presets/{id}", delete(delete_shared_preset))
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

fn extract_workspace_id(headers: &HeaderMap) -> String {
    let raw = headers
        .get("x-aquagrid-workspace")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("default")
        .trim();
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(48)
        .collect();
    if cleaned.is_empty() {
        "default".to_string()
    } else {
        cleaned
    }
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

async fn get_state(
    State(state): State<SharedState>,
    headers: HeaderMap,
) -> Result<Json<SessionView>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    let existed = guard.persisted.workspaces.contains_key(&ws_id);
    let view = guard.build_view(&ws_id);
    if !existed {
        guard.save()?;
    }
    Ok(Json(view))
}

async fn select_session(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Json(req): Json<SelectSessionReq>,
) -> Result<Json<SessionView>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    {
        let ws = guard.workspace_mut(&ws_id);
        if !ws.sessions.iter().any(|s| s.id == req.session_id) {
            return Err(ApiError(
                StatusCode::NOT_FOUND,
                format!("Puzzle session '{}' not found", req.session_id),
            ));
        }
        ws.active_session_id = req.session_id;
    }
    guard.save()?;
    Ok(Json(guard.build_view(&ws_id)))
}

async fn delete_session(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<SessionView>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    {
        let ws = guard.workspace_mut(&ws_id);
        if ws.sessions.len() <= 1 {
            return Err(ApiError(
                StatusCode::BAD_REQUEST,
                "Cannot delete the last remaining puzzle".to_string(),
            ));
        }
        let prev_len = ws.sessions.len();
        ws.sessions.retain(|s| s.id != id);
        if ws.sessions.len() == prev_len {
            return Err(ApiError(
                StatusCode::NOT_FOUND,
                format!("Puzzle session '{id}' not found"),
            ));
        }
        if ws.active_session_id == id {
            ws.active_session_id = ws.sessions[0].id.clone();
        }
    }
    guard.save()?;
    Ok(Json(guard.build_view(&ws_id)))
}

async fn start_shared_preset(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Json(req): Json<StartPresetReq>,
) -> Result<Json<SessionView>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    let preset = guard
        .persisted
        .shared_presets
        .iter()
        .find(|p| p.id == req.preset_id)
        .cloned()
        .ok_or_else(|| {
            ApiError(
                StatusCode::NOT_FOUND,
                format!("Shared preset '{}' not found", req.preset_id),
            )
        })?;

    {
        let ws = guard.workspace_mut(&ws_id);
        if !req.fresh {
            if let Some(existing) = ws.sessions.iter().find(|s| {
                s.puzzle.width == preset.width
                    && s.puzzle.height == preset.height
                    && s.puzzle.col_clues == preset.col_clues
                    && s.puzzle.row_clues == preset.row_clues
                    && s.puzzle.houses == preset.houses
            }) {
                ws.active_session_id = existing.id.clone();
                guard.save()?;
                return Ok(Json(guard.build_view(&ws_id)));
            }
        }
        let new_id = AppRuntime::alloc_session_id(ws);
        let session = PuzzleSession::new(new_id.clone(), preset);
        ws.sessions.push(session);
        ws.active_session_id = new_id;
    }
    guard.save()?;
    Ok(Json(guard.build_view(&ws_id)))
}

async fn publish_active_preset(
    State(state): State<SharedState>,
    headers: HeaderMap,
) -> Result<Json<SessionView>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    let puzzle = {
        let ws = guard.workspace_mut(&ws_id);
        AppRuntime::active_session(ws).puzzle.clone()
    };
    guard.persisted.publish_preset(&puzzle);
    guard.save()?;
    Ok(Json(guard.build_view(&ws_id)))
}

async fn delete_shared_preset(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<SessionView>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    let is_builtin = builtin_puzzles().iter().any(|p| p.id == id);
    if is_builtin {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "Cannot delete built-in presets".to_string(),
        ));
    }
    let prev_len = guard.persisted.shared_presets.len();
    guard.persisted.shared_presets.retain(|p| p.id != id);
    if guard.persisted.shared_presets.len() == prev_len {
        return Err(ApiError(
            StatusCode::NOT_FOUND,
            format!("Shared preset '{id}' not found"),
        ));
    }
    guard.save()?;
    Ok(Json(guard.build_view(&ws_id)))
}

async fn apply_action(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Json(action): Json<BoardAction>,
) -> Result<Json<SessionView>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    {
        let ws = guard.workspace_mut(&ws_id);
        AppRuntime::active_session_mut(ws).apply_action(action);
    }
    guard.save()?;
    Ok(Json(guard.build_view(&ws_id)))
}

async fn undo_move(
    State(state): State<SharedState>,
    headers: HeaderMap,
) -> Result<Json<SessionView>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    {
        let ws = guard.workspace_mut(&ws_id);
        AppRuntime::active_session_mut(ws).undo();
    }
    guard.save()?;
    Ok(Json(guard.build_view(&ws_id)))
}

async fn redo_move(
    State(state): State<SharedState>,
    headers: HeaderMap,
) -> Result<Json<SessionView>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    {
        let ws = guard.workspace_mut(&ws_id);
        AppRuntime::active_session_mut(ws).redo();
    }
    guard.save()?;
    Ok(Json(guard.build_view(&ws_id)))
}

async fn jump_step(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Json(req): Json<JumpStepReq>,
) -> Result<Json<SessionView>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    {
        let ws = guard.workspace_mut(&ws_id);
        AppRuntime::active_session_mut(ws)
            .jump_to_step(req.step_index)
            .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e))?;
    }
    guard.save()?;
    Ok(Json(guard.build_view(&ws_id)))
}

async fn update_modes(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Json(req): Json<ModesReq>,
) -> Result<Json<SessionView>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    {
        let ws = guard.workspace_mut(&ws_id);
        let session = AppRuntime::active_session_mut(ws);
        if let Some(lazy) = req.lazy_mode {
            session.set_lazy_mode(lazy);
        }
        if let Some(conflict) = req.conflict_mode {
            session.conflict_mode = conflict;
        }
    }
    guard.save()?;
    Ok(Json(guard.build_view(&ws_id)))
}

async fn fork_branch(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Json(req): Json<ForkBranchReq>,
) -> Result<Json<SessionView>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    {
        let ws = guard.workspace_mut(&ws_id);
        AppRuntime::active_session_mut(ws)
            .fork_branch(req.name, req.from_branch_id.as_deref(), req.from_step)
            .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e))?;
    }
    guard.save()?;
    Ok(Json(guard.build_view(&ws_id)))
}

async fn switch_branch(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Json(req): Json<SwitchBranchReq>,
) -> Result<Json<SessionView>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    {
        let ws = guard.workspace_mut(&ws_id);
        AppRuntime::active_session_mut(ws)
            .switch_branch(&req.branch_id)
            .map_err(|e| ApiError(StatusCode::NOT_FOUND, e))?;
    }
    guard.save()?;
    Ok(Json(guard.build_view(&ws_id)))
}

async fn delete_branch(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<SessionView>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    {
        let ws = guard.workspace_mut(&ws_id);
        AppRuntime::active_session_mut(ws)
            .delete_branch(&id)
            .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e))?;
    }
    guard.save()?;
    Ok(Json(guard.build_view(&ws_id)))
}

async fn create_checkpoint(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Json(req): Json<CreateCheckpointReq>,
) -> Result<Json<SessionView>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    {
        let ws = guard.workspace_mut(&ws_id);
        AppRuntime::active_session_mut(ws).create_checkpoint(req.name, req.note);
    }
    guard.save()?;
    Ok(Json(guard.build_view(&ws_id)))
}

async fn restore_checkpoint(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<RestoreCheckpointReq>,
) -> Result<Json<SessionView>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    {
        let ws = guard.workspace_mut(&ws_id);
        AppRuntime::active_session_mut(ws)
            .restore_checkpoint(&id, req.as_new_branch, req.branch_name)
            .map_err(|e| ApiError(StatusCode::NOT_FOUND, e))?;
    }
    guard.save()?;
    Ok(Json(guard.build_view(&ws_id)))
}

async fn delete_checkpoint(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<SessionView>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    {
        let ws = guard.workspace_mut(&ws_id);
        AppRuntime::active_session_mut(ws)
            .delete_checkpoint(&id)
            .map_err(|e| ApiError(StatusCode::NOT_FOUND, e))?;
    }
    guard.save()?;
    Ok(Json(guard.build_view(&ws_id)))
}

async fn verify_current_board(
    State(state): State<SharedState>,
    headers: HeaderMap,
) -> Result<Json<VerifyReport>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let (puzzle, board) = {
        let mut guard = lock_state(&state)?;
        let ws = guard.workspace_mut(&ws_id);
        let active = AppRuntime::active_session(ws);
        (active.puzzle.clone(), active.current_board().clone())
    };
    Ok(Json(verify_board(&puzzle, &board)))
}

async fn hint_current_board(
    State(state): State<SharedState>,
    headers: HeaderMap,
) -> Result<Json<HintResult>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let (puzzle, board) = {
        let mut guard = lock_state(&state)?;
        let ws = guard.workspace_mut(&ws_id);
        let active = AppRuntime::active_session(ws);
        (active.puzzle.clone(), active.current_board().clone())
    };
    Ok(Json(compute_hint(&puzzle, &board)))
}

async fn solve_current_board(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Json(req): Json<SolveReq>,
) -> Result<Json<SolveApiResp>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let (session_id, puzzle, board) = {
        let mut guard = lock_state(&state)?;
        let ws = guard.workspace_mut(&ws_id);
        let active = AppRuntime::active_session(ws);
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
        let mut guard = lock_state(&state)?;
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
            view: guard.build_view(&ws_id),
        }));
    };

    let mut guard = lock_state(&state)?;
    {
        let ws = guard.workspace_mut(&ws_id);
        if AppRuntime::active_session(ws).id == session_id {
            let solved_board = solution.to_board_state(&puzzle);
            let desc = if req.from_blank {
                "Auto-solve (from blank)".to_string()
            } else {
                "Auto-solve (from current)".to_string()
            };
            AppRuntime::active_session_mut(ws).apply_action(BoardAction::ApplySnapshot {
                description: desc,
                board: solved_board,
            });
        }
    }
    guard.save()?;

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
        view: guard.build_view(&ws_id),
    }))
}

async fn import_puzzle(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Json(req): Json<ImportJsonReq>,
) -> Result<Json<ImportApiResp>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;

    if is_saved_game_json(&req.json) {
        let id = {
            let ws = guard.workspace_mut(&ws_id);
            AppRuntime::alloc_session_id(ws)
        };
        let session =
            parse_game_json(&req.json, &id).map_err(|e| ApiError(StatusCode::BAD_REQUEST, e))?;
        let puzzle_copy = session.puzzle.clone();
        {
            let ws = guard.workspace_mut(&ws_id);
            ws.sessions.push(session);
            ws.active_session_id = id;
        }
        if req.share_as_preset {
            guard.persisted.publish_preset(&puzzle_copy);
        }
        guard.save()?;
        return Ok(Json(ImportApiResp {
            kind: "game".to_string(),
            warnings: Vec::new(),
            unique_solution: None,
            view: guard.build_view(&ws_id),
        }));
    }

    let id = {
        let ws = guard.workspace_mut(&ws_id);
        AppRuntime::alloc_session_id(ws)
    };
    let imported =
        parse_puzzle_json(&req.json, &id).map_err(|e| ApiError(StatusCode::BAD_REQUEST, e))?;
    let puzzle_copy = imported.puzzle.clone();

    {
        let ws = guard.workspace_mut(&ws_id);
        let session = PuzzleSession::new(id.clone(), imported.puzzle);
        ws.sessions.push(session);
        ws.active_session_id = id;
    }
    if req.share_as_preset {
        guard.persisted.publish_preset(&puzzle_copy);
    }
    guard.save()?;

    Ok(Json(ImportApiResp {
        kind: "blank".to_string(),
        warnings: imported.warnings,
        unique_solution: imported.unique_solution,
        view: guard.build_view(&ws_id),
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
    headers: HeaderMap,
) -> Result<Json<ExportApiResp>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    let ws = guard.workspace_mut(&ws_id);
    let puzzle = &AppRuntime::active_session(ws).puzzle;
    let json = export_puzzle_json(puzzle);
    let filename = format!("{}-blank.json", slugify_filename(&puzzle.title));
    Ok(Json(ExportApiResp { filename, json }))
}

async fn export_active_game(
    State(state): State<SharedState>,
    headers: HeaderMap,
) -> Result<Json<ExportApiResp>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    let ws = guard.workspace_mut(&ws_id);
    let session = AppRuntime::active_session(ws);
    let json = export_game_json(session);
    let filename = format!(
        "{}-save.aquagrid.json",
        slugify_filename(&session.puzzle.title)
    );
    Ok(Json(ExportApiResp { filename, json }))
}

async fn create_from_editor(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Json(req): Json<EditorCreateReq>,
) -> Result<Json<ImportApiResp>, ApiError> {
    let ws_id = extract_workspace_id(&headers);
    let mut guard = lock_state(&state)?;
    let id = {
        let ws = guard.workspace_mut(&ws_id);
        AppRuntime::alloc_session_id(ws)
    };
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

    let puzzle_copy = puzzle.clone();
    {
        let ws = guard.workspace_mut(&ws_id);
        let session = PuzzleSession::new(id.clone(), puzzle);
        ws.sessions.push(session);
        ws.active_session_id = id;
    }
    if req.share_as_preset {
        guard.persisted.publish_preset(&puzzle_copy);
    }
    guard.save()?;

    Ok(Json(ImportApiResp {
        kind: "blank".to_string(),
        warnings,
        unique_solution,
        view: guard.build_view(&ws_id),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PlayerCell;

    #[test]
    fn runtime_isolates_workspaces_and_shares_presets() {
        let dir = std::env::temp_dir().join("aquagrid_test_runtime_ws");
        let _ = std::fs::remove_dir_all(&dir);
        let mut runtime = AppRuntime::new(StateStore::new(&dir));

        {
            let ws_a = runtime.workspace_mut("pc-a");
            AppRuntime::active_session_mut(ws_a).apply_action(BoardAction::SetCell {
                coord: Coord::new(0, 2),
                mark: PlayerCell::Tank,
            });
        }

        let view_a = runtime.build_view("pc-a");
        let view_b = runtime.build_view("pc-b");
        assert_eq!(view_a.shared_presets.len(), 3);
        assert_eq!(view_b.shared_presets.len(), 3);
        assert_eq!(
            view_a
                .board
                .get(&runtime.persisted.shared_presets[0], Coord::new(0, 2)),
            PlayerCell::Tank
        );
        assert_eq!(
            view_b
                .board
                .get(&runtime.persisted.shared_presets[0], Coord::new(0, 2)),
            PlayerCell::Empty
        );
    }
}
