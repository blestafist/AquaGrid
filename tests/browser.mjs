import assert from "node:assert/strict";
import { mkdir, readdir, readFile } from "node:fs/promises";
import { chromium } from "playwright";

const origin = "http://127.0.0.1:8080";
const browser = await chromium.launch();
try {
  const context = await browser.newContext({ locale: "en-US", viewport: { width: 1440, height: 980 } });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const ready = () => page.locator(".grid-cell[data-position='0,0']").waitFor();
  await page.goto(origin);
  await ready();

  // Verify clutter was removed and board scales comfortably
  assert.equal(await page.locator("#metaBranch, #stepBadge, #boardHint, .library-workspaces").count(), 0);
  const heading = await page.locator(".puzzle-heading").boundingBox();
  const board = await page.locator(".board-toolbar").boundingBox();
  assert.ok(board.y - heading.y - heading.height < 40, "Board should stay close to the puzzle heading");
  const cellBox = await page.locator(".grid-cell[data-position='0,0']").boundingBox();
  assert.ok(cellBox.width >= 54, `Expected larger cozy grid cells on desktop, got ${cellBox.width}px`);

  // An open board remains playable without any API requests.
  const offlineRequests = [];
  const recordRequest = (request) => {
    if (new URL(request.url()).pathname.startsWith("/api/")) offlineRequests.push(request.url());
  };
  page.on("request", recordRequest);
  await context.setOffline(true);

  // Block a house side by clicking its edge, then with Shift+Arrow; both are undoable
  const house = page.locator(".grid-cell[data-position='0,1']");
  const blockedSides = page.locator(".side-handle.blocked");
  await house.hover();
  await house.locator(".side-handle.side-right").click();
  await blockedSides.first().waitFor();
  assert.equal(await blockedSides.count(), 1);
  assert.match(await house.getAttribute("aria-label"), /Blocked sides: Right/);
  await page.locator(".grid-cell[data-position='0,1']").focus();
  await page.keyboard.press("Shift+ArrowLeft");
  await page.waitForFunction(() => document.querySelectorAll(".side-handle.blocked").length === 2);
  await page.locator(".grid-cell[data-position='0,1'] .side-handle.side-right").click();
  await page.waitForFunction(() => document.querySelectorAll(".side-handle.blocked").length === 1);
  for (let i = 0; i < 3; i++) await page.getByRole("button", { name: "Undo", exact: true }).click();
  await blockedSides.first().waitFor({ state: "detached" });

  const tankCell = page.locator(".grid-cell[data-position='0,0']");
  const placedTank = tankCell.and(page.locator(".tank-cell"));
  await page.locator("#toggleLazy").check();
  await page.locator(".grid-cell[data-position='1,0'].excluded-cell").waitFor();
  const neighbor = page.locator(".grid-cell[data-position='0,2']");
  assert.ok(!(await neighbor.getAttribute("class")).includes("excluded-cell"));
  await tankCell.click();
  await placedTank.waitFor();
  await neighbor.and(page.locator(".excluded-cell")).waitFor();
  await page.locator("#linkOverlay line").waitFor({ state: "attached" });
  await page.locator("#btnUndo").click();
  await placedTank.waitFor({ state: "detached" });
  await page.locator("#btnRedo").click();
  await placedTank.waitFor();
  assert.deepEqual(offlineRequests, []);
  page.off("request", recordRequest);
  await context.setOffline(false);
  await page.reload();
  await placedTank.waitFor();
  await page.locator("#btnUndo").click();
  await placedTank.waitFor({ state: "detached" });
  await page.locator("#btnUndo").click();
  await neighbor.and(page.locator(".excluded-cell")).waitFor({ state: "detached" });
  await page.locator("#toggleLazy").uncheck();

  await mkdir("browser-captures", { recursive: true });
  await page.screenshot({ path: "browser-captures/desktop.png", fullPage: true });

  // Separate Import / Export dialog tabs
  await page.getByRole("button", { name: "Import / Export", exact: true }).click();
  await page.getByRole("tab", { name: "Export" }).click();
  await page.getByRole("button", { name: "Download Save (.json)" }).waitFor();
  await page.getByRole("tab", { name: "Photo → JSON" }).click();
  await page.getByRole("button", { name: "Copy LLM Prompt" }).waitFor();
  await page.keyboard.press("Escape");

  // Library: public catalog download + add & play + delete from My puzzles
  await page.getByRole("button", { name: "Library", exact: true }).click();
  await page.getByRole("tab", { name: "Public catalog" }).click();
  const entries = page.locator("#sharedPresetsList .catalog-entry");
  await entries.first().waitFor();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    entries.first().getByRole("button", { name: "Download puzzle" }).click(),
  ]);
  const blank = JSON.parse(await readFile(await download.path(), "utf8"));
  assert.ok(blank.rows.every((row) => /^[.H]+$/.test(row)));
  assert.equal(blank.branches, undefined);
  await entries.first().getByRole("button", { name: "Add & play" }).click();
  await page.locator("#modalPresets").waitFor({ state: "hidden" });

  // Place mark, save checkpoint on Git graph, reload, undo/redo
  const cell = page.locator(".grid-cell:not(.house-cell)").first();
  const mark = page.locator(".grid-cell:not(.house-cell)").first().and(page.locator(".excluded-cell"));
  await cell.focus();
  await page.keyboard.press("2");
  await page.keyboard.press("Enter");
  await mark.waitFor();
  await page.locator("#inputCheckpointName").fill("Browser checkpoint");
  await page.locator("#btnSaveCheckpoint").click();
  await page.locator(".git-tag-cp", { hasText: "Browser checkpoint" }).waitFor();
  await page.reload();
  await ready();
  await mark.waitFor();
  await page.locator(".git-tag-cp", { hasText: "Browser checkpoint" }).waitFor();
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await mark.waitFor({ state: "detached" });
  await page.reload();
  await ready();
  await page.getByRole("button", { name: "Redo", exact: true }).click();
  await mark.waitFor();

  // Git branch fork, SVG graph check, merge into main, undo merge
  await page.locator("#inputCheckpointName").fill("Try a second cell");
  await page.locator("#btnForkBranch").click();
  await page.locator(".branch-pill.active", { hasText: "Try a second cell" }).waitFor();
  await page.waitForFunction(() => document.querySelectorAll(".git-graph-svg path").length >= 1);
  const second = page.locator(".grid-cell:not(.house-cell)").nth(1);
  await second.focus();
  await page.keyboard.press("3");
  await page.keyboard.press("Enter");
  await second.and(page.locator(".note-cell")).waitFor();
  page.once("dialog", (dialog) => dialog.accept());
  await page.locator(".branch-pill", { hasText: "Try a second cell" }).getByRole("button", { name: "Merge into main" }).click();
  await page.locator(".branch-pill.active", { hasText: "main" }).waitFor();
  await second.and(page.locator(".note-cell")).waitFor();

  // Hard reset main back to checkpoint (discards merge step, preserves side branch)
  page.once("dialog", (dialog) => dialog.accept());
  await page.locator(".git-commit-row", { hasText: "Browser checkpoint" }).getByRole("button", { name: "Reset branch to here" }).click();
  await second.and(page.locator(".note-cell")).waitFor({ state: "detached" });

  // Archive side branch -> hides from active pills, keeps history in graph & archived list
  await page.locator(".branch-pill", { hasText: "Try a second cell" }).getByRole("button", { name: "Archive branch" }).click();
  await page.locator(".branch-pill", { hasText: "Try a second cell" }).waitFor({ state: "detached" });
  await page.locator("#archivedBranches summary", { hasText: "Archived (1)" }).waitFor();
  await page.locator(".git-commit-row.is-archived", { hasText: "Try a second cell" }).waitFor();

  // Generate random solvable puzzle
  const generator = page.locator("#modalGenerator");
  await page.locator("#btnOpenGenerator").click();
  await generator.waitFor({ state: "visible" });
  await page.locator("#genWidth").fill("");
  await page.locator("#genDifficultyGroup [data-difficulty='hard']").click();
  assert.equal(await page.locator("#genWidth").inputValue(), "");
  await page.locator("#btnSubmitGenerate").click();
  await generator.getByRole("alert").filter({ hasText: "Width and height must be integers between 4 and 30." }).waitFor();
  await page.locator("#genSizeChips [data-w='8'][data-h='8']").click();
  let releaseGeneration;
  const pendingGeneration = new Promise((resolve) => { releaseGeneration = resolve; });
  const delayGeneration = async (route) => {
    if (route.request().postDataJSON().path !== "/api/generate") return route.continue();
    await pendingGeneration;
    const response = await route.fetch();
    const json = await response.json();
    if (response.ok() && json.data.actual_difficulty === "hard") {
      // Exercise fallback feedback even if this random request matches the chosen level.
      json.data.requested_difficulty = "very_hard";
    }
    await route.fulfill({ response, json });
  };
  await page.route("**/api/local", delayGeneration);
  try {
    await page.locator("#btnSubmitGenerate").click();
    await generator.getByRole("button", { name: "Generating…" }).waitFor();
    assert.ok(await generator.getByRole("button", { name: "Cancel", exact: true }).isDisabled());
    await page.keyboard.press("Escape");
    assert.ok(await generator.isVisible());
    releaseGeneration();
    await generator.waitFor({ state: "hidden" });
    await page.locator("#statusBanner").filter({ hasText: /Requested: .*\. Generated:/ }).waitFor();
  } finally {
    releaseGeneration();
    await page.unroute("**/api/local", delayGeneration);
  }
  await page.getByRole("heading", { name: /8×8/ }).waitFor();
  await page.locator(".grid-cell[data-position='7,7']").waitFor();
  assert.equal(await page.locator(".grid-cell").count(), 64);

  // Delete a puzzle from Library -> My puzzles
  await page.getByRole("button", { name: "Library", exact: true }).click();
  const initialCount = await page.locator("#localPuzzlesList .catalog-entry").count();
  assert.ok(initialCount >= 2);
  page.once("dialog", (dialog) => dialog.accept());
  await page.locator("#localPuzzlesList .catalog-entry").last().getByRole("button", { name: "Delete puzzle" }).click();
  await page.waitForFunction((expected) => document.querySelectorAll("#localPuzzlesList .catalog-entry").length === expected, initialCount - 1);
  await page.keyboard.press("Escape");

  const fresh = await browser.newPage();
  await fresh.goto(origin);
  await fresh.locator(".grid-cell").first().waitFor();
  assert.equal(await fresh.locator(".excluded-cell").count(), 0);
  const files = await readdir(process.env.AQUAGRID_DATA_DIR).catch((error) => {
    if (error.code === "ENOENT") return [];
    throw error;
  });
  assert.ok(!files.includes("aquagrid_state.json"), `Server wrote a progress file: ${files}`);

  // Mobile responsive, translations, How to play, and Dark theme capture
  const phone = await browser.newContext({ locale: "en-US", viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  const mobile = await phone.newPage();
  await mobile.goto(origin);
  await mobile.locator(".grid-cell").first().waitFor();
  assert.ok(await mobile.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth));
  const mobileCell = mobile.locator(".grid-cell[data-position='0,0']");
  const mobileTank = mobileCell.and(mobile.locator(".tank-cell"));
  await phone.setOffline(true);
  await mobileCell.tap();
  await mobileTank.waitFor();
  await mobile.locator("#btnUndo").tap();
  await mobileTank.waitFor({ state: "detached" });
  await phone.setOffline(false);
  await mobile.screenshot({ path: "browser-captures/mobile.png", fullPage: true });
  await mobile.locator("#btnOpenGenerator").tap();
  const mobileGenerator = mobile.locator("#modalGenerator");
  await mobileGenerator.locator("[data-w='6'][data-h='6']").tap();
  await mobileGenerator.locator("[data-difficulty='easy']").tap();
  await mobileGenerator.locator("#btnSubmitGenerate").tap();
  await mobileGenerator.waitFor({ state: "hidden" });
  await mobile.getByRole("heading", { name: /6×6/ }).waitFor();
  for (const [locale, title] of [
    ["pl", "Jak grać w Architekta"],
    ["ru", "Как играть в «Архитект»"],
    ["de", "So spielst du Architekt"],
    ["en", "How to play Architekt"],
  ]) {
    await mobile.locator("#languageSelect").selectOption(locale);
    await mobile.locator("#btnBoardHelp").tap();
    await mobile.getByRole("heading", { name: title, exact: true }).waitFor();
    await mobile.keyboard.press("Escape");
    assert.equal(await mobile.locator("html").getAttribute("lang"), locale);
  }
  await mobile.getByRole("button", { name: "Dark theme" }).tap();
  assert.equal(await mobile.locator("html").getAttribute("data-theme"), "dark");
  await mobile.screenshot({ path: "browser-captures/mobile-dark.png", fullPage: true });
  assert.deepEqual(errors, []);
} finally {
  await browser.close();
}
