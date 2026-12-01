# AGENTS.md

Guidelines and architecture notes for this repository — a **Dockerized Rust WebApp** (styled in **Material Design 3**) for solving **Architekt** (Tents / Houses & Tanks) grid logic puzzles comfortably in the browser, featuring toggleable conflict highlighting, Lazy Mode auto-`X`, a built-in solver/verifier, step-by-step undo/redo, git-worktree-style branching checkpoints, and LLM-friendly JSON puzzle import.

## Strict Workflow Rules

- **NEVER Build Locally**: Do **not** run `cargo build`, `cargo check`, `cargo test`, `cargo clippy`, or `docker build` on the local machine. All building, testing, linting, and Docker image builds must run exclusively via **GitHub Actions** (`.github/workflows/`).
- **Commit After Every Logical Step**: Create a clean, descriptive git commit after each completed logical unit of work.
- **Specification Gate**: Confirm requirements, app name, and initial setup with the user before starting code implementation.

## Puzzle Domain & Rules ("Architekt")

Each puzzle is a rectangular grid of size `width × height` with:
- **Clues**: Non-negative integer counts for every column (top) and every row (left) indicating the exact number of tanks in that column/row.
- **Houses** (`domek`): Fixed cells on the grid.
- **Tanks** (`zbiornik`): Placed by the player in non-house cells.

Rules:
1. **1-to-1 Orthogonal Pairing**: Every house must be paired with exactly one tank placed orthogonally adjacent to it (up, down, left, or right), connected by a visible link line. Every tank must belong to exactly one orthogonally adjacent house. (A tank may sit orthogonally adjacent to another house it is *not* connected to, as long as it has its own paired house.)
2. **No Touching Tanks**: No two tanks may touch each other orthogonally or diagonally (8-neighborhood / king's move constraint).
3. **Row & Column Sums**: The number of tanks in each row and column must match its clue number.
4. **Player Marks**: Empty non-house cells may hold a `Tank` (with optional or explicit house link), an `X` (excluded / definitely no tank), or optional pencil/candidate marks.

## Key Requirements

1. **Dockerized Web Application (Browser UI)**:
   - Runs inside Docker (`Dockerfile` + `docker-compose.yml`), exposing an HTTP port (e.g., `8080`) for browser access.
   - Persists active puzzles, move history, and branches/checkpoints across reloads (e.g., JSON/file store in a mounted Docker volume).
2. **Ergonomic Solving UX & Material Design 3 (MD3)**:
   - Browser interface following **Material Design 3** design tokens: tonal surface hierarchy, light/dark color schemes, rounded shapes, pill/segmented tool selectors, MD3 switches, tonal/elevated cards for branches, and snackbar feedback.
   - Fast mouse/keyboard interaction to place/remove tanks, drag-paint `X` marks, manage house-tank link lines, and cross off/dim satisfied row/column clues.
   - Hover guides for active row and column.
3. **Lazy Mode (Auto-`X` Assistant)**:
   - Toggleable live mode (plus one-click trigger) that fills `X` in cells where tanks cannot be placed:
     - All 8 neighbors around every placed tank.
     - All empty cells in rows/columns with clue `0`, or whose target tank count is already reached.
     - Cells with no orthogonally adjacent house (or adjacent only to already-settled houses when pairings are fixed).
   - Auto-`X` updates go through the standard action/history pipeline so `Undo`/`Redo` reverts them cleanly.
4. **Toggleable Conflict Highlighting Mode**:
   - Can be turned on/off at any time while solving.
   - Highlights local rule violations in real time:
     - 8-neighbor touching tanks.
     - Row/column over-count or insufficient remaining empty cells to meet clue.
     - Tank with no valid adjacent house, or house with no available adjacent cell.
     - Link/pairing conflicts (bipartite matching violations).
5. **Built-in Solver & Solution Verifier**:
   - Pure-Rust constraint-propagation + backtracking solver capable of:
     - Solving arbitrary valid puzzles (and detecting unsolvable or multi-solution puzzles).
     - Verifying whether the player's current board state is still solvable / valid (flagging wrong placements or offering a hint / full solution).
6. **Undo/Redo & Git-Worktree-Style Checkpoints/Branches**:
   - Full `Undo` / `Redo` move history (`back` moves, `Ctrl+Z` / `Ctrl+Y`).
   - Named/auto-named checkpoints and independent branches ("worktrees"): snapshot the current board state or branch from any historical move, test hypotheses independently, and switch/roll back instantaneously between checkpoints/branches without losing other branches.
7. **JSON Import & LLM Photo-to-JSON Contract**:
   - Import blank puzzles (`houses` + `row_clues` + `col_clues`, zero player marks) via JSON paste or file upload.
   - Built-in **LLM Prompt + JSON Contract** copyable straight from the UI so the user can attach a puzzle photo + prompt in any multimodal LLM and paste the resulting JSON into the app.
   - In-app puzzle editor and built-in sample puzzles for immediate use.

## JSON Puzzle Import Contract (Blank Sheet)

Designed for minimal ambiguity and high accuracy when generated by vision LLMs from puzzle photos:

```json
{
  "version": 1,
  "title": "Przyklad 6x6",
  "width": 6,
  "height": 6,
  "col_clues": [1, 1, 2, 1, 1, 1],
  "row_clues": [1, 0, 2, 1, 2, 1],
  "rows": [
    ".H....",
    "......",
    "......",
    "..H..H",
    "H...H.",
    "..H..H"
  ]
}
```

- `rows`: array of `height` strings, each of length `width`, using `.` for empty cell and `H` for house (ignoring any handwritten solving marks in the photo).
- Import validation checks dimensions, clue lengths, non-negative clues, `sum(row_clues) == sum(col_clues) == house_count`, and can optionally run the solver to verify solvability (with clear warning if a transcribed sheet has a typo).

## Proposed Architecture

Keep puzzle logic strictly decoupled in Rust so rules, solver, conflict detection, branching history, and serialization are thoroughly unit-tested in CI:

```text
├── .github/workflows/
│   └── ci.yml             # Runs cargo check, cargo test, cargo clippy, and Docker build
├── Dockerfile             # Multi-stage build -> minimal runtime image
├── docker-compose.yml     # Single-command startup + persistent data volume
├── Cargo.toml
├── src/
│   ├── main.rs            # Entry point, Axum web server & state initialization
│   ├── model/             # Core puzzle definitions: Grid, Cell, Coord, Link, Clue
│   ├── rules/             # Rule validation, conflict detection, lazy auto-X, win check
│   ├── solver/            # Constraint propagation + backtracking solver & verifier
│   ├── history/           # Move log, Undo/Redo stack, Checkpoints & Branch/Worktree manager
│   ├── io/                # JSON import/export, LLM prompt template, persistence, sample puzzles
│   └── server/            # HTTP/JSON API handlers & static asset serving
└── web/                   # Browser UI in Material Design 3 (HTML/CSS/SVG/JS)
```

### Stack
- **Rust Backend (`axum`, `tokio`, `serde`, `serde_json`)**: Pure-Rust domain engine, solver, branching history, persistence, and HTTP API/static server.
- **Browser UI (Material Design 3)**: Crisp MD3 web frontend (SVG/DOM grid, MD3 color/shape/typography tokens, dark & light themes, drag-painting, keyboard shortcuts, clipboard prompt/JSON helpers).
- **CI & Container**: GitHub Actions for compilation, tests, clippy, and Docker image builds (multi-stage `Dockerfile` + `docker-compose.yml`).

## Engineering & Quality Standards

- **CI Checks (GitHub Actions ONLY — never run locally)**:
  - `cargo check` — verify compilation.
  - `cargo test` — run unit & integration tests (mandatory for `model`, `rules`, `solver`, `history`, and `io`).
  - `cargo clippy --all-targets -- -D warnings` — keep lints clean.
  - `docker build` — verify containerized WebApp image builds cleanly (and optionally push to GHCR).
- **Code Style**:
  - Keep pure domain logic (`model`, `rules`, `solver`, `history`) free of HTTP/UI dependencies.
  - Ensure all board state transitions go through a single command/action pipeline so `Undo`/`Redo`, Lazy Mode auto-`X`, and checkpoint snapshots remain consistent and deterministic.
  - Write concise doc comments on public types/functions and unit tests for edge cases (8-neighbor tank collisions, bipartite pairing conflicts, lazy auto-X, solver correctness/uniqueness, branch switching, undo across branches, JSON import validation).
