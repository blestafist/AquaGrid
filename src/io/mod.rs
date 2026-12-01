use crate::history::PuzzleSession;
use crate::model::{Coord, PuzzleDef};
use crate::solver::{solve_puzzle, SolveResult};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn default_version() -> u32 {
    1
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

/// Parses and validates a puzzle JSON payload matching `JsonPuzzleContract`.
pub fn parse_puzzle_json(raw: &str, id: impl Into<String>) -> Result<ImportResult, String> {
    let cleaned = strip_code_fences(raw);
    let contract: JsonPuzzleContract =
        serde_json::from_str(cleaned).map_err(|e| format!("Invalid JSON syntax/schema: {e}"))?;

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
    let contract = JsonPuzzleContract {
        version: 1,
        title: puzzle.title.clone(),
        width: puzzle.width,
        height: puzzle.height,
        col_clues: puzzle.col_clues.clone(),
        row_clues: puzzle.row_clues.clone(),
        rows,
    };
    serde_json::to_string_pretty(&contract).unwrap_or_else(|_| "{}".to_string())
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

/// Top-level persisted application state saved to the Docker volume.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPersistedState {
    pub active_session_id: String,
    pub sessions: Vec<PuzzleSession>,
    pub next_puzzle_seq: usize,
}

impl AppPersistedState {
    pub fn with_builtins() -> Self {
        let puzzles = builtin_puzzles();
        let sessions: Vec<PuzzleSession> = puzzles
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
            if let Ok(parsed) = serde_json::from_str::<AppPersistedState>(&raw) {
                if !parsed.sessions.is_empty() {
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
}
