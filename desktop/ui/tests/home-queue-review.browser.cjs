// Isolated decision, queue and long-text regression. Never uses the native bridge.
const { chromium } = require("playwright-core");
const { join } = require("node:path");
const { readFileSync, mkdirSync } = require("node:fs");
const assert = require("node:assert/strict");
(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH || undefined,
    headless: true,
  });
  const errors = [];
  const capture = process.env.DECK_CAPTURE;
  if (capture) mkdirSync(capture, { recursive: true });
  try {
    for (const width of [840, 1140]) {
      const p = await browser.newPage({
        locale: "zh-CN",
        viewport: { width, height: 700 },
        reducedMotion: "reduce",
      });
      p.setDefaultTimeout(5000);
      p.on("pageerror", (err) => errors.push(err.message));
      await p.route("**/*", (route) => {
        const url = new URL(route.request().url());
        if (
          url.origin !== "https://fixture.invalid" ||
          !/^\/(assets\/[\w.-]+)?$/.test(url.pathname)
        )
          return route.abort();
        const file = url.pathname === "/" ? "index.html" : url.pathname;
        return route.fulfill({
          body: readFileSync(
            join(process.env.DECK_DIST || join(__dirname, "../dist"), file),
          ),
          contentType: file.endsWith(".html")
            ? "text/html;charset=utf-8"
            : file.endsWith(".css")
              ? "text/css"
              : "text/javascript",
        });
      });
      await p.addInitScript(() => {
        localStorage.setItem("wumode.deck.language", "zh-CN");
        const projects = [1, 2].map((n) => ({
          id: [n],
          root: [n],
          name: "项目" + n + "x".repeat(55),
          location: "D:\\long\\" + "z".repeat(140) + n,
          archived: false,
        }));
        const tasks = projects.map((p, i) => ({
          title: "任务" + i + "t".repeat(76),
          branch: "task-" + i,
          repo: p.location,
          path: "E:\\jobs\\task-" + i,
          phase: "paused",
          updated: Date.now() - i * 60000,
          codex: false,
          result: "",
        }));
        const request = (n) => ({
          request: "id-" + n,
          status: "running",
          card: {
            request: "id-" + n,
            ticket: "T-" + n,
            project: "P".repeat(90),
            revision: 1,
            execution: "run-" + n,
            prompt: "status " + n,
            phase: "review",
            native: true,
            text_task: true,
            codex: true,
            preview: {
              version: "v1",
              epoch: "2",
              device: "local",
              proof: "auth" + n,
              expires: Math.floor(Date.now() / 1000) + 1800,
            },
          },
        });
        const snap = (window.snap = {
          sequence: 1,
          batch: [],
          paused: false,
          busy: false,
          ready: true,
          progress: null,
          failure: false,
        });
        window.fill = () => {
          snap.batch = [request(1), request(2)];
          snap.sequence++;
        };
        window.ops = [];
        window.__TAURI_INTERNALS__ = {
          metadata: {
            currentWindow: { label: "main" },
            currentWebview: { label: "main" },
          },
          invoke: async (op, args = {}) => {
            window.ops.push(op);
            if (op === "deck_pairing") return true;
            if (op === "local_analysis_sources")
              return window.reviewAccess
                ? {
                    config: {
                      name: "isolated-review",
                      endpoint: { protocol: "ollama", port: 11434 },
                    },
                    models: [],
                  }
                : null;
            if (op === "ticket_review") throw "测试服务不可用";
            if (op === "close_explanation") return null;
            if (op === "snapshot") return structuredClone(snap);
            if (op === "invalidate_binding") return ++snap.sequence;
            if (op === "project_index" && args.action.kind === "home")
              return structuredClone({ items: projects, tasks, choices: [] });
            if (op === "local_task" && args.request.kind === "progress") {
              const task = tasks.find((t) => t.branch === args.request.branch);
              task.phase = args.request.phase;
              task.updated = Date.now();
              tasks.sort((a, b) => b.updated - a.updated);
              return { ended: true };
            }
            if (op === "workspace_read")
              return { scope: "local", items: [], events: [], decisions: [] };
            if (op === "access_status") return { sequence: 1 };
            if (op === "cleanup_records")
              return { rules: [], holds: [], operations: [] };
            if (op === "model_settings_read")
              return { revision: 1, preference: null, invalid: false };
            if (op === "worktree_manager") return { pending: 0 };
            if (
              [
                "scans",
                "scan_choices",
                "ai_catalog",
                "results",
                "recent_tasks",
                "development_history",
                "token_meter",
                "deck_budget_scopes",
              ].includes(op)
            )
              return [];
            if (
              [
                "deck_destination",
                "assistant_connection",
                "set_deck_language",
                "deck_main",
              ].includes(op)
            )
              return null;
            throw Error("Blocked " + op);
          },
        };
      });
      await p.goto("https://fixture.invalid/");
      const home = p.locator("[data-discovery-home]");
      const check = async (name) => {
        const overflow = await home.evaluate((el) =>
          [
            el,
            ...el.querySelectorAll(
              ".paper,.queue,.task-title,.request,.requests,.actions,.row",
            ),
          ]
            .filter((e) => e.clientWidth && e.scrollWidth > e.clientWidth + 1)
            .map((e) => [e.className, e.scrollWidth, e.clientWidth]),
        );
        assert.deepEqual(overflow, [], name);
        if (capture)
          await p.screenshot({ path: join(capture, name + width + ".png") });
      };
      const click = (name) =>
        home.getByRole("button", { name, exact: true }).click();
      await home.locator(".ongoing").waitFor();
      await check("local");
      const density = await home
        .locator("[data-project-id]")
        .evaluateAll((rows) =>
          rows.map((r) => Math.round(r.getBoundingClientRect().height)),
        );
      assert(Math.abs(density[0] - density[1]) <= 2);
      await click("最近会话");
      await home.locator("[data-task-id='task-1']").click();
      const dlg = p.locator("dialog[open]").last();
      await dlg.getByRole("button", { name: "继续任务" }).click();
      await dlg.getByRole("button", { name: "暂停任务" }).waitFor();
      assert((await dlg.innerText()).includes("E:\\jobs\\task-1"));
      await p.keyboard.press("Escape");
      await dlg.waitFor({ state: "hidden" });
      assert.equal(
        await home
          .locator("[data-task-id]")
          .first()
          .getAttribute("data-task-id"),
        "task-1",
      );
      await click("最近项目");
      assert.equal(
        await home
          .locator("[data-project-id]")
          .first()
          .getAttribute("data-project-id"),
        "2",
      );
      await p.evaluate(() => window.fill());
      const rows = home.locator(".requests button");
      await rows.last().click();
      await check("queue");
      const follow = home.locator("[data-follow-ups]");
      await follow.locator("summary").click();
      await follow.locator("select").selectOption("Hub");
      const notice = follow.locator("button").filter({hasText:"T-2"});
      await notice.click();
      await p.locator("[data-ux=tasks] h1").waitFor();
      await p.locator(".subnav button").filter({hasText:"返回"}).first().click();
      await notice.waitFor();
      assert.equal(await follow.locator("select").inputValue(),"Hub");
      assert.equal(await notice.getAttribute("aria-pressed"),"true");
      assert(await notice.evaluate(el=>document.activeElement===el));
      await follow.locator("summary").click();
      await p.evaluate(() => {
        window.snap.batch.reverse();
        window.snap.sequence++;
      });
      await home
        .locator(".requests button:first-child[aria-pressed=true]")
        .filter({ hasText: "T-2" })
        .waitFor();
      await p.keyboard.press("Alt+Home");
      await p
        .locator("[data-queue-status]")
        .filter({ hasText: "待处理请求 · 2" })
        .waitFor();
      await p.keyboard.press("Escape");
      await p.evaluate(() => {
        window.snap.failure = true;
        window.snap.sequence++;
      });
      await home.getByText("远端请求暂不可读").waitFor();
      assert(!(await home.innerText()).includes("所有请求已处理"));
      await p.evaluate(() => {
        window.snap.failure = false;
        window.snap.sequence++;
      });
      await rows.last().waitFor();
      await p.context().setOffline(true);
      await home.locator(".ongoing").waitFor();
      await home.locator(".connection").waitFor();
      await p.context().setOffline(false);
      await rows.last().waitFor();
      await p.evaluate(() => {
        window.snap.batch = [];
        window.snap.sequence++;
      });
      await home.getByText("所有请求已处理").waitFor();
      await home.locator(".ongoing").waitFor();
      await p.keyboard.press("Alt+Home");
      await p
        .locator("[data-queue-status]")
        .filter({ hasText: "当前没有待处理请求" })
        .waitFor();
      await p
        .locator("dialog[open]")
        .getByRole("button", { name: "返回工作台" })
        .click();
      assert.equal(
        await p.evaluate(
          () =>
            window.ops.filter((s) =>
              [
                "approve_proposal",
                "stop_proposal",
                "batch_action",
                "ticket_review",
              ].includes(s),
            ).length,
        ),
        0,
      );
      await p.evaluate(() => {
        window.dispatchEvent(
          new CustomEvent("deck-go", { detail: "ticket-review" }),
        );
      });
      const review = p.locator("[data-ticket-review]");
      const input = review.locator("textarea");
      const sample = JSON.stringify({
        reviewId: "fixture",
        version: "v1",
        snapshot: {
          Ticket: {
            Title: "No external service",
            Definition: {
              Description: "Local regression",
              Acceptance: [{ ID: "A", Text: "No forwarding", Required: true }],
            },
          },
        },
      });
      await input.fill(sample);
      await review.getByRole("button", { name: /本机审核模型设置/ }).waitFor();
      assert(await review.locator("[data-review]").isDisabled());
      await p.evaluate(() => (window.reviewAccess = true));
      await review.locator(".local-source button").click();
      const prepare = () => review.locator("[data-review]").click();
      await prepare();
      await review.locator("[data-review-cancel]").click();
      assert.equal(await input.inputValue(), sample);
      await prepare();
      await p.evaluate(() => (window.reviewAccess = false));
      await review.locator("[data-review-confirm]").click();
      await review.getByText(/审核目标或权限已变化/).waitFor();
      assert.equal(
        await p.evaluate(
          () => window.ops.filter((s) => s === "ticket_review").length,
        ),
        0,
      );
      await p.evaluate(() => (window.reviewAccess = true));
      await review.locator(".local-source button").click();
      await prepare();
      await review.locator("[data-review-confirm]").evaluate((el) => {
        el.click();
        el.click();
      });
      await review.getByText("测试服务不可用").waitFor();
      assert.equal(await input.inputValue(), sample);
      assert.equal(
        await p.evaluate(
          () => window.ops.filter((s) => s === "ticket_review").length,
        ),
        1,
      );
      await review.getByRole("button", { name: "返回本机任务" }).click();
      await p.locator("[data-ux=tasks] h1").waitFor();
      console.log(
        width,
        JSON.stringify({
          density,
          reviewConfirmedOnce: true,
          reordered: true,
          returned: true,
          offline: true,
          zero: true,
        }),
      );
      await p.close();
    }
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
})().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
