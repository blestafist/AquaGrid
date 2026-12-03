(() => {
  "use strict";

  const { t, apply: applyLanguage } = window.aquaI18n;
  const storage = window.aquaStorage;
  const localPlayPaths = new Set(["/api/action", "/api/undo", "/api/redo", "/api/jump", "/api/modes"]);
  let play;
  let localProgress = null;
  let requestQueue = Promise.resolve();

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
    gitGraphRender: null,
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

  const SIDE_DIRS = [
    { dir: "up", dr: -1, dc: 0, label: "Up" },
    { dir: "down", dr: 1, dc: 0, label: "Down" },
    { dir: "left", dr: 0, dc: -1, label: "Left" },
    { dir: "right", dr: 0, dc: 1, label: "Right" },
  ];

  function sideKey(house, cell) {
    return `${keyOf(house.row, house.col)}>${keyOf(cell.row, cell.col)}`;
  }

  function buildBlockedSideSet(v) {
    return new Set((v.board.blocked_sides || []).map((s) => sideKey(s.house, s.cell)));
  }

  // Neighbor cell on `dir` side of a house, or null if off-board or another house.
  function sideNeighbor(v, houses, row, col, dir) {
    const side = SIDE_DIRS.find((s) => s.dir === dir);
    const r = row + side.dr;
    const c = col + side.dc;
    if (r < 0 || c < 0 || r >= v.puzzle.height || c >= v.puzzle.width || houses.has(keyOf(r, c))) return null;
    return { row: r, col: c };
  }

  function toggleSide(row, col, dir) {
    const v = state.view;
    if (!v) return false;
    const houses = buildHouseSet(v);
    if (!houses.has(keyOf(row, col))) return false;
    const cell = sideNeighbor(v, houses, row, col, dir);
    if (!cell) return false;
    const house = { row, col };
    const blocked = !buildBlockedSideSet(v).has(sideKey(house, cell));
    state.linkStart = null;
    sendAction({ type: "set_side_blocked", house, cell, blocked });
    return true;
  }

  function branchColor(lane) {
    return `var(--branch-${lane % 5})`;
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

  async function readResponse(resp) {
    const data = await resp.json().catch(() => ({}));
    if (!resp.ok) {
      throw new Error(t(data.error || "Request failed ({status})", { status: resp.status }));
    }
    return data;
  }

  function enqueue(task) {
    const pending = requestQueue.then(task);
    requestQueue = pending.catch(() => {});
    return pending;
  }

  async function saveProgress(progress, workspace) {
    await storage.save(progress.id, workspace, progress.revision);
    progress.snapshot = workspace;
    progress.revision++;
  }

  async function requestServer(progress, path, { method = "GET", body } = {}) {
    const { data, workspace } = await readResponse(await fetch("/api/local", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        path,
        method,
        body: body === undefined ? null : JSON.parse(body),
        workspace_id: progress.id,
        workspace: progress.snapshot,
      }),
      cache: "no-store",
    }));
    const view = data?.view || data;
    const hasView = view?.puzzle && Array.isArray(view.sessions);
    if (workspace != null && (progress.snapshot == null || (method !== "GET" && hasView))) {
      await saveProgress(progress, workspace);
    }
    if (hasView) {
      view.workspace_id = progress.id;
      progress.sharedPresets = view.shared_presets;
    }
    return data;
  }

  function api(path, options = {}) {
    const id = getWorkspaceId();
    return enqueue(async () => {
      const progress = localProgress;
      if (!progress || progress.id !== id) throw new Error(t("Open a workspace before continuing."));
      if (options.method !== "POST" || !localPlayPaths.has(path)) {
        return requestServer(progress, path, options);
      }
      // shortcut: the engine takes a full snapshot; revisit if long histories slow local moves.
      const { data: view, workspace } = JSON.parse(play(path, options.body ?? "null", id, JSON.stringify(progress.snapshot)));
      await saveProgress(progress, workspace);
      view.shared_presets = progress.sharedPresets;
      return view;
    });
  }

  function openWorkspace(id) {
    return enqueue(async () => {
      const saved = await storage.get(id);
      const progress = { id, snapshot: saved?.snapshot ?? null, revision: saved?.revision ?? 0 };
      const [view] = await Promise.all([
        requestServer(progress, "/api/state"),
        import("/play.js").then(async (engine) => {
          await engine.default();
          play = engine.play;
        }),
      ]);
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

    renderLibrary(v);
    renderToolbar(v);
    renderMetaAndStatus(v);
    renderGrid(v);
    renderSidebar(v);
    document.getElementById("llmPromptPreview").textContent = v.llm_prompt;
  }

  function renderLibrary(v) {
    const list = document.getElementById("localPuzzlesList");
    list.replaceChildren();
    const canDeleteSession = v.sessions.length > 1;
    for (const s of v.sessions) {
      const active = s.id === v.active_session_id;
      const item = libraryEntry(
        s,
        `${s.width} × ${s.height} · ${s.tanks_placed}/${s.total_houses} · ${t(s.is_solved ? "Solved" : "In progress")}`
      );
      item.classList.toggle("active", active);
      const actions = item.lastElementChild;
      actions.append(makeBtn(active ? "Resume" : "Open", "md-btn-tonal md-btn-sm", () => selectPuzzle(s.id)));
      const delBtn = makeIconBtn("i-trash", "Delete puzzle", "danger-icon", () => deleteSession(s.id));
      delBtn.disabled = !canDeleteSession;
      actions.append(delBtn);
      list.append(item);
    }
    document.getElementById("btnDeletePuzzle").disabled = !canDeleteSession;
    renderCatalog(v);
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
      return;
    }
    for (const p of puzzles) {
      const badge = p.is_builtin ? t("Built-in") : t("Shared");
      const item = libraryEntry(p, `${p.width} × ${p.height} · ${t("Houses: {count}", { count: p.houses_count })} · ${badge}`);
      const actions = item.lastElementChild;
      actions.append(
        makeBtn("Add & play", "md-btn-tonal md-btn-sm", () => startPreset(p.id)),
        makeIconBtn("i-download", "Download puzzle", "", () => downloadPreset(p.id)),
      );
      if (!p.is_builtin) {
        actions.append(makeIconBtn("i-trash", "Delete preset", "danger-icon", () => deletePreset(p.id)));
      }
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

  async function deleteSession(id) {
    if (!state.view || state.view.sessions.length <= 1) return;
    if (!window.confirm(t("Delete this puzzle and its saved progress?"))) return;
    try {
      applyView(await api(`/api/sessions/${encodeURIComponent(id)}`, { method: "DELETE" }));
      showSnackbar("Puzzle deleted");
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
      showSnackbar("Opened puzzle in your library");
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  async function deletePreset(presetId) {
    if (!window.confirm(t("Delete this preset from the public catalog?"))) return;
    try {
      applyView(await api(`/api/presets/${encodeURIComponent(presetId)}`, { method: "DELETE" }), false);
      showSnackbar("Preset deleted");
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

  function renderToolbar(v) {
    document.querySelectorAll(".seg-btn").forEach((btn) => {
      const active = btn.dataset.tool === state.tool;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-pressed", String(active));
    });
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
    document.getElementById("metaProgress").textContent = `${totalTanks} / ${v.puzzle.houses.length}`;
    const progress = document.getElementById("tankProgress");
    progress.max = v.puzzle.houses.length || 1;
    progress.value = totalTanks;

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
    const maxDim = Math.max(width, height);
    const cellMax = maxDim <= 7 ? "76px" : maxDim <= 11 ? "66px" : maxDim <= 16 ? "50px" : "40px";
    scroll.style.setProperty("--board-cols", width + 1);
    scroll.style.setProperty("--board-rows", height + 1);
    scroll.style.setProperty("--cell-max", cellMax);
    gridEl.style.gridTemplateColumns = `repeat(${width + 1}, var(--cell-size))`;
    gridEl.innerHTML = "";

    const houses = buildHouseSet(v);
    const conflictCells = new Set(
      v.conflict_mode ? v.conflicts.conflict_cells.map((c) => keyOf(c.row, c.col)) : []
    );
    const conflictRows = new Set(v.conflict_mode ? v.conflicts.conflict_rows : []);
    const conflictCols = new Set(v.conflict_mode ? v.conflicts.conflict_cols : []);
    const linked = new Set(normalizeLinkEntries(v.board.links).flatMap((coords) => coords.map((c) => keyOf(c.row, c.col))));
    const blockedSides = buildBlockedSideSet(v);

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

    const corner = document.createElement("div");
    corner.className = "clue-cell corner";
    gridEl.appendChild(corner);

    for (let c = 0; c < width; c++) {
      const clue = makeClue(-1, c, v.puzzle.col_clues[c], v.col_tank_counts[c], v.board.crossed_cols[c], conflictCols.has(c), `${t("Column")} ${c + 1}`);
      clue.addEventListener("click", () => sendAction({ type: "toggle_col_crossed", col: c }));
      gridEl.appendChild(clue);
    }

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
        const sides = isHouse
          ? SIDE_DIRS.map((side) => ({ ...side, cell: sideNeighbor(v, houses, r, c, side.dir) })).filter((side) => side.cell)
          : [];
        for (const side of sides) side.blocked = blockedSides.has(sideKey({ row: r, col: c }, side.cell));
        const blockedLabels = sides.filter((side) => side.blocked).map((side) => t(side.label));
        setupGridButton(cell, r, c, `${t("Row")} ${r + 1}, ${t("Column")} ${c + 1}: ${t(markLabel)}${linked.has(k) ? `, ${t("Linked")}` : ""}${blockedLabels.length ? `, ${t("Blocked sides: {sides}", { sides: blockedLabels.join(", ") })}` : ""}${conflictCells.has(k) ? `, ${t("Conflict")}` : ""}`);

        if (isHouse) {
          cell.classList.add("house-cell");
          cell.innerHTML = `<div class="cell-glyph">${HOUSE_SVG}</div>`;
          for (const side of sides) {
            const handle = document.createElement("span");
            handle.className = `side-handle side-${side.dir}`;
            handle.dataset.side = side.dir;
            handle.classList.toggle("blocked", side.blocked);
            handle.classList.toggle("verify-wrong", Boolean(state.verifyOverlay?.wrongSides.has(sideKey({ row: r, col: c }, side.cell))));
            handle.title = t(side.blocked ? "Unblock this side (Shift+Arrow)" : "Block this side: its tank is not here (Shift+Arrow)");
            handle.setAttribute("aria-hidden", "true");
            cell.append(handle);
          }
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

        if (state.hoverCoord && (state.hoverCoord.row === r || state.hoverCoord.col === c)) {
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
    const mergeFeedback = document.getElementById("mergeFeedback");
    mergeFeedback.textContent = "";
    mergeFeedback.classList.add("hidden");

    document.getElementById("toggleConflict").checked = v.conflict_mode;
    document.getElementById("toggleLazy").checked = v.lazy_mode;

    const conflictBox = document.getElementById("conflictBox");
    if (v.conflict_mode && v.conflicts.has_conflicts) {
      conflictBox.classList.remove("hidden");
      const listHtml = v.conflicts.messages
        .slice(0, 6)
        .map((m) => `<li>${escapeHtml(t(m))}</li>`)
        .join("");
      const extra = v.conflicts.messages.length > 6
        ? `<li>${escapeHtml(t("…and {count} more", { count: v.conflicts.messages.length - 6 }))}</li>`
        : "";
      conflictBox.innerHTML = `<strong>${t("Conflicts: {count}", { count: v.conflicts.messages.length })}</strong><ul>${listHtml}${extra}</ul>`;
    } else {
      conflictBox.classList.add("hidden");
      conflictBox.innerHTML = "";
    }

    renderGitBranches(v);
  }

  function renderGitBranches(v) {
    const laneById = new Map();
    const branchById = new Map();
    const sorted = [...v.branches].sort((a, b) => (a.id === "main" ? -1 : b.id === "main" ? 1 : 0));
    sorted.forEach((b, idx) => {
      laneById.set(b.id, idx);
      branchById.set(b.id, b);
    });

    // Branch selector pills (active/unarchived only)
    const pillsEl = document.getElementById("branchPills");
    pillsEl.replaceChildren();
    const archivedList = [];
    for (const b of sorted) {
      const lane = laneById.get(b.id) ?? 0;
      if (b.archived) {
        archivedList.push({ branch: b, lane });
        continue;
      }
      const pill = document.createElement("div");
      pill.className = "branch-pill" + (b.id === v.active_branch_id ? " active" : "");
      pill.setAttribute("role", "listitem");

      const switchBtn = document.createElement("button");
      switchBtn.type = "button";
      switchBtn.className = "branch-pill-switch";
      switchBtn.title = t("Switch branch");
      const dot = document.createElement("span");
      dot.className = "branch-dot";
      dot.style.background = branchColor(lane);
      const nameSpan = document.createElement("span");
      nameSpan.textContent = b.name;
      switchBtn.append(dot, nameSpan);
      switchBtn.addEventListener("click", () => {
        if (b.id !== v.active_branch_id) switchBranch(b.id);
      });
      pill.append(switchBtn);

      if (b.id !== "main" && v.branches.length > 1) {
        if (branchById.has("main")) {
          const mergeBtn = document.createElement("button");
          mergeBtn.type = "button";
          mergeBtn.className = "branch-pill-action";
          mergeBtn.title = t("Merge into main");
          mergeBtn.setAttribute("aria-label", t("Merge into main"));
          mergeBtn.innerHTML = `<svg class="icon" aria-hidden="true"><use href="#i-merge"/></svg>`;
          mergeBtn.addEventListener("click", () => mergeBranch(b));
          pill.append(mergeBtn);
        }
        const archBtn = document.createElement("button");
        archBtn.type = "button";
        archBtn.className = "branch-pill-action";
        archBtn.title = t("Archive branch");
        archBtn.setAttribute("aria-label", t("Archive branch"));
        archBtn.innerHTML = `<svg class="icon" aria-hidden="true"><use href="#i-archive"/></svg>`;
        archBtn.addEventListener("click", () => archiveBranch(b, true));
        pill.append(archBtn);

        const delBtn = document.createElement("button");
        delBtn.type = "button";
        delBtn.className = "branch-pill-action";
        delBtn.title = t("Delete branch");
        delBtn.setAttribute("aria-label", t("Delete branch"));
        delBtn.innerHTML = `<svg class="icon" aria-hidden="true"><use href="#i-trash"/></svg>`;
        delBtn.addEventListener("click", () => deleteBranch(b));
        pill.append(delBtn);
      }

      pillsEl.append(pill);
    }

    // Archived branches drawer
    const archivedEl = document.getElementById("archivedBranches");
    archivedEl.replaceChildren();
    if (archivedList.length === 0) {
      archivedEl.classList.add("hidden");
    } else {
      archivedEl.classList.remove("hidden");
      const details = document.createElement("details");
      const summary = document.createElement("summary");
      summary.textContent = t("Archived ({count})", { count: archivedList.length });
      const list = document.createElement("div");
      list.className = "archived-list";
      for (const { branch: b, lane } of archivedList) {
        const row = document.createElement("div");
        row.className = "archived-row";

        const label = document.createElement("span");
        label.className = "archived-row-name";
        const dot = document.createElement("span");
        dot.className = "branch-dot";
        dot.style.background = branchColor(lane);
        const text = document.createElement("span");
        text.textContent = b.name;
        label.append(dot, text);

        const actions = document.createElement("div");
        actions.className = "git-row-actions";
        const restoreBtn = makeIconBtn("i-unarchive", "Restore branch", "", () => archiveBranch(b, false));
        const delBtn = makeIconBtn("i-trash", "Delete branch", "danger-icon", () => deleteBranch(b));
        actions.append(restoreBtn, delBtn);

        row.append(label, actions);
        list.append(row);
      }
      details.append(summary, list);
      archivedEl.append(details);
    }

    // Group checkpoints by (branch_id, step_index)
    const checkpointsByStep = new Map();
    const orphanedCheckpoints = [];
    for (const cp of v.checkpoints) {
      const b = branchById.get(cp.branch_id);
      if (b && cp.step_index < b.steps.length) {
        const key = `${cp.branch_id}:${cp.step_index}`;
        if (!checkpointsByStep.has(key)) checkpointsByStep.set(key, []);
        checkpointsByStep.get(key).push(cp);
      } else {
        orphanedCheckpoints.push(cp);
      }
    }

    // Map child branches to their fork point (parent_branch_id, parent_step_index)
    const childrenByParentStep = new Map();
    const rootBranches = [];
    for (const b of sorted) {
      if (b.parent_branch_id && b.parent_step_index != null && branchById.has(b.parent_branch_id)) {
        const pBranch = branchById.get(b.parent_branch_id);
        if (b.parent_step_index < pBranch.steps.length) {
          const key = `${b.parent_branch_id}:${b.parent_step_index}`;
          if (!childrenByParentStep.has(key)) childrenByParentStep.set(key, []);
          childrenByParentStep.get(key).push(b);
          continue;
        }
      }
      rootBranches.push(b);
    }

    // Topological newest-first row list
    const rows = [];
    const visited = new Set();
    function emitBranch(branch) {
      if (visited.has(branch.id)) return;
      visited.add(branch.id);
      const lane = laneById.get(branch.id) ?? 0;
      for (let i = branch.steps.length - 1; i >= 0; i--) {
        const children = childrenByParentStep.get(`${branch.id}:${i}`) || [];
        for (const child of children) emitBranch(child);
        rows.push({ branch, step: branch.steps[i], lane });
      }
    }

    // Emit orphaned roots first, then main last so main forms the steady left rail
    for (const b of rootBranches) {
      if (b.id !== "main") emitBranch(b);
    }
    if (branchById.has("main")) emitBranch(branchById.get("main"));
    for (const b of sorted) emitBranch(b);

    const graphEl = document.getElementById("gitGraph");
    graphEl.replaceChildren();

    const inner = document.createElement("div");
    inner.className = "git-graph-inner";

    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.classList.add("git-graph-svg");
    svg.setAttribute("aria-hidden", "true");

    const listEl = document.createElement("div");
    listEl.className = "git-commit-list";

    const laneCount = Math.max(1, sorted.length);
    const stepX = laneCount > 4 ? 14 : 18;
    const graphPad = 20 + laneCount * stepX;

    for (const entry of rows) {
      const { branch, step, lane } = entry;
      const isHead = branch.id === v.active_branch_id && step.index === branch.cursor;
      const isTip = step.index === branch.steps.length - 1;
      const cps = checkpointsByStep.get(`${branch.id}:${step.index}`) || [];

      const rowEl = document.createElement("div");
      rowEl.className = "git-commit-row" + (isHead ? " is-head" : "") + (branch.archived ? " is-archived" : "");
      rowEl.dataset.branchId = branch.id;
      rowEl.dataset.stepIndex = String(step.index);
      rowEl.dataset.lane = String(lane);
      rowEl.style.setProperty("--graph-pad", `${graphPad}px`);

      const commitBtn = document.createElement("button");
      commitBtn.type = "button";
      commitBtn.className = "git-commit-btn";
      commitBtn.addEventListener("click", () => checkoutStep(branch.id, step.index));

      const mainLine = document.createElement("div");
      mainLine.className = "git-commit-main";

      const desc = document.createElement("span");
      desc.className = "git-commit-desc";
      desc.textContent = t(step.description);
      mainLine.append(desc);

      if (isHead) {
        const headTag = document.createElement("span");
        headTag.className = "git-tag git-tag-head";
        headTag.textContent = t("HEAD");
        mainLine.append(headTag);
      }

      if (isTip) {
        const branchTag = document.createElement("span");
        branchTag.className = "git-tag git-tag-branch";
        branchTag.textContent = branch.name;
        mainLine.append(branchTag);

        if (branch.archived) {
          const archTag = document.createElement("span");
          archTag.className = "git-tag git-tag-archived";
          archTag.textContent = t("Archived");
          mainLine.append(archTag);
        }
      }

      for (const cp of cps) {
        const cpTag = document.createElement("span");
        cpTag.className = "git-tag git-tag-cp";
        cpTag.innerHTML = `<svg class="icon" aria-hidden="true"><use href="#i-bookmark"/></svg><span></span>`;
        cpTag.querySelector("span").textContent = cp.name;
        mainLine.append(cpTag);
      }

      commitBtn.append(mainLine);

      const rowActions = document.createElement("div");
      rowActions.className = "git-row-actions";

      const forkBtn = document.createElement("button");
      forkBtn.type = "button";
      forkBtn.className = "git-mini-btn";
      forkBtn.title = t("Fork from this step");
      forkBtn.setAttribute("aria-label", t("Fork from this step"));
      forkBtn.innerHTML = `<svg class="icon" aria-hidden="true"><use href="#i-branch"/></svg>`;
      forkBtn.addEventListener("click", () => forkFromStep(branch.id, step.index));
      rowActions.append(forkBtn);

      if (step.index < branch.steps.length - 1) {
        const resetBtn = document.createElement("button");
        resetBtn.type = "button";
        resetBtn.className = "git-mini-btn danger-mini";
        resetBtn.title = t("Reset branch to here");
        resetBtn.setAttribute("aria-label", t("Reset branch to here"));
        resetBtn.innerHTML = `<svg class="icon" aria-hidden="true"><use href="#i-reset"/></svg>`;
        resetBtn.addEventListener("click", () => {
          if (cps.length > 0) resetToCheckpoint(cps[0].id, branch.name);
          else resetBranchToStep(branch, step.index);
        });
        rowActions.append(resetBtn);
      }

      for (const cp of cps) {
        const delCpBtn = document.createElement("button");
        delCpBtn.type = "button";
        delCpBtn.className = "git-mini-btn";
        delCpBtn.title = `${t("Delete checkpoint")}: ${cp.name}`;
        delCpBtn.setAttribute("aria-label", `${t("Delete checkpoint")}: ${cp.name}`);
        delCpBtn.innerHTML = `<svg class="icon" aria-hidden="true"><use href="#i-trash"/></svg>`;
        delCpBtn.addEventListener("click", () => deleteCheckpoint(cp.id));
        rowActions.append(delCpBtn);
      }

      rowEl.append(commitBtn, rowActions);
      listEl.append(rowEl);
    }

    if (orphanedCheckpoints.length > 0) {
      const orphanTitle = document.createElement("div");
      orphanTitle.className = "muted-text";
      orphanTitle.style.padding = "8px 8px 4px";
      orphanTitle.textContent = t("Orphaned checkpoints");
      listEl.append(orphanTitle);

      for (const cp of orphanedCheckpoints) {
        const rowEl = document.createElement("div");
        rowEl.className = "git-commit-row";
        rowEl.style.setProperty("--graph-pad", "10px");

        const info = document.createElement("div");
        info.className = "git-commit-btn";
        info.innerHTML = `<div class="git-commit-main"><span class="git-tag git-tag-cp"><svg class="icon" aria-hidden="true"><use href="#i-bookmark"/></svg><span></span></span></div>`;
        info.querySelector("span span").textContent = cp.name;
        info.addEventListener("click", () => restoreCheckpoint(cp.id, false));

        const actions = document.createElement("div");
        actions.className = "git-row-actions";
        const forkCp = document.createElement("button");
        forkCp.type = "button";
        forkCp.className = "git-mini-btn";
        forkCp.title = t("Fork branch");
        forkCp.innerHTML = `<svg class="icon" aria-hidden="true"><use href="#i-branch"/></svg>`;
        forkCp.addEventListener("click", () => restoreCheckpoint(cp.id, true));

        const delCp = document.createElement("button");
        delCp.type = "button";
        delCp.className = "git-mini-btn";
        delCp.title = t("Delete checkpoint");
        delCp.innerHTML = `<svg class="icon" aria-hidden="true"><use href="#i-trash"/></svg>`;
        delCp.addEventListener("click", () => deleteCheckpoint(cp.id));

        actions.append(forkCp, delCp);
        rowEl.append(info, actions);
        listEl.append(rowEl);
      }
    }

    inner.append(svg, listEl);
    graphEl.append(inner);

    state.gitGraphRender = () => drawGitGraphSvg(v, inner, svg, listEl, sorted, laneById, branchById, checkpointsByStep, stepX);
    state.gitGraphRender();
    requestAnimationFrame(() => {
      if (state.view === v && state.gitGraphRender) state.gitGraphRender();
    });
  }

  function drawGitGraphSvg(v, inner, svg, listEl, sortedBranches, laneById, branchById, checkpointsByStep, stepX) {
    const height = listEl.offsetHeight || 44;
    const width = inner.clientWidth || 300;
    svg.setAttribute("width", width);
    svg.setAttribute("height", height);
    svg.setAttribute("viewBox", `0 0 ${width} ${height}`);
    svg.innerHTML = "";

    const coords = new Map();
    for (const rowEl of listEl.querySelectorAll(".git-commit-row[data-branch-id]")) {
      const bId = rowEl.dataset.branchId;
      const stepIdx = Number(rowEl.dataset.stepIndex);
      const lane = Number(rowEl.dataset.lane);
      const x = 14 + lane * stepX;
      const y = rowEl.offsetTop + rowEl.offsetHeight / 2;
      coords.set(`${bId}:${stepIdx}`, { x, y });
    }

    const ns = "http://www.w3.org/2000/svg";
    const mkPath = (d, color, dashed = false) => {
      const p = document.createElementNS(ns, "path");
      p.setAttribute("d", d);
      p.setAttribute("fill", "none");
      p.setAttribute("stroke", color);
      p.setAttribute("stroke-width", "2.4");
      p.setAttribute("stroke-linecap", "round");
      if (dashed) {
        p.setAttribute("stroke-dasharray", "3 4");
        p.setAttribute("opacity", "0.5");
      }
      svg.append(p);
    };

    // 1. Fork curves from parent commit to child step 0
    for (const b of sortedBranches) {
      if (!b.parent_branch_id || b.parent_step_index == null || !branchById.has(b.parent_branch_id)) continue;
      const pBranch = branchById.get(b.parent_branch_id);
      if (b.parent_step_index >= pBranch.steps.length) continue;
      const parentPt = coords.get(`${b.parent_branch_id}:${b.parent_step_index}`);
      const childPt = coords.get(`${b.id}:0`);
      if (!parentPt || !childPt) continue;
      const lane = laneById.get(b.id) ?? 0;
      const midY = (parentPt.y + childPt.y) / 2;
      mkPath(
        `M ${parentPt.x} ${parentPt.y} C ${parentPt.x} ${midY}, ${childPt.x} ${midY}, ${childPt.x} ${childPt.y}`,
        branchColor(lane)
      );
    }

    // 2. Merge curves from merged source branch tip into merge commit
    for (const b of sortedBranches) {
      for (const step of b.steps) {
        if (!Array.isArray(step.merged_from) || step.merged_from.length === 0) continue;
        const targetPt = coords.get(`${b.id}:${step.index}`);
        if (!targetPt) continue;
        for (const srcId of step.merged_from) {
          const srcBranch = branchById.get(srcId);
          if (!srcBranch || srcBranch.steps.length === 0) continue;
          const srcPt = coords.get(`${srcId}:${srcBranch.steps.length - 1}`);
          if (!srcPt) continue;
          const srcLane = laneById.get(srcId) ?? 0;
          const midY = (srcPt.y + targetPt.y) / 2;
          mkPath(
            `M ${srcPt.x} ${srcPt.y} C ${srcPt.x} ${midY}, ${targetPt.x} ${midY}, ${targetPt.x} ${targetPt.y}`,
            branchColor(srcLane),
            true
          );
        }
      }
    }

    // 3. Vertical rails per branch
    for (const b of sortedBranches) {
      const lane = laneById.get(b.id) ?? 0;
      const color = branchColor(lane);
      for (let i = 0; i + 1 < b.steps.length; i++) {
        const a = coords.get(`${b.id}:${i}`);
        const c = coords.get(`${b.id}:${i + 1}`);
        if (!a || !c) continue;
        mkPath(`M ${a.x} ${a.y} L ${c.x} ${c.y}`, color, i >= b.cursor);
      }
    }

    // 4. Commit dots
    for (const b of sortedBranches) {
      const lane = laneById.get(b.id) ?? 0;
      const color = branchColor(lane);
      for (const step of b.steps) {
        const pt = coords.get(`${b.id}:${step.index}`);
        if (!pt) continue;
        const isHead = b.id === v.active_branch_id && step.index === b.cursor;
        const hasCp = checkpointsByStep.has(`${b.id}:${step.index}`);
        const isRedo = step.index > b.cursor;

        if (isHead || hasCp) {
          const halo = document.createElementNS(ns, "circle");
          halo.setAttribute("cx", pt.x);
          halo.setAttribute("cy", pt.y);
          halo.setAttribute("r", isHead ? "7.5" : "6.5");
          halo.setAttribute("fill", "var(--md-surface-container)");
          halo.setAttribute("stroke", color);
          halo.setAttribute("stroke-width", "1.8");
          svg.append(halo);
        }

        const dot = document.createElementNS(ns, "circle");
        dot.setAttribute("cx", pt.x);
        dot.setAttribute("cy", pt.y);
        dot.setAttribute("r", isHead ? "4.6" : "3.8");
        dot.setAttribute("fill", isRedo ? "var(--md-surface-container)" : color);
        if (isRedo) {
          dot.setAttribute("stroke", color);
          dot.setAttribute("stroke-width", "2");
        }
        svg.append(dot);
      }
    }
  }

  function makeBtn(label, cls, onClick) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `md-btn ${cls}`;
    btn.textContent = t(label);
    btn.addEventListener("click", onClick);
    return btn;
  }

  function makeIconBtn(iconId, label, extraCls, onClick) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `md-icon-btn md-icon-btn-sm ${extraCls}`.trim();
    btn.title = t(label);
    btn.setAttribute("aria-label", t(label));
    btn.innerHTML = `<svg class="icon" aria-hidden="true"><use href="#${iconId}"/></svg>`;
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

  async function checkoutStep(branchId, stepIndex) {
    try {
      if (state.view?.active_branch_id !== branchId) {
        const switched = await api("/api/branches/switch", {
          method: "POST",
          body: JSON.stringify({ branch_id: branchId }),
        });
        const target = switched.branches.find((b) => b.id === branchId);
        if (!target || target.cursor === stepIndex) {
          applyView(switched);
          return;
        }
      }
      await jumpToStep(stepIndex);
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  async function forkFromStep(branchId, stepIndex) {
    const nameEl = document.getElementById("inputCheckpointName");
    try {
      applyView(
        await api("/api/branches/fork", {
          method: "POST",
          body: JSON.stringify({
            name: nameEl.value.trim() || null,
            from_branch_id: branchId,
            from_step: stepIndex,
          }),
        }),
        false
      );
      nameEl.value = "";
      showSnackbar("Forked new branch");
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

  async function archiveBranch(branch, archived) {
    try {
      applyView(
        await api("/api/branches/archive", {
          method: "POST",
          body: JSON.stringify({ branch_id: branch.id, archived }),
        })
      );
      showSnackbar(archived ? "Branch archived" : "Branch restored");
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  async function resetBranchToStep(branch, stepIndex) {
    if (!window.confirm(t("Reset branch {name} to this point and erase all later moves?", { name: branch.name }))) return;
    try {
      applyView(
        await api("/api/branches/reset", {
          method: "POST",
          body: JSON.stringify({ branch_id: branch.id, step_index: stepIndex }),
        })
      );
      showSnackbar("Branch history reset to step");
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  async function resetToCheckpoint(id, branchName) {
    if (!window.confirm(t("Reset branch {name} to this point and erase all later moves?", { name: branchName }))) return;
    try {
      applyView(await api(`/api/checkpoints/${encodeURIComponent(id)}/reset`, { method: "POST" }));
      showSnackbar("Branch history reset to checkpoint");
    } catch (err) {
      showSnackbar(err.message);
    }
  }

  async function deleteBranch(branch) {
    if (!window.confirm(t("Delete branch {name}?", { name: branch.name }))) return;
    try {
      applyView(await api(`/api/branches/${encodeURIComponent(branch.id)}`, { method: "DELETE" }));
      showSnackbar("Branch deleted");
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
      const feedback = document.getElementById("mergeFeedback");
      feedback.textContent = t(err.message);
      feedback.classList.remove("hidden");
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
        showSnackbar("Forked new branch");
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
      if (e.shiftKey) {
        const dir = { ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right" }[e.key];
        if (e.target.classList.contains("grid-cell")) toggleSide(row, col, dir);
        return;
      }
      grid.querySelector(`[data-position="${keyOf(row + direction[0], col + direction[1])}"]`)?.focus();
    });

    grid.addEventListener("click", (e) => {
      const cell = e.target.closest(".grid-cell");
      if (cell && state.view && (e.detail === 0 || e.pointerType === "touch")) {
        const handle = e.target.closest(".side-handle");
        const { row, col } = parseKey(cell.dataset.position);
        if (handle && e.detail !== 0) {
          toggleSide(row, col, handle.dataset.side);
          return;
        }
        selectBoardCell({ row, col });
      }
    });

    grid.addEventListener("pointerdown", (e) => {
      const cellEl = e.target.closest(".grid-cell");
      if (!cellEl || !state.view || e.pointerType === "touch") return;
      const handle = e.target.closest(".side-handle");
      if (handle && e.button === 0) {
        toggleSide(Number(cellEl.dataset.row), Number(cellEl.dataset.col), handle.dataset.side);
        return;
      }
      const r = Number(cellEl.dataset.row);
      const c = Number(cellEl.dataset.col);
      const v = state.view;
      const houses = buildHouseSet(v);
      const isHouse = houses.has(keyOf(r, c));
      const mark = getCellMark(v, r, c);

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

      if (!state.hoverCoord || state.hoverCoord.row !== r || state.hoverCoord.col !== c) {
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
    grid.style.gridTemplateColumns = `repeat(${ed.width + 1}, 44px)`;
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

  function setupTabGroup(tabButtons) {
    for (const button of tabButtons) {
      button.addEventListener("click", () => {
        for (const item of tabButtons) {
          const selected = item === button;
          item.setAttribute("aria-selected", String(selected));
          document.getElementById(item.getAttribute("aria-controls")).classList.toggle("hidden", !selected);
        }
      });
    }
  }

  function syncThemeButtonLabel(theme) {
    const btn = document.getElementById("btnThemeToggle");
    const isDark = theme === "dark";
    const label = t(isDark ? "Light theme" : "Dark theme");
    btn.setAttribute("aria-pressed", String(isDark));
    btn.title = label;
    btn.setAttribute("aria-label", label);
  }

  function setupControls() {
    document.querySelectorAll(".seg-btn").forEach((btn) => {
      btn.addEventListener("click", () => chooseTool(btn.dataset.tool));
    });

    document.getElementById("btnDeletePuzzle").addEventListener("click", () => {
      if (state.view) deleteSession(state.view.active_session_id);
    });

    document.getElementById("btnThemeToggle").addEventListener("click", () => {
      const root = document.documentElement;
      const next = root.getAttribute("data-theme") === "dark" ? "light" : "dark";
      root.classList.add("theme-switching");
      root.setAttribute("data-theme", next);
      localStorage.setItem("aquagrid_theme", next);
      syncThemeButtonLabel(next);
      void root.offsetHeight;
      requestAnimationFrame(() => root.classList.remove("theme-switching"));
    });

    const savedTheme = localStorage.getItem("aquagrid_theme");
    if (savedTheme === "dark" || savedTheme === "light") {
      document.documentElement.setAttribute("data-theme", savedTheme);
    }

    const languageSelect = document.getElementById("languageSelect");
    const supported = Array.from(languageSelect.options, (option) => option.value);
    const preferred = [localStorage.getItem("aquagrid_language"), ...navigator.languages.map((locale) => locale.split("-")[0])];
    languageSelect.value = preferred.find((language) => supported.includes(language)) || "en";
    applyLanguage(languageSelect.value);
    syncThemeButtonLabel(document.documentElement.getAttribute("data-theme"));

    languageSelect.addEventListener("change", () => {
      applyLanguage(languageSelect.value);
      localStorage.setItem("aquagrid_language", languageSelect.value);
      syncThemeButtonLabel(document.documentElement.getAttribute("data-theme"));
      hideStatusBanner();
      renderAll();
    });

    const options = document.getElementById("puzzleOptions");
    const optionsButton = document.getElementById("btnPuzzleOptions");
    options.addEventListener("beforetoggle", (e) => {
      if (e.newState !== "open") return;
      const anchor = optionsButton.getBoundingClientRect();
      options.style.top = `${Math.max(8, Math.min(anchor.bottom + 8, window.innerHeight - 170))}px`;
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
    document.getElementById("btnAutoX").addEventListener("click", () => sendAction({ type: "apply_lazy_auto_x" }));

    document.getElementById("btnVerify").addEventListener("click", async () => {
      try {
        const rep = await api("/api/verify", { method: "POST" });
        state.verifyOverlay = {
          wrongTanks: new Set(rep.wrong_tanks.map((c) => keyOf(c.row, c.col))),
          wrongExclusions: new Set(rep.wrong_exclusions.map((c) => keyOf(c.row, c.col))),
          wrongLinks: new Set(rep.wrong_links.map((c) => keyOf(c.row, c.col))),
          wrongSides: new Set((rep.wrong_sides || []).map((s) => sideKey(s.house, s.cell))),
        };
        if (rep.is_solved) showStatusBanner("success", rep.summary);
        else if (rep.is_solvable_from_here) showStatusBanner("info", rep.summary);
        else showStatusBanner("warning", rep.summary);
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

    // Checkpoints & Git Branches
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
        showSnackbar("Created and switched to new branch");
      } catch (err) {
        showSnackbar(err.message);
      }
    });

    // Close modals
    document.querySelectorAll("[data-close]").forEach((btn) => {
      btn.addEventListener("click", () => {
        document.getElementById(btn.dataset.close).close();
      });
    });

    // Import & Export modal
    setupTabGroup([
      document.getElementById("tabImportBtn"),
      document.getElementById("tabExportBtn"),
      document.getElementById("tabLlmBtn"),
    ]);

    document.getElementById("btnOpenImport").addEventListener("click", () => {
      document.getElementById("importErrorBox").classList.add("hidden");
      document.getElementById("modalImport").showModal();
    });

    document.getElementById("btnDownloadSave").addEventListener("click", async () => {
      try {
        const res = await api("/api/export/game");
        downloadJsonFile(res.filename, res.json);
        showSnackbar(t("Saved game to {filename}", { filename: res.filename }));
      } catch (err) {
        showSnackbar(err.message);
      }
    });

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

    document.getElementById("btnDownloadBlank").addEventListener("click", async () => {
      try {
        const res = await api("/api/export");
        downloadJsonFile(res.filename, res.json);
        showSnackbar(t("Saved blank puzzle to {filename}", { filename: res.filename }));
      } catch (err) {
        showSnackbar(err.message);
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

    document.getElementById("btnCopyPrompt").addEventListener("click", async () => {
      if (!state.view) return;
      try {
        await navigator.clipboard.writeText(state.view.llm_prompt);
        showSnackbar("LLM prompt copied to clipboard");
      } catch {
        showSnackbar("Clipboard unavailable — copy from the preview box below");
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
          showStatusBanner("warning", res.warnings.map((w) => t(w)).join(" "));
        } else {
          showSnackbar("Puzzle imported and verified uniquely solvable!");
        }
      } catch (err) {
        errBox.textContent = t(err.message);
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
    const generatorDialog = document.getElementById("modalGenerator");
    const genSubmit = document.getElementById("btnSubmitGenerate");
    const genControls = generatorDialog.querySelectorAll("button, input");

    function syncGeneratorDifficulty() {
      document.querySelectorAll("#genDifficultyGroup .gen-diff-card").forEach((btn) => {
        btn.setAttribute("aria-checked", String(btn.dataset.difficulty === state.generator.difficulty));
      });
    }

    function syncGeneratorSize() {
      const gen = state.generator;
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
      genSubmit.textContent = t("Generate puzzle");
      syncGeneratorDifficulty();
      syncGeneratorSize();
      generatorDialog.showModal();
    });

    generatorDialog.addEventListener("cancel", (event) => {
      if (state.generator.busy) event.preventDefault();
    });

    document.getElementById("genDifficultyGroup").addEventListener("click", (e) => {
      const btn = e.target.closest(".gen-diff-card");
      if (!btn) return;
      state.generator.difficulty = btn.dataset.difficulty;
      syncGeneratorDifficulty();
    });

    document.getElementById("genSizeChips").addEventListener("click", (e) => {
      const chip = e.target.closest(".gen-size-chip");
      if (!chip) return;
      state.generator.width = Number(chip.dataset.w);
      state.generator.height = Number(chip.dataset.h);
      syncGeneratorSize();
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

    genSubmit.addEventListener("click", async () => {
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

      state.generator.busy = true;
      genControls.forEach((control) => { control.disabled = true; });
      genSubmit.textContent = t("Generating…");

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
        generatorDialog.close();
        document.getElementById("genTitle").value = "";
        applyView(res.view);
        const difficulty = t(difficultyLabels[res.actual_difficulty]);
        if (res.actual_difficulty !== res.requested_difficulty) {
          showStatusBanner("warning", t("Requested: {requested}. Generated: {actual}.", {
            requested: t(difficultyLabels[res.requested_difficulty]),
            actual: difficulty,
          }));
        } else {
          showSnackbar(
            t("Generated {width}×{height} puzzle ({difficulty}, {houses} houses)", {
              width: w,
              height: h,
              difficulty,
              houses: res.houses_count,
            })
          );
        }
      } catch (err) {
        errBox.textContent = err.message;
        errBox.classList.remove("hidden");
      } finally {
        state.generator.busy = false;
        genControls.forEach((control) => { control.disabled = false; });
        genSubmit.textContent = t("Generate puzzle");
        if (generatorDialog.open) genSubmit.focus();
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
          showStatusBanner("warning", res.warnings.map((w) => t(w)).join(" "));
        } else {
          showSnackbar("Custom puzzle created!");
        }
      } catch (err) {
        errBox.textContent = t(err.message);
        errBox.classList.remove("hidden");
      }
    });

    // Library Modal
    document.getElementById("btnOpenPresets").addEventListener("click", () => {
      document.getElementById("modalPresets").showModal();
    });
    setupTabGroup([
      document.getElementById("btnLocalLibrary"),
      document.getElementById("btnPublicLibrary"),
    ]);
    document.getElementById("presetSearch").addEventListener("input", () => {
      if (state.view) renderCatalog(state.view);
    });

    const publishCurrent = async () => {
      try {
        applyView(await api("/api/presets/publish", { method: "POST" }), false);
        showSnackbar("Published active puzzle to Public catalog");
      } catch (err) {
        showSnackbar(err.message);
      }
    };
    document.getElementById("btnPublishCurrent").addEventListener("click", publishCurrent);
    document.getElementById("btnPublishCurrentTop").addEventListener("click", publishCurrent);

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
      if (tool) chooseTool(tool);
    });

    new ResizeObserver(() => {
      if (state.view) renderLinks(state.view);
    }).observe(document.getElementById("boardContainer"));

    new ResizeObserver(() => {
      if (state.view && state.gitGraphRender) state.gitGraphRender();
    }).observe(document.getElementById("gitGraph"));
  }

  setupBoardInteractions();
  setupControls();
  loadInitial();
})();
