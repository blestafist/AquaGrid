(() => {
  "use strict";

  const state = {
    view: null,
    tool: "tank", // "tank" | "excluded" | "note" | "link" | "empty"
    hoverCoord: null,
    dragPaint: null, // { mark, coords: Set<string> }
    linkDragSource: null, // { row, col, isHouse }
    verifyOverlay: null, // { wrongTanks: Set, wrongExclusions: Set, wrongLinks: Set }
    hintCoord: null,
    snackbarTimer: null,
    editor: {
      width: 6,
      height: 6,
      colClues: [1, 1, 2, 1, 1, 1],
      rowClues: [1, 0, 2, 1, 2, 1],
      houses: new Set(["0,1", "3,2", "3,4", "4,0", "4,4", "5,2", "5,5"]),
    },
  };

  const HOUSE_SVG = `<svg viewBox="0 0 24 24" width="24" height="24" fill="currentColor" aria-hidden="true">
    <path d="M12 3L3 10.5V20a1 1 0 001 1h5.5v-6h5v6H20a1 1 0 001-1v-9.5L12 3z"/>
  </svg>`;

  const TANK_SVG = `<svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
    <rect x="5" y="5" width="14" height="14" rx="4" fill="currentColor" fill-opacity="0.22"/>
    <path d="M8 9h8M8 13h8" stroke-linecap="round"/>
  </svg>`;

  function keyOf(r, c) {
    return `${r},${c}`;
  }

  function parseKey(k) {
    const [r, c] = k.split(",").map(Number);
    return { row: r, col: c };
  }

  function isOrtho(a, b) {
    return Math.abs(a.row - b.row) + Math.abs(a.col - b.col) === 1;
  }

  function showSnackbar(message) {
    const el = document.getElementById("snackbar");
    el.textContent = message;
    el.classList.remove("hidden");
    if (state.snackbarTimer) clearTimeout(state.snackbarTimer);
    state.snackbarTimer = setTimeout(() => el.classList.add("hidden"), 3400);
  }

  function showStatusBanner(kind, message) {
    const el = document.getElementById("statusBanner");
    el.className = `status-banner ${kind}`;
    el.textContent = message;
    el.classList.remove("hidden");
  }

  function hideStatusBanner() {
    document.getElementById("statusBanner").classList.add("hidden");
  }

  function getWorkspaceId() {
    let ws = localStorage.getItem("aquagrid_workspace_id");
    if (!ws) {
      const rnd =
        typeof crypto !== "undefined" && crypto.randomUUID
          ? crypto.randomUUID().slice(0, 8)
          : Math.random().toString(36).slice(2, 10);
      ws = `ws-${rnd}`;
      localStorage.setItem("aquagrid_workspace_id", ws);
    }
    return ws;
  }

  function setWorkspaceId(ws) {
    const clean = String(ws || "")
      .trim()
      .replace(/[^a-zA-Z0-9_-]/g, "")
      .slice(0, 48);
    if (!clean) return false;
    localStorage.setItem("aquagrid_workspace_id", clean);
    return true;
  }

  async function api(path, options = {}) {
    const resp = await fetch(path, {
      headers: {
        "Content-Type": "application/json",
        "X-AquaGrid-Workspace": getWorkspaceId(),
      },
      ...options,
    });
    const data = await resp.json().catch(() => ({}));
    if (!resp.ok) {
      throw new Error(data.error || `Request failed (${resp.status})`);
    }
    return data;
  }

  async function loadInitial() {
    try {
      const view = await api("/api/state");
      applyView(view);
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  function applyView(view, clearOverlays = true) {
    state.view = view;
    if (clearOverlays) {
      state.verifyOverlay = null;
      state.hintCoord = null;
    }
    renderAll();
  }

  function renderAll() {
    const v = state.view;
    if (!v) return;

    renderTopBar(v);
    renderToolbar(v);
    renderMetaAndStatus(v);
    renderGrid(v);
    renderSidebar(v);
    document.getElementById("llmPromptPreview").textContent = v.llm_prompt;
  }

  function renderTopBar(v) {
    const select = document.getElementById("puzzleSelect");
    select.innerHTML = "";
    for (const s of v.sessions) {
      const opt = document.createElement("option");
      opt.value = s.id;
      const doneMark = s.is_solved ? "✓ " : "";
      opt.textContent = `${doneMark}${s.title} (${s.width}×${s.height}) [${s.tanks_placed}/${s.total_houses}]`;
      if (s.id === v.active_session_id) opt.selected = true;
      select.appendChild(opt);
    }
    document.getElementById("btnDeletePuzzle").disabled = v.sessions.length <= 1;
    document.getElementById("btnWorkspaceChip").textContent = `WS: ${v.workspace_id}`;
    renderPresetsModal(v);
  }

  function renderPresetsModal(v) {
    const pList = document.getElementById("sharedPresetsList");
    if (!pList) return;
    pList.innerHTML = "";
    for (const p of v.shared_presets || []) {
      const item = document.createElement("div");
      item.className = "wt-item";
      const badge = p.is_builtin ? "Built-in" : "Shared";
      item.innerHTML = `
        <div class="wt-top">
          <span class="wt-name">${escapeHtml(p.title)} (${p.width}×${p.height})</span>
          <span class="wt-meta">${p.houses_count} houses · ${badge}</span>
        </div>
        <div class="wt-actions"></div>
      `;
      const actions = item.querySelector(".wt-actions");
      actions.appendChild(
        makeBtn("Open / Play", "md-btn-tonal md-btn-sm", () => startPreset(p.id, false))
      );
      actions.appendChild(
        makeBtn("New Copy", "md-btn-outlined md-btn-sm", () => startPreset(p.id, true))
      );
      if (!p.is_builtin) {
        actions.appendChild(
          makeBtn("Delete", "md-btn-text md-btn-sm", () => deletePreset(p.id))
        );
      }
      pList.appendChild(item);
    }

    const wList = document.getElementById("workspacesList");
    if (!wList) return;
    wList.innerHTML = "";
    for (const w of v.available_workspaces || []) {
      const item = document.createElement("div");
      const isCur = w.id === v.workspace_id;
      item.className = "wt-item" + (isCur ? " active" : "");
      item.innerHTML = `
        <div class="wt-top">
          <span class="wt-name">${escapeHtml(w.id)}</span>
          <span class="wt-meta">${escapeHtml(w.active_title)} (${w.tanks_placed}/${w.total_houses}t) · ${w.sessions_count} puzzle(s)</span>
        </div>
        <div class="wt-actions"></div>
      `;
      const actions = item.querySelector(".wt-actions");
      if (isCur) {
        const badge = document.createElement("span");
        badge.className = "md-chip";
        badge.textContent = "Current workspace";
        actions.appendChild(badge);
      } else {
        actions.appendChild(
          makeBtn("Switch to this", "md-btn-tonal md-btn-sm", () => switchWorkspace(w.id))
        );
      }
      wList.appendChild(item);
    }
  }

  async function startPreset(presetId, fresh) {
    try {
      applyView(
        await api("/api/presets/start", {
          method: "POST",
          body: JSON.stringify({ preset_id: presetId, fresh }),
        })
      );
      document.getElementById("modalPresets").classList.add("hidden");
      showSnackbar(fresh ? "Started fresh copy in your workspace" : "Opened puzzle in your workspace");
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  async function deletePreset(presetId) {
    try {
      applyView(await api(`/api/presets/${encodeURIComponent(presetId)}`, { method: "DELETE" }), false);
      showSnackbar("Shared preset deleted");
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  async function switchWorkspace(wsId) {
    if (!setWorkspaceId(wsId)) {
      showSnackbar("Invalid workspace ID");
      return;
    }
    await loadInitial();
    document.getElementById("modalPresets").classList.add("hidden");
    showSnackbar(`Switched to workspace '${getWorkspaceId()}'`);
  }

  function renderToolbar(v) {
    document.querySelectorAll(".seg-btn").forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.tool === state.tool);
    });
    document.getElementById("btnUndo").disabled = !v.can_undo;
    document.getElementById("btnRedo").disabled = !v.can_redo;
  }

  function renderMetaAndStatus(v) {
    const totalTanks = v.row_tank_counts.reduce((a, b) => a + b, 0);
    document.getElementById("metaTitle").textContent = `${v.puzzle.title} (${v.puzzle.width}×${v.puzzle.height})`;
    document.getElementById("metaProgress").textContent = `Tanks: ${totalTanks} / ${v.puzzle.houses.length}`;
    const activeBranch = v.branches.find((b) => b.id === v.active_branch_id);
    document.getElementById("metaBranch").textContent = `Branch: ${activeBranch ? activeBranch.name : "main"}`;

    if (v.is_solved) {
      showStatusBanner("success", "Solved! Every house is paired 1-to-1 and all clues & spacing rules match.");
    } else if (!state.verifyOverlay && !state.hintCoord) {
      hideStatusBanner();
    }
  }

  function buildHouseSet(v) {
    const set = new Set();
    for (const h of v.puzzle.houses) set.add(keyOf(h.row, h.col));
    return set;
  }

  function getCellMark(v, r, c) {
    return v.board.cells[r * v.puzzle.width + c] || "empty";
  }

  function renderGrid(v) {
    const { width, height } = v.puzzle;
    const cellSize = width > 15 || height > 15 ? 36 : width > 11 || height > 11 ? 40 : 46;
    document.documentElement.style.setProperty("--cell-size", `${cellSize}px`);

    const gridEl = document.getElementById("boardGrid");
    gridEl.style.gridTemplateColumns = `repeat(${width + 1}, var(--cell-size))`;
    gridEl.innerHTML = "";

    const houses = buildHouseSet(v);
    const conflictCells = new Set(
      v.conflict_mode ? v.conflicts.conflict_cells.map((c) => keyOf(c.row, c.col)) : []
    );
    const conflictRows = new Set(v.conflict_mode ? v.conflicts.conflict_rows : []);
    const conflictCols = new Set(v.conflict_mode ? v.conflicts.conflict_cols : []);

    // Corner cell
    const corner = document.createElement("div");
    corner.className = "clue-cell corner";
    gridEl.appendChild(corner);

    // Top column clues
    for (let c = 0; c < width; c++) {
      const clue = document.createElement("div");
      const target = v.puzzle.col_clues[c];
      const placed = v.col_tank_counts[c];
      const isCrossed = v.board.crossed_cols[c];
      clue.className = "clue-cell";
      if (placed === target) clue.classList.add("satisfied");
      if (isCrossed) clue.classList.add("crossed");
      if (conflictCols.has(c)) clue.classList.add("conflict");
      clue.innerHTML = `<span>${target}</span><span class="clue-sub">${placed}/${target}</span>`;
      clue.title = `Column ${c + 1}: ${placed} of ${target} tanks (click to cross off)`;
      clue.addEventListener("click", () => sendAction({ type: "toggle_col_crossed", col: c }));
      gridEl.appendChild(clue);
    }

    // Rows
    for (let r = 0; r < height; r++) {
      const rowClue = document.createElement("div");
      const target = v.puzzle.row_clues[r];
      const placed = v.row_tank_counts[r];
      const isCrossed = v.board.crossed_rows[r];
      rowClue.className = "clue-cell";
      if (placed === target) rowClue.classList.add("satisfied");
      if (isCrossed) rowClue.classList.add("crossed");
      if (conflictRows.has(r)) rowClue.classList.add("conflict");
      rowClue.innerHTML = `<span>${target}</span><span class="clue-sub">${placed}/${target}</span>`;
      rowClue.title = `Row ${r + 1}: ${placed} of ${target} tanks (click to cross off)`;
      rowClue.addEventListener("click", () => sendAction({ type: "toggle_row_crossed", row: r }));
      gridEl.appendChild(rowClue);

      for (let c = 0; c < width; c++) {
        const k = keyOf(r, c);
        const cell = document.createElement("div");
        cell.className = "grid-cell";
        cell.dataset.row = String(r);
        cell.dataset.col = String(c);

        const isHouse = houses.has(k);
        const mark = getCellMark(v, r, c);

        if (isHouse) {
          cell.classList.add("house-cell");
          cell.innerHTML = `<div class="cell-glyph">${HOUSE_SVG}</div>`;
        } else if (mark === "tank") {
          cell.classList.add("tank-cell");
          cell.innerHTML = `<div class="cell-glyph">${TANK_SVG}</div>`;
        } else if (mark === "excluded") {
          cell.classList.add("excluded-cell");
          cell.innerHTML = `<div class="cell-glyph"><span class="x-glyph">✕</span></div>`;
        } else if (mark === "note") {
          cell.classList.add("note-cell");
          cell.innerHTML = `<div class="cell-glyph"><span class="note-glyph">✓</span></div>`;
        }

        if (
          state.hoverCoord &&
          (state.hoverCoord.row === r || state.hoverCoord.col === c)
        ) {
          cell.classList.add("hover-guide");
        }
        if (conflictCells.has(k)) cell.classList.add("conflict-cell");

        if (state.verifyOverlay) {
          if (
            state.verifyOverlay.wrongTanks.has(k) ||
            state.verifyOverlay.wrongExclusions.has(k) ||
            state.verifyOverlay.wrongLinks.has(k)
          ) {
            cell.classList.add("verify-wrong");
          }
        }
        if (state.hintCoord && state.hintCoord === k) {
          cell.classList.add("hint-highlight");
        }
        if (
          state.linkDragSource &&
          state.linkDragSource.row === r &&
          state.linkDragSource.col === c
        ) {
          cell.classList.add("link-source");
        }

        gridEl.appendChild(cell);
      }
    }

    requestAnimationFrame(() => renderLinks(v));
  }

  function renderLinks(v) {
    const svg = document.getElementById("linkOverlay");
    const container = document.getElementById("boardContainer");
    const cRect = container.getBoundingClientRect();
    svg.setAttribute("viewBox", `0 0 ${cRect.width} ${cRect.height}`);
    svg.innerHTML = "";

    const links = v.board.links || {};
    // BoardState.links serializes BTreeMap<Coord, Coord>; in JSON keys may be objects or strings depending on serde.
    // Wait: serde_json serializes BTreeMap<Coord, Coord> as map or wait — Coord is a struct!
    // Let's handle both entries array or object keys safely.
    const pairs = normalizeLinkEntries(links);

    for (const [tank, house] of pairs) {
      const tEl = document.querySelector(`.grid-cell[data-row="${tank.row}"][data-col="${tank.col}"]`);
      const hEl = document.querySelector(`.grid-cell[data-row="${house.row}"][data-col="${house.col}"]`);
      if (!tEl || !hEl) continue;

      const tRect = tEl.getBoundingClientRect();
      const hRect = hEl.getBoundingClientRect();
      const x1 = tRect.left - cRect.left + tRect.width / 2;
      const y1 = tRect.top - cRect.top + tRect.height / 2;
      const x2 = hRect.left - cRect.left + hRect.width / 2;
      const y2 = hRect.top - cRect.top + hRect.height / 2;

      const line = document.createElementNS("http://www.w3.org/2000/svg", "line");
      line.setAttribute("x1", x1.toFixed(1));
      line.setAttribute("y1", y1.toFixed(1));
      line.setAttribute("x2", x2.toFixed(1));
      line.setAttribute("y2", y2.toFixed(1));
      line.setAttribute("stroke", "var(--md-primary)");
      line.setAttribute("stroke-width", "4");
      line.setAttribute("stroke-linecap", "round");
      line.setAttribute("stroke-opacity", "0.78");
      svg.appendChild(line);
    }
  }

  function normalizeLinkEntries(links) {
    if (!Array.isArray(links)) return [];
    return links.map((entry) => [entry.tank, entry.house]);
  }

  function renderSidebar(v) {
    document.getElementById("toggleConflict").checked = v.conflict_mode;
    document.getElementById("toggleLazy").checked = v.lazy_mode;

    const conflictBox = document.getElementById("conflictBox");
    if (v.conflict_mode && v.conflicts.has_conflicts) {
      conflictBox.classList.remove("hidden");
      const listHtml = v.conflicts.messages
        .slice(0, 6)
        .map((m) => `<li>${escapeHtml(m)}</li>`)
        .join("");
      const extra = v.conflicts.messages.length > 6 ? `<li>…and ${v.conflicts.messages.length - 6} more</li>` : "";
      conflictBox.innerHTML = `<strong>${v.conflicts.messages.length} conflict(s) detected:</strong><ul>${listHtml}${extra}</ul>`;
    } else {
      conflictBox.classList.add("hidden");
      conflictBox.innerHTML = "";
    }

    const activeBranch = v.branches.find((b) => b.id === v.active_branch_id);
    document.getElementById("stepBadge").textContent = activeBranch
      ? `Step ${activeBranch.cursor} / ${activeBranch.total_steps - 1}`
      : "Step 0";

    // Branches list
    const bList = document.getElementById("branchesList");
    bList.innerHTML = "";
    for (const b of v.branches) {
      const item = document.createElement("div");
      item.className = "wt-item" + (b.id === v.active_branch_id ? " active" : "");

      const parentInfo = b.parent_branch_id
        ? ` · from ${findBranchName(v, b.parent_branch_id)} @ ${b.parent_step_index}`
        : "";
      item.innerHTML = `
        <div class="wt-top">
          <span class="wt-name">${escapeHtml(b.name)}</span>
          <span class="wt-meta">step ${b.cursor}/${b.total_steps - 1}${escapeHtml(parentInfo)}</span>
        </div>
        <div class="wt-actions"></div>
      `;
      const actions = item.querySelector(".wt-actions");

      if (b.id !== v.active_branch_id) {
        const swBtn = makeBtn("Switch", "md-btn-tonal md-btn-sm", () => switchBranch(b.id));
        actions.appendChild(swBtn);
      } else {
        const curBadge = document.createElement("span");
        curBadge.className = "md-chip";
        curBadge.textContent = "Active worktree";
        actions.appendChild(curBadge);
      }

      if (b.id !== "main" && v.branches.length > 1) {
        const delBtn = makeBtn("Delete", "md-btn-text md-btn-sm", () => deleteBranch(b.id));
        actions.appendChild(delBtn);
      }
      bList.appendChild(item);
    }

    // Checkpoints list
    const cpList = document.getElementById("checkpointsList");
    cpList.innerHTML = "";
    if (v.checkpoints.length === 0) {
      cpList.innerHTML = `<div class="muted-text">No checkpoints yet. Save one before trying a guess.</div>`;
    } else {
      for (const cp of v.checkpoints) {
        const item = document.createElement("div");
        item.className = "wt-item";
        item.innerHTML = `
          <div class="wt-top">
            <span class="wt-name">${escapeHtml(cp.name)}</span>
            <span class="wt-meta">${escapeHtml(findBranchName(v, cp.branch_id))} @ ${cp.step_index} · ${cp.tanks_count} tanks</span>
          </div>
          <div class="wt-actions"></div>
        `;
        const actions = item.querySelector(".wt-actions");
        actions.appendChild(
          makeBtn("Rollback", "md-btn-tonal md-btn-sm", () => restoreCheckpoint(cp.id, false))
        );
        actions.appendChild(
          makeBtn("Fork Worktree", "md-btn-outlined md-btn-sm", () => restoreCheckpoint(cp.id, true))
        );
        actions.appendChild(
          makeBtn("✕", "md-btn-text md-btn-sm", () => deleteCheckpoint(cp.id))
        );
        cpList.appendChild(item);
      }
    }

    // Timeline list
    const tl = document.getElementById("timelineList");
    tl.innerHTML = "";
    if (activeBranch) {
      for (const step of activeBranch.steps) {
        const row = document.createElement("button");
        row.className = "step-row" + (step.index === activeBranch.cursor ? " current" : "");
        row.innerHTML = `<span>#${step.index} ${escapeHtml(step.description)}</span><span>${step.tanks_count}t</span>`;
        row.addEventListener("click", () => jumpToStep(step.index));
        tl.appendChild(row);
      }
    }
  }

  function findBranchName(v, id) {
    const b = v.branches.find((x) => x.id === id);
    return b ? b.name : id;
  }

  function makeBtn(label, cls, onClick) {
    const btn = document.createElement("button");
    btn.className = `md-btn ${cls}`;
    btn.textContent = label;
    btn.addEventListener("click", onClick);
    return btn;
  }

  function escapeHtml(s) {
    return String(s)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  async function sendAction(action) {
    try {
      const view = await api("/api/action", {
        method: "POST",
        body: JSON.stringify(action),
      });
      applyView(view);
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  async function undoMove() {
    try {
      applyView(await api("/api/undo", { method: "POST" }));
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  async function redoMove() {
    try {
      applyView(await api("/api/redo", { method: "POST" }));
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  async function jumpToStep(stepIndex) {
    try {
      applyView(
        await api("/api/jump", {
          method: "POST",
          body: JSON.stringify({ step_index: stepIndex }),
        })
      );
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  async function switchBranch(branchId) {
    try {
      applyView(
        await api("/api/branches/switch", {
          method: "POST",
          body: JSON.stringify({ branch_id: branchId }),
        })
      );
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  async function deleteBranch(branchId) {
    try {
      applyView(await api(`/api/branches/${encodeURIComponent(branchId)}`, { method: "DELETE" }));
      showSnackbar("Worktree deleted");
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  async function restoreCheckpoint(id, asNewBranch) {
    try {
      const nameInput = document.getElementById("inputCheckpointName").value.trim();
      applyView(
        await api(`/api/checkpoints/${encodeURIComponent(id)}/restore`, {
          method: "POST",
          body: JSON.stringify({
            as_new_branch: asNewBranch,
            branch_name: asNewBranch && nameInput ? nameInput : null,
          }),
        })
      );
      if (asNewBranch) {
        document.getElementById("inputCheckpointName").value = "";
        showSnackbar("Forked new worktree from checkpoint");
      } else {
        showSnackbar("Rolled back to checkpoint");
      }
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  async function deleteCheckpoint(id) {
    try {
      applyView(await api(`/api/checkpoints/${encodeURIComponent(id)}`, { method: "DELETE" }));
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  // Board Pointer / Drag Interactions
  function setupBoardInteractions() {
    const grid = document.getElementById("boardGrid");

    grid.addEventListener("contextmenu", (e) => e.preventDefault());

    grid.addEventListener("pointerdown", (e) => {
      const cellEl = e.target.closest(".grid-cell");
      if (!cellEl || !state.view) return;
      const r = Number(cellEl.dataset.row);
      const c = Number(cellEl.dataset.col);
      const v = state.view;
      const houses = buildHouseSet(v);
      const isHouse = houses.has(keyOf(r, c));
      const mark = getCellMark(v, r, c);

      // Right click -> fast drag-paint Excluded / Empty
      if (e.button === 2) {
        if (isHouse) return;
        const targetMark = mark === "excluded" ? "empty" : "excluded";
        state.dragPaint = { mark: targetMark, coords: new Set([keyOf(r, c)]) };
        previewCellPaint(cellEl, targetMark);
        return;
      }

      if (e.button !== 0) return;

      // Link drag from House or Tank
      if (state.tool === "link" || isHouse) {
        if (isHouse || mark === "tank") {
          state.linkDragSource = { row: r, col: c, isHouse };
          renderGrid(v);
        }
        return;
      }

      if (state.tool === "tank") {
        const nextMark = mark === "tank" ? "empty" : "tank";
        sendAction({ type: "set_cell", coord: { row: r, col: c }, mark: nextMark });
        return;
      }

      // Drag-paint tools: excluded, note, empty
      let targetMark = state.tool;
      if (state.tool === "excluded" && mark === "excluded") targetMark = "empty";
      if (state.tool === "note" && mark === "note") targetMark = "empty";
      state.dragPaint = { mark: targetMark, coords: new Set([keyOf(r, c)]) };
      previewCellPaint(cellEl, targetMark);
    });

    grid.addEventListener("pointermove", (e) => {
      const cellEl = e.target.closest(".grid-cell");
      if (!cellEl || !state.view) return;
      const r = Number(cellEl.dataset.row);
      const c = Number(cellEl.dataset.col);

      if (
        !state.hoverCoord ||
        state.hoverCoord.row !== r ||
        state.hoverCoord.col !== c
      ) {
        state.hoverCoord = { row: r, col: c };
        updateHoverGuide(r, c);
      }

      if (state.dragPaint) {
        const houses = buildHouseSet(state.view);
        const k = keyOf(r, c);
        if (!houses.has(k) && !state.dragPaint.coords.has(k)) {
          state.dragPaint.coords.add(k);
          previewCellPaint(cellEl, state.dragPaint.mark);
        }
      }
    });

    grid.addEventListener("pointerleave", () => {
      state.hoverCoord = null;
      updateHoverGuide(-1, -1);
    });

    window.addEventListener("pointerup", (e) => {
      if (state.dragPaint) {
        const coords = Array.from(state.dragPaint.coords).map(parseKey);
        const mark = state.dragPaint.mark;
        state.dragPaint = null;
        if (coords.length === 1) {
          sendAction({ type: "set_cell", coord: coords[0], mark });
        } else if (coords.length > 1) {
          sendAction({ type: "paint_cells", coords, mark });
        }
      }

      if (state.linkDragSource && state.view) {
        const src = state.linkDragSource;
        state.linkDragSource = null;
        const targetEl = document.elementFromPoint(e.clientX, e.clientY)?.closest(".grid-cell");
        if (targetEl) {
          const dst = { row: Number(targetEl.dataset.row), col: Number(targetEl.dataset.col) };
          const houses = buildHouseSet(state.view);
          if (src.row === dst.row && src.col === dst.col && !src.isHouse) {
            // Clicking same tank in Link mode clears its link
            sendAction({ type: "set_link", tank: { row: src.row, col: src.col }, house: null });
            return;
          }
          if (isOrtho(src, dst)) {
            const dstIsHouse = houses.has(keyOf(dst.row, dst.col));
            if (src.isHouse && !dstIsHouse) {
              // If user dragged House -> empty cell, place tank and link!
              const dstMark = getCellMark(state.view, dst.row, dst.col);
              if (dstMark !== "tank") {
                sendAction({ type: "set_cell", coord: dst, mark: "tank" }).then(() =>
                  sendAction({ type: "set_link", tank: dst, house: { row: src.row, col: src.col } })
                );
              } else {
                sendAction({ type: "set_link", tank: dst, house: { row: src.row, col: src.col } });
              }
              return;
            }
            if (!src.isHouse && dstIsHouse) {
              sendAction({ type: "set_link", tank: { row: src.row, col: src.col }, house: dst });
              return;
            }
          }
        }
        renderGrid(state.view);
      }
    });
  }

  function updateHoverGuide(row, col) {
    document.querySelectorAll(".grid-cell").forEach((el) => {
      const r = Number(el.dataset.row);
      const c = Number(el.dataset.col);
      el.classList.toggle("hover-guide", row >= 0 && (r === row || c === col));
    });
  }

  function previewCellPaint(cellEl, mark) {
    cellEl.classList.remove("tank-cell", "excluded-cell", "note-cell");
    if (mark === "excluded") {
      cellEl.classList.add("excluded-cell");
      cellEl.innerHTML = `<div class="cell-glyph"><span class="x-glyph">✕</span></div>`;
    } else if (mark === "note") {
      cellEl.classList.add("note-cell");
      cellEl.innerHTML = `<div class="cell-glyph"><span class="note-glyph">✓</span></div>`;
    } else if (mark === "empty") {
      cellEl.innerHTML = "";
    }
  }

  // Editor Modal Logic
  function renderEditorGrid() {
    const ed = state.editor;
    const grid = document.getElementById("editorGrid");
    grid.style.gridTemplateColumns = `repeat(${ed.width + 1}, 40px)`;
    grid.innerHTML = "";

    const corner = document.createElement("div");
    grid.appendChild(corner);

    for (let c = 0; c < ed.width; c++) {
      const inp = document.createElement("input");
      inp.type = "number";
      inp.min = "0";
      inp.max = String(ed.height);
      inp.className = "ed-clue-input";
      inp.value = String(ed.colClues[c] ?? 0);
      inp.addEventListener("input", () => {
        ed.colClues[c] = Math.max(0, Number(inp.value) || 0);
        updateEditorBalance();
      });
      grid.appendChild(inp);
    }

    for (let r = 0; r < ed.height; r++) {
      const inp = document.createElement("input");
      inp.type = "number";
      inp.min = "0";
      inp.max = String(ed.width);
      inp.className = "ed-clue-input";
      inp.value = String(ed.rowClues[r] ?? 0);
      inp.addEventListener("input", () => {
        ed.rowClues[r] = Math.max(0, Number(inp.value) || 0);
        updateEditorBalance();
      });
      grid.appendChild(inp);

      for (let c = 0; c < ed.width; c++) {
        const k = keyOf(r, c);
        const btn = document.createElement("button");
        btn.type = "button";
        const isHouse = ed.houses.has(k);
        btn.className = "ed-cell-btn" + (isHouse ? " house" : "");
        btn.innerHTML = isHouse ? HOUSE_SVG : "";
        btn.addEventListener("click", () => {
          if (ed.houses.has(k)) ed.houses.delete(k);
          else ed.houses.add(k);
          renderEditorGrid();
        });
        grid.appendChild(btn);
      }
    }

    updateEditorBalance();
  }

  function updateEditorBalance() {
    const ed = state.editor;
    const rSum = ed.rowClues.reduce((a, b) => a + b, 0);
    const cSum = ed.colClues.reduce((a, b) => a + b, 0);
    const hCount = ed.houses.size;
    const chip = document.getElementById("edBalanceChip");
    chip.textContent = `Row sum: ${rSum} · Col sum: ${cSum} · Houses: ${hCount}`;
    chip.classList.toggle("md-chip-primary", rSum === cSum && rSum === hCount && hCount > 0);
  }

  function setupControls() {
    // Segmented tool buttons
    document.querySelectorAll(".seg-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        state.tool = btn.dataset.tool;
        if (state.view) renderToolbar(state.view);
      });
    });

    // Top bar controls
    document.getElementById("puzzleSelect").addEventListener("change", async (e) => {
      try {
        applyView(
          await api("/api/sessions/select", {
            method: "POST",
            body: JSON.stringify({ session_id: e.target.value }),
          })
        );
      } catch (err) {
        showSnackbar(err.message);
      }
    });

    document.getElementById("btnDeletePuzzle").addEventListener("click", async () => {
      if (!state.view) return;
      try {
        applyView(
          await api(`/api/sessions/${encodeURIComponent(state.view.active_session_id)}`, {
            method: "DELETE",
          })
        );
        showSnackbar("Puzzle deleted");
      } catch (err) {
        showSnackbar(err.message);
      }
    });

    document.getElementById("btnThemeToggle").addEventListener("click", () => {
      const root = document.documentElement;
      const next = root.getAttribute("data-theme") === "dark" ? "light" : "dark";
      root.setAttribute("data-theme", next);
      localStorage.setItem("aquagrid_theme", next);
    });

    const savedTheme = localStorage.getItem("aquagrid_theme");
    if (savedTheme === "dark" || savedTheme === "light") {
      document.documentElement.setAttribute("data-theme", savedTheme);
    }

    // History & Reset
    document.getElementById("btnUndo").addEventListener("click", undoMove);
    document.getElementById("btnRedo").addEventListener("click", redoMove);
    document.getElementById("btnReset").addEventListener("click", () =>
      sendAction({ type: "reset_board" })
    );

    // Switches
    document.getElementById("toggleConflict").addEventListener("change", async (e) => {
      try {
        applyView(
          await api("/api/modes", {
            method: "POST",
            body: JSON.stringify({ conflict_mode: e.target.checked }),
          }),
          false
        );
      } catch (err) {
        showSnackbar(err.message);
      }
    });

    document.getElementById("toggleLazy").addEventListener("change", async (e) => {
      try {
        applyView(
          await api("/api/modes", {
            method: "POST",
            body: JSON.stringify({ lazy_mode: e.target.checked }),
          })
        );
      } catch (err) {
        showSnackbar(err.message);
      }
    });

    // Solver & Assist
    document.getElementById("btnAutoX").addEventListener("click", () =>
      sendAction({ type: "apply_lazy_auto_x" })
    );

    document.getElementById("btnVerify").addEventListener("click", async () => {
      try {
        const rep = await api("/api/verify", { method: "POST" });
        state.verifyOverlay = {
          wrongTanks: new Set(rep.wrong_tanks.map((c) => keyOf(c.row, c.col))),
          wrongExclusions: new Set(rep.wrong_exclusions.map((c) => keyOf(c.row, c.col))),
          wrongLinks: new Set(rep.wrong_links.map((c) => keyOf(c.row, c.col))),
        };
        if (rep.is_solved) {
          showStatusBanner("success", rep.summary);
        } else if (rep.is_solvable_from_here) {
          showStatusBanner("info", rep.summary);
        } else {
          showStatusBanner("warning", rep.summary);
        }
        renderGrid(state.view);
      } catch (err) {
        showSnackbar(err.message);
      }
    });

    document.getElementById("btnHint").addEventListener("click", async () => {
      try {
        const hint = await api("/api/hint", { method: "POST" });
        if (hint.found && hint.action && hint.action.kind === "place_tank") {
          const { coord, house } = hint.action;
          await sendAction({ type: "set_cell", coord, mark: "tank" });
          await sendAction({ type: "set_link", tank: coord, house });
          state.hintCoord = keyOf(coord.row, coord.col);
          showStatusBanner("info", hint.message);
          renderGrid(state.view);
        } else {
          showStatusBanner("warning", hint.message);
        }
      } catch (err) {
        showSnackbar(err.message);
      }
    });

    document.getElementById("btnSolve").addEventListener("click", async () => {
      try {
        let resp = await api("/api/solve", {
          method: "POST",
          body: JSON.stringify({ from_blank: false }),
        });
        if (!resp.solved) {
          resp = await api("/api/solve", {
            method: "POST",
            body: JSON.stringify({ from_blank: true }),
          });
        }
        applyView(resp.view);
        showStatusBanner(resp.solved ? "success" : "warning", resp.message);
      } catch (err) {
        showSnackbar(err.message);
      }
    });

    // Checkpoints & Worktrees
    document.getElementById("btnSaveCheckpoint").addEventListener("click", async () => {
      const nameEl = document.getElementById("inputCheckpointName");
      try {
        applyView(
          await api("/api/checkpoints", {
            method: "POST",
            body: JSON.stringify({ name: nameEl.value.trim() || null, note: null }),
          }),
          false
        );
        nameEl.value = "";
        showSnackbar("Checkpoint saved");
      } catch (err) {
        showSnackbar(err.message);
      }
    });

    document.getElementById("btnForkBranch").addEventListener("click", async () => {
      const nameEl = document.getElementById("inputCheckpointName");
      try {
        applyView(
          await api("/api/branches/fork", {
            method: "POST",
            body: JSON.stringify({
              name: nameEl.value.trim() || null,
              from_branch_id: null,
              from_step: null,
            }),
          }),
          false
        );
        nameEl.value = "";
        showSnackbar("Created and switched to new worktree");
      } catch (err) {
        showSnackbar(err.message);
      }
    });

    // Modals close
    document.querySelectorAll("[data-close]").forEach((btn) => {
      btn.addEventListener("click", () => {
        document.getElementById(btn.dataset.close).classList.add("hidden");
      });
    });

    function downloadJsonFile(filename, text) {
      const blob = new Blob([text], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = filename;
      document.body.appendChild(a);
      a.click();
      a.remove();
      URL.revokeObjectURL(url);
    }

    async function downloadCurrentSave() {
      try {
        const res = await api("/api/export/game");
        downloadJsonFile(res.filename, res.json);
        showSnackbar(`Saved game to ${res.filename}`);
      } catch (err) {
        showSnackbar(err.message);
      }
    }

    document.getElementById("btnSaveGameTop").addEventListener("click", downloadCurrentSave);
    document.getElementById("btnDownloadSave").addEventListener("click", downloadCurrentSave);

    document.getElementById("btnCopySave").addEventListener("click", async () => {
      try {
        const res = await api("/api/export/game");
        document.getElementById("textareaImportJson").value = res.json;
        await navigator.clipboard.writeText(res.json).catch(() => {});
        showSnackbar("Saved game JSON copied");
      } catch (err) {
        showSnackbar(err.message);
      }
    });

    // Import Modal
    document.getElementById("btnOpenImport").addEventListener("click", () => {
      document.getElementById("importErrorBox").classList.add("hidden");
      document.getElementById("modalImport").classList.remove("hidden");
    });

    document.getElementById("btnCopyPrompt").addEventListener("click", async () => {
      if (!state.view) return;
      try {
        await navigator.clipboard.writeText(state.view.llm_prompt);
        showSnackbar("LLM prompt copied to clipboard");
      } catch {
        showSnackbar("Clipboard unavailable — copy from the preview box below");
      }
    });

    document.getElementById("btnExportCurrent").addEventListener("click", async () => {
      try {
        const res = await api("/api/export");
        document.getElementById("textareaImportJson").value = res.json;
        await navigator.clipboard.writeText(res.json).catch(() => {});
        showSnackbar("Blank puzzle JSON copied");
      } catch (err) {
        showSnackbar(err.message);
      }
    });

    document.getElementById("fileImportJson").addEventListener("change", (e) => {
      const file = e.target.files?.[0];
      if (!file) return;
      const reader = new FileReader();
      reader.onload = () => {
        document.getElementById("textareaImportJson").value = String(reader.result || "");
      };
      reader.readAsText(file);
    });

    document.getElementById("btnSubmitImport").addEventListener("click", async () => {
      const raw = document.getElementById("textareaImportJson").value;
      const errBox = document.getElementById("importErrorBox");
      errBox.classList.add("hidden");
      try {
        const res = await api("/api/import", {
          method: "POST",
          body: JSON.stringify({
            json: raw,
            share_as_preset: document.getElementById("chkImportSharePreset").checked,
          }),
        });
        document.getElementById("modalImport").classList.add("hidden");
        applyView(res.view);
        if (res.kind === "game") {
          showSnackbar("Saved game restored (branches & checkpoints loaded)!");
        } else if (res.warnings.length > 0) {
          showStatusBanner("warning", res.warnings.join(" "));
        } else {
          showSnackbar("Puzzle imported and verified uniquely solvable!");
        }
      } catch (err) {
        errBox.textContent = err.message;
        errBox.classList.remove("hidden");
      }
    });

    // Editor Modal
    document.getElementById("btnOpenEditor").addEventListener("click", () => {
      document.getElementById("editorErrorBox").classList.add("hidden");
      renderEditorGrid();
      document.getElementById("modalEditor").classList.remove("hidden");
    });

    document.getElementById("btnEdResize").addEventListener("click", () => {
      const w = Math.min(30, Math.max(2, Number(document.getElementById("edWidth").value) || 6));
      const h = Math.min(30, Math.max(2, Number(document.getElementById("edHeight").value) || 6));
      const ed = state.editor;
      ed.width = w;
      ed.height = h;
      ed.colClues = Array.from({ length: w }, (_, i) => ed.colClues[i] ?? 0);
      ed.rowClues = Array.from({ length: h }, (_, i) => ed.rowClues[i] ?? 0);
      ed.houses = new Set(
        Array.from(ed.houses).filter((k) => {
          const { row, col } = parseKey(k);
          return row < h && col < w;
        })
      );
      renderEditorGrid();
    });

    document.getElementById("btnSubmitEditor").addEventListener("click", async () => {
      const errBox = document.getElementById("editorErrorBox");
      errBox.classList.add("hidden");
      const ed = state.editor;
      const payload = {
        title: document.getElementById("edTitle").value.trim(),
        width: ed.width,
        height: ed.height,
        col_clues: ed.colClues,
        row_clues: ed.rowClues,
        houses: Array.from(ed.houses).map(parseKey),
        share_as_preset: document.getElementById("chkEditorSharePreset").checked,
      };
      try {
        const res = await api("/api/editor/create", {
          method: "POST",
          body: JSON.stringify(payload),
        });
        document.getElementById("modalEditor").classList.add("hidden");
        applyView(res.view);
        if (res.warnings.length > 0) {
          showStatusBanner("warning", res.warnings.join(" "));
        } else {
          showSnackbar("Custom puzzle created!");
        }
      } catch (err) {
        errBox.textContent = err.message;
        errBox.classList.remove("hidden");
      }
    });

    // Shared Presets & Workspaces Modal
    const openPresetsModal = () => {
      document.getElementById("modalPresets").classList.remove("hidden");
    };
    document.getElementById("btnOpenPresets").addEventListener("click", openPresetsModal);
    document.getElementById("btnWorkspaceChip").addEventListener("click", openPresetsModal);

    document.getElementById("btnPublishCurrent").addEventListener("click", async () => {
      try {
        applyView(await api("/api/presets/publish", { method: "POST" }), false);
        showSnackbar("Published active puzzle to Shared Presets");
      } catch (err) {
        showSnackbar(err.message);
      }
    });

    document.getElementById("btnSwitchWorkspace").addEventListener("click", () => {
      const val = document.getElementById("inputWorkspaceId").value;
      switchWorkspace(val);
    });

    document.getElementById("btnNewWorkspace").addEventListener("click", () => {
      const rnd =
        typeof crypto !== "undefined" && crypto.randomUUID
          ? crypto.randomUUID().slice(0, 8)
          : Math.random().toString(36).slice(2, 10);
      switchWorkspace(`ws-${rnd}`);
    });

    // Keyboard Shortcuts
    window.addEventListener("keydown", (e) => {
      if (e.target.matches("input, textarea, select")) return;
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        if (e.shiftKey) redoMove();
        else undoMove();
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "y") {
        e.preventDefault();
        redoMove();
        return;
      }
      const keyMap = {
        "1": "tank",
        t: "tank",
        "2": "excluded",
        x: "excluded",
        "3": "note",
        n: "note",
        "4": "link",
        l: "link",
        "5": "empty",
        e: "empty",
      };
      const tool = keyMap[e.key.toLowerCase()];
      if (tool) {
        state.tool = tool;
        if (state.view) renderToolbar(state.view);
      }
    });

    window.addEventListener("resize", () => {
      if (state.view) renderLinks(state.view);
    });
  }

  setupBoardInteractions();
  setupControls();
  loadInitial();
})();
