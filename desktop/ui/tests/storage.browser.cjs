// Run from the repository root with Playwright available. In-memory build; all IPC and HTTP mocked.
const { chromium } = require(process.env.CHROMIUM_PATH ? "playwright-core" : "playwright");
const { resolve } = require("node:path");
const { createRequire } = require("node:module");
const { pathToFileURL } = require("node:url");
const assert = require("node:assert/strict");
(async () => {
  const ui = resolve("desktop/ui");
  const loader = createRequire(resolve(ui, "package.json"));
  const dependency = name => import(pathToFileURL(loader.resolve(name)));
  const { build } = await dependency("vite");
  const vue = (await dependency("@vitejs/plugin-vue")).default;
  const { output } = await build({ root: ui, configFile: false, plugins: [vue()], build: {write:false}, logLevel: "error" });
  const files = new Map(output.map(asset => ["/" + asset.fileName, asset.source ?? asset.code]));
  const browser = await chromium.launch({executablePath:process.env.CHROMIUM_PATH || undefined, headless: true});
  const failures = [];
  try {
    const page = await browser.newPage({ reducedMotion:"reduce" });
    page.setDefaultTimeout(5000);
    page.on("pageerror", e => failures.push(e.message));
    await page.route("**/*", route => {
      const url = new URL(route.request().url());
      if (url.hostname !== "deck.invalid") return route.abort();
      const path = url.pathname === "/" ? "/index.html" : url.pathname;
      return route.fulfill({ body: files.get(path) || "", contentType:path.endsWith(".js") ? "application/javascript" : path.endsWith(".css") ? "text/css" : "text/html" });
    });
    await page.addInitScript(() => {
      localStorage.setItem("wumode.deck.startPage","files");
      localStorage.setItem("wumode.deck.language",location.search.slice(1));
      const name = "example.gguf";
      const scan = { id:5, started:Math.floor(Date.now()/1000)-10, status:"complete", files:1,
        bytes:1024000, allocated:1028100, excluded:0, links:0, offline:1, errors:2, ranges:["D:/Fixture"], available:true };
      scan.status = "partial";
      window.calls = [];
      window.__TAURI_INTERNALS__ = {
        metadata: {currentWindow:{label:"main"},currentWebview:{label:"main"}},
        invoke: async (op, args = {}) => {
          window.calls.push(op);
          if (op === "deck_pairing") return false;
          if (op === "snapshot") return {sequence:1,busy:false,ready:true,paused:false,failure:false,progress:null,inventory_maintenance:"deferred",capacity_notice:"Fixture",disk_retry:[5,[["D","device-d"]]]};
          if (op === "scan_disks") { window.request = args; return false; }
          if (op === "scans") return [scan];
          if (op === "space_map") return [{name,folder:false,bytes:1024000,total:1024000,items:1,files:1}];
          if (op === "results") return [{entry:1,path:name,category:"model",allocated:1028100,bytes:1024000,duplicate:false}];
          if (op === "discover") {
            if (window.calls.filter(v => v === op).length === 1) throw "fixture-failure";
            return {groups:[],omitted:0};
          }
          if (op === "scan_choices" || op === "list_disks") return [];
          if (op === "cleanup_records") return {rules:[],holds:[],operations:[]};
          if (op === "local_status") return {reply:{state:"ready"}, job:null, last:{started:scan.started,files:1}};
          if (op === "access_status") return {sequence:1, monitor:null,pairing:null,scan:null,check:null};
          return null;
        },
      };
    });
    for (const [width,height,zoom] of [[672,456,1],[840,570,1],[840,570,1.25],[1140,760,1],[1280,800,1]]) {
      await page.setViewportSize({width,height});
      for (const lang of ["zh-CN","en-US"]) {
        await page.goto("http://deck.invalid/?" + lang);
        await page.evaluate(factor => { document.documentElement.style.zoom = factor; }, zoom);
        const tile = page.locator(".canvas [data-tile]").first();
        const retry = page.locator(".category-warning button");
        await retry.waitFor();
        await tile.waitFor();
        const bounds = await tile.boundingBox();
        const visible = Math.min(height - bounds.y, bounds.height);
        console.log(lang,width,height,zoom,"map visible pixels",Math.round(visible),"top",Math.round(bounds.y));
        assert.match(await tile.getAttribute("aria-label"), /%/);
        assert((await page.locator(".measures").boundingBox()).y >= bounds.y + bounds.height);
        if (visible < 85) failures.push([lang,width,height,zoom,visible]);
        const tabs = page.locator(".catalog [data-category]");
        assert.equal(await tabs.count(),10);
        assert.equal(await page.locator(".catalog details").count(),0);
        const box = await tabs.first().boundingBox();
        assert(box.y >= bounds.y + bounds.height);
        await tabs.first().press("ArrowRight");
        assert(await tabs.nth(1).evaluate(el=>el===document.activeElement));
        for (const index of [1,2,3,4,5,6,8,9,0]) {
          await tabs.nth(index).press("Enter");
          assert.equal(await tabs.nth(index).getAttribute("aria-pressed"),"true");
          assert(await tile.isVisible());
          assert(await page.evaluate(()=>document.documentElement.scrollWidth <= innerWidth));
        }
        await retry.press("Enter");
        await retry.waitFor({state:"detached"});
        await tile.waitFor();
        const calls = await page.evaluate(() => window.calls);
        assert.equal(calls.filter(op => op === "discover").length, 2);
        assert.equal(calls.filter(op => op === "space_map").length, 1);
        assert(!calls.some(op => ["pick_scan","scan_disks","scan_suggestions","explain_local","docker_action"].includes(op)));
        await page.locator("[data-retry-drives]").press("Enter");
        assert.deepEqual(await page.evaluate(() => window.request.selection), [["D","device-d"]]);
      }
    }
    assert.deepEqual(failures, []);
    console.log("Read-only map, category retry, keyboard and zoom checks passed");
  } finally { await browser.close(); }
})().catch(err => {console.error(err); process.exitCode = 1;});
