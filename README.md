# AquaGrid

A **Dockerized Rust WebApp** styled in **Material Design 3** for solving **Architekt** (Tents / Houses & Tanks) grid logic puzzles in the browser.

## Features

- **Ergonomic Browser Grid**: Fast tank placement, automatic unambiguous house-tank pairing, drag-to-link pipes, drag-painting `X` marks (left tool or right-click/drag), candidate `✓` notes, hover row/col guides, and clickable clue counters.
- **Blocked house sides**: Click the edge of a house (or focus it and press `Shift+Arrow`) to mark that its tank is not on that side. The cell stays free for other houses' tanks. Lazy Mode, conflict highlighting, auto-linking, hints, and the solver/verifier all respect blocked sides, and they are saved, undoable, and mergeable like any other move.
- **Material 3 Expressive workspace**: Board-first layout, warm light/dark themes, keyboard and touch controls, and a **How to play?** guide. Switch between English, Polish, Russian, and German in the app bar.
- **Conflict Highlighting Mode**: Toggleable real-time detection of 8-neighbor tank collisions, row/column over-counts or impossible remaining counts, unattached tanks, blocked houses, and bipartite pairing conflicts.
- **Lazy Mode (Auto-`X`)**: Automatically fills `X` around placed tanks, in `0` or already-satisfied rows/columns, and in cells with no free adjacent house (fully undoable).
- **Built-in Solver & Verifier**: Constraint-propagation + backtracking solver for full board verification (flags wrong placements), next-move hints, and one-click solving.
- **Branches, Checkpoints & Visual Timeline**:
  - **Main draft (`main`) & Checkpoints**: Solve on `main` and click **Save checkpoint** to bookmark a state you trust.
  - **Side branches (`New branch`)**: Open a separate sandbox draft from the current board or any past step to test a guess without affecting `main`.
  - **Merge into `main`**: When a guess works out, click the merge arrow on its branch pill to copy those moves into `main` as one undoable step (the side branch stays intact).
  - **Archive branch**: Hide finished or parked branches from the active pills bar while keeping their history visible in the timeline; restore or delete them anytime from the **Archived** section.
  - **Reset branch to here**: Click the reset icon on a checkpoint or earlier step to rewind that branch and erase all moves made after it—side branches remain safe and independent.
- **Import / Export**: Use **Import / Export** in the top bar to restore a saved game or blank puzzle JSON, download/copy your current game (including branches, archive flags, and checkpoints), or copy the **Photo → JSON** prompt for a vision LLM.
- **Library (My puzzles & Public catalog)**: Switch between saved puzzles, delete finished puzzles, search the public catalog, add a puzzle to play your own copy, or remove custom shared presets.

## Quick Start (Docker / GHCR)

```bash
docker compose up -d
```

Then open [http://localhost:18083](http://localhost:18083).

## Random puzzle difficulty

Difficulty describes the logic needed, not the board size. A larger board can still take longer at the same level.

| Level | What it takes |
| --- | --- |
| Easy | Direct deductions from clues, neighboring cells, and forced house–tank pairs. |
| Medium | Row and column patterns after basic deductions pair at least half the houses. |
| Hard | Row and column patterns are needed earlier, or several houses must be considered together to work out their pairings. |
| Very hard | At least one move must be proved by showing that its opposite leads to a contradiction. |

Every generated puzzle must have one solution and be solvable by deduction. If the generator cannot find the requested level within its search budget, it reports the level it actually produced. Small boards may have fewer candidates for advanced levels. A manual run of the **CI** workflow prints a fixed-seed balance report by size and requested level, including fallbacks and generation times.

## Where progress is stored

Your collection, undo/redo history, checkpoints, and branches live in **IndexedDB** for the current browser profile and site address. Clearing that site's data deletes them. Download a JSON backup before clearing site data or moving to a different browser. Once the page loads, board moves, auto-X, and stepping through the current branch's history run in the browser using the same Rust rules compiled to WebAssembly. Opening the page, managing branches/checkpoints, and using the catalog, editor or solver still require the server. These operations can send the current workspace, but the server does not keep private workspaces between requests.

The `aquagrid_data` Docker volume (`/data`) stores the public catalog (`aquagrid_presets.json`) only on new installs. Upgrading does not overwrite or delete the old `aquagrid_state.json`; public definitions from that file can populate the catalog, but private progress is not automatically moved to IndexedDB. To keep existing progress, download each puzzle's game JSON from the previous release before upgrading and import it in the new browser UI. Keep the old volume as a backup if you need the full legacy timelines.

## Shortcuts

- `Ctrl+Z` / `Ctrl+Y`: Undo / Redo
- `1` or `T`: Tank tool
- `2` or `X`: Mark `X` (drag-paint)
- `3` or `N`: Candidate Note `✓`
- `4` or `L`: Link House ↔ Tank
- `5` or `E`: Erase
- Right-click / drag: Fast toggle `X`
- Click a house edge or `Shift+Arrow` on a focused house: Block / unblock that side
