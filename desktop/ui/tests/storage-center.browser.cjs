// Run from the repository root with Playwright available. In-memory build; all IPC and HTTP mocked.
const { chromium } = require(process.env.CHROMIUM_PATH ? "playwright-core" : "playwright");
const { resolve } = require("node:path");
const { createRequire } = require("node:module");
const { pathToFileURL } = require("node:url");
const assert = require("node:assert/strict");
(async () => {
  const ui = resolve("desktop/ui");
  const loader = createRequire(resolve(ui, "package.json"));
  const dependency = (name) => import(pathToFileURL(loader.resolve(name)));
  const { build } = await dependency("vite");
  const vue = (await dependency("@vitejs/plugin-vue")).default;
  const { output } = await build({
    root: ui,
    configFile: false,
    plugins: [vue()],
    build: { write: false },
    logLevel: "error",
  });
  const files = new Map(
    output.map((asset) => ["/" + asset.fileName, asset.source ?? asset.code]),
  );
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH || undefined,
    headless: true,
  });
  const failures = [];
  try {
    const page = await browser.newPage({ reducedMotion: "reduce" });
    page.setDefaultTimeout(5000);
    page.on("pageerror", (e) => failures.push(e.message));
    await page.route("**/*", (route) => {
      const url = new URL(route.request().url());
      if (url.hostname !== "deck.invalid") return route.abort();
      const path = url.pathname === "/" ? "/index.html" : url.pathname;
      return route.fulfill({
        body: files.get(path) || "",
        contentType: path.endsWith(".js")
          ? "application/javascript"
          : path.endsWith(".css")
            ? "text/css"
            : "text/html",
      });
    });
    const screen = async (name) => {
      if (process.env.STORAGE_PROOFS)
        await page.screenshot({
          path: resolve(process.env.STORAGE_PROOFS, name + ".png"),
        });
    };
    await page.addInitScript(() => {
      localStorage.setItem("wumode.deck.language", location.search.slice(1));
      const selected = "D:\\Fixture";
      const scan = {
        id: 5,
        started: Math.floor(Date.now() / 1000) - 10,
        status: "complete",
        files: 4,
        bytes: 10000,
        allocated: 10000,
        excluded: 0,
        links: 0,
        offline: 0,
        errors: 0,
        ranges: [selected],
        available: true,
      };
      const folder = "D:\\Archive\\" + "Very long folder ".repeat(18);
      window.calls = [];
      window.historyRows = [];
      window.seq = 1;
      window.__TAURI_INTERNALS__ = {
        metadata: {
          currentWindow: { label: "main" },
          currentWebview: { label: "main" },
        },
        invoke: async (op, args = {}) => {
          window.calls.push({ op, args });
          if (op === "deck_pairing") return false;
          if (op === "snapshot")
            return {
              sequence: window.seq,
              busy: false,
              ready: true,
              paused: false,
              failure: false,
              progress: null,
            };
          if (op === "scans") return window.historyRows;
          if (op === "scan_choices")
            return [{ label: "D:\\Saved", id: Array(16).fill(2) }];
          if (op === "pick_inventory_folder")
            return { receipt: 14, label: selected };
          if (op === "start_inventory_folder") {
            window.seq++;
            window.historyRows = [scan, { ...scan, id: 4, ranges: [folder] }];
            return { id: 5, label: selected, remembered: args.remember };
          }
          if (op === "inventory_map") {
            const categories = {
              all: ["models", "projects", "cache", "other"],
              models: ["gguf", "safetensors", "onnx", "other"],
              projects: ["source", "assets", "tests", "docs"],
            };
            return {
              id: args.id,
              groups: categories[args.filter].map((key, i) => ({
                key,
                count: 2,
                bytes: [5400, 2400, 1400, 800][i],
              })),
              rows: [
                { path: "assets/cover.png", bytes: 4200 },
                { path: "draft/cover.png", bytes: 1200 },
              ],
            };
          }
          if (op === "check_duplicates")
            return {
              stats: {
                eligible: 2,
                checked: 2,
                groups: 1,
                skipped: 0,
                matched: 2,
                read_bytes: 28,
              },
              rows: ["A/photo.png", "B/photo.png"].map((path, i) => ({
                entry: i + 1,
                path,
                copies: 2,
                group: 1,
                bytes: 14,
              })),
            };
          if (op === "results") return [];
          if (op === "project_index")
            return { items: [], tasks: [], choices: [] };
          if (op === "patrol")
            return {
              choices: [],
              rows: [],
              plan: { roots: [], hour: 9, alerts: false },
            };
          if (op === "worktree_patrol" && args.action === "read")
            return { enabled: false };
          if (op === "list_disks")
            return [{ letter: "D", free: 1000, total: 3000 }];
          if (op === "cleanup_records")
            return {
              rules: [],
              holds: [
                { relative: "photo.png", at: 1, bytes: 222, phase: "held" },
              ],
              audit: [
                {
                  object: "purged.txt",
                  at: 1,
                  action: "purge",
                  outcome: "verified",
                },
              ],
            };
          if (op === "worktree_patrol" && args.action === "history")
            return {
              history: [
                {
                  path: "D:\\Build",
                  kind: "Rust 构建缓存",
                  time: 1,
                  bytes: 222,
                },
              ],
            };
          if (op === "deletion_summary") {
            if (window.problem === "failure") throw Error("blocked");
            if (window.problem === "timeout") return new Promise(() => {});
            const data = {
              global: false,
              scheduled: true,
              paused: false,
              hour: 9,
              running: true,
              roots: [selected],
              projects: ["ready", "waiting", "unapproved", "protected"].map(
                (status, i) => ({
                  repo: selected + "\\" + ["Orion", "Atlas", "Test", "Demo"][i],
                  status,
                  grant:
                    status === "unapproved"
                      ? null
                      : {
                          automatic: true,
                          hours: 24,
                          types: ["Rust 构建缓存"],
                          keep: 2,
                        },
                }),
              ),
              budgets: [],
            };
            if (window.problem === "partial") delete data.roots;
            return data;
          }
          if (op === "local_status")
            return {
              reply: { state: "ready" },
              job: null,
              last: { started: scan.started, files: 1 },
            };
          if (op === "access_status")
            return {
              sequence: 1,
              monitor: null,
              pairing: null,
              scan: null,
              check: null,
            };
          return null;
        },
      };
    });
    const go = (id) =>
      page.evaluate(
        (id) => dispatchEvent(new CustomEvent("deck-go", { detail: id })),
        id,
      );
    const dlg = page.locator("dialog[data-storage-center][open]");
    const at = (id) =>
      page.locator('dialog[open][data-page="' + id + '"]').waitFor();
    const link = (id) => dlg.locator('[data-storage-link="' + id + '"]');
    const calls = (name) =>
      page.evaluate((name) => window.calls.filter((v) => v.op === name), name);
    const esc = () => page.keyboard.press("Escape");
    for (const [width, height] of [
      [840, 570],
      [672, 456],
    ]) {
      await page.setViewportSize({ width, height });
      for (const lang of ["zh-CN", "en-US"]) {
        await page.goto("https://deck.invalid/?" + lang);
        await page
          .locator("[data-storage]")
          .first()
          .waitFor({ state: "attached" });
        await go("storage");
        await at("storage");
        assert.deepEqual(
          await dlg
            .locator(".entry")
            .evaluateAll((els) => els.map((el) => el.dataset.storageLink)),
          [
            "files",
            "savedFolders",
            "scan",
            "dupes",
            "scanHistory",
            "policies",
            "restore",
            "cleanup",
            "report",
            "protection",
          ],
        );
        await dlg.locator("progress").waitFor();
        await link("dupes").click();
        await at("dupes");
        await dlg.locator(".lead").waitFor();
        await link("scan").click();
        await at("scan");
        await dlg.locator("[data-choice]:focus").waitFor();
        assert(await dlg.locator("[data-start-folder]").isDisabled());
        await dlg.locator("[data-pick]").click();
        await dlg.locator("[data-picked]").waitFor();
        assert.equal((await calls("start_inventory_folder")).length, 0);
        await dlg.locator("[data-start-folder]").click();
        const tile = dlg.locator("[data-block]").first();
        await tile.waitFor();
        assert.equal(
          (await calls("start_inventory_folder"))[0].args.remember,
          false,
        );
        const box = await tile.boundingBox();
        const expected = Math.max(185, 0.38 * height);
        assert(
          Math.abs(box.height - expected) < 1 && box.y + box.height < height,
        );
        console.log(
          lang,
          width,
          height,
          "map",
          box.height,
          "expected",
          expected,
          "delta",
          box.height - expected,
        );
        assert.equal(
          await dlg
            .locator(".storage-scroll")
            .evaluate((el) => el.scrollWidth - el.clientWidth),
          0,
        );
        await screen("map-" + lang + "-" + width);
        const filters = dlg.locator("[data-filter]");
        const options = dlg.locator(".map-filters button");
        assert.equal(await filters.getAttribute("aria-expanded"), "false");
        assert.equal(await tile.evaluate(el => getComputedStyle(el.parentElement).gap), "3px");
        assert(await dlg.locator("[data-block]").evaluateAll(blocks =>
          blocks.length > 1 && blocks.every(b => b.innerText.includes("%") && !b.innerText.includes("NaN"))));
        for (const [from, to] of [[0, 2], [2, 0], [0, 1]]) {
          await filters.click();
          assert.equal(await filters.getAttribute("aria-expanded"), "true");
          assert.deepEqual(await options.evaluateAll(rows => rows.map(b => b.getAttribute("aria-pressed"))),
            [0, 1, 2].map(i => String(i === from)));
          await options.nth(to).click();
          assert.equal(await filters.getAttribute("aria-expanded"), "false");
          assert.equal(await options.count(), 0);
        }
        assert.equal((await calls("start_inventory_folder")).length, 1);
        const model = dlg.locator('[data-block="gguf"]');
        await model.focus();
        const scroll = await dlg
          .locator(".storage-scroll")
          .evaluate((el) => el.scrollTop);
        await page.keyboard.press("Enter");
        await dlg.locator("[data-back-map]:focus").waitFor();
        await dlg.locator(".map-line").first().waitFor();
        await esc();
        await dlg.locator('[data-block="gguf"]:focus').waitFor();
        assert.equal(
          await dlg.locator(".storage-scroll").evaluate((el) => el.scrollTop),
          scroll,
        );
        await esc();
        await at("dupes");
        assert.equal((await calls("check_duplicates")).length, 0);
        await dlg.locator("[data-start-check]").click();
        await dlg.locator(".member").first().waitFor();
        assert.equal((await calls("check_duplicates"))[0].args.filter.id, 5);
        await esc();
        await at("storage");
        await link("scanHistory").click();
        await link("4").click();
        await tile.waitFor();
        assert.equal((await calls("inventory_map")).at(-1).args.id, 4);
        await link("dupes").click();
        await at("dupes");
        assert.equal(
          await dlg.locator("label select").first().inputValue(),
          "4",
        );
        assert(
          await dlg
            .locator(".storage-scroll")
            .evaluate((el) => el.scrollWidth <= el.clientWidth + 1),
        );
        assert.equal((await calls("check_duplicates")).length, 1);
        await esc();
        await at("scanHistory");
        await tile.waitFor();
        await esc();
        await dlg.locator('[data-storage-link="4"]:focus').waitFor();
        await esc();
        await at("storage");
        if (width === 840 && lang === "zh-CN") {
          await link("policies").click();
          await at("policies");
          await dlg.locator(".project").first().waitFor();
          await screen("policy-success");
          await dlg.locator("[data-storage-search]").click();
          await page.locator(".finder input:focus").waitFor();
          await esc();
          await dlg.locator("[data-storage-search]:focus").waitFor();
          await page.setViewportSize({ width: 1140, height: 760 });
          await screen("policy-success-1140");
          await page.setViewportSize({ width, height });
          for (const term of [
            "已关闭",
            "运行中",
            "已达到条件",
            "尚未到期",
            "未授权",
            "已保护",
          ])
            assert((await dlg.innerText()).includes(term));
          await link("restore").click();
          await at("restore");
          await dlg.locator(".project").first().waitFor();
          for (const term of ["可核对后恢复", "缓存已清除", "永久移除"])
            assert((await dlg.innerText()).includes(term));
          await esc();
          await at("policies");
          await dlg.locator('[data-storage-link="restore"]:focus').waitFor();
          await dlg
            .locator(".storage-scroll")
            .evaluate((el) => (el.scrollTop = 0));
          for (const state of ["partial", "failure", "timeout", "recovery"]) {
            await page.evaluate((state) => (window.problem = state), state);
            await dlg.locator("[data-recheck]").click();
            await dlg
              .locator("[data-recheck]:enabled")
              .waitFor({ timeout: 8000 });
            if (state === "recovery")
              await dlg.locator(".project").first().waitFor();
            else {
              assert(
                (await dlg.locator("[role=alert]").innerText()).includes(
                  "当前是否执行未知",
                ),
              );
              assert((await dlg.innerText()).includes("范围未知"));
              if (state !== "partial")
                assert(!(await dlg.innerText()).includes("已关闭\n"));
            }
            await screen("policy-" + state);
          }
          assert.deepEqual(
            (await calls("worktree_patrol")).map((v) => v.args.action),
            ["history"],
          );
          await link("automation").click();
          assert.equal(
            JSON.parse((await calls("worktree_manager")).at(-1).args.values[0])
              .page,
            "automation",
          );
          for (const id of ["protection", "report", "cleanup"]) {
            await link(id).click();
            const parent = page
              .locator("main:visible [data-review-link=policies]")
              .first();
            await parent.waitFor();
            if (id !== "protection") {
              await page
                .locator("main:visible [data-review-link=restore]")
                .first()
                .click();
              await at("restore");
              await esc();
              await parent.waitFor();
            }
            await parent.click();
            await at("policies");
          }
          assert(
            !(await calls("worktree_patrol")).some(
              (v) => !["read", "history"].includes(v.args.action),
            ),
          );
          assert.equal((await calls("cleanup_action")).length, 0);
          assert.equal(
            (await calls("patrol")).filter((v) => v.args.action.kind !== "read")
              .length,
            0,
          );
        }
      }
    }
    assert.deepEqual(failures, []);
  } finally {
    await browser.close();
  }
})().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
