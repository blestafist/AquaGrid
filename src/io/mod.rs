use crate::history::{Branch, Checkpoint, HistoryEntry, MergeBase, PuzzleSession};
use crate::model::{BoardState, Coord, PlayerCell, PuzzleDef};
use crate::solver::{solve_puzzle, SolveResult};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{BufReader, ErrorKind};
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
    /// Blocked house sides encoded as `[house_row, house_col, cell_row, cell_col]`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked_sides: Vec<[usize; 4]>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fork_board: Option<CompactBoard>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub merge_bases: BTreeMap<String, CompactBoard>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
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

    let blocked_sides = board
        .blocked_sides
        .iter()
        .map(|side| [side.house.row, side.house.col, side.cell.row, side.cell.col])
        .collect();

    CompactBoard {
        marks,
        links,
        crossed_rows,
        crossed_cols,
        blocked_sides,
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

    for &[hr, hc, cr, cc] in &compact.blocked_sides {
        let (house, cell) = (Coord::new(hr, hc), Coord::new(cr, cc));
        if !puzzle.is_house_side(house, cell) {
            return Err(format!(
                "Invalid blocked side between ({},{}) and ({},{}) in saved board",
                hr + 1,
                hc + 1,
                cr + 1,
                cc + 1
            ));
        }
        board.set_side_blocked(puzzle, house, cell, true);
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
            fork_board: b
                .fork_board
                .as_ref()
                .map(|board| encode_board(&session.puzzle, board)),
            merge_bases: b.timeline[..=b.cursor]
                .iter()
                .flat_map(|entry| &entry.merges)
                .map(|merge| {
                    (
                        merge.source_id.clone(),
                        encode_board(&session.puzzle, &merge.board),
                    )
                })
                .collect(),
            archived: b.archived,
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
            fork_board: None,
            archived: false,
            timeline: vec![HistoryEntry {
                description: "Imported save".to_string(),
                board,
                merges: Vec::new(),
            }],
            cursor: 0,
        });
    } else {
        for cb in saved.branches {
            let board = decode_board(&puzzle, &cb.board)?;
            let fork_board = cb
                .fork_board
                .as_ref()
                .map(|board| decode_board(&puzzle, board))
                .transpose()?;
            let merges = cb
                .merge_bases
                .into_iter()
                .map(|(source_id, board)| {
                    Ok(MergeBase {
                        source_id,
                        board: decode_board(&puzzle, &board)?,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            branches.push(Branch {
                id: cb.id,
                name: cb.name,
                parent_branch_id: cb.parent_branch_id,
                parent_step_index: cb.parent_step_index,
                fork_board,
                archived: cb.archived,
                timeline: vec![HistoryEntry {
                    description: "Imported save".to_string(),
                    board,
                    merges,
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

    let session = PuzzleSession::from_restored(
        session_id,
        puzzle,
        saved.lazy_mode,
        saved.conflict_mode,
        branches,
        saved.active_branch_id,
        checkpoints,
    );
    session.validate()?;
    Ok(session)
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

/// A browser-owned workspace including full history for every solving session.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceState {
    pub active_session_id: String,
    pub sessions: Vec<PuzzleSession>,
    pub next_puzzle_seq: usize,
}

impl WorkspaceState {
    pub(crate) fn active_session(&self) -> &PuzzleSession {
        self.sessions
            .iter()
            .find(|s| s.id == self.active_session_id)
            .unwrap_or(&self.sessions[0])
    }

    pub(crate) fn active_session_mut(&mut self) -> &mut PuzzleSession {
        let active_id = self.active_session_id.clone();
        if let Some(pos) = self.sessions.iter().position(|s| s.id == active_id) {
            &mut self.sessions[pos]
        } else {
            &mut self.sessions[0]
        }
    }

    pub fn from_presets(presets: &[PuzzleDef]) -> Self {
        let list = if presets.is_empty() {
            builtin_puzzles()
        } else {
            presets.to_vec()
        };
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

    pub fn validate(&self) -> Result<(), String> {
        if self.next_puzzle_seq == 0 || self.next_puzzle_seq > u32::MAX as usize {
            return Err("Invalid puzzle session ID sequence".to_string());
        }
        let mut ids = BTreeSet::new();
        for session in &self.sessions {
            if session.id.is_empty() || !ids.insert(session.id.as_str()) {
                return Err("Empty or duplicate puzzle session ID".to_string());
            }
            session.validate()?;
        }
        if !ids.contains(self.active_session_id.as_str()) {
            return Err("Active puzzle session does not exist".to_string());
        }
        Ok(())
    }

    pub fn alloc_session_id(&mut self) -> String {
        loop {
            let id = format!("puzzle-{}", self.next_puzzle_seq);
            self.next_puzzle_seq = self.next_puzzle_seq % u32::MAX as usize + 1;
            if !self.sessions.iter().any(|session| session.id == id) {
                return id;
            }
        }
    }
}

/// Reads only the blank definitions from the separate catalog or an older volume.
/// Serde skips progress fields even when reading the old combined file.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PresetCatalog {
    #[serde(default)]
    pub shared_presets: Vec<PuzzleDef>,
    #[serde(default)]
    next_preset_seq: usize,
}

impl PresetCatalog {
    /// Adds `puzzle` to `shared_presets` unless an identical grid/clues preset already exists.
    pub fn publish_preset(&mut self, puzzle: &PuzzleDef) -> bool {
        if self.shared_presets.iter().any(|p| {
            p.width == puzzle.width
                && p.height == puzzle.height
                && p.col_clues == puzzle.col_clues
                && p.row_clues == puzzle.row_clues
                && p.houses == puzzle.houses
        }) {
            return false;
        }
        let id = loop {
            self.next_preset_seq = self.next_preset_seq % u32::MAX as usize + 1;
            let id = format!("preset-{}", self.next_preset_seq);
            if !self.shared_presets.iter().any(|p| p.id == id) {
                break id;
            }
        };
        let mut preset = puzzle.clone();
        preset.id = id;
        self.shared_presets.push(preset);
        true
    }
}

/// JSON-file storage for shared blank puzzles. Never writes the legacy file.
#[derive(Debug, Clone)]
pub struct PresetStore {
    dir: PathBuf,
}

impl PresetStore {
    pub fn new(data_dir: impl AsRef<Path>) -> Self {
        Self {
            dir: data_dir.as_ref().to_path_buf(),
        }
    }

    pub fn load(&self) -> Result<PresetCatalog, String> {
        let mut catalog = match File::open(self.dir.join("aquagrid_presets.json")) {
            Ok(file) => Self::read_catalog(file)?,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                match File::open(self.dir.join("aquagrid_state.json")) {
                    Ok(file) => Self::read_catalog(file)?,
                    Err(error) if error.kind() == ErrorKind::NotFound => PresetCatalog::default(),
                    Err(error) => return Err(format!("Failed to open legacy catalog: {error}")),
                }
            }
            Err(error) => return Err(format!("Failed to open preset catalog: {error}")),
        };
        let mut presets = builtin_puzzles();
        let mut ids: BTreeSet<_> = presets.iter().map(|p| p.id.clone()).collect();
        for preset in catalog.shared_presets.drain(..) {
            preset.validate()?;
            if ids.insert(preset.id.clone()) && !preset.id.is_empty() {
                presets.push(preset);
            }
        }
        catalog.shared_presets = presets;
        Ok(catalog)
    }

    fn read_catalog(file: File) -> Result<PresetCatalog, String> {
        serde_json::from_reader(BufReader::new(file))
            .map_err(|e| format!("Failed to read preset catalog: {e}"))
    }

    pub fn save(&self, catalog: &PresetCatalog) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir)
            .map_err(|e| format!("Failed to create preset directory: {e}"))?;
        let path = self.dir.join("aquagrid_presets.json");
        let tmp = path.with_extension("json.tmp");
        let payload = serde_json::to_vec_pretty(catalog)
            .map_err(|e| format!("Failed to serialize presets: {e}"))?;
        std::fs::write(&tmp, payload).map_err(|e| format!("Failed to write presets: {e}"))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("Failed to commit preset catalog: {e}"))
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
        session.apply_action(BoardAction::SetSideBlocked {
            house: Coord::new(3, 2),
            cell: Coord::new(3, 3),
            blocked: true,
        });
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
        assert!(restored
            .current_board()
            .is_side_blocked(Coord::new(3, 2), Coord::new(3, 3)));
        assert_eq!(restored.checkpoints[0].board.blocked_sides.len(), 1);
    }

    #[test]
    fn saved_game_rejects_invalid_blocked_side() {
        let p = builtin_puzzles().remove(0);
        let session = PuzzleSession::new("orig", p);
        let mut save: serde_json::Value =
            serde_json::from_str(&export_game_json(&session)).unwrap();
        save["branches"][0]["board"]["blocked_sides"] = serde_json::json!([[0, 0, 1, 1]]);
        let err = parse_game_json(&save.to_string(), "bad").unwrap_err();
        assert!(err.contains("Invalid blocked side"));
    }

    #[test]
    fn catalog_reads_legacy_presets_and_writes_only_blank_definitions() {
        let dir = std::env::temp_dir().join(format!("aquagrid-catalog-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let store = PresetStore::new(&dir);
        let p = PuzzleDef::new(
            "preset-2",
            "Legacy preset",
            4,
            4,
            vec![1, 0, 1, 1],
            vec![1, 1, 0, 1],
            [Coord::new(0, 1), Coord::new(1, 3), Coord::new(3, 1)],
        );
        let legacy = serde_json::json!({
            "shared_presets": [p],
            "next_preset_seq": 2,
            "workspaces": { "private": "ignored progress" }
        });
        let legacy_path = dir.join("aquagrid_state.json");
        std::fs::write(&legacy_path, legacy.to_string()).unwrap();

        let mut catalog = store.load().unwrap();
        assert_eq!(catalog.shared_presets.len(), 4);
        assert!(!catalog.publish_preset(&p));
        catalog.shared_presets.retain(|preset| preset != &p);
        store.save(&catalog).unwrap();

        let saved = std::fs::read_to_string(dir.join("aquagrid_presets.json")).unwrap();
        assert!(!saved.contains("workspaces"));
        assert_eq!(store.load().unwrap().shared_presets, builtin_puzzles());
        assert_eq!(
            std::fs::read_to_string(legacy_path).unwrap(),
            legacy.to_string()
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
