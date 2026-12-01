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
  const heading = await page.locator(".puzzle-heading").boundingBox();
  const board = await page.locator(".board-toolbar").boundingBox();
  assert.ok(board.y - heading.y - heading.height < 40, "Board should stay close to the puzzle heading");
  await mkdir("browser-captures", { recursive: true });
  await page.screenshot({ path: "browser-captures/desktop.png", fullPage: true });

  await page.getByRole("button", { name: "Library", exact: true }).click();
  await page.getByRole("button", { name: "Public catalog" }).click();
  const entries = page.locator("#sharedPresetsList .catalog-entry");
  await entries.first().waitFor();
  const [download] = await Promise.all([
    page.waitForEvent("download"), entries.first().getByRole("button", { name: "Download puzzle" }).click(),
  ]);
  const blank = JSON.parse(await readFile(await download.path(), "utf8"));
  assert.ok(blank.rows.every((row) => /^[.H]+$/.test(row)));
  assert.equal(blank.branches, undefined);
  await entries.first().getByRole("button", { name: "Add & play" }).click();
  await page.locator("#modalPresets").waitFor({ state: "hidden" });

  const cell = page.locator(".grid-cell:not(.house-cell)").first();
  const mark = page.locator(".grid-cell:not(.house-cell)").first().and(page.locator(".excluded-cell"));
  await cell.focus();
  await page.keyboard.press("2");
  await page.keyboard.press("Enter");
  await mark.waitFor();
  await page.locator(".progress-details > summary").click();
  await page.locator("#inputCheckpointName").fill("Browser checkpoint");
  await page.locator("#btnSaveCheckpoint").click();
  await page.getByText("Browser checkpoint", { exact: true }).waitFor();
  await page.reload();
  await ready();
  await mark.waitFor();
  await page.locator(".progress-details > summary").click();
  await page.getByText("Browser checkpoint", { exact: true }).waitFor();
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await mark.waitFor({ state: "detached" });
  await page.reload();
  await ready();
  await page.getByRole("button", { name: "Redo", exact: true }).click();
  await mark.waitFor();

  await page.locator(".progress-details > summary").click();
  await page.locator("#inputCheckpointName").fill("Try a second cell");
  await page.locator("#btnForkBranch").click();
  await page.locator("#metaBranch").getByText("Try a second cell", { exact: false }).waitFor();
  const second = page.locator(".grid-cell:not(.house-cell)").nth(1);
  await second.focus();
  await page.keyboard.press("3");
  await page.keyboard.press("Enter");
  await second.and(page.locator(".note-cell")).waitFor();
  page.once("dialog", (dialog) => dialog.accept());
  await page.getByRole("button", { name: "Merge into main" }).click();
  await page.getByText("Branch: main", { exact: true }).waitFor();
  await second.and(page.locator(".note-cell")).waitFor();
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await second.and(page.locator(".note-cell")).waitFor({ state: "detached" });

  await page.locator("#btnOpenGenerator").click();
  await page.locator("#modalGenerator").waitFor({ state: "visible" });
  await page.locator("#genDifficultyGroup [data-difficulty='hard']").click();
  await page.locator("#genSizeChips [data-w='8'][data-h='8']").click();
  await page.locator("#btnSubmitGenerate").click();
  await page.locator("#modalGenerator").waitFor({ state: "hidden" });
  await page.locator("#metaSize").getByText("8 × 8", { exact: true }).waitFor();
  await page.locator(".grid-cell[data-position='7,7']").waitFor();

  const fresh = await browser.newPage();
  await fresh.goto(origin);
  await fresh.locator(".grid-cell").first().waitFor();
  assert.equal(await fresh.locator(".excluded-cell").count(), 0);
  const files = await readdir(process.env.AQUAGRID_DATA_DIR).catch((error) => {
    if (error.code === "ENOENT") return [];
    throw error;
  });
  assert.ok(!files.includes("aquagrid_state.json"), `Server wrote a progress file: ${files}`);

  const phone = await browser.newContext({ locale: "en-US", viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  const mobile = await phone.newPage();
  await mobile.goto(origin);
  await mobile.locator(".grid-cell").first().waitFor();
  assert.ok(await mobile.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth));
  await mobile.screenshot({ path: "browser-captures/mobile.png", fullPage: true });
  for (const [locale, title] of [
    ["pl", "Jak grać w Architekta"], ["ru", "Как играть в «Архитект»"], ["de", "So spielst du Architekt"], ["en", "How to play Architekt"],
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
