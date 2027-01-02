// From the repo root, run node desktop/ui/tests/feedback.browser.cjs with Playwright available.
// CHROMIUM_PATH optionally selects a local Chromium executable. All IPC and HTTP are mocked.
const { chromium } = require(process.env.CHROMIUM_PATH ? "playwright-core" : "playwright");
const { pathToFileURL } = require("node:url");
(async () => {
  const b = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH || undefined,
    headless: true,
  });
  try {
    const p = await b.newPage({ viewport: { width: 1140, height: 760 } });
    p.setDefaultTimeout(5000);
    const errors = [];
    p.on("pageerror", (e) => errors.push(e.message));
    process.chdir(require("node:path").join(__dirname, ".."));
    const { build } = await import(pathToFileURL(require.resolve("vite")));
    const vue = (
      await import(pathToFileURL(require.resolve("@vitejs/plugin-vue")))
    ).default;
    const { output } = await build({
      configFile: false,
      plugins: [vue()],
      build: { write: false },
      logLevel: "error",
    });
    const files = new Map(
      output.map((e) => ["/" + e.fileName, e.source ?? e.code]),
    );
    console.log([...files.keys()]);
    await p.route("**/*", (r) => {
      let s = new URL(r.request().url()).pathname;
      return r.fulfill({
        body: files.get(s === "/" ? "/index.html" : s) || "",
        contentType: s.endsWith("js")
          ? "application/javascript"
          : s.endsWith("css")
            ? "text/css"
            : "text/html",
      });
    });
    await p.addInitScript(() => {
      localStorage.setItem("wumode.deck.startPage","files");
      const inventory = location.search.includes("inventory-review");
      if (inventory) localStorage.setItem("wumode.deck.language", "en-US");
      let tree = location.search.includes("tree"),
        multi = location.search.includes("many");
      const items = Array.from({ length: 12 }, (_, i) => ({
        repo: "D:/Projects/demo", cache: true, kind:"Rust 构建缓存",
        branch: "feature-" + i,
        target: "develop",
        head: "abc",
        reason: "已合并",
        eligible: true,
        pending: false,
        token: "t" + i,
        path: "D:/Projects/demo/worktree-" + i,
        size: { bytes: 23487899, partial: false },
      }));
      window.__TAURI_INTERNALS__ = {
        metadata: {
          currentWindow: { label: tree ? "worktrees" : "main" },
          currentWebview: { label: "main" },
        },
        invoke: async (c, a = {}) => {
          if(location.search.includes("waza-case")){
            if(c==="waza_list"){
              if(!window.wazaOnline) throw "restricted";
              return {space:"mock",bytes:0,cached:[],rows:[
                {id:"one",version:1,title:"评审项目",snippet:"先核对项目的目标，再列出三个关键风险。",effect:true},
                {id:"two",version:2,title:"整理待办",snippet:"将以下会议记录整理成任务清单。",effect:false}
              ].filter(r=>(r.title+r.snippet).includes(a.query))};
            }
            if(c==="waza_copy") {window.copied=a;return}
            if(c==="waza_preferences")return a.changes||{enabled:true,muted:true,scale:100,volume:30,reduced:false,position:0,codex:true,edits:true};
            if(c==="waza_status")return {connected:false,muted:true};
            if(c==="waza_connect")throw "unsupported";
          }
          if(c==="deck_pairing") return location.search.includes("paired");
          if (inventory) {
            const name = "model-" + "verylong".repeat(12) + ".gguf";
            if (c === "scans") return [{
              id: 5, started: Math.floor(Date.now() / 1000) - 300, status: "complete",
              files: 1, bytes: 1024000, allocated: 1028100, excluded: 0, links: 0,
              offline: 0, errors: 0, ranges: ["D:/Demo"], available: true, content_check: true,
            }];
            if (c === "space_map") return [{name, folder: false, bytes: 1024000, total: 1024000, items: 1, files: 1}];
            if (c === "results") return [{entry: 1, path: name, category: "model", allocated: 1028100, bytes: 1024000, duplicate: false}];
            if (c === "cleanup_pick") return {number: 4, rows: [{
              entry: 1, relative: "example.tmp", kind: "low", idle_seconds: 40 * 86400, bytes: 102400, allocated: 120006,
            }]};
            if (c === "cleanup_hold") return {items: [], skipped: 0, free_delta: 1024};
          }
          if (location.search.includes("paired")) {
            if (c === "access_status") return {sequence: 1, receiver_check: "verified"};
            if (c === "workspace_access") return {
              connection: "online", last_verified: {access: "workspace", action: "available", checked_at: 1700000000, expires_at: null, access_pending: false}
            };
            if (c === "hub_projects") {
              const project = {
                workspace_id: "test", device_id: "desktop", project_id: "p1",
                origin: "https://demo.invalid", name: "LongName".repeat(12),
                business_access: true, access_pending: false, use_device_flag: true,
              };
              return {
                revision: 1, selected: project, projects: [project, {...project, project_id: "p2"}],
                folder: {path: "D:/" + "long-folder-name".repeat(13) + "/repo", binding: project},
              };
            }
          }
          if (c == "access_status")
            return {
              sequence: 1,
              monitor: null,
              pairing: null,
              scan: null,
              check: null,
            };
          if (c == "model_settings_impact") return false;
          if (c == "model_settings_read")
            return { revision: 1, preference: null, invalid: false };
          if (c == "ai_catalog")
            return [
              {
                protocol: "ollama",
                model: "test-local",
                credential: "anonymous",
                endpoint: "http://127.0.0.1:11434",
                timeout_seconds: 90,
              },
            ];
          if (c == "snapshot")
            return {
              sequence: 1,
              busy: false,
              ready: true,
              paused: false,
              failure: false,
              progress: null,
              ...(multi
                ? {
                    paused: true,
                    startup_check: "expired",
                    capacity_notice: "C 盘可用空间不足",
                  }
                : {}),
            };
          if (c == "list_disks")
            return ["C", "D", "E"].map((letter, i) => ({
              letter,
              token: letter,
              total: 512 * 2 ** 30,
              free: (50 + 110 * i) * 2 ** 30,
              mft: true,
            }));

          if (c == "assistant_connection") return null;
          if (
            c == "scans" ||
            c == "results" ||
            (c == "scan_choices" && a.action.kind == "list")
          )
            return [];
          if (c == "cleanup_records")
            return { rules: [], holds: [], operations: [] };
          if (c == "worktree_manager") {
            if (a.action === "appdata_scan") return {
              rows: [{token: "cache", path: "D:/Demo/cache", estimate: 12345, kind: "cache", files: 1, detail: "Verified"}],
              skipped: [],
            };
            if (a.action == "models") return [];
            if (a.action == "progress") return null;
            if (a.action == "confirm_preview")
              return {
                id: "preview",
                action: "clean",
                title: "清理这 12 个目录？",
                confirmLabel: "清理所选目录",
                message: "完整核对文本",
                items,
                count: items.length,
                totalBytes: 281854788,
                lose: "所选目录；符合条件的已合并本地分支也会一并清理",
                keep: ["远端分支", "待确认项", "受保护目录", "未选中的目录"],
                recovery: "无法撤销",
                warning: "只会处理复核通过的目录，但删除后无法撤销。",
                expiresInSeconds: 300,
              };
            if (a.action == "confirm_commit")
              throw "确认已过期，请关闭后重新核对。";
            return { items, rules: [], notes: [], history: [], projects: [{
              id:"demo",repo:"D:/Projects/demo",time:111,common:"D:/Projects/demo/.git",
              trees:[{path:"D:/Projects/demo",verified:true,state:"主仓库",aliases:[]}],
              types:{},versions:0,bytes:1024,estimate:512,sharedTotal:0,
            }] };
          }
          throw "暂时无法读取，请重试。";
        },
      };
    });
    const load = async (q = "") => {
        await p.goto("http://127.0.0.1:18437/?" + q);
        await p.waitForTimeout(200);
      },
      click = async (s) => p.locator(s).first().click(),
      visit = async (id) => {
        if(id==="files"||id==="history"){
          await click(".discovery-skin button:visible:has(.lucide-ellipsis)");
          await click("[data-"+id+"]");
        }else{
          await p.keyboard.press("Control+k");
          const q={processes:"本机进程",report:"巡检与报告",protection:"保护清单",cleanup:"清理与恢复"};
          await p.locator(".finder input").fill(q[id]);
          await click('.finder [data-id="'+id+'"]');
        }
        await p.waitForTimeout(100);
      },
      resize = async (width, height) => p.setViewportSize({ width, height });
    const assert = require("node:assert/strict");
    if(process.env.WUMODE_WAZA_TEST){
      for(const [w,h] of [[1140,760],[840,570],[672,456]]){
        await resize(w,h); await load("waza-case&paired");
        await p.keyboard.press("Control+k");
        await p.locator(".finder input").fill("Waza");
        await click('.finder [data-id="waza"]');
        const page=p.locator(".waza-page");
        await page.getByText("重试",{exact:true}).waitFor();
        await p.evaluate(()=>{window.wazaOnline=true});
        await page.getByText("重试",{exact:true}).click();
        const field=page.getByRole("combobox");
        await field.fill("项目");
        await page.locator(".pick").first().waitFor();
        await field.press("Enter");
        await page.getByText("已复制完整正文").waitFor();
        assert.deepEqual(await p.evaluate(()=>window.copied),{space:"mock",id:"one",version:1});
        await page.locator(".pin").first().click();
        await page.locator(".media").first().click();
        await page.getByText(/特效不可用/).waitFor();
        await field.fill("");
        await page.getByText("整理待办").waitFor();
        assert.equal(await page.locator(".results").evaluate(el=>el.firstElementChild.getBoundingClientRect().bottom<=el.getBoundingClientRect().bottom+1),true,"first row visible");
        if(process.env.WAZA_SHOT)await p.screenshot({path:process.env.WAZA_SHOT+w+".png"});
        for(const name of ["我的招式","特效与偏好","自动播放"]){
          await page.getByText(name,{exact:true}).click();
          if(name==="特效与偏好")await page.locator(".options").waitFor();
          if(name==="自动播放"){await page.getByText("启用自动播放").click();await page.getByText(/请更新 Hub/).waitFor();}
          assert.equal(await page.evaluate(el=>el.scrollWidth>el.clientWidth+1),false,name+w);
        }
        console.log("Waza OK",w,h)
      }
      assert.deepEqual(errors,[]);return;
    }
    let checks = 0;
    const visible = async (...selectors) => {
      await p.waitForTimeout(100);
      for (const s of selectors) {
        const problem = await p
          .locator(s)
          .first()
          .evaluate((e) => {
            const b = e.getBoundingClientRect();
            const rect = [b.left, b.top, b.right, b.bottom].map(Math.round);
            if (
              !b.width ||
              !b.height ||
              b.left < -0.5 ||
              b.top < -0.5 ||
              b.right > innerWidth + 0.5 ||
              b.bottom > innerHeight + 0.5
            )
              return ["viewport", rect];
            for (let a = e.parentElement; a; a = a.parentElement) {
              let c = getComputedStyle(a);
              const r = a.getBoundingClientRect();
              if (
                a !== document.documentElement &&
                ((/(auto|scroll|clip|hidden)/.test(c.overflowY) &&
                  (b.top < r.top - 1 || b.bottom > r.bottom + 1)) ||
                  (/(auto|scroll|clip|hidden)/.test(c.overflowX) &&
                    (b.left < r.left - 1 || b.right > r.right + 1)))
              )
                return ["clipped", rect, a.className];
              // Native modal dialogs render in the top layer, outside ancestor clips.
              if (a.matches("dialog:modal")) break;
            }
            for (const y of [b.top + 3, b.bottom - 3, b.top + b.height / 2])
              for (const x of [
                b.left + b.width * 0.2,
                b.left + b.width * 0.5,
                b.left + b.width * 0.8,
              ]) {
                if (x !== b.left + b.width * 0.5 && y !== b.top + b.height / 2)
                  continue;
                let top = document.elementFromPoint(x, y);
                if (!e.contains(top)) return ["obscured", rect, top?.className];
              }
            return null;
          });
        if(problem&&process.env.DECK_CAPTURE)await p.screenshot({path:require("node:path").join(process.env.DECK_CAPTURE,"feedback-failure.png"),fullPage:true});
        assert.equal(problem, null, s + " " + JSON.stringify(problem));
        checks++;
      }
    };
    const active = (s) =>
      p.evaluate((s) => document.activeElement?.matches(s), s);
    for (const [w, h, n] of [
      [720, 500, 12],
      [960, 700, 1],
      [720, 500, 1],
      [960, 700, 12],
    ]) {
      await resize(w, h);
      await load("tree");
      await p.evaluate((n) => {
        const base = window.__TAURI_INTERNALS__.invoke;
        window.events = [];
        window.__TAURI_INTERNALS__.invoke = async (c, a = {}) => {
          if (a.action) window.events.push(a.action);
          const r = await base(c, a);
          if (r?.items) {
            r.items = r.items.slice(0, n);
            r.items[0].path = "D:/" + "长目录名".repeat(90) + "/worktree-0";
            if (a.action === "confirm_preview") {
              r.count = n;
              r.title = "清理这 " + n + " 个目录？";
            }
          }
          return r;
        };
      }, n);
      // Review the project before selecting any of its cache candidates.
      await click('button:has-text("核对本项目缓存")');
      await visible(".head-actions button:has-text('重新扫描')", ".cleanbar input", ".cleanbar button");
      await p.locator(".category summary").first().focus();
      await visible(".category summary");
      await click(".head-actions button:has-text('重新扫描')");
      await visible(".notice-toast", ".notice-toast button");
      assert.equal(await p.locator(".cleanbar input").isChecked(), false);
      await click(".cleanbar input");
      await click(".cleanbar button");
      await visible("#confirm-impact", ".confirm-actions .danger-solid");
      assert(await active(".confirm-actions .outline"));
      await p.keyboard.press("Tab");
      assert(await active(".confirm-actions .danger-solid"));
      await p
        .locator(".confirm-body")
        .evaluate((e) => (e.scrollTop = e.scrollHeight));
      await p.locator(".confirm-actions .danger-solid").evaluate((e) => {
        e.click();
        e.click();
      });
      await visible(
        ".confirm-error",
        ".confirm-actions .primary",
        ".confirm-actions .outline",
      );
      await click(".confirm-actions .primary");
      await visible(".confirm-actions .danger-solid");
      assert.deepEqual(
        await p.evaluate(() =>
          window.events.filter((v) => v.startsWith("confirm_")),
        ),
        ["confirm_preview", "confirm_commit", "confirm_preview"],
      );
      await p.keyboard.press("Escape");
      await p.waitForTimeout(75);
      assert(await active(".cleanbar button"));
      console.log("Workspace", w, h, n, "OK");
    }
    for (const lang of ["en-US", "zh-CN"]) {
      await p.evaluate(l => localStorage.setItem("wumode.deck.language", l), lang);
      await resize(720, 500);
      await load("tree");
      await click(lang === "en-US" ? 'button:has-text("Review project caches")' : 'button:has-text("核对本项目缓存")');
      await p.locator(".category summary").first().scrollIntoViewIfNeeded();
      await visible(".category summary");
      await click(lang === "en-US" ? 'button:has-text("Back to project")' : 'button:has-text("返回原项目")');
      await click(lang === "en-US" ? '.tabs button:has-text("Automation and budgets")' : '.tabs button:has-text("自动清理与预算")');
      await p.locator(".app-data .outline").first().scrollIntoViewIfNeeded();
      await visible(".app-data .outline");
      await click(".app-data .outline");
      await click(".app-data .choice input");
      const review = p.locator(".app-data .primary");
      assert(await review.isEnabled());
      await review.hover();
      await visible(".app-data .primary");
      assert(await review.evaluate(el => {
        const {color, backgroundColor} = getComputedStyle(el);
        return color !== backgroundColor && backgroundColor !== "rgba(0, 0, 0, 0)";
      }));
      await resize(840, 570);
      await load("paired");
      await click("[data-access]");
      await click(".settings-tabs button:nth-child(3)");
      await p.evaluate(() => {
        const ipc = window.__TAURI_INTERNALS__, base = ipc.invoke;
        ipc.invoke = async (op, args = {}) => op !== "project_browser" ? base(op,args) : {
          projects: ["p1","p2"], state:"ready",
          summary:{name:"Browser "+args.query.project,project_id:args.query.project}
        };
      });
      const project = ".project-browser .project-list button:first-child";
      await p.locator(project).focus();
      await p.keyboard.press("Enter");
      await p.locator(".project-content h3").filter({hasText:"Browser p1"}).waitFor();
      assert(await active(project));
      await click(".project-toolbar button");
      await p.locator(".project-instruction").waitFor();
      assert.equal(await p.locator(".project-content h3").count(), 0);
    }
    await load();
    await p.evaluate(() => {
      const ipc = window.__TAURI_INTERNALS__, base = ipc.invoke;
      window.actions = [];
      ipc.invoke = async (op, args = {}) => {
        if (op === "worktree_manager" || op === "quick_sources") window.actions.push(args.action || op);
        return base(op, args);
      };
      window.dispatchEvent(new CustomEvent("wumode-cleanup",{detail:"demo"}));
    });
    await p.locator("[data-caches-only]").waitFor();
    assert.equal(await p.locator(".scope-row select").inputValue(), "demo");
    await click("[data-caches-only]");
    assert.equal(await p.locator(".candidate input:checked").count(), 12);
    await click("[data-clean-apps]");
    await click("[data-clean-projects]");
    await p.waitForTimeout(450);
    assert.deepEqual(await p.evaluate(() => window.actions.filter(a=>a!=="summary")), ["cleanup_list","cleanup_list"]);
    console.log("Project cleanup uses saved candidates, no scans or policy writes");
    // Pair once, then retry only the project list while the new device syncs.
    await load("paired");
    await p.evaluate(() => {
      const ipc = window.__TAURI_INTERNALS__;
      const base = ipc.invoke;
      ipc.transformCallback = () => 1;
      window.pairActions = [];
      let paired = false, reads = 0;
      ipc.invoke = async (op, args = {}) => {
        if (op === "pair_hub") {
          window.pairActions.push("pair");
          args.progress.onmessage("12ab34cd56ef");
          await new Promise(resolve => { window.completePair = resolve; });
          paired = true;
          return "desktop";
        }
        if (op === "hub_projects") {
          const kind = args.request.kind;
          window.pairActions.push(kind);
          const catalog = await base(op, args);
          if (!paired) throw "unconfigured";
          if (kind === "list") reads++;
          return {...catalog, projects: reads >= 2 ? catalog.projects : [], selected:null};
        }
        if (op === "project_browser") {
          window.pairActions.push(args.query.project);
          return {state:"ready",projects:["p1","p2"],summary:{name:"Browser p2",project_id:args.query.project}};
        }
        return base(op, args);
      };
    });
    await click("[data-access]");
    await click(".settings-tabs button:nth-child(3)");
    await click(".workspace-lead .primary");
    await p.locator(".connect-guide input").fill("https://demo.invalid/owner/");
    await p.keyboard.press("Enter");
    await visible(".connect-guide .fingerprint", ".connect-guide .wu-actions button");
    assert(await active(".connect-guide .fingerprint"));
    await p.evaluate(() => window.completePair());
    await p.locator(".connect-guide .primary:focus").waitFor();
    assert.match(await p.locator(".connect-guide").innerText(), /无需重新配对/);
    await p.keyboard.press("Enter");
    await p.locator(".connect-guide").waitFor({state:"hidden"});
    await p.locator(".project-list button").nth(1).focus();
    await p.keyboard.press("Enter");
    await p.locator(".project-content h3").filter({hasText:"Browser p2"}).waitFor();
    assert.deepEqual(await p.evaluate(() => window.pairActions), ["list", "pair", "list", "list", "p2"]);
    console.log("Pairing, delayed project list, keyboard retry and project browser OK");
    for (const [w, h] of [
      [840, 570],
      [1140, 760],
    ]) {
      await resize(w, h);
      await load("paired");
      await visit("files");
      await p.locator(".disk-grid").evaluate(el => el.scrollIntoView({block:"center"}));
      await visible(
        "[data-start-disks]",
        ".disk-grid label:first-child",
        ".disk-grid label:last-child",
      );
      // The expanded rail scrolls on shorter screens. Keyboard navigation must reveal its footer.
      await p.locator(".desk nav [data-access]:not(.device)").focus();
      await visible(".desk nav [data-access]:not(.device)");
      await p.locator(".desk nav .device").focus();
      await visible(".desk nav .device");
      assert(await p.locator(".desk nav").evaluate(el => el.scrollWidth <= el.clientWidth + 1));
      assert.equal(await p.locator("[aria-current=page]").innerText(), "磁盘扫描与空间地图");
      await p.locator(".disk-grid input").last().focus();
      for (const selector of [".inv-docker input", "[data-settings]", "[data-settings] + button"]) {
        await p.keyboard.press("Tab");
        assert(await active(selector), selector);
        await visible(selector);
      }
      await click("[data-start-disks]");
      await visible(".disk-scan [role=alert]", ".disk-scan .wu-feedback button");
      for (const [section, target] of [
        ["history", ".page-empty"],
        ["processes", "[data-read-processes]"],
        ["report", "main:visible > header button:visible"],
        ["tasks", "[data-local-task] > summary"],
      ]) {
        if (section==="processes") await click("[data-monitor]");
        if (section==="tasks") await click("[data-tasks]");
        else await visit(section);
        await visible("main:visible h1:visible", target);
        assert.equal(await p.evaluate(() => window.scrollY), 0);
        assert.equal(await p.locator("[aria-current=page]").count(), 1);
      }
      await click("[data-access]");
      await click(".settings-tabs button:nth-child(2)");
      await visible('[aria-label="默认 AI"]', "[data-model-settings]");
      await click(".wu-row button:has-text('管理本机工具')");
      await p.locator("dialog[open]").evaluate(el => el.scrollTop = el.scrollHeight);
      await visible("dialog[open] .wu-dialog-close");
      await p.keyboard.press("Escape");
      await click("[data-model-settings]");
      await visible("dialog[open] .wu-dialog-close", ".model-actions .ms-primary");
      const draft = p.locator("dialog[open] input[data-model]");
      await draft.fill("demo");
      await p.keyboard.press("Escape");
      await visible(".discard-model[open] [data-keep]", ".discard-model[open] [data-discard]");
      await click("[data-keep]");
      assert.equal(await draft.inputValue(), "demo");
      await click("dialog[open] .wu-dialog-close");
      await click("[data-discard]");
      await p.locator("dialog[open]").waitFor({state:"hidden"});
      await visit("files");
      await visit("cleanup");
      await click("[data-tool-cache]");
      await visible(".cache-hint button");
      await click(".cache-hint button");
      await visible("[data-start-disks]");
      const scanPage = p.locator(".desk nav [data-files]");
      await scanPage.hover();
      assert.equal(await scanPage.getAttribute("aria-current"), "page");
      await visit("protection");
      // Wait beyond QuickPlan's automatic preview delay before checking the actual destination.
      await p.waitForTimeout(400);
      await visible("[data-rules-title]");
      assert(await active("[data-rules-title]"));
      await load();
      await visit("files");
      await visit("cleanup");
      await click(".clean-view .inv-tabs button:last-child");
      await p.waitForTimeout(400);
      assert.equal(await p.locator(".clean-view .inv-tabs button:last-child").getAttribute("aria-pressed"), "true");
      await click(".clean-view .inv-tabs button:has-text('长期未用')");
      await click("[data-quick-preview]");
      await visible(".actions .plan-result", "[data-quick-preview]");
      await click("[data-monitor]");
      await click(".archive button:last-child");
      await click(".archive .primary");
      await visible(
        ".history-feedback",
        "[data-review]",
        ".archive button:last-child",
      );
      await click("[data-access]");
      await click(".settings-tabs button:nth-child(2)");
      let a = p.locator('select[aria-label="工单审核"]');
      await a.evaluate((e) => e.scrollIntoView({ block: "center" }));
      await a.selectOption("0");
      let f = '[data-purpose-feedback="ticket_review"]';
      await visible(f, f + " button");
      for (const key of ["F1", "Alt+Home", "click"]) {

        if (key === "click") {const more=p.locator(".subnav button:has(.lucide-ellipsis)");
          const box=await more.boundingBox();
          assert(box.y>=0&&box.y<60);
          await p.mouse.click(box.x+box.width/2,box.y+box.height/2);
          await click(".extras [data-inbox]");}
        else await p.keyboard.press(key);
        await p.waitForSelector("dialog[open]");
        await p.keyboard.press("Escape");
        await p.waitForTimeout(80);
        assert.equal(await p.locator("dialog[open]").count(), 0);
        await visible(f, f + " button");
      }
      await click(f + " button");
      assert.match(await p.locator(f).innerText(), /当前设置/);
      await load("many");
      await visit("files");
      await visible(
        ".inventory-feedback",
        ".inventory-feedback button",
        ".reminder-row:first-child button",
        ".reminder-row:last-child button",
      );
      console.log("Main", w, h, "OK");
    }
    await resize(840,570);
    await load();
    await p.evaluate(() => {
      const base = window.__TAURI_INTERNALS__.invoke;
      window.calls = [];
      window.__TAURI_INTERNALS__.invoke = async (op, args = {}) => {
        window.calls.push([op,args]);
        if (op === "worktree_manager" && args.action === "summary") return { pending: 6 };
        if (op === "scan_choices" && !window.allowList) throw "目录读取失败";
        if (op === "scan_choices") return [{id:[1],label:"D:/Studio"}];
        if (op === "model_settings_impact") return true;
        if (op === "model_settings_update") return { revision:2, preference:args.edit.preference, invalid:false };
        return base(op,args);
      };
    });
    await visit("files");
    await click("[data-exclude-private]:visible");
    assert.equal(await p.evaluate(() => window.calls.some(([op]) => op === "pick_scan")), false);
    assert.match(await p.locator("[data-start-disks]").innerText(),/扫描 C 盘/);
    await p.locator(".disk-grid input").nth(1).check();
    assert.match(await p.locator("[data-start-disks]").innerText(),/2 个磁盘/);
    await click("[data-settings]");
    const retry = p.getByRole("button",{name:"重新读取目录"});
    await retry.waitFor();
    await click(".disk-scan details summary:has-text('扫描预设')");
    await click(".disk-scan details button:has-text('刷新')");
    await retry.waitFor();
    await p.evaluate(() => {window.allowList = true;});
    await retry.click();
    await p.locator("[data-extra-choice]").check();
    assert.equal(await retry.count(),0);
    assert.match(await p.locator("[data-start-disks]").innerText(),/扫描已选范围/);
    await p.locator(".disk-scan select").first().selectOption("models");
    await click(".disk-scan details summary:has-text('扫描预设')");
    assert.match(await p.locator(".disk-actions h2").first().innerText(),/跨盘模型库/);
    await click("button:has-text('返回磁盘扫描')");
    await visit("cleanup");
    await click(".inv-tabs button:has-text('最近产生')");
    await click("[data-tool-cache]");
    await click(".cache-hint button");
    await click("[data-back-cleanup]");
    assert.match(await p.locator(".clean-view .inv-tabs [aria-pressed=true]").innerText(),/最近产生/);
    assert(await active(".cache-hint button"));
    await click(".protect button");
    assert.equal(await p.locator(".desk nav [data-storage]").getAttribute("aria-current"),"page");
    assert.equal(await p.locator("[data-quick-preview]:visible").count(),0);
    await visit("protection");
    assert.equal(await p.locator("[data-back-cleanup]").count(),0);
    assert.equal(await p.locator("main:visible h1:visible").innerText(),"保护清单");
    await p.locator(".desk nav [data-storage]").focus();
    await p.keyboard.press("Control+Shift+e");
    await p.waitForSelector(".settings-tabs button:first-child:focus");
    await p.keyboard.press("Escape");
    await p.waitForSelector(".desk nav [data-storage]:focus");
    await click("[data-access]");
    for(let i=1;i<=4;i++){
      await click(".settings-tabs button:nth-child("+i+")");
      await click(".desk nav .device");
      await p.waitForSelector("dialog[open][data-ux=device]");
      await click("[data-device-settings]");
      await p.waitForSelector(".settings-tabs button:nth-child(3)[aria-pressed=true]");
      assert(await p.locator("[data-ux=device]").evaluate(el=>el.contains(document.activeElement)));
    }
    await click(".settings-tabs button:nth-child(2)");
    const ai = p.locator("select[aria-label='默认 AI']");
    await ai.selectOption("0");
    await visible(".model-change[open] [data-confirm-change]");
    await p.keyboard.press("Escape");
    assert.equal(await p.evaluate(()=>window.calls.some(([op])=>op==="model_settings_update")),false);
    await ai.selectOption("0");
    await click("[data-confirm-change]");
    assert.equal(await p.evaluate(()=>window.calls.filter(([op,a])=>op==="model_settings_update" && a.acknowledged).length),1);
    await p.keyboard.press("Alt+Home");
    await visible("[data-workspace-pending]");
    assert.match(await p.locator("[data-workspace-pending]").innerText(),/6 项待确认/);
    await click("[data-workspace-pending]");
    assert(await p.evaluate(()=>window.calls.some(([op,a])=>op==="worktree_manager" && a.action==="window" && a.values[0]==="pending")));
    await p.evaluate(() => {
      const base = window.__TAURI_INTERNALS__.invoke;
      window.__TAURI_INTERNALS__.invoke = async (op, args = {}) => {
        if (op === "worktree_manager" && args.action === "summary") {
          if (!window.resolved) throw "unavailable";
          return {pending:0};
        }
        return base(op,args);
      };
      window.dispatchEvent(new Event("focus"));
    });
    await p.locator(".workspace-queue").filter({hasText:"尚未核对"}).waitFor();
    assert.doesNotMatch(await p.locator("[data-workspace-pending]").innerText(),/0 项/);
    await p.evaluate(()=>{window.resolved = true;});
    await click(".workspace-queue button:has-text('重试')");
    await p.locator("[data-workspace-pending]").filter({hasText:"0 项"}).waitFor();
    await load("tree&tab=pending");
    assert(await active(".tabs [aria-pressed=true]"));
    assert.match(await p.locator(".tabs [aria-pressed=true]").innerText(),/需要你确认/);
    console.log("Navigation, exclusions, retry, AI cancellation and pending handoff OK");
    await load();
    await p.evaluate(() => {
      const ipc = window.__TAURI_INTERNALS__;
      const base = ipc.invoke;
      let failStop = true;
      ipc.transformCallback = () => 4;
      ipc.invoke = async (op, args) => {
        if (op === "recent_tasks") return [{
          tool: "agy", ticket: "WI-922", request: "ABC", project: "Studio",
          events: [], cursor: [3], pending: 2, phase: "unknown", started: 1,
          checkout: "released", text: false,
        }];
        if (op === "development_history") return [];
        if (op === "checkout_removal") {
          if (args.action === "manual") throw "未确认当前工单已完成且合入目标，已保留";
          return { key: "t", ticket: "WI-922", automatic: false, phase: "ready", description: "feature → main" };
        }
        if (op === "start_local") return 17;
        if (op === "read_local") return [];
        if (op === "stop_local") {
          if (failStop) { failStop = false; throw "timeout"; }
          return;
        }
        return base(op, args);
      };
    });
    await click("[data-tasks]");
    await click(".wu-tabs button:nth-child(3)");
    await p.locator(".history [data-filter]").evaluate(el => el.scrollIntoView({block:"center"}));
    await p.locator(".history [data-filter]").fill("wi-922");
    await visible(".history [data-reset-history]");
    await click(".history [data-reset-history]");
    assert(await active(".history [data-filter]"));
    await click(".checkout .actions button:first-child");
    await visible(".checkout [role=status]", ".checkout .actions button:first-child", ".checkout .wu-link");
    await click("[data-monitor]");
    await click(".archive button:last-child");
    assert(await active(".archive .outline"));
    await p.keyboard.press("Escape");
    assert(await active(".archive button:last-child"));
    await p.locator("[data-monitor-start]").press("Enter");
    await p.waitForSelector("[data-monitor-stop]:focus");
    await p.keyboard.press("Enter");
    await p.waitForSelector("[data-retry-stop]:focus");
    await visible("[data-retry-stop]", "main [role=alert]");
    await p.keyboard.press("Enter");
    await p.waitForSelector("[data-monitor-start]:focus");
    console.log("Task history, worktree retention and monitor retry focus OK");
    // Exercise the real navigation with synthetic receipts, no native side effects.
    for (const [locale, width, height] of [["en-US", 840, 570], ["zh-CN", 1140, 760]]) {
      await resize(width, height);
      await load("paired");
      await p.evaluate(() => {
        const api = window.__TAURI_INTERNALS__, base = api.invoke;
        const row = {
          tool: "codex", ticket: "WI-096", request: "request-1", project: "demo",
          events: [], cursor: [1], pending: 1, phase: "applied", started: 1,
          review: { category: "pending", epoch: 1, last_at: 1 },
        };
        window.calls = [];
        api.invoke = async (op, args) => {
          window.calls.push([op,args]);
          if (op === "recent_tasks") return [row, ...Array.from({ length: 10 }, (_, i) => ({
            ...row, request: "done-" + i, cursor: [i + 2], pending: 0,
            review: { category: "done", epoch: 1, last_at: 1 },
          }))];
          if (op === "development_history") return [];
          if (op === "local_task" && args.request.kind === "choose")
            return { id: 5, message:"D:/Demo → D:/Tasks", ended:false };
          if (op === "local_task" && args.request.kind === "begin")
            return { id: 1, message: "D:/Demo/test", ended: false };
          if (op === "end_local_task") return;
          if (op === "task_context") {
            if (args.remote) await new Promise(resolve => { window.finishRead = resolve; });
            return { payload: {
              local: { ...row, state: "pending", epoch: 1, pending: [9], last_at: 1 },
              remote: { status: args.remote ? "offline" : "unknown" },
            }};
          }
          if (op === "preview_update") return {
            decision: "review_source", current: "0.1.67", target: "0.1.68",
            source: "fixture", changed: ["WuMode.exe", "WuMode-File-Worker.exe"],
          };
          return base(op, args);
        };
      });
      await click("[data-access]");
      await click(".settings-tabs button:first-child");
      await p.selectOption("#deck-language", locale);
      const enter = async (from, to) => {
        await p.locator(from).press("Enter");
        await p.waitForSelector(to + ":focus");
      };
      const origin = p.locator(".waza-settings .preview-origin select");
      await origin.selectOption("harness");
      for (const [w, h] of [[840, 570], [1140, 760]]) {
        await resize(w, h);
        await origin.focus();
        await visible(".waza-settings .preview-origin select");
        assert(await origin.evaluate(el => {
          const font = getComputedStyle(el), ctx = document.createElement("canvas").getContext("2d");
          ctx.font = font.fontSize + " " + font.fontFamily;
          return el.clientWidth >= ctx.measureText(el.selectedOptions[0].text).width + parseFloat(font.paddingLeft) + 18;
        }), "the longest simulated origin fits alongside the native arrow");
      }
      await resize(width, height);
      const play = ".waza-settings .primary";
      await p.locator(".waza-settings input[type=file]").setInputFiles({
        name: "broken.waza", mimeType: "application/octet-stream", buffer: Buffer.from("invalid"),
      });
      await p.locator(play).press("Enter");
      await p.waitForSelector(".waza-settings [role=status]");
      await p.waitForSelector(play + ":focus");
      await enter(".waza-settings button.outline:has(+ .primary)", play);
      await p.check(".waza-settings .wu-row:has(.preview-origin) input[type=checkbox]");
      const stopPreview = ".waza-settings .wu-row:has(input[type=checkbox]) > button";
      await enter(play, stopPreview);
      await enter(stopPreview, play);
      await click(".settings-tabs button:nth-child(3)");
      // Hub relocation is available, but navigating to the device page must leave it closed.
      assert.equal(await p.locator(".move > button").getAttribute("aria-expanded"), "false");
      assert(!await p.evaluate(()=>window.calls.some(([op])=>op==="hub_relocation")));
      await enter("[data-terminal-link]", "[data-ux=terminal] > summary");
      assert(await p.locator("[data-ux=terminal]").evaluate(el => el.open));
      await click("details:has([data-compare]) > summary");
      await enter("[data-compare]", "[data-compare]");
      if (locale === "en-US")
        assert.match(await p.locator(".wu-check-result .result").innerText(), /Desktop host, File components/);
      await p.keyboard.press("Escape");
      await click("[data-tasks]");
      await click(".wu-tabs button:nth-child(4)");
      await click(".delegated .execution-context > button");
      const remote = ".delegated [role=status] > button:first-of-type";
      for (const move of [false, true]) {
        await p.locator(remote).press("Enter");
        await p.waitForFunction(() => !!window.finishRead);
        if (move) await p.focus(".delegated summary");
        await p.evaluate(() => { window.finishRead(); delete window.finishRead; });
        await p.waitForSelector(remote);
        assert(await active(move ? ".delegated summary" : remote));
      }
      await click("[data-local-task] > summary");
      await enter("[data-choose]", "[data-local-task] select");
      await p.locator("[data-local-task] select").selectOption({ index: 1 });
      await enter("[data-begin]", "fieldset:has([data-codex-task]) label:first-of-type select");
      await click("[data-home]");
      await click("[data-tasks]");
      await p.waitForSelector("[data-local-task] [data-end]");
      assert.match(await p.locator("[data-local-task]").innerText(), /D:\/Demo\/test/);
      await enter("[data-end]", "[data-choose]");
      await click(".wu-tabs button:nth-child(3)");
      const prev = ".history footer button:first-child", next = ".history footer button:last-child";
      await enter(next, prev);
      await enter(prev, next);
      console.log(locale, "Delegation, local task, Waza, terminal shortcut and version check OK");
    }
    await resize(840, 570);
    await load("inventory-review");
    await visit("files");
    if (!await p.locator("[data-model-filter]").first().isVisible()) await click("nav.inv-tabs button");
    await click("[data-model-filter]");
    await click(".result-tabs button:first-child");
    const review = ".space-files td details summary";
    const fits = () => p.locator(".inventory-results").evaluate(e => e.scrollWidth <= e.clientWidth + 1);
    await p.waitForSelector(review);
    assert(await fits(), "long file name fits inventory");
    await click(review);
    await p.locator(".space-files table").evaluate(e => e.scrollIntoView({block: "center"}));
    await visible(review, ".space-files .result-actions button:first-child");
    assert(await fits(), "expanded review fits inventory");
    await visit("cleanup");
    await click(".advanced-clean > summary");
    await click("[data-preview]");
    await click("[data-cleanup-entry]");
    await p.locator("[data-delete-low]").press("Enter");
    await p.waitForSelector(".cleanup-result:focus");
    await visible(".cleanup-result");
    assert.match(await p.locator(".cleanup-result").innerText(), /1 KiB/);
    await p.evaluate(() => localStorage.removeItem("wumode.deck.language"));
    console.log("Inventory review and cleanup receipt focus OK");
    console.log("Bounds & occlusion checks", checks);
    await p.emulateMedia({ reducedMotion: "reduce" });
    await p.clock.install();
    await resize(720, 500);
    await load("tree");
    await click(".head-actions button:has-text('重新扫描')");
    const toast = p.locator(".notice-toast");
    await toast.waitFor();
    assert.equal(
      await toast.evaluate((e) => getComputedStyle(e).animationName),
      "none",
    );
    await p.evaluate(() => window.dispatchEvent(new Event("blur")));
    await p.clock.fastForward(7000);
    assert(await toast.isVisible());
    await p.evaluate(() => window.dispatchEvent(new Event("focus")));
    await p.clock.fastForward(1500);
    assert(await toast.isVisible());
    await toast.hover();
    await p.clock.fastForward(6500);
    assert(await toast.isVisible());
    await toast.locator("button").focus();
    await p.mouse.move(70, 50);
    await p.clock.fastForward(6500);
    assert(await toast.isVisible());
    await p.locator(".head-actions button:has-text('重新扫描')").first().focus();
    await p.clock.fastForward(6500);
    assert(!(await toast.isVisible()));
    console.log("Reduced motion, blur/focus, hover and keyboard timeout OK");
    assert.deepEqual(errors, []);
  } finally {
    await b.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
