// Run after npm run build with playwright-core available. All IPC is simulated.
const { chromium } = require("playwright-core");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const assert = require("node:assert/strict");
(async () => {
  const b = await chromium.launch({ ...(process.env.CHROMIUM_PATH ? { executablePath: process.env.CHROMIUM_PATH } : { channel: "msedge" }), headless: true });
  try {
    const p = await b.newPage({
      viewport: { width: 960, height: 700 },
      locale: "zh-CN",
    });
    p.setDefaultTimeout(5000);
    const errors = [];
    p.on("pageerror", (e) => errors.push(e.message));
    await p.route("**/*", (route) => {
      const u = new URL(route.request().url());
      if (
        u.origin !== "https://fixture.invalid" ||
        !/^\/(assets\/[\w.-]+)?$/.test(u.pathname)
      )
        return route.abort();
      const file = u.pathname === "/" ? "index.html" : u.pathname;
      return route.fulfill({
        body: readFileSync(join(process.env.WORKSPACE_DIST || join(__dirname, "../dist"), file)),
        contentType: file.endsWith("html")
          ? "text/html; charset=utf-8"
          : file.endsWith("css")
            ? "text/css"
            : "text/javascript",
      });
    });
    await p.addInitScript(() => {
      const project = "studio/deck",
        head = "c".repeat(40),
        branch = "feat/journal";
      const time = Math.floor(Date.now() / 1000) - 60;
      const items = {
        sessions: [
          {
            ref: "r",
            agent: "Codex",
            project,
            device: "desktop",
            source: "Hub",
            request: "abc",
            title: "等待答复",
            action: "等待用户答复",
            state: "waiting",
            time,
            contact: time,
            key: "DEMO-17",
            tickets: ["DEMO-17"],
            head,
            branch,
            usage: {
              meter: "a".repeat(64), issueTurn:1, start: time-60, end: time,
              total: 120,
              input: 100,
              cached: 80,
              output: 20,
              reasoning: 5,
              model: "example",
              evidence:{repeats:{testTurns:1,turns:1,tokens:120,sequences:[{
                kind:"read",failures:0,events:[{id:"one",turn:1,at:new Date(time*1000).toISOString(),manual:true,result:"ok"},
                {id:"two",turn:2,at:new Date((time+10)*1000).toISOString(),manual:false,result:"ok"}],
              }]}},
              groups: [{ category: "构建验证", tokens: 120 }],
            },
          },
        ],
        pulls: [
          {
            ref: "pr",
            id: "pr",
            repo: project,
            project,
            title: "按项目查看最近工作",
            author: "example",
            url: "https://github.com/studio/deck/pull/42",
            head,
            headRepo: project,
            headBranch: branch,
            number: 42,
            checks: "SUCCESS",
            time: time - 200,
            requested: true,
          },
        ],
        trees: [
          {
            id: "tree",
            project,
            github: project,
            repo: "D:/demo",
            path: "D:/demo/client",
            head,
            branch,
            time: time - 700,
            ahead: 2,
            behind: 0,
            upstream: "origin/feat/journal",
            changed: 1,
            untracked: 1,
          },
        ],
      };
      window.ops = [];
      window.__TAURI_INTERNALS__ = {
        metadata: {
          currentWindow: { label: "worktrees" },
          currentWebview: { label: "worktrees" },
        },
        invoke: async (op, args) => {
          window.ops.push([op, args]);
          if (op === "deck_pairing") return true;
          if (op === "deck_budget_scopes") return window.budgetScope ? [window.budgetScope] : [];
          if (op === "token_meter") {
            const session = "a".repeat(64), at = new Date(time * 1000).toISOString();
            const totals = { input:100,cached:80,uncached:20,output:20,reasoning:5,net:40,total:120 };
            const record = { session, at, model:"gpt-5", total:120 };
            if (args.request.action === "budgets") return {items:[{
              scope:"demo-grant",level:"project",label:"studio/deck",version:1,
              policy:{tokens:321,cents:0,pause:false,price:null},status:"normal",
              models:[],runs:0,metered:0,attempts:0,known:0,priced:0,tokens:null,usd:null
            }]};
            if (args.request.action === "list") return [record];
            if (args.request.action !== "read") throw Error("unexpected write");
            return {session,version:1,complete:true,totals,warnings:[],preview:[],
              turnReview:{progress:null,activity:null,items:Array.from({length:11},(_,i)=>({
                metric:"uncached",turn:i+1,model:"demo",ids:["one"],covered:1,current:100,
                baseline:50,delta:50,multiple:2,reason:"",refs:[],
              }))},
              repeats:{testTurns:1,turns:1,tokens:10,sequences:[{
                kind:"test",failures:0,events:[{id:"one",turn:1,at,manual:true,result:"ok"}],
              }]},
              rows:[{...totals,at,model:"gpt-5",id:"one",turn:1,tools:["shell"],failures:0,
                     issue:"回归验证",category:"测试",manual:true}]};
          }
          if (op === "decision_mark")
            return { seen: true, later: args.action === "decision_later" ? time + 3600 : 0 };
          if (op === "decision_open") return "pr";
          if (op === "worktree_manager" && args.action === "progress") return null;
          if (op === "worktree_manager") {
            const record = {
              repo: "studio/deck", task: "batch", path: "D:/demo/old", manual: true,
              time, bytes: 1024, branch: "old", branchDeleted: false, branchReason: "",
              drive: "D:", freeBefore: 1024, freeAfter: 2048,
            };
            return {
              rules: [], items: [], notes: [],
              history: [
                {...record, path: "E:/failed", drive: "E:", pending: true, failed: true, reason: "清理中断", freeAfter: null},
                {...record, path: "D:/skipped", skipped: true, reason: "文件已变化"},
                record,
              ],
              projects: ["other", "client"].map(id => ({
                id, repo: "demo/" + id, time, common: "D:/demo/.git",
                trees: [{path: "D:/demo/" + id, branch, source: "Git 登记", state: "Git 登记", verified: true}],
                bytes: 1024, count: 1, estimate: 0, sharedTotal: 0, types: {}, versions: 0,
              })),
            };
          }
          if (op !== "workspace_read") return null;
          if (window.emptyWorkspace)
            return {fetchedAt:time,scope:"demo",items:[],events:[],registrations:[],partial:false};
          if (args.source==="pulls") {
            if (window.pullCondition==="pending") await new Promise(resolve=>window.releasePull=resolve);
            else if (window.pullCondition==="empty") return {fetchedAt:time,scope:"demo",items:[],events:[],partial:false,login:"example",repoCount:1};
            else if (window.pullCondition) throw window.pullCondition;
          }
          const src = args.source === "hub" ? "sessions" : args.source;
          return {
            fetchedAt: time,
            scope: "demo",
            login: "example",
            partial: false,
            repoCount: 1,
            registrations: src==="trees" ? [
              {key:project,name:"Deck",path:"D:/demo/client",root:Array(16).fill(1)},
              {key:"studio/api",name:"API",path:"D:/demo/api",root:Array(16).fill(2)},
            ] : undefined,
            decisions: src === "pulls" ? [{
              token:"a".repeat(64),expiry:time+3600,source:"pulls",rank:2,
              reason:"请你评审",seen:false,later:0,
              targets:[{label:"#42 · 按项目查看最近工作",project,id:"demo"}],
            }] : [],
            items: items[src],
            events: items[src].map((r) => ({
              id: src,
              project,
              time: r.time,
              title: r.title || "保存工作区筛选条件",
              actor: src === "sessions" ? "Agent" : "未知",
              ref: r.ref || r.id,
              token: src[0].repeat(64),
              seen: 0,
            })),
          };
        },
      };
    });
    await p.goto("https://fixture.invalid/?overview");
    await p.locator(".ws-event").first().waitFor();
    const click = (label) =>
      p.getByRole("button", { name: label, exact: true }).first().click();
    const shot = async (label) => {
      if (process.env.WORKSPACE_SHOTS)
        await p.screenshot({
          path: join(process.env.WORKSPACE_SHOTS, label + ".png"),
        });
    };
    const check = async () =>
      assert.ok(
        await p.evaluate(
          () =>
            document.documentElement.scrollWidth <= innerWidth &&
            Array.from(
              document.querySelectorAll(".ws-home,.ws-detail,.ws-grid"),
            ).every((e) => e.scrollWidth <= e.clientWidth + 1),
        ),
      );
    await p.setViewportSize({width:840,height:570});
    const projectSelect = p.getByLabel("工作区项目",{exact:true});
    assert.equal(await projectSelect.inputValue(),"studio/deck");
    await shot("ws-start");
    await check();
    const tab = (name) => p.locator(".ws-tabs button").filter({hasText:name}).click();
    const remoteReads = () => p.evaluate(()=>window.ops.filter(([op,q])=>op==="workspace_read" && q.source.startsWith("pulls")).map(([,q])=>q));
    const budget = p.locator(".ws-tabs button").filter({hasText:"执行预算"});
    assert.equal(await budget.count(),0);
    await p.evaluate(()=>{window.budgetScope="studio/deck";window.dispatchEvent(new Event("focus"));});
    await budget.waitFor();
    await projectSelect.selectOption("studio/api");
    assert.equal(await budget.count(),0);
    await projectSelect.selectOption("studio/deck");
    await budget.click();
    await p.locator("[data-ux=budget][open]").waitFor();
    const budgetReads = () => p.evaluate(()=>window.ops.filter(([op,q])=>op==="token_meter" && ["budgets","save_budget"].includes(q.request.action)).length);
    await p.locator('[data-ux=budget] option[value="demo-grant"]').waitFor({state:"attached"});
    const beforeRevocation = await budgetReads();
    assert.ok(beforeRevocation>0);
    await p.evaluate(()=>{window.budgetScope=null;window.dispatchEvent(new Event("focus"));});
    await budget.waitFor({state:"detached"});
    await p.locator("[data-ux=budget]").waitFor({state:"detached"});
    await p.evaluate(()=>window.dispatchEvent(new CustomEvent("deck-go",{detail:"budget"})));
    await p.getByText("当前项目没有可核对的执行预算权限。",{exact:true}).waitFor();
    assert.equal(await budgetReads(),beforeRevocation);
    assert.equal(await p.locator('[value="demo-grant"]').count(),0);
    console.log("Budget loaded, revoked and deep link denied without another read or save");
    await tab("工作区总览");
    await tab("开放 PR");
    await p.getByText("尚未读取 GitHub",{exact:true}).waitFor();
    await shot("ws-pr");
    await projectSelect.selectOption("studio/api");
    await tab("工作区总览");
    await p.getByText("D:/demo/api",{exact:true}).first().waitFor();
    await shot("ws-second");
    await projectSelect.selectOption("studio/deck");
    assert.deepEqual(await remoteReads(),[]);
    await tab("开放 PR");
    const manualRead=()=>p.locator(".ws-detail .ws-discovery-actions button").click();
    for (const reason of ["找不到 GitHub CLI","请先登录 GitHub CLI","当前账号无权限","读取超时"]) {
      await p.evaluate(reason=>window.pullCondition=reason,reason);
      await manualRead();
      await p.locator(".ws-detail [role=alert]").filter({hasText:reason}).waitFor();
      await p.locator(".ws-detail .ws-discovery-actions button").filter({hasText:"重新读取"}).waitFor();
    }
    await p.evaluate(()=>window.pullCondition="pending");
    const beforePending = (await remoteReads()).length;
    await p.locator(".ws-detail .ws-discovery-actions button").evaluate(button => {
      button.click();
      button.click();
    });
    await p.waitForFunction(()=>!!window.releasePull);
    assert.equal((await remoteReads()).length, beforePending + 1);
    await projectSelect.selectOption("studio/api");
    await projectSelect.selectOption("studio/deck");
    await p.evaluate(()=>window.releasePull());
    await p.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    await p.getByText("尚未读取 GitHub",{exact:true}).waitFor();
    assert.equal(await p.locator(".pr-title").count(),0);
    await projectSelect.selectOption("studio/api");
    await p.getByText("尚未读取 GitHub",{exact:true}).waitFor();
    assert.equal(await p.locator(".pr-title").count(),0);
    await p.evaluate(()=>window.pullCondition="empty");
    await manualRead();
    await p.locator(".ws-detail .ws-discovery-actions button").waitFor({state:"hidden"});
    assert.equal(await p.locator(".pr-title").count(),0);
    await projectSelect.selectOption("studio/deck");
    await tab("工作区总览");
    const reads=[...Array(5).fill({source:"pulls",project:"studio/deck"}),{source:"pulls",project:"studio/api"}];
    assert.deepEqual(await remoteReads(),reads);
    await p.evaluate(()=>window.pullCondition=null);
    await p.setViewportSize({width:960,height:700});
    await click("读取 GitHub");
    assert.deepEqual(await remoteReads(),[...reads,{source:"pulls",project:"studio/deck"}]);
    await p.getByText("请你评审").waitFor();
    assert.equal(await p.locator("[data-decision-count]").innerText(), "1");
    await click("标为已读");
    await p.getByText("已读",{exact:true}).waitFor();
    const focused = (selector) => p.evaluate(s => document.activeElement?.matches(s), selector);
    assert(await focused(".decision-row .decision-head button"));
    await p.keyboard.press("Enter");
    await p.locator(".decision-row").waitFor({ state: "hidden" });
    assert(await focused(".decision-head button[aria-pressed]"));
    await p.keyboard.press("Enter");
    await click("恢复显示");
    await p.locator(".decision-link").click();
    assert.ok(await p.evaluate(()=>window.ops.some(([op])=>op==="decision_open")));
    assert.equal(await p.locator("[data-decision-count]").innerText(), "1");
    await p.locator(".ws-event").first().scrollIntoViewIfNeeded();
    await p.waitForFunction(() =>
      window.ops.some(([op]) => op === "workspace_viewed"),
    );
    await check();
    await shot("journal");
    await p.locator(".ws-event").filter({ hasText: "等待答复" }).click();
    await p.getByText("构建验证", { exact: false }).first().waitFor();
    assert(await focused(".ws-detail .ws-link"));
    await shot("session");
    await click("查看问题与轮次");
    await p.locator(".tm-report").waitFor();
    assert.ok(await p.evaluate(()=>window.ops.some(([op,q])=>op==="token_meter" && q.request.session==="a".repeat(64))));
    await p.getByText("回归验证",{exact:false}).first().waitFor();
    await check();
    assert(await focused('.tm-toggle[aria-expanded="true"]'));
    await shot("meter");
    const setLanguage = (locale) => p.evaluate(value => {
      localStorage.setItem("wumode.deck.language", value);
      window.dispatchEvent(new StorageEvent("storage", { key:"wumode.deck.language", newValue:value }));
    }, locale);
    await setLanguage("en-US");
    await p.locator(".token-meter .repeat-review summary").click();
    assert.match(await p.locator(".token-meter .repeat-review article").innerText(), /Corrected/);
    await p.locator(".turn-review summary").click();
    await p.getByRole("button", { name:"Show more", exact:true }).press("Enter");
    assert(await focused(".turn-review > div:nth-of-type(11) > button"));
    await setLanguage("zh-CN");
    await click("返回AI 会话");
    await p.getByRole("button",{name:"查看问题与轮次",exact:true}).waitFor();
    assert(await focused(".measure button"));
    await click("返回工作记录");
    assert(await focused(".ws-event"));
    await p.locator(".ws-event").filter({ hasText: "按项目" }).click();
    await p.locator(".pr-title").first().waitFor();
    await shot("pr");
    await p.locator(".pr-title").first().click();
    assert.ok(
      await p.evaluate(() =>
        window.ops.some(([op]) => op === "workspace_open_pr"),
      ),
    );
    await click("返回工作记录");
    await p.locator(".ws-event").filter({ hasText: "保存工作区" }).click();
    await p.locator("[aria-expanded=true]").first().waitFor();
    await shot("tree");
    for (const width of [720, 960, 1350]) {
      await p.setViewportSize({ width, height: 700 });
      for (const name of ["工作区总览", "AI 会话", "AI 用量与费用", "开放 PR", "工作树"]) {
        await p.locator(".ws-tabs button").filter({ hasText: name }).click();
        await check();
      }
    }
    await p.locator(".ws-tabs button").filter({ hasText: "AI 会话" }).click();
    const status = p.getByLabel("会话状态", { exact: true });
    await status.selectOption("waiting");
    await p.locator(".session button.summary").first().click();
    await p.locator(".ws-detail .related-list button").filter({hasText:"检查重复动作"}).first().click();
    await p.getByRole("heading",{name:"检查重复动作"}).waitFor();
    const repeat=p.locator(".scope-summary[data-ux=repeat]");
    await repeat.getByText("查看动作依据",{exact:false}).click();
    assert.match(await repeat.locator("article").innerText(),/重复读取/);
    await shot("ws-repeat");
    await p.keyboard.press("Escape");
    assert.equal(await status.inputValue(),"waiting");
    await click("查看问题与轮次");
    await click("返回AI 会话");
    assert.equal(await status.inputValue(), "waiting");
    assert(await focused(".measure button"));
    await click("空间管理");
    await p.getByRole("heading", { name: "工作区管理" }).waitFor();
    assert(await focused(".trees h1"));
    await click("工作总览");
    await p.locator(".ws-tabs").waitFor();
    assert(await focused(".ws-header .ws-manage"));
    await p.evaluate(() => window.dispatchEvent(new Event("wumode-pending")));
    await p.locator(".trees .tabs [aria-pressed=true]").filter({hasText:"需要你确认"}).waitFor();
    await click("工作总览");
    await p.locator(".ws-tabs").waitFor();
    // Workspace labels can change while both windows stay open.
    await p.setViewportSize({width: 720, height: 500});
    await p.evaluate(() => {
      const key = "wumode.deck.language";
      localStorage.setItem(key, "en-US");
      window.dispatchEvent(new StorageEvent("storage", { key }));
    });
    await p.locator(".ws-tabs button").filter({hasText: "Worktrees"}).click();
    await p.locator(".tree-toggle").first().click();
    const manageTree = p.locator(".tree-links button:last-child").first();
    await manageTree.focus();
    await p.keyboard.press("Enter");
    const picker = p.locator(".insights select").first();
    await picker.waitFor();
    assert.equal(await picker.inputValue(), "client");
    assert(await focused(".insights select"));
    assert(!(await p.locator(".insights .totals").innerText()).includes("未知"));
    await p.locator("[data-return-overview]").click();
    await p.locator('.tree-toggle[aria-expanded="true"]').waitFor();
    assert(await focused(".tree-toggle"));
    await manageTree.click();
    await p.locator(".insights > button").last().click();
    await p.locator(".history-panel").waitFor();
    assert(await focused(".trees .tabs [aria-pressed=true]"));
    await p.locator(".history-panel .batch summary").click();
    const batch = await p.locator(".history-panel .batch").innerText();
    assert.match(batch, /1 cleaned.*1 skipped.*1 failed/);
    assert.match(batch, /E: · Not measured/);
    assert.match(batch, /D: free space 1.0 KiB → 2.0 KiB/);
    assert.match(batch, /E:\/failed · Failed · Cleanup interrupted/);
    assert(!batch.includes("未测量"));
    assert.equal((await p.locator(".history-panel .amount").innerText()).trim(), "1.0 KiB");
    await shot("history");
    assert.deepEqual(errors, []);
    assert.ok(
      await p.evaluate(() =>
        window.ops.every(
          ([op, args]) =>
            op !== "worktree_manager" ||
            ["read", "progress"].includes(args.action),
        ),
      ),
    );
    await setLanguage("zh-CN");
    await p.addInitScript(()=>window.emptyWorkspace=true);
    await p.setViewportSize({width:840,height:570});
    await p.reload();
    await p.getByText("尚未登记本机项目。你也可以直接查看开放 PR。",{exact:true}).waitFor();
    assert.equal(await projectSelect.count(),0);
    await shot("ws-empty");
    await p.locator(".ws-discovery-start .related-list button").filter({hasText:"开放 PR"}).click();
    await p.getByText("尚未读取 GitHub",{exact:true}).waitFor();
    assert.deepEqual(await remoteReads(),[]);
    await p.keyboard.press("Escape");
    await p.getByRole("heading",{name:"工作区总览"}).waitFor();
    const origin = p.locator(".ws-discovery-start .related-list button").filter({hasText:"开放 PR"});
    assert(await origin.evaluate(el=>el===document.activeElement), "return to the originating PR link");
    await p.keyboard.press("Escape");
    await click("返回主窗口");
    assert.deepEqual(await p.evaluate(()=>window.ops.filter(([op])=>op==="deck_main").map(([,args])=>args.target.page)),["return","return"]);
    assert.deepEqual(errors,[]);
    console.log(
      "Workspace: journal, viewed markers, session usage, PR link, worktree, layout and management passed",
    );
  } finally {
    await b.close();
  }
})().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
