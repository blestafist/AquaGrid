# AquaGrid

A **Dockerized Rust WebApp** styled in **Material Design 3** for solving **Architekt** (Tents / Houses & Tanks) grid logic puzzles in the browser.

## Features

- **Ergonomic Browser Grid**: Fast tank placement, automatic unambiguous house-tank pairing, drag-to-link pipes, drag-painting `X` marks (left tool or right-click/drag), candidate `✓` notes, hover row/col guides, and clickable clue counters.
- **Material 3 Expressive workspace**: Board-first layout, light/dark themes, keyboard and touch controls, and a **How to play?** guide. Switch between English, Polish, Russian, and German in the app bar.
- **Conflict Highlighting Mode**: Toggleable real-time detection of 8-neighbor tank collisions, row/column over-counts or impossible remaining counts, unattached tanks, blocked houses, and bipartite pairing conflicts.
- **Lazy Mode (Auto-`X`)**: Automatically fills `X` around placed tanks, in `0` or already-satisfied rows/columns, and in cells with no free adjacent house (fully undoable).
- **Built-in Solver & Verifier**: Constraint-propagation + backtracking solver for full board verification (flags wrong placements), next-move hints, and one-click solving.
- **Undo/Redo & Git-Worktree Checkpoints**: Step-by-step history (`Ctrl+Z` / `Ctrl+Y`), clickable timeline, named checkpoints, and independent worktree branches to test hypotheses without losing progress.
- **Merge into main**: In **Progress → History & branches**, merge non-conflicting edits from a worktree into `main` as one undoable move. The source branch remains intact.
- **JSON Import & Export**: Use **Puzzle options → Import or export JSON** for the paper-puzzle editor prompt or to restore a file. **Download progress** exports the current puzzle's progress, links, branches, and checkpoints. The portable game format keeps the current board of each branch, not its full undo timeline.
- **Public catalog & My puzzles**: Search the catalog, add a puzzle to play your own copy, or download its blank JSON. Publishing is optional and shares only the blank puzzle definition, never its marks or history.

## Quick Start (Docker / GHCR)

```bash
docker compose up -d
```

Then open [http://localhost:18083](http://localhost:18083).

## Where progress is stored

Your collection, undo/redo history, checkpoints, and branches live in **IndexedDB** for the current browser profile and site address. Clearing that site's data deletes them. Download a JSON backup before clearing site data or moving to a different browser. Solving still requires the server: it receives the current workspace for the duration of a request to apply the Rust rules or run the solver, but does not keep a private workspace between requests.

The `aquagrid_data` Docker volume (`/data`) stores the public catalog (`aquagrid_presets.json`) only on new installs. Upgrading does not overwrite or delete the old `aquagrid_state.json`; public definitions from that file can populate the catalog, but private progress is not automatically moved to IndexedDB. To keep existing progress, download each puzzle's game JSON from the previous release before upgrading and import it in the new browser UI. Keep the old volume as a backup if you need the full legacy timelines.

## Shortcuts

- `Ctrl+Z` / `Ctrl+Y`: Undo / Redo
- `1` or `T`: Tank tool
- `2` or `X`: Mark `X` (drag-paint)
- `3` or `N`: Candidate Note `✓`
- `4` or `L`: Link House ↔ Tank
- `5` or `E`: Erase
- Right-click / drag: Fast toggle `X`
