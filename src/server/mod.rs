use crate::generator::{generate_puzzle, GenerateConfig};
use crate::history::{BoardAction, PuzzleSession};
use crate::io::{
    builtin_puzzles, export_game_json, export_puzzle_json, is_saved_game_json, llm_prompt_template,
    parse_game_json, parse_puzzle_json, PresetCatalog, PresetStore, WorkspaceState,
};
use crate::model::{BoardState, Coord, PuzzleDef};
use crate::rules::{analyze_conflicts, is_solved, ConflictReport};
use crate::solver::{
    compute_hint, solve_from_board, solve_puzzle, verify_board, DeductionStats, Difficulty,
    HintResult, SolveResult, VerifyReport,
};
use axum::body::{to_bytes, Body};
use axum::extract::{rejection::JsonRejection, DefaultBodyLimit, Path, Request, State};
use axum::http::{header, Method, StatusCode, Uri};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Extension, Json, Router, ServiceExt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard};

const INDEX_HTML: &str = include_str!("../../web/index.html");
const STYLES_CSS: &str = include_str!("../../web/styles.css");
const APP_JS: &str = include_str!("../../web/app.js");
const I18N_JS: &str = include_str!("../../web/i18n.js");
const STORAGE_JS: &str = include_str!("../../web/storage.js");
const MAX_REQUEST_BYTES: usize = 32 * 1024 * 1024;
const MAX_WORKSPACE_BYTES: usize = 28 * 1024 * 1024;

struct SharedPresets {
    store: PresetStore,
    catalog: Mutex<PresetCatalog>,
}

impl SharedPresets {
    fn lock(&self) -> Result<MutexGuard<'_, PresetCatalog>, ApiError> {
        self.catalog
            .lock()
            .map_err(|e| ApiError::internal(e.to_string()))
    }

    fn edit(
        &self,
        edit: impl FnOnce(&mut PresetCatalog) -> Result<bool, ApiError>,
    ) -> Result<(), ApiError> {
        let mut current = self.lock()?;
        let mut candidate = current.clone();
        if edit(&mut candidate)? {
            self.store.save(&candidate).map_err(ApiError::internal)?;
            *current = candidate;
        }
        Ok(())
    }

    fn publish(&self, puzzle: &PuzzleDef) -> Result<(), ApiError> {
        self.edit(|catalog| Ok(catalog.publish_preset(puzzle)))
    }
}

#[derive(Clone)]
struct ServerState {
    presets: Arc<SharedPresets>,
    operations: Router,
}

/// Solving state exists on the server only for the lifetime of a single request.
struct AppRuntime {
    workspace_id: String,
    workspace: WorkspaceState,
    presets: Arc<SharedPresets>,
}

impl AppRuntime {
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

    fn build_view(&self) -> Result<SessionView, ApiError> {
        let builtin_ids: BTreeSet<String> = builtin_puzzles().into_iter().map(|p| p.id).collect();
        let shared_presets: Vec<PresetSummary> = self
            .presets
            .lock()?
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

        let ws = &self.workspace;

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

        Ok(SessionView {
            workspace_id: self.workspace_id.clone(),
            available_workspaces: vec![WorkspaceSummary {
                id: self.workspace_id.clone(),
                active_title: active.puzzle.title.clone(),
                tanks_placed: board.all_tanks(&active.puzzle).len(),
                total_houses: active.puzzle.houses.len(),
                sessions_count: ws.sessions.len(),
            }],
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
        })
    }
}

type RequestState = Arc<Mutex<AppRuntime>>;

#[derive(Debug)]
struct ApiError(StatusCode, String);

impl ApiError {
    fn internal(message: String) -> Self {
        Self(StatusCode::INTERNAL_SERVER_ERROR, message)
    }

    fn bad_request(message: String) -> Self {
        Self(StatusCode::BAD_REQUEST, message)
    }
}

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
struct ArchiveBranchReq {
    branch_id: String,
    archived: bool,
}

#[derive(Debug, Deserialize)]
struct ResetBranchReq {
    branch_id: String,
    step_index: usize,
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

#[derive(Debug, Deserialize)]
struct GenerateReq {
    width: usize,
    height: usize,
    difficulty: Difficulty,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    seed: Option<u64>,
    #[serde(default)]
    share_as_preset: bool,
}

#[derive(Debug, Serialize)]
struct GenerateApiResp {
    requested_difficulty: Difficulty,
    actual_difficulty: Difficulty,
    houses_count: usize,
    stats: DeductionStats,
    seed: u64,
    attempts: usize,
    view: SessionView,
}

#[derive(Debug, Serialize)]
struct ExportApiResp {
    filename: String,
    json: String,
}

fn operation_router() -> Router {
    Router::new()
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
        .route("/api/branches/archive", post(archive_branch))
        .route("/api/branches/reset", post(reset_branch))
        .route("/api/branches/merge", post(merge_branch))
        .route("/api/branches/{id}", delete(delete_branch))
        .route("/api/checkpoints", post(create_checkpoint))
        .route("/api/checkpoints/{id}/restore", post(restore_checkpoint))
        .route("/api/checkpoints/{id}/reset", post(reset_checkpoint))
        .route("/api/checkpoints/{id}", delete(delete_checkpoint))
        .route("/api/verify", post(verify_current_board))
        .route("/api/hint", post(hint_current_board))
        .route("/api/solve", post(solve_current_board))
        .route("/api/import", post(import_puzzle))
        .route("/api/export", get(export_active_puzzle))
        .route("/api/export/game", get(export_active_game))
        .route("/api/editor/create", post(create_from_editor))
        .route("/api/generate", post(generate_random_puzzle))
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BYTES))
}

/// Builds the public router. Progress operations require a client-provided workspace envelope.
pub fn build_router(store: PresetStore) -> Result<Router, String> {
    let catalog = Mutex::new(store.load()?);
    let server = ServerState {
        presets: Arc::new(SharedPresets { store, catalog }),
        operations: operation_router(),
    };
    Ok(Router::new()
        .route("/", get(serve_index))
        .route("/styles.css", get(serve_css))
        .route("/app.js", get(|| async { serve_js(APP_JS) }))
        .route("/i18n.js", get(|| async { serve_js(I18N_JS) }))
        .route("/storage.js", get(|| async { serve_js(STORAGE_JS) }))
        .route("/api/local", post(local_api))
        .route("/api/presets/{id}", get(export_shared_preset))
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BYTES))
        .with_state(server))
}

fn lock_state(state: &RequestState) -> Result<MutexGuard<'_, AppRuntime>, ApiError> {
    state
        .lock()
        .map_err(|_| ApiError::internal("Workspace lock poisoned".to_string()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LocalReq {
    path: String,
    method: String,
    body: Option<serde_json::Value>,
    workspace_id: Option<String>,
    workspace: Option<WorkspaceState>,
}

async fn local_api(
    State(server): State<ServerState>,
    payload: Result<Json<LocalReq>, JsonRejection>,
) -> impl IntoResponse {
    let response = match payload {
        Ok(Json(req)) => run_local(server, req).await,
        Err(error) => Err(ApiError(error.status(), error.body_text())),
    };
    ([(header::CACHE_CONTROL, "no-store")], response)
}

// Axum re-exports ServiceExt, which provides the Service bound without another dependency.
async fn call_router<S>(mut router: S, req: Request) -> Response
where
    S: ServiceExt<Request, Response = Response, Error = std::convert::Infallible>,
{
    router.call(req).await.expect("Axum router is infallible")
}

async fn run_local(server: ServerState, req: LocalReq) -> Result<Response, ApiError> {
    let workspace_id = req.workspace_id.unwrap_or_else(|| "default".to_string());
    if workspace_id.is_empty()
        || workspace_id.len() > 48
        || !workspace_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(ApiError::bad_request("Invalid workspace ID".to_string()));
    }
    let method = match req.method.as_str() {
        "GET" => Method::GET,
        "POST" => Method::POST,
        "DELETE" => Method::DELETE,
        _ => {
            return Err(ApiError::bad_request(
                "Invalid local API method".to_string(),
            ))
        }
    };
    let uri = req
        .path
        .parse::<Uri>()
        .ok()
        .filter(|uri| {
            uri.path().starts_with("/api/") && uri.query().is_none() && uri.authority().is_none()
        })
        .ok_or_else(|| ApiError::bad_request("Invalid local API path".to_string()))?;
    let workspace = match req.workspace {
        Some(workspace) => {
            workspace.validate().map_err(ApiError::bad_request)?;
            workspace
        }
        None => WorkspaceState::from_presets(&builtin_puzzles()),
    };
    let state = Arc::new(Mutex::new(AppRuntime {
        workspace_id,
        workspace,
        presets: server.presets,
    }));
    let payload = req
        .body
        .map_or_else(Body::empty, |json| Body::from(json.to_string()));
    let mut request = Request::new(payload);
    *request.uri_mut() = uri;
    *request.method_mut() = method;
    request.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/json"),
    );
    request.extensions_mut().insert(Arc::clone(&state));

    let response = call_router(server.operations, request).await;
    let status = response.status();
    let data = to_bytes(response.into_body(), MAX_REQUEST_BYTES)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    if !status.is_success() {
        let error = serde_json::from_slice::<serde_json::Value>(&data)
            .ok()
            .and_then(|v| v["error"].as_str().map(str::to_string))
            .unwrap_or_else(|| {
                if data.is_empty() {
                    status
                        .canonical_reason()
                        .unwrap_or("Request failed")
                        .to_string()
                } else {
                    String::from_utf8_lossy(&data).into_owned()
                }
            });
        return Err(ApiError(status, error));
    }

    let workspace = serde_json::to_vec(&lock_state(&state)?.workspace)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    if workspace.len() > MAX_WORKSPACE_BYTES {
        return Err(ApiError(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Workspace exceeds the size limit; delete an unused puzzle or branch".to_string(),
        ));
    }
    // Both fragments are already serialized JSON; don't deserialize either again.
    let envelope = [
        b"{\"data\":".as_slice(),
        &data,
        b",\"workspace\":",
        &workspace,
        b"}",
    ]
    .concat();
    Ok((
        status,
        [(header::CONTENT_TYPE, "application/json")],
        envelope,
    )
        .into_response())
}

async fn serve_index() -> impl IntoResponse {
    ([(header::CACHE_CONTROL, "no-store")], Html(INDEX_HTML))
}

async fn serve_css() -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/css; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        STYLES_CSS,
    )
        .into_response()
}

fn serve_js(script: &'static str) -> Response {
    (
        [
            (
                header::CONTENT_TYPE,
                "application/javascript; charset=utf-8",
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
        script,
    )
        .into_response()
}

async fn get_state(
    Extension(state): Extension<RequestState>,
) -> Result<Json<SessionView>, ApiError> {
    Ok(Json(lock_state(&state)?.build_view()?))
}

async fn select_session(
    Extension(state): Extension<RequestState>,
    Json(req): Json<SelectSessionReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    {
        let ws = &mut guard.workspace;
        if !ws.sessions.iter().any(|s| s.id == req.session_id) {
            return Err(ApiError(
                StatusCode::NOT_FOUND,
                format!("Puzzle session '{}' not found", req.session_id),
            ));
        }
        ws.active_session_id = req.session_id;
    }
    Ok(Json(guard.build_view()?))
}

async fn delete_session(
    Extension(state): Extension<RequestState>,
    Path(id): Path<String>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    {
        let ws = &mut guard.workspace;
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
    Ok(Json(guard.build_view()?))
}

async fn start_shared_preset(
    Extension(state): Extension<RequestState>,
    Json(req): Json<StartPresetReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    let preset = guard
        .presets
        .lock()?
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
        let ws = &mut guard.workspace;
        if !req.fresh {
            if let Some(existing) = ws.sessions.iter().find(|s| {
                s.puzzle.width == preset.width
                    && s.puzzle.height == preset.height
                    && s.puzzle.col_clues == preset.col_clues
                    && s.puzzle.row_clues == preset.row_clues
                    && s.puzzle.houses == preset.houses
            }) {
                ws.active_session_id = existing.id.clone();
                return Ok(Json(guard.build_view()?));
            }
        }
        let new_id = ws.alloc_session_id();
        let session = PuzzleSession::new(new_id.clone(), preset);
        ws.sessions.push(session);
        ws.active_session_id = new_id;
    }
    Ok(Json(guard.build_view()?))
}

async fn publish_active_preset(
    Extension(state): Extension<RequestState>,
) -> Result<Json<SessionView>, ApiError> {
    let guard = lock_state(&state)?;
    let puzzle = &AppRuntime::active_session(&guard.workspace).puzzle;
    guard.presets.publish(puzzle)?;
    Ok(Json(guard.build_view()?))
}

async fn delete_shared_preset(
    Extension(state): Extension<RequestState>,
    Path(id): Path<String>,
) -> Result<Json<SessionView>, ApiError> {
    let guard = lock_state(&state)?;
    let is_builtin = builtin_puzzles().iter().any(|p| p.id == id);
    if is_builtin {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "Cannot delete built-in presets".to_string(),
        ));
    }
    guard.presets.edit(|catalog| {
        let prev_len = catalog.shared_presets.len();
        catalog.shared_presets.retain(|p| p.id != id);
        if catalog.shared_presets.len() == prev_len {
            return Err(ApiError(
                StatusCode::NOT_FOUND,
                format!("Shared preset '{id}' not found"),
            ));
        }
        Ok(true)
    })?;
    Ok(Json(guard.build_view()?))
}

async fn apply_action(
    Extension(state): Extension<RequestState>,
    Json(action): Json<BoardAction>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    let session = AppRuntime::active_session_mut(&mut guard.workspace);
    if let BoardAction::ApplySnapshot { board, .. } = &action {
        board
            .validate(&session.puzzle)
            .map_err(ApiError::bad_request)?;
    }
    session.apply_action(action);
    Ok(Json(guard.build_view()?))
}

async fn undo_move(
    Extension(state): Extension<RequestState>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    AppRuntime::active_session_mut(&mut guard.workspace).undo();
    Ok(Json(guard.build_view()?))
}

async fn redo_move(
    Extension(state): Extension<RequestState>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    AppRuntime::active_session_mut(&mut guard.workspace).redo();
    Ok(Json(guard.build_view()?))
}

async fn jump_step(
    Extension(state): Extension<RequestState>,
    Json(req): Json<JumpStepReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    AppRuntime::active_session_mut(&mut guard.workspace)
        .jump_to_step(req.step_index)
        .map_err(ApiError::bad_request)?;
    Ok(Json(guard.build_view()?))
}

async fn update_modes(
    Extension(state): Extension<RequestState>,
    Json(req): Json<ModesReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    let session = AppRuntime::active_session_mut(&mut guard.workspace);
    if let Some(lazy) = req.lazy_mode {
        session.set_lazy_mode(lazy);
    }
    if let Some(conflict) = req.conflict_mode {
        session.conflict_mode = conflict;
    }
    Ok(Json(guard.build_view()?))
}

async fn fork_branch(
    Extension(state): Extension<RequestState>,
    Json(req): Json<ForkBranchReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    AppRuntime::active_session_mut(&mut guard.workspace)
        .fork_branch(req.name, req.from_branch_id.as_deref(), req.from_step)
        .map_err(ApiError::bad_request)?;
    Ok(Json(guard.build_view()?))
}

async fn switch_branch(
    Extension(state): Extension<RequestState>,
    Json(req): Json<SwitchBranchReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    AppRuntime::active_session_mut(&mut guard.workspace)
        .switch_branch(&req.branch_id)
        .map_err(|e| ApiError(StatusCode::NOT_FOUND, e))?;
    Ok(Json(guard.build_view()?))
}

async fn merge_branch(
    Extension(state): Extension<RequestState>,
    Json(req): Json<SwitchBranchReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    let session = AppRuntime::active_session_mut(&mut guard.workspace);
    if !session
        .merge_into_main(&req.branch_id)
        .map_err(|error| ApiError(StatusCode::CONFLICT, error))?
    {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "No changes to merge.".to_string(),
        ));
    }
    Ok(Json(guard.build_view()?))
}
async fn delete_branch(
    Extension(state): Extension<RequestState>,
    Path(id): Path<String>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    AppRuntime::active_session_mut(&mut guard.workspace)
        .delete_branch(&id)
        .map_err(ApiError::bad_request)?;
    Ok(Json(guard.build_view()?))
}

async fn archive_branch(
    Extension(state): Extension<RequestState>,
    Json(req): Json<ArchiveBranchReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    AppRuntime::active_session_mut(&mut guard.workspace)
        .set_branch_archived(&req.branch_id, req.archived)
        .map_err(ApiError::bad_request)?;
    Ok(Json(guard.build_view()?))
}

async fn reset_branch(
    Extension(state): Extension<RequestState>,
    Json(req): Json<ResetBranchReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    AppRuntime::active_session_mut(&mut guard.workspace)
        .reset_branch_to_step(&req.branch_id, req.step_index)
        .map_err(ApiError::bad_request)?;
    Ok(Json(guard.build_view()?))
}

async fn create_checkpoint(
    Extension(state): Extension<RequestState>,
    Json(req): Json<CreateCheckpointReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    AppRuntime::active_session_mut(&mut guard.workspace).create_checkpoint(req.name, req.note);
    Ok(Json(guard.build_view()?))
}

async fn restore_checkpoint(
    Extension(state): Extension<RequestState>,
    Path(id): Path<String>,
    Json(req): Json<RestoreCheckpointReq>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    AppRuntime::active_session_mut(&mut guard.workspace)
        .restore_checkpoint(&id, req.as_new_branch, req.branch_name)
        .map_err(|e| ApiError(StatusCode::NOT_FOUND, e))?;
    Ok(Json(guard.build_view()?))
}

async fn reset_checkpoint(
    Extension(state): Extension<RequestState>,
    Path(id): Path<String>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    AppRuntime::active_session_mut(&mut guard.workspace)
        .reset_to_checkpoint(&id)
        .map_err(|e| ApiError(StatusCode::NOT_FOUND, e))?;
    Ok(Json(guard.build_view()?))
}

async fn delete_checkpoint(
    Extension(state): Extension<RequestState>,
    Path(id): Path<String>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = lock_state(&state)?;
    AppRuntime::active_session_mut(&mut guard.workspace)
        .delete_checkpoint(&id)
        .map_err(|e| ApiError(StatusCode::NOT_FOUND, e))?;
    Ok(Json(guard.build_view()?))
}

async fn verify_current_board(
    Extension(state): Extension<RequestState>,
) -> Result<Json<VerifyReport>, ApiError> {
    let guard = lock_state(&state)?;
    let active = AppRuntime::active_session(&guard.workspace);
    Ok(Json(verify_board(&active.puzzle, active.current_board())))
}

async fn hint_current_board(
    Extension(state): Extension<RequestState>,
) -> Result<Json<HintResult>, ApiError> {
    let guard = lock_state(&state)?;
    let active = AppRuntime::active_session(&guard.workspace);
    Ok(Json(compute_hint(&active.puzzle, active.current_board())))
}

async fn solve_current_board(
    Extension(state): Extension<RequestState>,
    Json(req): Json<SolveReq>,
) -> Result<Json<SolveApiResp>, ApiError> {
    let mut guard = lock_state(&state)?;
    let active = AppRuntime::active_session_mut(&mut guard.workspace);

    let solve_res = if req.from_blank {
        solve_puzzle(&active.puzzle, 2)
    } else {
        solve_from_board(&active.puzzle, active.current_board(), 2)
    };

    let Some(solution) = solve_res.first_solution() else {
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
            view: guard.build_view()?,
        }));
    };

    let mut solved_board = solution.to_board_state(&active.puzzle);
    // Keep the player's blocked sides unless the solution pairs across one of them.
    solved_board.blocked_sides = active
        .current_board()
        .blocked_sides
        .iter()
        .copied()
        .filter(|side| solution.links.get(&side.cell) != Some(&side.house))
        .collect();
    let description = if req.from_blank {
        "Auto-solve (from blank)".to_string()
    } else {
        "Auto-solve (from current)".to_string()
    };
    active.apply_action(BoardAction::ApplySnapshot {
        description,
        board: solved_board,
    });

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
        view: guard.build_view()?,
    }))
}

async fn import_puzzle(
    Extension(state): Extension<RequestState>,
    Json(req): Json<ImportJsonReq>,
) -> Result<Json<ImportApiResp>, ApiError> {
    let mut guard = lock_state(&state)?;
    let id = guard.workspace.alloc_session_id();

    if is_saved_game_json(&req.json) {
        let session = parse_game_json(&req.json, &id).map_err(ApiError::bad_request)?;
        if req.share_as_preset {
            guard.presets.publish(&session.puzzle)?;
        }
        guard.workspace.sessions.push(session);
        guard.workspace.active_session_id = id;
        return Ok(Json(ImportApiResp {
            kind: "game".to_string(),
            warnings: Vec::new(),
            unique_solution: None,
            view: guard.build_view()?,
        }));
    }

    let imported = parse_puzzle_json(&req.json, &id).map_err(ApiError::bad_request)?;
    if req.share_as_preset {
        guard.presets.publish(&imported.puzzle)?;
    }
    let session = PuzzleSession::new(id.clone(), imported.puzzle);
    guard.workspace.sessions.push(session);
    guard.workspace.active_session_id = id;

    Ok(Json(ImportApiResp {
        kind: "blank".to_string(),
        warnings: imported.warnings,
        unique_solution: imported.unique_solution,
        view: guard.build_view()?,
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

async fn export_shared_preset(
    State(server): State<ServerState>,
    Path(id): Path<String>,
) -> Result<Json<ExportApiResp>, ApiError> {
    let catalog = server.presets.lock()?;
    let puzzle = catalog
        .shared_presets
        .iter()
        .find(|puzzle| puzzle.id == id)
        .ok_or_else(|| {
            ApiError(
                StatusCode::NOT_FOUND,
                format!("Shared preset '{id}' not found"),
            )
        })?;
    Ok(Json(blank_puzzle_file(puzzle)))
}

fn blank_puzzle_file(puzzle: &PuzzleDef) -> ExportApiResp {
    ExportApiResp {
        filename: format!("{}-blank.json", slugify_filename(&puzzle.title)),
        json: export_puzzle_json(puzzle),
    }
}

async fn export_active_puzzle(
    Extension(state): Extension<RequestState>,
) -> Result<Json<ExportApiResp>, ApiError> {
    let guard = lock_state(&state)?;
    let puzzle = &AppRuntime::active_session(&guard.workspace).puzzle;
    Ok(Json(blank_puzzle_file(puzzle)))
}

async fn export_active_game(
    Extension(state): Extension<RequestState>,
) -> Result<Json<ExportApiResp>, ApiError> {
    let guard = lock_state(&state)?;
    let session = AppRuntime::active_session(&guard.workspace);
    let json = export_game_json(session);
    let filename = format!(
        "{}-save.aquagrid.json",
        slugify_filename(&session.puzzle.title)
    );
    Ok(Json(ExportApiResp { filename, json }))
}

async fn create_from_editor(
    Extension(state): Extension<RequestState>,
    Json(req): Json<EditorCreateReq>,
) -> Result<Json<ImportApiResp>, ApiError> {
    let mut guard = lock_state(&state)?;
    let id = guard.workspace.alloc_session_id();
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
    puzzle.validate().map_err(ApiError::bad_request)?;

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

    if req.share_as_preset {
        guard.presets.publish(&puzzle)?;
    }
    let session = PuzzleSession::new(id.clone(), puzzle);
    guard.workspace.sessions.push(session);
    guard.workspace.active_session_id = id;

    Ok(Json(ImportApiResp {
        kind: "blank".to_string(),
        warnings,
        unique_solution,
        view: guard.build_view()?,
    }))
}

async fn generate_random_puzzle(
    Extension(state): Extension<RequestState>,
    Json(req): Json<GenerateReq>,
) -> Result<Json<GenerateApiResp>, ApiError> {
    let config = GenerateConfig {
        width: req.width,
        height: req.height,
        difficulty: req.difficulty,
        seed: req.seed,
        title: req.title,
    };

    let generated = tokio::task::spawn_blocking(move || generate_puzzle(&config))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .map_err(ApiError::bad_request)?;

    let mut guard = lock_state(&state)?;
    let id = guard.workspace.alloc_session_id();
    let mut puzzle = generated.puzzle;
    puzzle.id = id.clone();

    if req.share_as_preset {
        guard.presets.publish(&puzzle)?;
    }

    let houses_count = puzzle.houses.len();
    let session = PuzzleSession::new(id.clone(), puzzle);
    guard.workspace.sessions.push(session);
    guard.workspace.active_session_id = id;

    Ok(Json(GenerateApiResp {
        requested_difficulty: generated.requested_difficulty,
        actual_difficulty: generated.actual_difficulty,
        houses_count,
        stats: generated.stats,
        seed: generated.seed,
        attempts: generated.attempts,
        view: guard.build_view()?,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    async fn local(
        app: &Router,
        path: &str,
        method: &str,
        body: Value,
        workspace: &Value,
    ) -> (StatusCode, Value) {
        let payload = json!({
            "workspace_id": "same-id",
            "path": path,
            "method": method,
            "body": body,
            "workspace": workspace,
        });
        let request = axum::http::Request::builder()
            .method(Method::POST)
            .uri("/api/local")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(payload.to_string()))
            .unwrap();
        let response = call_router(app.clone(), request).await;
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        let status = response.status();
        let bytes = to_bytes(response.into_body(), MAX_REQUEST_BYTES)
            .await
            .unwrap();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    async fn success(
        app: &Router,
        path: &str,
        method: &str,
        body: Value,
        workspace: &Value,
    ) -> Value {
        let (status, envelope) = local(app, path, method, body, workspace).await;
        assert_eq!(status, StatusCode::OK, "{envelope}");
        envelope
    }

    #[tokio::test]
    async fn full_timelines_are_client_owned_across_requests_and_restart() {
        let dir = std::env::temp_dir().join(format!("aquagrid-local-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let store = PresetStore::new(&dir);
        let app = build_router(store.clone()).unwrap();
        let moved = success(
            &app,
            "/api/action",
            "POST",
            json!({"type": "set_cell", "coord": {"row": 0, "col": 2}, "mark": "tank"}),
            &Value::Null,
        )
        .await;
        let checkpoint = success(
            &app,
            "/api/checkpoints",
            "POST",
            json!({"name": "first move"}),
            &moved["workspace"],
        )
        .await;
        let fork = success(
            &app,
            "/api/branches/fork",
            "POST",
            json!({}),
            &checkpoint["workspace"],
        )
        .await;
        let main = success(
            &app,
            "/api/branches/switch",
            "POST",
            json!({"branch_id": "main"}),
            &fork["workspace"],
        )
        .await;
        let undone = success(&app, "/api/undo", "POST", Value::Null, &main["workspace"]).await;
        assert_eq!(undone["data"]["board"]["cells"][2], "empty");
        assert_eq!(undone["data"]["can_redo"], true);

        let blank = success(&app, "/api/state", "GET", Value::Null, &Value::Null).await;
        assert_eq!(blank["data"]["workspace_id"], "same-id");
        assert_eq!(blank["data"]["can_redo"], false);
        assert_eq!(blank["data"]["branches"].as_array().unwrap().len(), 1);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);

        drop(app);
        let restarted = build_router(store).unwrap();
        let redone = success(
            &restarted,
            "/api/redo",
            "POST",
            Value::Null,
            &undone["workspace"],
        )
        .await;
        assert_eq!(redone["data"]["board"]["cells"][2], "tank");
        assert_eq!(redone["data"]["branches"].as_array().unwrap().len(), 2);
        assert_eq!(redone["data"]["checkpoints"][0]["name"], "first move");
        std::fs::remove_dir(dir).unwrap();
    }

    #[tokio::test]
    async fn public_preset_is_blank_and_added_only_on_request() {
        let dir = std::env::temp_dir().join(format!("aquagrid-public-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let store = PresetStore::new(&dir);
        let mut catalog = store.load().unwrap();
        let puzzle = PuzzleDef::new("private-id", "Shared", 1, 1, vec![0], vec![0], []);
        assert!(catalog.publish_preset(&puzzle));
        let id = catalog.shared_presets.last().unwrap().id.clone();
        store.save(&catalog).unwrap();
        let app = build_router(store).unwrap();

        let request = Request::builder()
            .uri(format!("/api/presets/{id}"))
            .body(Body::empty())
            .unwrap();
        let response = call_router(app.clone(), request).await;
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), MAX_REQUEST_BYTES)
            .await
            .unwrap();
        let exported: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(exported["filename"], "shared-blank.json");
        assert_eq!(exported["json"], export_puzzle_json(&puzzle));

        let blank = success(&app, "/api/state", "GET", Value::Null, &Value::Null).await;
        assert_eq!(blank["workspace"]["sessions"].as_array().unwrap().len(), 3);
        let start = json!({"preset_id": id, "fresh": false});
        let started = success(
            &app,
            "/api/presets/start",
            "POST",
            start.clone(),
            &blank["workspace"],
        )
        .await;
        let reopened = success(
            &app,
            "/api/presets/start",
            "POST",
            start,
            &started["workspace"],
        )
        .await;
        assert_eq!(
            reopened["workspace"]["sessions"].as_array().unwrap().len(),
            4
        );
        assert_eq!(reopened["workspace"], started["workspace"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn rejects_invalid_snapshots_and_does_not_expose_inner_routes() {
        let dir = std::env::temp_dir().join(format!("aquagrid-invalid-{}", std::process::id()));
        let app = build_router(PresetStore::new(dir)).unwrap();
        let mut bad = success(&app, "/api/state", "GET", Value::Null, &Value::Null).await;
        let branch = &mut bad["workspace"]["sessions"][0]["branches"][0];
        let mut invalid_step = branch["timeline"][0].clone();
        invalid_step["board"]["cells"] = json!([]);
        branch["timeline"]
            .as_array_mut()
            .unwrap()
            .push(invalid_step);
        let (status, error) =
            local(&app, "/api/state", "GET", Value::Null, &bad["workspace"]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(error["error"]
            .as_str()
            .unwrap()
            .contains("Board dimensions"));
        assert!(error.get("workspace").is_none());

        let (status, _) = local(
            &app,
            "/api/action",
            "POST",
            json!({"type": "apply_snapshot", "description": "invalid", "board": {
                "cells": [], "crossed_rows": [], "crossed_cols": [], "links": []
            }}),
            &Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let direct = axum::http::Request::builder()
            .uri("/api/state")
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            call_router(app, direct).await.status(),
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn publishing_a_preset_never_writes_its_progress() {
        let dir = std::env::temp_dir().join(format!("aquagrid-publish-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let store = PresetStore::new(&dir);
        let app = build_router(store.clone()).unwrap();
        let created = success(
            &app,
            "/api/editor/create",
            "POST",
            json!({"title": "Shared", "width": 2, "height": 1,
                "col_clues": [0, 1], "row_clues": [1], "houses": [{"row": 0, "col": 0}]}),
            &Value::Null,
        )
        .await;
        let marked = success(
            &app,
            "/api/action",
            "POST",
            json!({"type": "set_cell", "coord": {"row": 0, "col": 1}, "mark": "tank"}),
            &created["workspace"],
        )
        .await;
        let published = success(
            &app,
            "/api/presets/publish",
            "POST",
            Value::Null,
            &marked["workspace"],
        )
        .await;
        let preset_id = &published["data"]["shared_presets"][3]["id"];
        assert_eq!(published["data"]["board"]["cells"][1], "tank");
        drop(app);

        let restarted = build_router(store).unwrap();
        let started = success(
            &restarted,
            "/api/presets/start",
            "POST",
            json!({"preset_id": preset_id}),
            &Value::Null,
        )
        .await;
        assert_eq!(started["data"]["puzzle"]["title"], "Shared");
        assert_eq!(started["data"]["board"]["cells"][1], "empty");
        assert_eq!(started["data"]["can_undo"], false);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn generate_endpoint_creates_unique_solvable_session() {
        let dir = std::env::temp_dir().join(format!("aquagrid-gen-{}", std::process::id()));
        let app = build_router(PresetStore::new(&dir)).unwrap();
        let generated = success(
            &app,
            "/api/generate",
            "POST",
            json!({
                "width": 8,
                "height": 8,
                "difficulty": "medium",
                "seed": 12345
            }),
            &Value::Null,
        )
        .await;

        assert_eq!(generated["data"]["requested_difficulty"], "medium");
        assert_eq!(generated["data"]["stats"]["solved"], true);
        assert_eq!(generated["data"]["view"]["puzzle"]["width"], 8);
        assert_eq!(generated["data"]["view"]["puzzle"]["height"], 8);
        assert_eq!(
            generated["workspace"]["sessions"].as_array().unwrap().len(),
            4
        );
    }
}
