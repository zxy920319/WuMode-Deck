// Isolated worktrees window. Uses the caller's Vite output and local IPC fixtures only.
const { chromium } = require("playwright-core");
const { readFileSync } = require("node:fs");
const { resolve } = require("node:path");
const assert = require("node:assert/strict");
(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
    headless: true,
  });
  const p = await browser.newPage({
    viewport: { width: 960, height: 700 },
    locale: "zh-CN",
  });
  p.setDefaultTimeout(4000);
  const errors = [];
  p.on("pageerror", (e) => errors.push(e.message));
  const shot = async (label) => {
    if (process.env.WORKSPACE_SHOTS)
      await p.screenshot({
        path: resolve(process.env.WORKSPACE_SHOTS, "scope-" + label + ".png"),
      });
  };
  try {
    await p.route("**/*", (route) => {
      const url = new URL(route.request().url());
      if (
        url.origin !== "https://fixture.invalid" ||
        !/^\/(assets\/[\w.-]+)?$/.test(url.pathname)
      )
        return route.abort();
      const file = url.pathname === "/" ? "index.html" : url.pathname.slice(1);
      return route.fulfill({
        body: readFileSync(
          resolve(
            process.env.WORKSPACE_DIST || resolve(__dirname, "../dist"),
            file,
          ),
        ),
        contentType: file.endsWith(".js")
          ? "text/javascript"
          : file.endsWith(".css")
            ? "text/css"
            : "text/html; charset=utf-8",
      });
    });
    await p.addInitScript(() => {
      const projects = ["Alpha", "Beta"].map((name, i) => ({
        name,
        key: "local:" + name,
        path: "D:/" + name,
        root: Array(16).fill(1 + i),
      }));
      const time = (Date.now() / 1000) | 0;
      window.ops = [];
      window.scene = "both";
      window.__TAURI_INTERNALS__ = {
        metadata: {
          currentWindow: { label: "worktrees" },
          currentWebview: { label: "worktrees" },
        },
        invoke: async (op, args = {}) => {
          window.ops.push([op, args]);
          if (op === "deck_pairing") return false;
          if (op === "deck_budget_scopes") return [];
          if (op === "deck_destination" && window.delay)
            return new Promise(
              (resolve) =>
                (window.release = () =>
                  resolve({ page: "overview", projectRoot: projects[0].root })),
            );
          if (op === "deck_main") {
            if (window.closedMain) throw Error("closed");
            return true;
          }
          const rows =
            window.scene === "both"
              ? projects
              : window.scene === "empty"
                ? []
                : [projects[1]];
          if (op === "workspace_read") {
            const trees = args.source === "trees";
            if (trees && window.scene === "denied") throw "读取权限失效";
            return {
              scope: "local",
              fetchedAt: time,
              partial: false,
              items: [],
              events: [],
              registrations: trees ? rows : undefined,
            };
          }
          if (op === "worktree_manager" && args.action === "read") {
            if (window.offline) throw "权限已失效";
            return {
              rules: [],
              items: [],
              history: rows.map((r) => ({
                time,
                path: r.path + "/old",
                repo: r.path,
                manual: true,
                bytes: 1024,
                failed: r.name === "Beta",
              })),
              notes: [],
              enabled: false,
              paused: false,
              scheduled: true,
              projects: rows.map((r) => ({
                repo: r.path,
                id: r.key,
                trees: [],
                policy: {
                  automatic: true,
                  hours: r.name === "Alpha" ? 24 : 72,
                  keep: 2,
                  types: ["Rust"],
                },
              })),
              budgets: rows.map((r) => ({
                id: r.key,
                repo: r.path,
                present: true,
                bytes: 2048,
                free: 999999,
                trial: [1024, 512, r.name === "Alpha" ? 256 : 128],
                limits: {
                  automatic: false,
                  hours: 24,
                  cap: r.name === "Alpha" ? 102400 : 1024,
                  reserve: 0,
                },
              })),
            };
          }
          return null;
        },
      };
    });
    const go = (detail) =>
      p.evaluate(
        (detail) =>
          window.dispatchEvent(new CustomEvent("deck-go", { detail })),
        detail,
      );
    const scope = p.getByLabel("工作区项目", { exact: true });
    const policies = p.locator("[data-ux=policies][open]");
    const back = async () => {
      await p.locator("[data-return-overview]").click();
      await p.locator(".ws-tabs").waitFor();
    };
    const reload = () =>
      p.locator(".ws-header .ws-actions .ws-icon").first().click();
    await p.goto("https://fixture.invalid/?overview");
    await scope.waitFor();
    await p.evaluate(() => {
      window.delay = true;
      window.dispatchEvent(new Event("wumode-overview"));
    });
    await p.waitForFunction(() => window.release !== undefined);
    await scope.selectOption("local:Beta");
    await p
      .locator(".ws-discovery-lead code")
      .filter({ hasText: "Beta" })
      .waitFor();
    await p.evaluate(() => window.release());
    await p.waitForTimeout(70);
    assert.equal(await scope.inputValue(), "local:Beta");
    await p.locator(".ws-discovery-start .related-list button").filter({hasText:"本机项目"}).click();
    await p.waitForFunction(()=>window.ops.some(([op])=>op==="deck_main"));
    const target = await p.evaluate(()=>window.ops.find(([op])=>op==="deck_main")[1].target);
    assert.equal(target.page,"projects");
    assert.deepEqual(target.projectRoot,Array(16).fill(2));
    const mainAction = p.locator(".ws-discovery-start .ws-discovery-actions button").first();
    const returnButton = p.locator(".ws-discovery-bar .ws-link");
    await mainAction.click();
    await returnButton.click();
    assert(await mainAction.evaluate(el=>el===document.activeElement), "restore focus to overview action");
    const openPR = p.locator(".ws-discovery-start .related-list button").filter({hasText:"开放 PR"});
    await openPR.focus();
    const savedTop = await p.locator(".ws-home").evaluate(el=>el.scrollTop);
    await openPR.press("Enter");
    await p.getByText("尚未读取 GitHub", {exact:true}).waitFor();
    await p.keyboard.press("Escape");
    assert(await openPR.evaluate(el=>el===document.activeElement), "restore related link after returning");
    assert.equal(await p.locator(".ws-home").evaluate(el=>el.scrollTop),savedTop);
    await go("sessions");
    await go("repeat");
    await p.locator("[data-ux=repeat]").waitFor();
    await go("pulls");
    await returnButton.click();
    assert(await p.locator("[data-ux=repeat]").isVisible(), "restore nested repeat review before sessions");
    await returnButton.click();
    assert.equal(await p.locator("[data-ux=repeat]").count(),0);
    await returnButton.click();
    await scope.selectOption("local:Beta");
    await go({page:"cache",projectRoot:Array(16).fill(99)});
    await p.getByText(/找不到来源项目/).waitFor();
    assert.equal(await scope.inputValue(),"");
    assert.equal(await p.locator("[data-cache-trial]").count(),0);
    await scope.selectOption("local:Beta");
    console.log("Overview focus, related links, nested repeat review and missing project fallback passed");
    // Three levels, a repeated deep link, and a return must not jump to the journal early.
    const activeTab = () => p.locator(".ws-tabs button").evaluateAll(nodes =>
      nodes.findIndex(n => n.getAttribute("aria-pressed") === "true"));
    const previous = p.locator(".ws-discovery-bar .ws-link");
    for (const key of ["trees", "sessions", "pulls", "pulls"]) await go(key);
    assert.equal(await activeTab(), 2);
    for (const expected of [3, 1, 0]) {
      await previous.click();
      assert.equal(await activeTab(), expected);
      assert.equal(await scope.inputValue(), "local:Beta");
    }
    await go("sessions");
    await go("pulls");
    await go("overview");
    await go("trees");
    await p.keyboard.press("Escape");
    assert.equal(await activeTab(), 0);
    await go("trees");
    await go("pulls");
    await scope.selectOption("local:Alpha");
    await previous.click();
    assert.equal(await activeTab(), 0);
    assert.equal(await scope.inputValue(), "local:Alpha");
    console.log("Repeated destinations, multi-level return, project change and explicit reset passed");
    for (const name of ["Alpha", "Beta"]) {
      await scope.selectOption("local:" + name);
      await go("cache");
      const trial = p.locator("[data-cache-trial]");
      await trial.waitFor();
      assert.equal(
        await p.getByLabel("预算项目").inputValue(),
        "local:" + name,
      );
      assert.equal(await p.locator("[data-ux=cache] [role=status]").count(), 0);
      await trial.click();
      const estimate = p.locator("[data-ux=cache] [role=status]");
      await estimate.waitFor();
      const last = await estimate.locator("b").last().innerText();
      assert.equal(parseInt(last, 10), name === "Alpha" ? 256 : 128);
      const remaining = await p.locator("[data-ux=cache] p").filter({hasText:"预算剩余"}).innerText();
      assert.equal(/预算剩余\s*0(?:\.0+)?\s*\D/.test(remaining), name === "Beta");
      await back();
      await p
        .locator(".ws-tabs button")
        .filter({ hasText: "工作树与缓存" })
        .click();
      await p
        .locator(".ws-detail .related-list button")
        .filter({ hasText: "自动化状态" })
        .first()
        .click();
      await policies.waitFor();
      await policies.locator("article").waitFor();
      const text = await policies.innerText();
      assert(
        text.includes(name) &&
          !text.includes(name === "Alpha" ? "Beta" : "Alpha"),
      );
      assert(text.includes(name === "Alpha" ? "24 小时" : "72 小时"));
      assert(text.includes(name === "Alpha" ? "手动 · 已回收" : "手动 · 失败"));
      await shot(name);
      for (const word of ["自动删除规则", "恢复文件与记录"])
        await policies
          .locator(".related-list button")
          .filter({ hasText: word })
          .click();
      await back();
      await p
        .locator(".ws-tabs button")
        .filter({ hasText: "工作区总览" })
        .click();
    }
    await p.evaluate(() => (window.offline = true));
    await go("automation");
    await policies.locator("[data-retry-policies]").waitFor();
    assert.equal(await policies.locator("article").count(), 0);
    await p.evaluate(() => (window.offline = false));
    await policies.locator("[data-retry-policies]").click();
    await policies.locator("article").filter({ hasText: "Beta" }).waitFor();
    await back();
    await scope.selectOption("local:Alpha");
    await p.evaluate(() => (window.scene = "beta"));
    await reload();
    await p.getByText(/原项目已移除/).waitFor();
    assert.equal(await scope.inputValue(), "");
    await go("automation");
    await policies.waitFor();
    assert.equal(await policies.locator("article").count(), 0);
    await shot("removed");
    await back();
    await scope.selectOption("local:Beta");
    await p.evaluate(() => (window.scene = "denied"));
    await reload();
    await p.getByText(/本机项目尚未完整核对/).waitFor();
    assert.equal(await p.locator(".ws-discovery-lead code").count(), 0);
    await go({page:"automation",projectRoot:Array(16).fill(2)});
    await p.getByText(/找不到来源项目/).waitFor();
    assert.equal(await policies.count(),0);
    await p.evaluate(() => (window.scene = "empty"));
    await reload();
    await p.getByText(/尚未登记本机项目/).waitFor();
    await shot("empty");
    await go("automation");
    await policies.waitFor();
    assert.equal(await policies.locator("article").count(), 0);
    await shot("empty-automation");
    await back();
    await p.evaluate(() => (window.closedMain = true));
    await p.getByRole("button", { name: "返回主窗口" }).click();
    await p.getByText(/未能返回主窗口/).waitFor();
    await p.getByRole("button", { name: "登记项目", exact: true }).click();
    await p.getByText(/请先完成编辑/).waitFor();
    const ops = await p.evaluate(() => window.ops);
    assert.deepEqual(
      ops
        .filter(([op]) => op === "deck_main")
        .slice(0, 5)
        .map(([, args]) => args.target.page),
      ["projects", "policies", "restore", "policies", "restore"],
    );
    assert(
      !ops.some(
        ([op, q]) =>
          (op === "worktree_manager" &&
            !["read", "progress"].includes(q.action)) ||
          (op === "workspace_read" &&
            !["sessions", "trees"].includes(q.source)),
      ),
    );
    assert.deepEqual(errors, []);
    console.log(
      "PASS stale destination, scoped automation, trial reset, links, retry, removal, denied access, empty, unavailable main window",
    );
  } catch (e) {
    console.error(
      errors,
      await p
        .locator("body")
        .innerText()
        .then((s) => s.slice(0, 580)),
    );
    throw e;
  } finally {
    await browser.close();
  }
})().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
