// Playwright on the built desktop. Only an isolated synthetic IPC origin is permitted.
const { chromium } = require("playwright-core");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const assert = require("node:assert/strict");
(async () => {
  const browser = await chromium.launch({
    ...(process.env.CHROMIUM_PATH
      ? { executablePath: process.env.CHROMIUM_PATH }
      : { channel: "msedge" }),
    headless: true,
  });
  const errors = [];
  let p;
  try {
    const make = async (hub, width, fresh = false) => {
      const page = await browser.newPage({
        locale: "zh-CN",
        viewport: { width, height: 700 },
        reducedMotion: "reduce",
      });
      page.setDefaultTimeout(4500);
      page.on("pageerror", (error) => errors.push(String(error)));
      await page.route("**/*", (route) => {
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
      await page.addInitScript(({hub, fresh}) => {
        localStorage.setItem("wumode.deck.language", "zh-CN");
        const project = {
          name: "Studio",
          location: "D:\\Studio",
          root: Array(16).fill(1),
          id: [10],
          added: Date.now(),
          archived: false,
        };
        const task = {
          branch: "codex/task-" + "a".repeat(32),
          repo: project.location,
          path: "E:\\jobs\\task-example",
          title: "检查登录流程",
          updated: Date.now(),
          phase: "pending",
          codex: false,
          result: "",
        };
        const view = {
          items: hub ? [project] : [],
          choices: fresh ? [] : [{ id: [2], label: "D:\\Samples" }],
          tasks: hub ? [task] : [],
        };
        const row = (n) => ({
          request: "id-" + n,
          status: "running",
          card: {
            request: "id-" + n,
            project: "Studio",
            ticket: "TEST-" + n,
            native: true,
            codex: true,
            phase: "review",
            text_task: true,
            prompt: n === 1 ? null : "核对任务 " + n,
            revision: 1,
            execution: "run-" + n,
            activity: [{ at_ms: Date.now() }],
            preview: {
              device: "PC-" + n,
              epoch: "1",
              version: "0.1",
              expires: Math.floor(Date.now() / 1000) + 3600,
              proof: "proof-" + n,
            },
          },
        });
        const snapshot = (window.snap = {
          sequence: 1,
          batch: hub ? [row(1), row(2)] : [],
          paused: false,
          busy: false,
          ready: true,
          progress: null,
          failure: false,
        });
        window.ops = [];
        window.__TAURI_INTERNALS__ = {
          metadata: {
            currentWindow: { label: "main" },
            currentWebview: { label: "main" },
          },
          invoke: async (op, args = {}) => {
            window.ops.push([op, JSON.parse(JSON.stringify(args))]);
            if (op === "deck_pairing") return hub;
            if (op === "deck_budget_scopes") return [];
            if (op === "project_index") {
              const action = args.action;
              if (action.kind === "home") {
                if (window.unreadable) throw Error("unreadable");
                if (window.extraRows) return structuredClone({
                  ...view,
                  tasks: [...view.tasks, ...[2, 3, 4, 5].map(i => ({
                    ...task, branch: "branch-" + i, path: "D:/example/task-" + i,
                    title: "本机记录 " + i + " 很长的项目标题".repeat(12),
                  }))],
                });
                return structuredClone(view);
              }
              if (action.kind === "browse")
                return { ...view, picked: project.root, candidate: project.location };
              if (action.kind === "register") {
                if (window.conflict) throw "已有其他窗口登记同名项目。";
                view.items = [{ ...project, name: action.name }];
                return { ...view, picked: project.root };
              }
              throw Error("unexpected index operation");
            }
            if (op === "local_task") {
              const r = args.request;
              if (r.kind === "repository") {
                if (window.invalidRepo) throw "不是 Git 仓库，请重新选择。";
                return { id: 11, message: project.location };
              }
              if (r.kind === "destination")
                return { id: 12, message: "E:\\jobs" };
              if (r.kind === "check_codex") {
                if (window.noLogin) throw "未登录";
                return { id: 12, message: "Codex" };
              }
              if (r.kind === "create") {
                if (r.selection !== 12 || r.codex !== r.once)
                  throw Error("scope mismatch");
                if (window.refuse) throw "创建未确认";
                view.tasks = [{ ...task, title: r.title, codex: r.codex }];
                return { id: 12, ended: true, message: task.branch };
              }
              if (r.kind === "progress") {
                if (window.failProgress) throw "记录已变化";
                if (r.updated !== view.tasks[0].updated) throw Error("stale");
                view.tasks[0].phase = r.phase;
                view.tasks[0].updated++;
                return { ended: true };
              }
              throw Error("unrequested tool execution");
            }
            if (op === "snapshot") return structuredClone(snapshot);
            if (op === "list_disks") return [{letter:"C",token:"system",total:2**40,free:2**39,mft:true}];
            if (op === "invalidate_binding") return ++snapshot.sequence;
            if (op === "batch_action") {
              const i = snapshot.batch.findIndex(
                (r) =>
                  r.request === args.request &&
                  r.card.preview.proof === args.proof,
              );
              if (i < 0 || window.reject) return false;
              snapshot.batch.splice(i, 1);
              snapshot.sequence++;
              return true;
            }
            if (op === "access_status") return { sequence: 1 };
            if (op === "cleanup_records")
              return { rules: [], holds: [], operations: [] };
            if (op === "model_settings_read")
              return { revision: 1, preference: null, invalid: false };
            if (
              [
                "scans",
                "scan_choices",
                "ai_catalog",
                "results",
                "recent_tasks",
                "development_history",
                "token_meter",
              ].includes(op)
            )
              return [];
            if (
              [
                "deck_destination",
                "worktree_manager",
                "assistant_connection",
                "set_deck_language",
                "deck_main",
              ].includes(op)
            )
              return null;
            throw Error("unavailable " + op);
          },
        };
      }, {hub, fresh});
      await page.goto("https://fixture.invalid/");
      return page;
    };
    const btn = (name, root = p) =>
      root.getByRole("button", { name, exact: typeof name === "string" });
    const dialog = () => p.locator("dialog[open]").last();
    const click = async (name) => btn(name, dialog()).click();
    const home = () => p.locator("[data-discovery-home]");
    const act = async (name) => btn(name, home()).click();
    const close = async () => {
      await p.keyboard.press("Escape");
      await dialog().waitFor({ state: "hidden" });
    };
    const overflow = async () => {
      assert.deepEqual(
        await p.evaluate(() =>
          [
            ...document.querySelectorAll(
              ".wrap,.paper,dialog[open],.dk-dialog-body",
            ),
          ]
            .filter(
              (el) => el.clientWidth && el.scrollWidth > el.clientWidth + 1,
            )
            .map((el) => [el.className, el.clientWidth, el.scrollWidth]),
        ),
        [],
      );
    };
    const calls = (op) =>
      p.evaluate(
        (op) =>
          window.ops.filter(([name]) => name === op).map(([, args]) => args),
        op,
      );
    for (const [source, target] of [
      ["[data-find-folders]", ".disk-scan select"],
      ["[data-choose-folder]", "[data-storage-center] [data-pick]"],
      ["[data-import-folders]", "[data-import-list]"],
    ]) {
      p = await make(false, 672, true);
      await p.setViewportSize({width:672, height:456});
      await home().locator(".folder-guide summary").click();
      await overflow();
      await home().locator(source).press("Enter");
      await p.locator(target + ":focus").waitFor({timeout:5000});
      assert.ok((await calls("scan_choices")).every(({action}) => action.kind === "list"));
      for (const op of ["cleanup_action","pick_inventory_folder","pick_scan","scan_disks","scan_choice"])
        assert.equal((await calls(op)).length, 0, op);
      await p.close();
    }
    p = await make(false, 672, true);
    await p.setViewportSize({width: 672, height: 456});
    await home().locator("[data-skip-folders]").press("Enter");
    await home().locator("[data-home-folders]:focus").waitFor();
    await overflow();
    await p.reload();
    await home().locator("[data-home-activity]").click();
    await p.waitForFunction(() => window.ops.some(([op]) => op === "worktree_manager"));
    const target = (await calls("worktree_manager")).at(-1);
    assert.equal(JSON.parse(target.values[0]).page, "sessions");
    await home().locator("[data-home-folders]").click();
    await p.locator("[data-folder-scope][aria-pressed=true]:focus").waitFor();
    await p.locator("[data-scan-choices][open] [data-add-folder]").waitFor();
    const choices = await calls("scan_choices");
    assert.ok(choices.length && choices.every(({action}) => action.kind === "list"));
    assert.equal((await calls("cleanup_action")).length, 0);
    assert.equal((await calls("pick_scan")).length, 0);
    assert.equal((await calls("scan_disks")).length, 0);
    await p.close();
    p = await make(false, 840);
    await home().locator(".starter").waitFor();
    assert.deepEqual(
      await home()
        .locator(".start-row")
        .evaluateAll((rows) =>
          rows.map((b) => [
            b.getAttribute("aria-label"),
            !!document.getElementById(b.getAttribute("aria-describedby")),
          ]),
        ),
      [
        ["查看电脑资源", true],
        ["扫描文件夹", true],
        ["从 Git 仓库建任务", true],
      ],
    );
    await overflow();
    await btn("从 Git 仓库建任务").press("Space");
    await dialog().waitFor();
    assert.equal(
      await dialog()
        .locator("select")
        .evaluate((el) => el === document.activeElement),
      true,
    );
    assert.deepEqual(await calls("local_task"), []);
    await close();
    assert.equal(
      await btn("从 Git 仓库建任务").evaluate(
        (el) => el === document.activeElement,
      ),
      true,
    );
    await act("登记本机项目");
    await dialog().locator(".entry").waitFor();
    assert(await btn("仅保存项目", dialog()).isDisabled());
    await dialog().locator(".entry").first().click();
    assert.equal(await dialog().locator("input").inputValue(), "Samples");
    await close();
    await act("登记本机项目");
    await click("选择目录");
    const input = dialog().locator("input");
    assert.equal(await input.inputValue(), "Studio");
    await input.fill("名".repeat(61));
    assert.equal((await input.inputValue()).length,60);
    await input.fill("   ");
    assert(await btn("仅保存项目", dialog()).isDisabled());
    await input.fill(" Studio ");
    await p.evaluate(() => (window.conflict = true));
    await click("仅保存项目");
    await dialog().getByRole("alert").waitFor();
    assert.equal(await input.inputValue(), " Studio ");
    await p.evaluate(() => (window.conflict = false));
    await click("仅保存项目");
    await home().getByText("已登记 · Studio").waitFor();
    const ops = await calls("project_index");
    assert.deepEqual(
      ops.filter((x) => x.action.kind === "register").map((x) => x.action.name),
      ["Studio", "Studio"],
    );
    assert(
      ops.every((x) => ["home", "browse", "register"].includes(x.action.kind)),
    );
    assert.deepEqual(await calls("pick_scan"), []);
    await act("登记项目");
    assert(await dialog().locator(".entry").first().isDisabled());
    await dialog().locator(".entry").last().click();
    await input.fill("sTUDIO");
    assert(await btn("仅保存项目", dialog()).isDisabled());
    await close();
    await act("新建第一个任务");
    assert.equal(await dialog().locator("select").inputValue(), Array(16).fill(1).join());
    await p.evaluate(() => (window.invalidRepo = true));
    await click(/独立存放目录|选择存放目录/);
    await dialog()
      .getByText(/不是 Git/)
      .waitFor();
    await p.evaluate(() => (window.invalidRepo = false));
    await click(/独立存放目录|选择存放目录/);
    await dialog()
      .getByText(/task-…/)
      .waitFor();
    assert(await btn("创建工作副本", dialog()).isDisabled());
    const title = dialog().locator("input[maxlength='80']");
    await title.fill("任".repeat(81));
    assert.equal((await title.inputValue()).length,80);
    await title.fill("测试副本");
    const boxes = dialog().locator("input[type=checkbox]");
    await p.evaluate(() => (window.noLogin = true));
    await boxes.first().check();
    await dialog().getByText("未登录", { exact: true }).waitFor();
    assert(await btn("创建工作副本", dialog()).isDisabled());
    await p.evaluate(() => (window.noLogin = false));
    await click("重新核验");
    await boxes.last().check();
    await dialog().locator("label button").filter({ hasText: "E:\\jobs" }).click();
    assert.equal(await boxes.last().isChecked(), false);
    assert(await btn("创建工作副本", dialog()).isDisabled());
    await boxes.last().check();
    await title.fill("测试副本2");
    assert.equal(await boxes.last().isChecked(), false);
    await boxes.last().check();
    await close();
    assert(
      !(await calls("local_task")).some((x) => x.request.kind === "create"),
    );
    await act("继续编辑");
    assert.equal(await title.inputValue(), "测试副本2");
    assert.equal(await boxes.count(), 1);
    assert.equal(await boxes.first().isChecked(), false);
    await p.evaluate(() => (window.refuse = true));
    await click("创建工作副本");
    await dialog().getByText("创建未确认").waitFor();
    await p.evaluate(() => (window.refuse = false));
    await click("创建工作副本");
    await home().getByText("已创建 · 测试副本2").waitFor();
    const requests = (await calls("local_task")).map((x) => x.request);
    assert.deepEqual(requests.at(-1), {
      kind: "create",
      title: "测试副本2",
      selection: 12,
      codex: false,
      once: false,
    });
    assert(!requests.some((r) => r.kind === "execute"));
    await overflow();
    await p.evaluate(() => (window.failProgress = true));
    await act("开始任务");
    await home().getByText("记录已变化").waitFor();
    await p.evaluate(() => (window.failProgress = false));
    await btn("开始任务", home()).evaluate((e) => {
      e.click();
      e.click();
    });
    await act("暂停任务");
    await act("继续任务");
    await act("任务详情");
    await click("标记完成");
    await dialog().getByText("100%").waitFor();
    await close();
    await btn("查看结果", home()).waitFor();
    assert.deepEqual(
      (await calls("local_task"))
        .filter((x) => x.request.kind === "progress")
        .map((x) => x.request.phase),
      ["running", "running", "paused", "running", "completed"],
    );
    const openProject = (id) => p.evaluate(id => {
      window.dispatchEvent(new CustomEvent("deck-go", {detail:{page:"projects",projectRoot:Array(16).fill(id)}}));
    },id);
    await openProject(1);
    await dialog().getByRole("heading",{name:"项目详情"}).waitFor();
    await dialog().getByRole("heading",{name:"Studio"}).waitFor();
    await close();
    await openProject(9);
    await dialog().getByText(/找不到来源项目/).waitFor();
    await close();
    const localCalls = (await calls("local_task")).length;
    const projectRow = home().locator("[data-project-id]").first();
    await projectRow.click();
    const projectTask = dialog().locator(".entry").filter({hasText:"测试副本2"});
    await projectTask.click();
    await dialog().getByRole("heading",{name:"任务详情"}).waitFor();
    await p.keyboard.press("Escape");
    await projectTask.waitFor({timeout:3000});
    assert(await projectTask.evaluate(el=>el===document.activeElement), "return to the task inside the project");
    await close();
    assert(await projectRow.evaluate(el=>el===document.activeElement));
    await p.evaluate(() => { window.extraRows = true; });
    await p.locator("nav [data-tasks]").click();
    const tasks = p.locator('[data-ux="tasks"]');
    const localRow = tasks.locator("[data-local-branch]").filter({hasText:"测试副本2"});
    await localRow.waitFor({timeout:3000});
    assert(await localRow.evaluate(row => {
      const title = row.querySelector("strong");
      const meta = row.querySelector("small");
      return parseFloat(getComputedStyle(title).fontSize) <= 16 &&
        meta.offsetWidth >= title.offsetWidth - 1 && row.scrollWidth <= row.clientWidth + 1;
    }), "compact task title and full-width metadata");
    const rows = tasks.locator("[data-local-branch]");
    assert.equal(await rows.count(), 3);
    await tasks.getByRole("button", { name: "查看全部本机任务" }).click();
    assert.equal(await rows.count(), 5);
    assert(await rows.evaluateAll(items => items.every(row => row.scrollWidth <= row.clientWidth + 1)));
    const last = tasks.locator('[data-local-branch="branch-5"]');
    await last.click();
    await dialog().getByText("D:/example/task-5").waitFor();
    await close();
    assert(await last.evaluate(el => el === document.activeElement));
    await tasks.getByRole("button", { name: "收起列表" }).click();
    assert.equal(await rows.count(), 3);
    await p.evaluate(() => { window.unreadable = true; });
    await tasks.getByRole("button", { name: "刷新", exact: true }).first().click();
    await tasks.locator(".local-copies [role=alert]").waitFor();
    assert.equal(await rows.count(), 0);
    await p.evaluate(() => { window.unreadable = false; });
    await tasks.locator(".local-copies [role=alert] button").click();
    await localRow.waitFor();
    await localRow.press("Enter");
    await dialog().getByText("100%").waitFor();
    await close();
    assert(await localRow.evaluate(el=>el===document.activeElement));
    await tasks.locator(".wu-tabs button").nth(2).click();
    await p.keyboard.press("Control+k");
    await p.locator(".finder input").fill("本机任务");
    await p.keyboard.press("Enter");
    await localRow.waitFor({timeout:3000});
    assert.equal((await calls("local_task")).length,localCalls);
    await p.locator("nav [data-home]").click();
    console.log("Project task, nested back, local list, keyboard return and search reset passed");
    await act("自定义布局");
    await click("最近会话");
    await dialog().locator("input[type=checkbox]").check();
    await close();
    await act("最近项目");
    await act("自定义布局");
    await dialog().locator("input[type=checkbox]").uncheck();
    assert.equal(await home().locator('.tabs [aria-pressed=true]').innerText(), "最近项目");
    assert.equal(await home().evaluate(el=>el.classList.contains("dense")), false);
    await dialog().locator("input[type=checkbox]").check();
    await close();
    assert.equal(await home().locator('.tabs [aria-pressed=true]').innerText(), "最近项目");
    assert.deepEqual(
      await p.evaluate(() =>
        JSON.parse(localStorage.getItem("wumode.deck.home.layout")),
      ),
      { version: 1, first: 1, compact: true },
    );
    await p.reload();
    await home().waitFor();
    assert(await home().evaluate((el) => el.classList.contains("dense")));
    await act("从 Git 仓库建任务");
    await click("选择其他 Git 仓库");
    await click(/独立存放目录|选择存放目录/);
    await title.fill("仅创建待开始的工具任务");
    await boxes.first().check();
    await boxes.last().check();
    await btn("创建工作副本", dialog()).evaluate((e) => {
      e.click();
      e.click();
    });
    await home().getByText("已创建 · 仅创建待开始的工具任务").waitFor();
    assert.equal(
      (await calls("local_task")).filter((x) => x.request.kind === "create")
        .length,
      1,
    );
    assert.deepEqual((await calls("local_task")).at(-1).request, {
      kind: "create",
      title: "仅创建待开始的工具任务",
      selection: 12,
      codex: true,
      once: true,
    });
    await home().locator(".task-meta").filter({ hasText: "Codex" }).waitFor();
    await btn("开始任务", home()).waitFor();
    await p.close();
    console.log(
      "D08 D09 D11 D12 passed: registration, Git draft, scope reset, retry, manual transitions and layout",
    );
    p = await make(true, 1140);
    await home().locator(".requests button").first().waitFor();
    const accessibleDialog = async (required) => {
      const session = await p.context().newCDPSession(p);
      try {
        const { nodes } = await session.send("Accessibility.getFullAXTree");
        const visible = nodes.filter(node => !node.ignored);
        assert(visible.some(node => node.role.value === "dialog" && node.name?.value === "核对并决定"));
        for (const term of required)
          assert(visible.some(node => node.name?.value?.includes(term)), term);
      } finally {
        await session.detach();
      }
    };
    const queue = home().locator(".requests button");
    assert.equal(await queue.count(), 2);

    await act("核对并决定");
    await dialog()
      .getByText(/范围或结果去向未核实/)
      .waitFor();
    await accessibleDialog(["范围或结果去向未核实", "仅这一次", "结果去向"]);
    assert(await btn("仅允许本次", dialog()).isDisabled());
    await close();
    await p.evaluate(() => {
      window.snap.batch[0].card.prompt = "已重新核对";
      window.snap.sequence++;
    });
    await queue.last().click();
    await act("查看项目");
    await dialog().getByText("id-2").waitFor();
    await close();
    assert.equal(await queue.last().getAttribute("aria-pressed"), "true");
    await act("核对并决定");
    await accessibleDialog(["TEST-2", "id-2", "不授权写入", "结果去向", "仅允许本次"]);
    await click("稍后处理");
    await act("核对并决定");
    await close();
    assert.equal((await calls("batch_action")).length, 0);
    await act("核对并决定");
    await p.evaluate(() => {
      window.snap.batch[1].card.preview.proof = "changed";
      window.snap.sequence++;
    });
    await dialog().waitFor({ state: "hidden" });
    assert.equal((await calls("batch_action")).length, 0);
    await p.evaluate(() => (window.reject = true));
    await act("核对并决定");
    await click("仅允许本次");
    await dialog().waitFor({ state: "hidden" });
    assert.equal(await queue.count(), 2);
    await p.evaluate(() => (window.reject = false));
    await act("核对并决定");
    await btn("仅允许本次", dialog()).evaluate((e) => {
      e.click();
      e.click();
    });
    await home()
      .getByText(/已允许一次 · TEST-2/)
      .waitFor();
    assert.equal(await queue.count(), 1);
    assert.equal(
      await queue.first().evaluate((el) => el === document.activeElement),
      true,
    );
    await act("核对并决定");
    await click("拒绝");
    await home().getByText("所有请求已处理").waitFor();
    const actions = await calls("batch_action");
    assert.deepEqual(
      actions.map((a) => [a.request, a.proof, a.action]),
      [
        ["id-2", "changed", "approve_proposal"],
        ["id-2", "changed", "approve_proposal"],
        ["id-1", "proof-1", "stop_proposal"],
      ],
    );
    await act(/处理记录/);
    assert.equal(await dialog().locator(".line").count(), 2);
    await close();
    await p.evaluate(() => {
      window.snap.schedule_error = true;
      window.snap.sequence++;
    });
    await home().getByText("远端请求暂不可读").waitFor();
    await p.context().setOffline(true);
    await home()
      .getByText(/Hub 已离线/)
      .waitFor();
    await btn("开始任务", home()).waitFor();
    await p.evaluate(() => {
      window.snap.schedule_error = false;
      window.snap.sequence++;
    });
    await p.context().setOffline(false);
    await home().locator(".connection").waitFor({ state: "hidden" });
    await overflow();
    assert.deepEqual(errors, []);
    console.log(
      "D10 passed: same-project requests, invalidation, retry, single decision, history, offline and reconnect",
    );
  } catch (e) {
    if (p && !p.isClosed())
      console.error(
        (await p.locator("body").innerText()).slice(0, 1000),
        errors,
      );
    throw e;
  } finally {
    await browser.close();
  }
})().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
