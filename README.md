# AquaGrid

A **Dockerized Rust WebApp** styled in **Material Design 3** for solving **Architekt** (Tents / Houses & Tanks) grid logic puzzles in the browser.

## Features

- **Ergonomic Browser Grid**: Fast tank placement, automatic unambiguous house-tank pairing, drag-to-link pipes, drag-painting `X` marks (left tool or right-click/drag), candidate `✓` notes, hover row/col guides, and clickable clue counters.
- **Material Design 3 UI**: Tonal light/dark themes, MD3 switches, segmented tool controls, chips, dialogs, and snackbars.
- **Conflict Highlighting Mode**: Toggleable real-time detection of 8-neighbor tank collisions, row/column over-counts or impossible remaining counts, unattached tanks, blocked houses, and bipartite pairing conflicts.
- **Lazy Mode (Auto-`X`)**: Automatically fills `X` around placed tanks, in `0` or already-satisfied rows/columns, and in cells with no free adjacent house (fully undoable).
- **Built-in Solver & Verifier**: Constraint-propagation + backtracking solver for full board verification (flags wrong placements), next-move hints, and one-click solving.
- **Undo/Redo & Git-Worktree Checkpoints**: Step-by-step history (`Ctrl+Z` / `Ctrl+Y`), clickable timeline, named checkpoints, and independent worktree branches to test hypotheses without losing progress.
- **JSON Import & LLM Photo-to-JSON Prompt**: Built-in copyable prompt + JSON contract to transcribe paper puzzle photos using any multimodal LLM, plus an interactive in-app puzzle editor.

## Quick Start (Docker / GHCR)

```bash
docker compose up -d
```

Then open [http://localhost:18083](http://localhost:18083). State (puzzles, moves, checkpoints, and branches) persists in the `aquagrid_data` Docker volume (`/data`).

## Shortcuts

- `Ctrl+Z` / `Ctrl+Y`: Undo / Redo
- `1` or `T`: Tank tool
- `2` or `X`: Mark `X` (drag-paint)
- `3` or `N`: Candidate Note `✓`
- `4` or `L`: Link House ↔ Tank
- `5` or `E`: Erase
- Right-click / drag: Fast toggle `X`
