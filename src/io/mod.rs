use crate::history::{Branch, Checkpoint, HistoryEntry, PuzzleSession};
use crate::model::{BoardState, Coord, PlayerCell, PuzzleDef};
use crate::solver::{solve_puzzle, SolveResult};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn default_version() -> u32 {
    1
}

fn default_true() -> bool {
    true
}

fn default_main_branch() -> String {
    "main".to_string()
}

fn default_title() -> String {
    "Imported Puzzle".to_string()
}

/// Blank-sheet JSON contract designed for reliable LLM photo-to-JSON transcription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JsonPuzzleContract {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default = "default_title")]
    pub title: String,
    pub width: usize,
    pub height: usize,
    pub col_clues: Vec<usize>,
    pub row_clues: Vec<usize>,
    pub rows: Vec<String>,
}

/// Result of importing and validating a puzzle JSON payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportResult {
    pub puzzle: PuzzleDef,
    pub unique_solution: Option<bool>,
    pub warnings: Vec<String>,
}

/// Strips optional markdown code fences (e.g. ```json ... ```) from LLM output.
fn strip_code_fences(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("```") {
        let after_lang = match rest.find('\n') {
            Some(idx) => &rest[idx + 1..],
            None => rest,
        };
        if let Some(end_idx) = after_lang.rfind("```") {
            return after_lang[..end_idx].trim();
        }
    }
    trimmed
}

/// Converts a validated `JsonPuzzleContract` into a `PuzzleDef`.
fn puzzle_from_contract(
    contract: JsonPuzzleContract,
    id: impl Into<String>,
) -> Result<PuzzleDef, String> {
    if contract.version != 1 {
        return Err(format!(
            "Unsupported contract version {} (expected 1)",
            contract.version
        ));
    }
    if contract.rows.len() != contract.height {
        return Err(format!(
            "Expected {} rows, got {}",
            contract.height,
            contract.rows.len()
        ));
    }

    let mut houses = BTreeSet::new();
    for (r, line) in contract.rows.iter().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        if chars.len() != contract.width {
            return Err(format!(
                "Row {} has length {} (expected width {})",
                r + 1,
                chars.len(),
                contract.width
            ));
        }
        for (c, ch) in chars.into_iter().enumerate() {
            match ch {
                '.' => {}
                'H' | 'h' => {
                    houses.insert(Coord::new(r, c));
                }
                other => {
                    return Err(format!(
                        "Invalid character '{other}' at row {}, col {} (only '.' and 'H' are allowed)",
                        r + 1,
                        c + 1
                    ));
                }
            }
        }
    }

    let title = if contract.title.trim().is_empty() {
        default_title()
    } else {
        contract.title.trim().to_string()
    };

    let puzzle = PuzzleDef::new(
        id,
        title,
        contract.width,
        contract.height,
        contract.col_clues,
        contract.row_clues,
        houses,
    );
    puzzle.validate()?;
    Ok(puzzle)
}

/// Converts a `PuzzleDef` into the blank-sheet JSON contract.
fn puzzle_to_contract(puzzle: &PuzzleDef) -> JsonPuzzleContract {
    let mut rows = Vec::with_capacity(puzzle.height);
    for r in 0..puzzle.height {
        let mut s = String::with_capacity(puzzle.width);
        for c in 0..puzzle.width {
            if puzzle.is_house(Coord::new(r, c)) {
                s.push('H');
            } else {
                s.push('.');
            }
        }
        rows.push(s);
    }
    JsonPuzzleContract {
        version: 1,
        title: puzzle.title.clone(),
        width: puzzle.width,
        height: puzzle.height,
        col_clues: puzzle.col_clues.clone(),
        row_clues: puzzle.row_clues.clone(),
        rows,
    }
}

/// Parses and validates a puzzle JSON payload matching `JsonPuzzleContract`.
pub fn parse_puzzle_json(raw: &str, id: impl Into<String>) -> Result<ImportResult, String> {
    let cleaned = strip_code_fences(raw);
    let contract: JsonPuzzleContract =
        serde_json::from_str(cleaned).map_err(|e| format!("Invalid JSON syntax/schema: {e}"))?;
    let puzzle = puzzle_from_contract(contract, id)?;

    let mut warnings = Vec::new();
    let unique_solution = match solve_puzzle(&puzzle, 2) {
        SolveResult::Unique { .. } => Some(true),
        SolveResult::Multiple { .. } => {
            warnings.push("Puzzle is solvable but has multiple valid solutions.".to_string());
            Some(false)
        }
        SolveResult::Unsolvable { .. } => {
            warnings.push(
                "Warning: Puzzle clues/houses passed sum checks, but the solver found NO valid solution (check photo transcription for a misplaced house or digit)."
                    .to_string(),
            );
            None
        }
        SolveResult::Aborted { .. } => {
            warnings.push("Solver search limit reached during import verification.".to_string());
            None
        }
    };

    Ok(ImportResult {
        puzzle,
        unique_solution,
        warnings,
    })
}

/// Serializes a `PuzzleDef` to the blank-sheet JSON contract format.
pub fn export_puzzle_json(puzzle: &PuzzleDef) -> String {
    let contract = puzzle_to_contract(puzzle);
    serde_json::to_string_pretty(&contract).unwrap_or_else(|_| "{}".to_string())
}

/// Compact board representation for portable PC-to-PC game saves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompactBoard {
    /// `height` strings of length `width`: `H` house, `T` tank, `X` excluded, `?` note, `.` empty.
    pub marks: Vec<String>,
    /// Links encoded as `[tank_row, tank_col, house_row, house_col]`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<[usize; 4]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub crossed_rows: Vec<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub crossed_cols: Vec<usize>,
}

/// Compact branch snapshot inside a portable game save.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompactBranch {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_branch_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_step_index: Option<usize>,
    pub board: CompactBoard,
}

/// Compact checkpoint snapshot inside a portable game save.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompactCheckpoint {
    pub name: String,
    pub branch_id: String,
    #[serde(default)]
    pub step_index: usize,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    pub board: CompactBoard,
}

/// Lightweight portable save JSON for transferring an active game between PCs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JsonSavedGame {
    pub format: String,
    #[serde(default = "default_version")]
    pub version: u32,
    pub puzzle: JsonPuzzleContract,
    #[serde(default)]
    pub lazy_mode: bool,
    #[serde(default = "default_true")]
    pub conflict_mode: bool,
    #[serde(default = "default_main_branch")]
    pub active_branch_id: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub branches: Vec<CompactBranch>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checkpoints: Vec<CompactCheckpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board: Option<CompactBoard>,
}

fn encode_board(puzzle: &PuzzleDef, board: &BoardState) -> CompactBoard {
    let mut marks = Vec::with_capacity(puzzle.height);
    for r in 0..puzzle.height {
        let mut row_str = String::with_capacity(puzzle.width);
        for c in 0..puzzle.width {
            let coord = Coord::new(r, c);
            if puzzle.is_house(coord) {
                row_str.push('H');
            } else {
                let ch = match board.get(puzzle, coord) {
                    PlayerCell::Empty => '.',
                    PlayerCell::Tank => 'T',
                    PlayerCell::Excluded => 'X',
                    PlayerCell::Note => '?',
                };
                row_str.push(ch);
            }
        }
        marks.push(row_str);
    }

    let links = board
        .links
        .iter()
        .map(|(&t, &h)| [t.row, t.col, h.row, h.col])
        .collect();
    let crossed_rows = board
        .crossed_rows
        .iter()
        .enumerate()
        .filter_map(|(i, &v)| if v { Some(i) } else { None })
        .collect();
    let crossed_cols = board
        .crossed_cols
        .iter()
        .enumerate()
        .filter_map(|(i, &v)| if v { Some(i) } else { None })
        .collect();

    CompactBoard {
        marks,
        links,
        crossed_rows,
        crossed_cols,
    }
}

fn decode_board(puzzle: &PuzzleDef, compact: &CompactBoard) -> Result<BoardState, String> {
    if compact.marks.len() != puzzle.height {
        return Err(format!(
            "Saved board marks have {} rows (expected {})",
            compact.marks.len(),
            puzzle.height
        ));
    }
    let mut board = BoardState::new(puzzle);
    for (r, line) in compact.marks.iter().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        if chars.len() != puzzle.width {
            return Err(format!(
                "Saved board row {} has length {} (expected {})",
                r + 1,
                chars.len(),
                puzzle.width
            ));
        }
        for (c, ch) in chars.into_iter().enumerate() {
            let coord = Coord::new(r, c);
            if puzzle.is_house(coord) {
                continue;
            }
            let mark = match ch {
                '.' | 'H' | 'h' => PlayerCell::Empty,
                'T' | 't' => PlayerCell::Tank,
                'X' | 'x' => PlayerCell::Excluded,
                '?' | '*' => PlayerCell::Note,
                other => {
                    return Err(format!(
                        "Invalid mark '{other}' at row {}, col {} in saved board",
                        r + 1,
                        c + 1
                    ));
                }
            };
            board.set_cell(puzzle, coord, mark);
        }
    }

    for &[tr, tc, hr, hc] in &compact.links {
        board.set_link(puzzle, Coord::new(tr, tc), Some(Coord::new(hr, hc)));
    }
    for &r in &compact.crossed_rows {
        if r < board.crossed_rows.len() {
            board.crossed_rows[r] = true;
        }
    }
    for &c in &compact.crossed_cols {
        if c < board.crossed_cols.len() {
            board.crossed_cols[c] = true;
        }
    }
    Ok(board)
}

/// Returns true if the JSON payload looks like a saved game (`format == "aquagrid_game"`).
pub fn is_saved_game_json(raw: &str) -> bool {
    let cleaned = strip_code_fences(raw);
    let Ok(val) = serde_json::from_str::<serde_json::Value>(cleaned) else {
        return false;
    };
    val.get("format").and_then(|v| v.as_str()) == Some("aquagrid_game")
}

/// Exports the active solving session (puzzle, marks, links, worktrees, checkpoints) to compact JSON.
pub fn export_game_json(session: &PuzzleSession) -> String {
    let branches = session
        .branches
        .iter()
        .map(|b| CompactBranch {
            id: b.id.clone(),
            name: b.name.clone(),
            parent_branch_id: b.parent_branch_id.clone(),
            parent_step_index: b.parent_step_index,
            board: encode_board(&session.puzzle, b.current_board()),
        })
        .collect();

    let checkpoints = session
        .checkpoints
        .iter()
        .map(|cp| CompactCheckpoint {
            name: cp.name.clone(),
            branch_id: cp.branch_id.clone(),
            step_index: cp.step_index,
            note: cp.note.clone(),
            board: encode_board(&session.puzzle, &cp.board),
        })
        .collect();

    let save = JsonSavedGame {
        format: "aquagrid_game".to_string(),
        version: 1,
        puzzle: puzzle_to_contract(&session.puzzle),
        lazy_mode: session.lazy_mode,
        conflict_mode: session.conflict_mode,
        active_branch_id: session.active_branch_id.clone(),
        branches,
        checkpoints,
        board: None,
    };
    serde_json::to_string_pretty(&save).unwrap_or_else(|_| "{}".to_string())
}

/// Parses a lightweight saved game JSON into a restored `PuzzleSession`.
pub fn parse_game_json(raw: &str, id: impl Into<String>) -> Result<PuzzleSession, String> {
    let cleaned = strip_code_fences(raw);
    let saved: JsonSavedGame = serde_json::from_str(cleaned)
        .map_err(|e| format!("Invalid saved game JSON syntax/schema: {e}"))?;

    if saved.format != "aquagrid_game" {
        return Err(format!(
            "Unsupported save format '{}' (expected 'aquagrid_game')",
            saved.format
        ));
    }
    if saved.version != 1 {
        return Err(format!(
            "Unsupported save version {} (expected 1)",
            saved.version
        ));
    }

    let session_id = id.into();
    let puzzle = puzzle_from_contract(saved.puzzle, session_id.clone())?;

    let mut branches = Vec::new();
    if saved.branches.is_empty() {
        let board = match &saved.board {
            Some(compact) => decode_board(&puzzle, compact)?,
            None => BoardState::new(&puzzle),
        };
        branches.push(Branch {
            id: "main".to_string(),
            name: "main".to_string(),
            parent_branch_id: None,
            parent_step_index: None,
            timeline: vec![HistoryEntry {
                description: "Imported save".to_string(),
                board,
            }],
            cursor: 0,
        });
    } else {
        for cb in saved.branches {
            let board = decode_board(&puzzle, &cb.board)?;
            branches.push(Branch {
                id: cb.id,
                name: cb.name,
                parent_branch_id: cb.parent_branch_id,
                parent_step_index: cb.parent_step_index,
                timeline: vec![HistoryEntry {
                    description: "Imported save".to_string(),
                    board,
                }],
                cursor: 0,
            });
        }
    }

    let mut checkpoints = Vec::with_capacity(saved.checkpoints.len());
    for (idx, ccp) in saved.checkpoints.into_iter().enumerate() {
        let board = decode_board(&puzzle, &ccp.board)?;
        checkpoints.push(Checkpoint {
            id: format!("cp-{}", idx + 1),
            name: ccp.name,
            branch_id: ccp.branch_id,
            step_index: ccp.step_index,
            board,
            note: ccp.note,
        });
    }

    Ok(PuzzleSession::from_restored(
        session_id,
        puzzle,
        saved.lazy_mode,
        saved.conflict_mode,
        branches,
        saved.active_branch_id,
        checkpoints,
    ))
}

/// Returns the ready-to-copy prompt for multimodal LLMs to transcribe a paper puzzle photo into JSON.
pub fn llm_prompt_template() -> &'static str {
    r#"Transcribe the blank Architekt (Houses & Tanks / Tents) puzzle grid from the attached image into a single JSON object.

Rules for transcription:
1. IGNORE all handwritten pencil/pen solving marks (X marks, drawn squares/tanks, connecting lines, checkmarks, crossed-out numbers). Extract ONLY the printed blank puzzle.
2. Count the exact grid width (columns) and height (rows).
3. Read `col_clues` left-to-right from the top border numbers.
4. Read `row_clues` top-to-bottom from the left border numbers.
5. Build `rows` as an array of `height` strings, each of exact length `width`:
   - Use `H` for a printed house icon.
   - Use `.` for any cell without a printed house icon.
6. Self-check BEFORE outputting:
   - `col_clues.length == width` and `row_clues.length == height`
   - `rows.length == height` and every string in `rows` has length `width`
   - `sum(col_clues) == sum(row_clues) == total count of 'H' in rows`
   If your counts don't match, re-inspect the image row by row and column by column until they match exactly.

Output ONLY valid JSON matching this contract (no commentary):
{
  "version": 1,
  "title": "Puzzle Title",
  "width": 6,
  "height": 6,
  "col_clues": [1, 1, 2, 1, 1, 1],
  "row_clues": [1, 0, 2, 1, 2, 1],
  "rows": [
    ".H....",
    "......",
    "......",
    "..H.H.",
    "H...H.",
    "..H..H"
  ]
}"#
}

/// Returns built-in verified sample puzzles so the app is immediately playable.
pub fn builtin_puzzles() -> Vec<PuzzleDef> {
    let p1 = PuzzleDef::new(
        "przyklad-6x6",
        "Przyklad 6x6 (Starter)",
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
    );

    let p2 = PuzzleDef::new(
        "aquagrid-8x8",
        "AquaGrid 8x8 (Medium)",
        8,
        8,
        vec![2, 1, 1, 1, 1, 1, 2, 1],
        vec![3, 0, 2, 0, 2, 0, 2, 1],
        [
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
        ],
    );

    let p3 = PuzzleDef::new(
        "aquagrid-10x10",
        "AquaGrid 10x10 (Challenge)",
        10,
        10,
        vec![3, 1, 1, 2, 2, 1, 2, 2, 1, 3],
        vec![4, 0, 3, 0, 4, 0, 3, 0, 3, 1],
        [
            Coord::new(0, 1),
            Coord::new(0, 7),
            Coord::new(1, 3),
            Coord::new(1, 9),
            Coord::new(2, 0),
            Coord::new(2, 5),
            Coord::new(3, 6),
            Coord::new(3, 7),
            Coord::new(4, 2),
            Coord::new(5, 0),
            Coord::new(5, 9),
            Coord::new(6, 1),
            Coord::new(6, 9),
            Coord::new(7, 5),
            Coord::new(8, 3),
            Coord::new(8, 9),
            Coord::new(9, 0),
            Coord::new(9, 7),
        ],
    );

    vec![p1, p2, p3]
}

fn default_preset_seq() -> usize {
    1
}

/// Isolated solving workspace belonging to a single browser/client ID.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceState {
    pub active_session_id: String,
    pub sessions: Vec<PuzzleSession>,
    pub next_puzzle_seq: usize,
}

impl WorkspaceState {
    pub fn from_presets(presets: &[PuzzleDef]) -> Self {
        let mut list = if presets.is_empty() {
            builtin_puzzles()
        } else {
            presets.to_vec()
        };
        if list.is_empty() {
            list = builtin_puzzles();
        }
        let sessions: Vec<PuzzleSession> = list
            .into_iter()
            .map(|p| {
                let id = p.id.clone();
                PuzzleSession::new(id, p)
            })
            .collect();
        let active_session_id = sessions[0].id.clone();
        Self {
            active_session_id,
            sessions,
            next_puzzle_seq: 1,
        }
    }
}

/// Top-level persisted application state saved to the Docker volume.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPersistedState {
    #[serde(default)]
    pub shared_presets: Vec<PuzzleDef>,
    #[serde(default)]
    pub workspaces: BTreeMap<String, WorkspaceState>,
    #[serde(default = "default_preset_seq")]
    pub next_preset_seq: usize,
    #[serde(default, skip_serializing)]
    pub active_session_id: String,
    #[serde(default, skip_serializing)]
    pub sessions: Vec<PuzzleSession>,
    #[serde(default, skip_serializing)]
    pub next_puzzle_seq: usize,
}

impl AppPersistedState {
    pub fn with_builtins() -> Self {
        let presets = builtin_puzzles();
        let mut workspaces = BTreeMap::new();
        workspaces.insert(
            "default".to_string(),
            WorkspaceState::from_presets(&presets),
        );
        Self {
            shared_presets: presets,
            workspaces,
            next_preset_seq: 1,
            active_session_id: String::new(),
            sessions: Vec::new(),
            next_puzzle_seq: 1,
        }
    }

    /// Migrates legacy single-workspace state files and ensures presets exist.
    pub fn normalize(&mut self) {
        if self.shared_presets.is_empty() {
            self.shared_presets = builtin_puzzles();
        }
        if self.workspaces.is_empty() && !self.sessions.is_empty() {
            let legacy_sessions = std::mem::take(&mut self.sessions);
            for s in &legacy_sessions {
                self.publish_preset(&s.puzzle);
            }
            let active_id = if legacy_sessions
                .iter()
                .any(|s| s.id == self.active_session_id)
            {
                std::mem::take(&mut self.active_session_id)
            } else {
                legacy_sessions[0].id.clone()
            };
            self.workspaces.insert(
                "default".to_string(),
                WorkspaceState {
                    active_session_id: active_id,
                    sessions: legacy_sessions,
                    next_puzzle_seq: self.next_puzzle_seq.max(1),
                },
            );
        }
    }

    /// Ensures `workspace_id` exists (seeded with `shared_presets`) and returns a mutable ref.
    pub fn ensure_workspace_mut(&mut self, workspace_id: &str) -> &mut WorkspaceState {
        if !self.workspaces.contains_key(workspace_id) {
            let ws = WorkspaceState::from_presets(&self.shared_presets);
            self.workspaces.insert(workspace_id.to_string(), ws);
        }
        self.workspaces
            .get_mut(workspace_id)
            .expect("workspace inserted above")
    }

    /// Adds `puzzle` to `shared_presets` unless an identical grid/clues preset already exists.
    pub fn publish_preset(&mut self, puzzle: &PuzzleDef) -> PuzzleDef {
        if let Some(existing) = self.shared_presets.iter().find(|p| {
            p.width == puzzle.width
                && p.height == puzzle.height
                && p.col_clues == puzzle.col_clues
                && p.row_clues == puzzle.row_clues
                && p.houses == puzzle.houses
        }) {
            return existing.clone();
        }
        let id = format!("preset-{}", self.next_preset_seq);
        self.next_preset_seq += 1;
        let mut preset = puzzle.clone();
        preset.id = id;
        self.shared_presets.push(preset.clone());
        preset
    }
}

/// Simple JSON-file persistence backend for Docker volume storage.
#[derive(Debug, Clone)]
pub struct StateStore {
    path: PathBuf,
}

impl StateStore {
    pub fn new(data_dir: impl AsRef<Path>) -> Self {
        Self {
            path: data_dir.as_ref().join("aquagrid_state.json"),
        }
    }

    pub fn load_or_init(&self) -> AppPersistedState {
        if let Ok(raw) = std::fs::read_to_string(&self.path) {
            if let Ok(mut parsed) = serde_json::from_str::<AppPersistedState>(&raw) {
                parsed.normalize();
                if !parsed.workspaces.is_empty() || !parsed.shared_presets.is_empty() {
                    return parsed;
                }
            }
        }
        AppPersistedState::with_builtins()
    }

    pub fn save(&self, state: &AppPersistedState) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create data directory: {e}"))?;
        }
        let tmp = self.path.with_extension("json.tmp");
        let payload = serde_json::to_string_pretty(state)
            .map_err(|e| format!("Failed to serialize state: {e}"))?;
        std::fs::write(&tmp, payload).map_err(|e| format!("Failed to write state: {e}"))?;
        std::fs::rename(&tmp, &self.path).map_err(|e| format!("Failed to commit state file: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_puzzles_are_valid_and_solvable() {
        let builtins = builtin_puzzles();
        assert_eq!(builtins.len(), 3);
        for p in builtins {
            p.validate().expect("builtin puzzle must validate");
            let res = solve_puzzle(&p, 2);
            assert!(
                res.first_solution().is_some(),
                "builtin puzzle {} must be solvable",
                p.title
            );
        }
    }

    #[test]
    fn json_import_strips_fences_and_roundtrips() {
        let json = r#"```json
        {
          "version": 1,
          "title": "Roundtrip 6x6",
          "width": 6,
          "height": 6,
          "col_clues": [1, 1, 2, 1, 1, 1],
          "row_clues": [1, 0, 2, 1, 2, 1],
          "rows": [
            ".H....",
            "......",
            "......",
            "..H.H.",
            "H...H.",
            "..H..H"
          ]
        }
        ```"#;

        let imported = parse_puzzle_json(json, "custom-1").expect("should import cleanly");
        assert_eq!(imported.unique_solution, Some(true));
        assert!(imported.warnings.is_empty());

        let exported = export_puzzle_json(&imported.puzzle);
        let reimported = parse_puzzle_json(&exported, "custom-2").expect("roundtrip must pass");
        assert_eq!(imported.puzzle.houses, reimported.puzzle.houses);
        assert_eq!(imported.puzzle.col_clues, reimported.puzzle.col_clues);
    }

    #[test]
    fn json_import_rejects_bad_dimensions_or_characters() {
        let bad = r#"{
            "version": 1,
            "width": 3,
            "height": 2,
            "col_clues": [1, 0, 0],
            "row_clues": [1, 0],
            "rows": ["X.H", "..."]
        }"#;
        let err = parse_puzzle_json(bad, "bad").unwrap_err();
        assert!(err.contains("Invalid character"));
    }

    #[test]
    fn saved_game_json_roundtrips_marks_links_branches_and_checkpoints() {
        use crate::history::BoardAction;

        let p = builtin_puzzles().remove(0);
        let mut session = PuzzleSession::new("orig", p.clone());
        session.lazy_mode = true;
        session.apply_action(BoardAction::SetCell {
            coord: Coord::new(0, 2),
            mark: PlayerCell::Tank,
        });
        session.apply_action(BoardAction::SetCell {
            coord: Coord::new(2, 0),
            mark: PlayerCell::Note,
        });
        session.apply_action(BoardAction::ToggleRowCrossed { row: 0 });
        session.create_checkpoint(Some("cp-1".to_string()), None);
        session
            .fork_branch(Some("alt".to_string()), None, None)
            .expect("fork succeeds");
        session.apply_action(BoardAction::SetCell {
            coord: Coord::new(2, 2),
            mark: PlayerCell::Tank,
        });

        let saved_json = export_game_json(&session);
        assert!(is_saved_game_json(&saved_json));
        assert!(!is_saved_game_json(&export_puzzle_json(&p)));

        let restored = parse_game_json(&saved_json, "restored").expect("save import must succeed");
        assert_eq!(restored.puzzle.houses, session.puzzle.houses);
        assert_eq!(restored.lazy_mode, session.lazy_mode);
        assert_eq!(restored.branches.len(), 2);
        assert_eq!(restored.checkpoints.len(), 1);
        assert_eq!(restored.active_branch().name, "alt");
        assert_eq!(
            restored.current_board().get(&p, Coord::new(2, 2)),
            PlayerCell::Tank
        );
        assert_eq!(
            restored.current_board().tank_linked_house(Coord::new(0, 2)),
            Some(Coord::new(0, 1))
        );
        assert!(restored.current_board().crossed_rows[0]);
    }

    #[test]
    fn workspaces_stay_isolated_while_sharing_presets() {
        let mut state = AppPersistedState::with_builtins();
        let custom = PuzzleDef::new(
            "tmp",
            "Shared 4x4",
            4,
            4,
            vec![1, 0, 1, 1],
            vec![1, 1, 0, 1],
            [Coord::new(0, 1), Coord::new(1, 3), Coord::new(3, 1)],
        );
        let published = state.publish_preset(&custom);
        assert_eq!(state.shared_presets.len(), 4);
        assert_eq!(published.title, "Shared 4x4");

        // Deduplicates identical presets.
        let dup = state.publish_preset(&custom);
        assert_eq!(dup.id, published.id);
        assert_eq!(state.shared_presets.len(), 4);

        // New workspace starts with all shared presets as independent sessions.
        let ws_a = state.ensure_workspace_mut("alice").clone();
        let ws_b = state.ensure_workspace_mut("bob").clone();
        assert_eq!(ws_a.sessions.len(), 4);
        assert_eq!(ws_b.sessions.len(), 4);
    }

    #[test]
    fn legacy_state_migrates_to_default_workspace_and_shared_presets() {
        use crate::history::BoardAction;

        let p = PuzzleDef::new(
            "puzzle-1",
            "Legacy Custom",
            4,
            4,
            vec![1, 0, 1, 1],
            vec![1, 1, 0, 1],
            [Coord::new(0, 1), Coord::new(1, 3), Coord::new(3, 1)],
        );
        let mut session = PuzzleSession::new("puzzle-1", p.clone());
        session.apply_action(BoardAction::SetCell {
            coord: Coord::new(0, 0),
            mark: PlayerCell::Tank,
        });

        let legacy_json = serde_json::json!({
            "active_session_id": "puzzle-1",
            "sessions": [session],
            "next_puzzle_seq": 2
        })
        .to_string();

        let mut parsed: AppPersistedState =
            serde_json::from_str(&legacy_json).expect("legacy JSON must parse");
        parsed.normalize();

        let default_ws = parsed
            .workspaces
            .get("default")
            .expect("default workspace must exist");
        assert_eq!(default_ws.active_session_id, "puzzle-1");
        assert_eq!(
            default_ws.sessions[0]
                .current_board()
                .get(&p, Coord::new(0, 0)),
            PlayerCell::Tank
        );
        assert!(parsed
            .shared_presets
            .iter()
            .any(|pr| pr.title == "Legacy Custom"));
    }
}
