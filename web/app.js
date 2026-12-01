(() => {
  "use strict";

  const { t, apply: applyLanguage } = window.aquaI18n;
  const storage = window.aquaStorage;
  let localProgress = null;
  let requestQueue = Promise.resolve();
  const toolHints = {
    tank: "Select a cell to place or remove a tank.",
    excluded: "Mark cells that cannot hold a tank.",
    note: "Mark cells that might hold a tank.",
    link: "Select a house, then select an adjacent cell.",
    empty: "Select cells to clear their marks.",
  };

  const state = {
    view: null,
    tool: "tank", // "tank" | "excluded" | "note" | "link" | "empty"
    hoverCoord: null,
    dragPaint: null, // { mark, coords: Set<string> }
    linkDragSource: null, // { row, col, isHouse }
    linkStart: null, // selected house or tank for click, touch and keyboard linking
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
    generator: {
      difficulty: "medium",
      width: 10,
      height: 10,
      busy: false,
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
    el.textContent = t(message);
    el.classList.remove("hidden");
    if (state.snackbarTimer) clearTimeout(state.snackbarTimer);
    state.snackbarTimer = setTimeout(() => el.classList.add("hidden"), 3400);
  }

  function showStatusBanner(kind, message) {
    const el = document.getElementById("statusBanner");
    el.className = `status-banner ${kind}`;
    el.textContent = t(message);
  }

  function hideStatusBanner() {
    document.getElementById("statusBanner").textContent = "";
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

  function cleanWorkspaceId(ws) {
    const clean = String(ws || "")
      .trim()
      .replace(/[^a-zA-Z0-9_-]/g, "")
      .slice(0, 48);
    return clean;
  }

  async function readResponse(resp) {
    const data = await resp.json().catch(() => ({}));
    if (!resp.ok) {
      throw new Error(data.error || t("Request failed ({status})", { status: resp.status }));
    }
    return data;
  }

  function enqueue(task) {
    const pending = requestQueue.then(task);
    requestQueue = pending.catch(() => {});
    return pending;
  }

  async function requestLocal(progress, path, { method = "GET", body } = {}) {
    const { data, workspace } = await readResponse(await fetch("/api/local", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ path, method, body: body === undefined ? null : JSON.parse(body), workspace_id: progress.id, workspace: progress.snapshot }),
      cache: "no-store",
    }));
    const view = data?.view || data;
    if (workspace != null && (progress.snapshot == null || (method !== "GET" && view?.puzzle && Array.isArray(view.sessions)))) {
      await storage.save(progress.id, workspace, progress.revision);
      progress.snapshot = workspace;
      progress.revision++;
    }
    if (view?.puzzle && Array.isArray(view.sessions)) view.workspace_id = progress.id;
    return data;
  }

  function api(path, options = {}) {
    const id = getWorkspaceId();
    return enqueue(() => {
      if (!localProgress || localProgress.id !== id) throw new Error(t("Open a workspace before continuing."));
      return requestLocal(localProgress, path, options);
    });
  }

  function openWorkspace(id) {
    return enqueue(async () => {
      const saved = await storage.get(id);
      const progress = { id, snapshot: saved?.snapshot ?? null, revision: saved?.revision ?? 0 };
      const view = await requestLocal(progress, "/api/state");
      localStorage.setItem("aquagrid_workspace_id", id);
      localProgress = progress;
      applyView(view);
    });
  }

  async function loadInitial() {
    try {
      await openWorkspace(getWorkspaceId());
    } catch (err) {
      showStatusBanner("warning", err.message);
    }
  }

  function applyView(view, clearOverlays = true) {
    state.view = view;
    if (clearOverlays) {
      state.verifyOverlay = null;
      state.hintCoord = null;
      state.linkStart = null;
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
    const list = document.getElementById("localPuzzlesList");
    list.replaceChildren();
    for (const s of v.sessions) {
      const active = s.id === v.active_session_id;
      const item = libraryEntry(s, `${s.width} × ${s.height} · ${s.tanks_placed}/${s.total_houses} · ${t(s.is_solved ? "Solved" : "In progress")}`);
      item.classList.toggle("active", active);
      item.lastElementChild.append(makeBtn(active ? "Resume" : "Open", "md-btn-tonal", () => selectPuzzle(s.id)));
      list.append(item);
    }
    document.getElementById("btnDeletePuzzle").disabled = v.sessions.length <= 1;
    document.getElementById("workspaceName").textContent = `${t("Current workspace")}: ${v.workspace_id}`;
    renderPresetsModal(v);
  }

  function renderPresetsModal(v) {
    renderCatalog(v);
    const wList = document.getElementById("workspacesList");
    storage.keys().then((ids) => {
      if (state.view !== v) return;
      wList.replaceChildren(...ids.filter((id) => id !== v.workspace_id).map((id) => {
        const item = document.createElement("div");
        item.className = "wt-item wt-top";
        const label = document.createElement("span");
        label.className = "wt-name";
        label.textContent = id;
        item.append(label, makeBtn("Switch", "md-btn-tonal md-btn-sm", () => switchWorkspace(id)));
        return item;
      }));
    }).catch((err) => showSnackbar(err.message));
  }

  function libraryEntry(puzzle, description) {
    const item = document.createElement("article");
    item.className = "catalog-entry";
    item.innerHTML = '<div><h3></h3><p class="muted-text"></p></div><div class="wt-actions"></div>';
    item.querySelector("h3").textContent = puzzle.title;
    item.querySelector("p").textContent = description;
    return item;
  }

  function renderCatalog(v) {
    const pList = document.getElementById("sharedPresetsList");
    const query = document.getElementById("presetSearch").value.trim().toLocaleLowerCase();
    const puzzles = (v.shared_presets || []).filter((p) => p.title.toLocaleLowerCase().includes(query));
    pList.replaceChildren();
    if (!puzzles.length) {
      const message = document.createElement("p");
      message.className = "muted-text";
      message.textContent = t(query ? "No puzzles match your search." : "No shared presets yet.");
      pList.append(message);
    }
    for (const p of puzzles) {
      const badge = p.is_builtin ? t("Built-in") : t("Shared");
      const item = libraryEntry(p, `${p.width} × ${p.height} · ${t("Houses: {count}", { count: p.houses_count })} · ${badge}`);
      item.lastElementChild.append(
        makeBtn("Add & play", "md-btn-tonal", () => startPreset(p.id)),
        makeBtn("Download puzzle", "md-btn-text", () => downloadPreset(p.id)),
      );
      pList.append(item);
    }
  }

  async function selectPuzzle(id) {
    try {
      if (state.view?.active_session_id !== id) {
        applyView(await api("/api/sessions/select", {
          method: "POST",
          body: JSON.stringify({ session_id: id }),
        }));
      }
      document.getElementById("modalPresets").close();
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  async function startPreset(presetId) {
    try {
      applyView(
        await api("/api/presets/start", {
          method: "POST",
          body: JSON.stringify({ preset_id: presetId, fresh: false }),
        })
      );
      document.getElementById("modalPresets").close();
      showSnackbar("Opened puzzle in your workspace");
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  async function downloadPreset(presetId) {
    try {
      const { filename, json } = await readResponse(await fetch(`/api/presets/${encodeURIComponent(presetId)}`));
      downloadJsonFile(filename, json);
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  async function switchWorkspace(wsId) {
    const id = cleanWorkspaceId(wsId);
    if (!id) {
      showSnackbar("Invalid workspace ID");
      return;
    }
    try {
      await openWorkspace(id);
      document.getElementById("modalPresets").close();
      showSnackbar(t("Switched to workspace {name}", { name: id }));
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  function renderToolbar(v) {
    document.querySelectorAll(".seg-btn").forEach((btn) => {
      const active = btn.dataset.tool === state.tool;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-pressed", String(active));
    });
    document.getElementById("boardHint").textContent = t(state.linkStart ? "Select an adjacent cell to finish the link, or press Escape to cancel." : toolHints[state.tool]);
    document.getElementById("btnUndo").disabled = !v?.can_undo;
    document.getElementById("btnRedo").disabled = !v?.can_redo;
  }

  function chooseTool(tool) {
    state.tool = tool;
    state.linkStart = null;
    document.querySelector(".link-source")?.classList.remove("link-source");
    renderToolbar(state.view);
  }

  function renderMetaAndStatus(v) {
    const totalTanks = v.row_tank_counts.reduce((a, b) => a + b, 0);
    document.getElementById("metaTitle").textContent = v.puzzle.title;
    document.getElementById("metaSize").textContent = `${v.puzzle.width} × ${v.puzzle.height}`;
    document.getElementById("metaProgress").textContent = `${totalTanks} / ${v.puzzle.houses.length}`;
    const progress = document.getElementById("tankProgress");
    progress.max = v.puzzle.houses.length || 1;
    progress.value = totalTanks;
    const activeBranch = v.branches.find((b) => b.id === v.active_branch_id);
    document.getElementById("metaBranch").textContent = `${t("Branch")}: ${activeBranch ? activeBranch.name : "main"}`;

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
    const gridEl = document.getElementById("boardGrid");
    const focused = gridEl.contains(document.activeElement) ? document.activeElement.dataset.position : null;
    const previousPosition = gridEl.querySelector('[tabindex="0"]')?.dataset.position;
    const scroll = gridEl.closest(".puzzle-scroll");
    scroll.style.setProperty("--board-cols", width + 1);
    scroll.style.setProperty("--cell-max", width > 15 || height > 15 ? "37px" : "46px");
    gridEl.style.gridTemplateColumns = `repeat(${width + 1}, var(--cell-size))`;
    gridEl.innerHTML = "";

    const houses = buildHouseSet(v);
    const conflictCells = new Set(
      v.conflict_mode ? v.conflicts.conflict_cells.map((c) => keyOf(c.row, c.col)) : []
    );
    const conflictRows = new Set(v.conflict_mode ? v.conflicts.conflict_rows : []);
    const conflictCols = new Set(v.conflict_mode ? v.conflicts.conflict_cols : []);
    const linked = new Set(normalizeLinkEntries(v.board.links).flatMap((coords) => coords.map((c) => keyOf(c.row, c.col))));

    function setupGridButton(button, row, col, label) {
      button.type = "button";
      button.dataset.position = keyOf(row, col);
      button.tabIndex = -1;
      button.setAttribute("aria-label", label);
    }

    function makeClue(row, col, target, placed, crossed, conflict, label) {
      const clue = document.createElement("button");
      clue.className = "clue-cell";
      clue.classList.toggle("satisfied", placed === target);
      clue.classList.toggle("crossed", crossed);
      clue.classList.toggle("conflict", conflict);
      clue.innerHTML = `<span>${target}</span><span class="clue-sub">${placed}/${target}</span>`;
      clue.title = `${label}: ${placed}/${target} · ${t("Select to cross off")}`;
      setupGridButton(clue, row, col, `${label}: ${placed}/${target}${conflict ? `, ${t("Conflict")}` : ""}`);
      clue.setAttribute("aria-pressed", crossed);
      return clue;
    }

    // Corner cell
    const corner = document.createElement("div");
    corner.className = "clue-cell corner";
    gridEl.appendChild(corner);

    // Top column clues
    for (let c = 0; c < width; c++) {
      const clue = makeClue(-1, c, v.puzzle.col_clues[c], v.col_tank_counts[c], v.board.crossed_cols[c], conflictCols.has(c), `${t("Column")} ${c + 1}`);
      clue.addEventListener("click", () => sendAction({ type: "toggle_col_crossed", col: c }));
      gridEl.appendChild(clue);
    }

    // Rows
    for (let r = 0; r < height; r++) {
      const rowClue = makeClue(r, -1, v.puzzle.row_clues[r], v.row_tank_counts[r], v.board.crossed_rows[r], conflictRows.has(r), `${t("Row")} ${r + 1}`);
      rowClue.addEventListener("click", () => sendAction({ type: "toggle_row_crossed", row: r }));
      gridEl.appendChild(rowClue);

      for (let c = 0; c < width; c++) {
        const k = keyOf(r, c);
        const cell = document.createElement("button");
        cell.className = "grid-cell";
        cell.dataset.row = String(r);
        cell.dataset.col = String(c);

        const isHouse = houses.has(k);
        const mark = getCellMark(v, r, c);
        const markLabel = isHouse ? "House" : { tank: "Tank", excluded: "Mark X", note: "Note", empty: "Empty" }[mark];
        setupGridButton(cell, r, c, `${t("Row")} ${r + 1}, ${t("Column")} ${c + 1}: ${t(markLabel)}${linked.has(k) ? `, ${t("Linked")}` : ""}${conflictCells.has(k) ? `, ${t("Conflict")}` : ""}`);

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
        const source = state.linkDragSource || state.linkStart;
        if (source?.row === r && source.col === c) {
          cell.classList.add("link-source");
        }

        gridEl.appendChild(cell);
      }
    }

    const entry = gridEl.querySelector(`[data-position="${focused || previousPosition || "0,0"}"]`) || gridEl.querySelector(".grid-cell");
    if (entry) {
      entry.tabIndex = 0;
      if (focused) entry.focus({ preventScroll: true });
    }
    requestAnimationFrame(() => { if (state.view === v) renderLinks(v); });
  }

  function renderLinks(v) {
    const svg = document.getElementById("linkOverlay");
    const container = document.getElementById("boardContainer");
    const cRect = container.getBoundingClientRect();
    svg.setAttribute("width", cRect.width);
    svg.setAttribute("height", cRect.height);
    svg.setAttribute("viewBox", `0 0 ${cRect.width} ${cRect.height}`);
    svg.innerHTML = "";

    const links = v.board.links || {};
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
    document.getElementById("mergeFeedback").textContent = "";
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
      conflictBox.innerHTML = `<strong>${t("Conflicts: {count}", { count: v.conflicts.messages.length })}</strong><ul>${listHtml}${extra}</ul>`;
    } else {
      conflictBox.classList.add("hidden");
      conflictBox.innerHTML = "";
    }

    const activeBranch = v.branches.find((b) => b.id === v.active_branch_id);
    document.getElementById("stepBadge").textContent = activeBranch
      ? t("Step {current} / {total}", { current: activeBranch.cursor, total: activeBranch.total_steps - 1 })
      : t("Step 0");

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
          <span class="wt-meta">${t("Step {current} / {total}", { current: b.cursor, total: b.total_steps - 1 })}${escapeHtml(parentInfo)}</span>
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
        curBadge.textContent = t("Active branch");
        actions.appendChild(curBadge);
      }

      if (b.id !== "main" && v.branches.length > 1) {
        if (v.branches.some((branch) => branch.id === "main")) {
          actions.append(makeBtn("Merge into main", "md-btn-outlined md-btn-sm", () => mergeBranch(b)));
        }
        const delBtn = makeBtn("Delete", "md-btn-text md-btn-sm", () => deleteBranch(b.id));
        actions.appendChild(delBtn);
      }
      bList.appendChild(item);
    }

    // Checkpoints list
    const cpList = document.getElementById("checkpointsList");
    cpList.innerHTML = "";
    if (v.checkpoints.length === 0) {
      cpList.innerHTML = `<div class="muted-text">${t("No checkpoints yet. Save one before trying a guess.")}</div>`;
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
          makeBtn("Delete", "md-btn-text md-btn-sm", () => deleteCheckpoint(cp.id))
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
    btn.textContent = t(label);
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

  function downloadJsonFile(filename, text) {
    const url = URL.createObjectURL(new Blob([text], { type: "application/json" }));
    const a = document.createElement("a");
    a.href = url;
    a.download = filename;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  async function sendAction(action) {
    try {
      const view = await api("/api/action", {
        method: "POST",
        body: JSON.stringify(action),
      });
      applyView(view);
      return true;
    } catch (err) {
      showSnackbar(err.message);
      if (state.view) renderGrid(state.view);
      return false;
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

  async function mergeBranch(branch) {
    if (!window.confirm(t("Merge {name} into main? The source branch will be kept.", { name: branch.name }))) return;
    try {
      applyView(await api("/api/branches/merge", {
        method: "POST",
        body: JSON.stringify({ branch_id: branch.id }),
      }));
      showSnackbar(t("Merged {name} into main.", { name: branch.name }));
    } catch (err) {
      const cell = /^Merge conflict at row (\d+), column (\d+)\./.exec(err.message);
      const message = cell ? t("Both branches changed row {row}, column {col} differently. Nothing was merged.", { row: cell[1], col: cell[2] }) : t(err.message);
      document.getElementById("mergeFeedback").textContent = message;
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
  function finishLink(src, dst) {
    if (src.row === dst.row && src.col === dst.col && !src.isHouse) {
      sendAction({ type: "set_link", tank: dst, house: null });
      return true;
    }
    if (!isOrtho(src, dst)) return false;
    const dstIsHouse = buildHouseSet(state.view).has(keyOf(dst.row, dst.col));
    if (src.isHouse === dstIsHouse) return false;
    const origin = { row: src.row, col: src.col };
    const tank = src.isHouse ? dst : origin;
    const house = src.isHouse ? origin : dst;
    const link = () => sendAction({ type: "set_link", tank, house });
    if (getCellMark(state.view, tank.row, tank.col) !== "tank") {
      sendAction({ type: "set_cell", coord: tank, mark: "tank" }).then((ok) => { if (ok) link(); });
    } else {
      link();
    }
    return true;
  }

  function selectBoardCell(coord) {
    const { row, col } = coord;
    const isHouse = buildHouseSet(state.view).has(keyOf(row, col));
    const mark = getCellMark(state.view, row, col);
    if (state.tool === "link" || isHouse || state.linkStart) {
      const start = state.linkStart;
      state.linkStart = null;
      if (!start || !finishLink(start, coord)) {
        if (isHouse || mark === "tank") state.linkStart = { ...coord, isHouse };
        renderGrid(state.view);
      }
      renderToolbar(state.view);
      return;
    }
    sendAction({ type: "set_cell", coord, mark: mark === state.tool ? "empty" : state.tool });
  }

  function setupBoardInteractions() {
    const grid = document.getElementById("boardGrid");

    grid.addEventListener("contextmenu", (e) => e.preventDefault());

    grid.addEventListener("focusin", (e) => {
      if (!e.target.dataset.position) return;
      const previous = grid.querySelector('[tabindex="0"]');
      if (previous && previous !== e.target) previous.tabIndex = -1;
      e.target.tabIndex = 0;
    });

    grid.addEventListener("keydown", (e) => {
      if (!e.target.dataset.position) return;
      const direction = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] }[e.key];
      if (!direction) return;
      e.preventDefault();
      const { row, col } = parseKey(e.target.dataset.position);
      grid.querySelector(`[data-position="${keyOf(row + direction[0], col + direction[1])}"]`)?.focus();
    });

    grid.addEventListener("click", (e) => {
      const cell = e.target.closest(".grid-cell");
      if (cell && state.view && (e.detail === 0 || e.pointerType === "touch")) {
        selectBoardCell(parseKey(cell.dataset.position));
      }
    });

    grid.addEventListener("pointerdown", (e) => {
      const cellEl = e.target.closest(".grid-cell");
      if (!cellEl || !state.view || e.pointerType === "touch") return;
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

      if (state.linkStart) {
        selectBoardCell({ row: r, col: c });
        return;
      }

      // Link drag from House or Tank
      if (state.tool === "link" || isHouse) {
        if (isHouse || mark === "tank") {
          state.linkDragSource = { row: r, col: c, isHouse };
          cellEl.classList.add("link-source");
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
      if (!cellEl || !state.view || e.pointerType === "touch") return;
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
      if (e.pointerType === "touch") return;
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
        const dst = targetEl && parseKey(targetEl.dataset.position);
        if (dst && finishLink(src, dst)) return;
        if (dst && src.isHouse && src.row === dst.row && src.col === dst.col) state.linkStart = src;
        renderGrid(state.view);
        renderToolbar(state.view);
      }
    });
    window.addEventListener("pointercancel", () => {
      if (!state.dragPaint && !state.linkDragSource) return;
      state.dragPaint = state.linkDragSource = null;
      if (state.view) renderGrid(state.view);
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
    chip.textContent = t("Row sum: {rows} · Col sum: {cols} · Houses: {houses}", { rows: rSum, cols: cSum, houses: hCount });
    chip.classList.toggle("md-chip-primary", rSum === cSum && rSum === hCount && hCount > 0);
  }

  function setupControls() {
    // Segmented tool buttons
    document.querySelectorAll(".seg-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        chooseTool(btn.dataset.tool);
      });
    });

    document.getElementById("btnDeletePuzzle").addEventListener("click", async () => {
      if (!state.view || !window.confirm(t("Delete this puzzle and its saved progress?"))) return;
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
      document.getElementById("btnThemeToggle").setAttribute("aria-pressed", String(next === "dark"));
    });

    const savedTheme = localStorage.getItem("aquagrid_theme");
    if (savedTheme === "dark" || savedTheme === "light") {
      document.documentElement.setAttribute("data-theme", savedTheme);
    }
    document.getElementById("btnThemeToggle").setAttribute("aria-pressed", String(savedTheme === "dark"));

    const languageSelect = document.getElementById("languageSelect");
    const supported = Array.from(languageSelect.options, (option) => option.value);
    const preferred = [localStorage.getItem("aquagrid_language"), ...navigator.languages.map((locale) => locale.split("-")[0])];
    languageSelect.value = preferred.find((language) => supported.includes(language)) || "en";
    applyLanguage(languageSelect.value);
    languageSelect.addEventListener("change", () => {
      applyLanguage(languageSelect.value);
      localStorage.setItem("aquagrid_language", languageSelect.value);
      hideStatusBanner();
      renderAll();
    });

    const options = document.getElementById("puzzleOptions");
    const optionsButton = document.getElementById("btnPuzzleOptions");
    options.addEventListener("beforetoggle", (e) => {
      if (e.newState !== "open") return;
      const anchor = optionsButton.getBoundingClientRect();
      options.style.top = `${Math.max(8, Math.min(anchor.bottom + 8, window.innerHeight - 206))}px`;
      options.style.right = `${Math.max(8, document.documentElement.clientWidth - anchor.right)}px`;
    });
    options.addEventListener("click", (e) => {
      if (e.target.closest("button")) {
        options.hidePopover();
        if (!document.querySelector("dialog[open]")) optionsButton.focus();
      }
    }, { capture: true });
    document.getElementById("btnBoardHelp").addEventListener("click", () => document.getElementById("modalHelp").showModal());

    // History & Reset
    document.getElementById("btnUndo").addEventListener("click", undoMove);
    document.getElementById("btnRedo").addEventListener("click", redoMove);
    document.getElementById("btnReset").addEventListener("click", () => {
      if (state.view && window.confirm(t("Clear marks and links on this branch? You can undo this."))) sendAction({ type: "reset_board" });
    });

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
          if (!await sendAction({ type: "set_cell", coord, mark: "tank" })) return;
          if (!await sendAction({ type: "set_link", tank: coord, house })) return;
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
      if (!state.view || !window.confirm(t("Fill in the full solution? This changes the current board."))) return;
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
        document.getElementById(btn.dataset.close).close();
      });
    });

    async function downloadCurrentSave() {
      try {
        const res = await api("/api/export/game");
        downloadJsonFile(res.filename, res.json);
        showSnackbar(t("Saved game to {filename}", { filename: res.filename }));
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
      document.getElementById("modalImport").showModal();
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
        document.getElementById("modalImport").close();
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

    // Random Puzzle Generator Modal
    const difficultyLabels = {
      easy: "Easy",
      medium: "Medium",
      hard: "Hard",
      very_hard: "Very hard",
    };

    function syncGeneratorControls() {
      const gen = state.generator;
      document.querySelectorAll("#genDifficultyGroup .gen-diff-card").forEach((btn) => {
        btn.setAttribute("aria-checked", String(btn.dataset.difficulty === gen.difficulty));
      });
      document.getElementById("genWidth").value = String(gen.width);
      document.getElementById("genHeight").value = String(gen.height);
      syncGeneratorChips(gen.width, gen.height);
    }

    function syncGeneratorChips(w, h) {
      document.querySelectorAll("#genSizeChips .gen-size-chip").forEach((chip) => {
        const match = Number(chip.dataset.w) === w && Number(chip.dataset.h) === h;
        chip.setAttribute("aria-pressed", String(match));
      });
    }

    document.getElementById("btnOpenGenerator").addEventListener("click", () => {
      document.getElementById("genErrorBox").classList.add("hidden");
      document.getElementById("btnSubmitGenerate").textContent = t("Generate puzzle");
      syncGeneratorControls();
      document.getElementById("modalGenerator").showModal();
    });

    document.getElementById("genDifficultyGroup").addEventListener("click", (e) => {
      const btn = e.target.closest(".gen-diff-card");
      if (!btn) return;
      state.generator.difficulty = btn.dataset.difficulty;
      syncGeneratorControls();
    });

    document.getElementById("genSizeChips").addEventListener("click", (e) => {
      const chip = e.target.closest(".gen-size-chip");
      if (!chip) return;
      state.generator.width = Number(chip.dataset.w);
      state.generator.height = Number(chip.dataset.h);
      syncGeneratorControls();
    });

    for (const id of ["genWidth", "genHeight"]) {
      document.getElementById(id).addEventListener("input", () => {
        const w = Number(document.getElementById("genWidth").value);
        const h = Number(document.getElementById("genHeight").value);
        if (Number.isInteger(w) && w >= 4 && w <= 30) state.generator.width = w;
        if (Number.isInteger(h) && h >= 4 && h <= 30) state.generator.height = h;
        syncGeneratorChips(w, h);
      });
    }

    document.getElementById("btnSubmitGenerate").addEventListener("click", async () => {
      if (state.generator.busy) return;
      const errBox = document.getElementById("genErrorBox");
      errBox.classList.add("hidden");

      const w = Number(document.getElementById("genWidth").value);
      const h = Number(document.getElementById("genHeight").value);
      if (!Number.isInteger(w) || !Number.isInteger(h) || w < 4 || w > 30 || h < 4 || h > 30) {
        errBox.textContent = t("Width and height must be integers between 4 and 30.");
        errBox.classList.remove("hidden");
        return;
      }

      const submitBtn = document.getElementById("btnSubmitGenerate");
      state.generator.busy = true;
      submitBtn.disabled = true;
      submitBtn.textContent = t("Generating…");

      try {
        const title = document.getElementById("genTitle").value.trim();
        const res = await api("/api/generate", {
          method: "POST",
          body: JSON.stringify({
            width: w,
            height: h,
            difficulty: state.generator.difficulty,
            title: title || null,
            share_as_preset: document.getElementById("chkGenSharePreset").checked,
          }),
        });
        document.getElementById("modalGenerator").close();
        document.getElementById("genTitle").value = "";
        applyView(res.view);
        const diffText = t(difficultyLabels[res.actual_difficulty] || "Medium");
        showSnackbar(
          t("Generated {width}×{height} puzzle ({difficulty}, {houses} houses)", {
            width: w,
            height: h,
            difficulty: diffText,
            houses: res.houses_count,
          })
        );
      } catch (err) {
        errBox.textContent = err.message;
        errBox.classList.remove("hidden");
      } finally {
        state.generator.busy = false;
        submitBtn.disabled = false;
        submitBtn.textContent = t("Generate puzzle");
      }
    });

    // Editor Modal
    document.getElementById("btnOpenEditor").addEventListener("click", () => {
      document.getElementById("editorErrorBox").classList.add("hidden");
      renderEditorGrid();
      document.getElementById("modalEditor").showModal();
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
        document.getElementById("modalEditor").close();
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
      document.getElementById("modalPresets").showModal();
    };
    document.getElementById("btnOpenPresets").addEventListener("click", openPresetsModal);
    const libraryButtons = [document.getElementById("btnLocalLibrary"), document.getElementById("btnPublicLibrary")];
    for (const button of libraryButtons) {
      button.addEventListener("click", () => {
        for (const item of libraryButtons) {
          item.setAttribute("aria-pressed", String(item === button));
          document.getElementById(item.getAttribute("aria-controls")).classList.toggle("hidden", item !== button);
        }
      });
    }
    document.getElementById("presetSearch").addEventListener("input", () => {
      if (state.view) renderCatalog(state.view);
    });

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
      if (document.querySelector("dialog[open], #puzzleOptions:popover-open") || e.target.matches("input, textarea, select")) return;
      if (e.key === "Escape" && state.linkStart) chooseTool(state.tool);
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
      if (e.ctrlKey || e.metaKey || e.altKey || e.repeat) return;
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
      const tool = keyMap[e.key.toLowerCase()] || keyMap[e.code.replace(/^Key/, "").toLowerCase()];
      if (tool) {
        chooseTool(tool);
      }
    });

    new ResizeObserver(() => {
      if (state.view) renderLinks(state.view);
    }).observe(document.getElementById("boardContainer"));
  }

  setupBoardInteractions();
  setupControls();
  loadInitial();
})();
