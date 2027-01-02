// Launch only the isolated executable from prepare.ps1. No scan or catalog IPC is mocked.
const { chromium } = require("playwright-core"),
  cp = require("node:child_process"),
  fs = require("node:fs"),
  path = require("node:path"),
  assert = require("node:assert/strict");
const nonce = process.argv[2];
assert.match(nonce, /^[a-f0-9]{12}$/);
const out = path.join(process.env.TEMP, "DeckRun-" + nonce),
  exe = path.join(out, "bin", "WuMode.exe");
const root = path.join(process.env.USERPROFILE, "DeckTest-" + nonce, "Alpha");
const binary = fs.readFileSync(exe);
assert(binary.includes("app.wumode.desktop.scanfixture" + nonce));
assert(binary.includes("DeckTest-" + nonce));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function test(phase) {
  const port = 19000 + Math.floor(Math.random() * 3000);
  const url = "http://127.0.0.1:" + port + "/json/version";
  assert.equal(
    await fetch(url)
      .then(() => true)
      .catch(() => false),
    false,
  );
  const proc = cp.spawn(exe, [], {
    cwd: path.dirname(exe),
    env: {
      ...process.env,
      DECK_TEST_RECEIVER: phase === "hub" ? "fixture" : "",
      WEBVIEW2_USER_DATA_FOLDER: path.join(out, "web"),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
        "--remote-debugging-port=" +
        port +
        " --remote-debugging-address=127.0.0.1",
    },
  });
  const errors = [];
  let browser, p;
  try {
    for (let i = 0; i < 60 && !browser; i++) {
      await sleep(250);
      if (proc.exitCode !== null) throw Error("exit " + proc.exitCode);
      if (
        await fetch("http://127.0.0.1:" + port + "/json/version")
          .then((r) => r.ok)
          .catch(() => false)
      )
        browser = await chromium.connectOverCDP("http://127.0.0.1:" + port);
    }
    if (!browser) throw Error("no webview");
    const ctx = browser.contexts()[0];
    p = ctx.pages()[0] || (await ctx.waitForEvent("page", { timeout: 5000 }));
    p.setDefaultTimeout(7500);
    p.on("console", (e) => {
      if (e.type() === "error") errors.push(e.text().slice(0, 200));
    });
    p.on("pageerror", (e) => errors.push(e.message));
    const q = (s) => p.locator(s).first(),
      click = (s) => q(s).click(),
      snap = async (name) => {
        await sleep(450);
        await p.screenshot({
          scale: "css",
          path: path.join(out, phase + "-" + name + ".png"),
        });
      };
    await q("#deck-navigation").waitFor({ state: "attached" });
    await sleep(750);
    console.log(
      "Window",
      await p.title(),
      p.viewportSize(),
      await p.evaluate(() => [innerWidth, innerHeight]),
    );
    const rail = async (id) => {
      if (!(await q("#deck-navigation").isVisible()))
        await click(".top button.icon:visible, .subnav button.icon:visible");
      await click("#deck-navigation [data-" + id + "]");
    };

      const dialog = (action) =>
        cp.execFileSync(
          "python",
          [
            "-X",
            "utf8",
            path.join(__dirname, "dialogs.py"),
            "" + proc.pid,
            action,
            root,
          ],
          { windowsHide: true, encoding: "utf8" },
        );
    const nav = p.locator("#deck-navigation button");
    assert.deepEqual((await nav.allTextContents()).slice(0,3).map(s=>s.trim()), ["工作台","全部功能","磁盘扫描"]);
    await q('[data-all] + [data-rail-divider] + .rail-pages [data-files]').waitFor();
    const middle = q("#deck-navigation .rail-pages");
    const fixed = () => p.locator("#deck-navigation > :is(.brand,button,.sep)").evaluateAll(nodes=>nodes.map(n=>n.getBoundingClientRect().top));
    const top = await fixed();
    const dims=await nav.nth(2).evaluate(b=>[b.offsetHeight,getComputedStyle(b).fontSize,getComputedStyle(b.parentElement).rowGap]);
    assert.deepEqual(dims,[42,"14px","4px"]);
    assert.equal(await middle.evaluate(el=>getComputedStyle(el).scrollbarWidth),"none");
    await snap("workbench");
    await middle.hover();
    await p.mouse.wheel(0,1250);
    await p.waitForFunction(()=>document.querySelector("#deck-navigation .rail-pages").scrollTop>0);
    assert.deepEqual(await fixed(),top);
    await snap("scrolled");
    await nav.nth(1).focus();
    await p.keyboard.press("Tab");
    await q("#deck-navigation [data-files]:focus").waitFor();
    assert.deepEqual(await fixed(),top);
    console.log("state", phase);
    if(phase!=="fresh"){
      await q('[data-home-result]:has-text("#1")').waitFor();
      await q('[data-home-folders]:has-text("1")').waitFor();
    }
    if (phase === "hub") {
      await q('[data-discovery-home]:has-text("TEST-1")').waitFor();
      await q(
        '#deck-navigation [data-tasks] .rail-count:has-text("1")',
      ).waitFor();
      await snap("home");
      const toggle = async () => {
        await click(".top [aria-expanded]");
        await click("[data-grouped-nav]");
      };
      await toggle();
      await q('#deck-navigation:has-text("任务接收在线")').waitFor();
      await snap("receiver");
      await toggle();
    }
    if (phase === "fresh") {
      await rail("files");
      if (!(await q(".disk-scan").isVisible()))
        await click(".inv-tabs button:last-child");
      await q(".disk-grid input").waitFor();
      const drives = p.locator(".disk-grid input");
      const n = await drives.count();
      assert.equal(n, 2);
      if ((await p.locator(".disk-grid input:checked").count()) !== n)
        await click(".disk-scan [data-all]");
      await snap("disks");
      const cdp = await ctx.newCDPSession(p);
      for (const [width, height] of [
        [840, 570],
        [672, 456],
        [1140, 760],
      ]) {
        await cdp.send("Emulation.setDeviceMetricsOverride", {
          width,
          height,
          deviceScaleFactor: 1,
          mobile: false,
        });
        await sleep(220);
        console.log(
          "size",
          await p.evaluate(() => [
            innerWidth,
            innerHeight,
            document.documentElement.scrollWidth,
          ]),
        );
        assert(
          await p.evaluate(
            () => document.documentElement.scrollWidth <= innerWidth,
          ),
        );
        await q("[data-start-disks]").scrollIntoViewIfNeeded();
        await snap("size" + width);
      }
      await cdp.send("Emulation.clearDeviceMetricsOverride");
      if (n > 1)
        assert((await p.locator(".disk-grid input:checked").count()) >= 2);
      await click(".disk-scan [data-all]");
      assert.equal(await p.locator(".disk-grid input:checked").count(), 0);
      assert(await q("[data-start-disks]").isDisabled());
      await drives.nth(0).check();
      assert(!(await q("[data-start-disks]").isDisabled()));
      if (!(await q(".disk-scan").isVisible()))
        await click(".inv-tabs button:last-child");
      await click("[data-start-disks]");
      console.log(dialog("cancel"));
      await sleep(550);
      assert.equal(await p.locator(".disk-grid input:checked").count(), 1);
      await click("[data-start-disks]");
      console.log(dialog("scan"));
      console.log(dialog("usn"));
      await q(".canvas [data-tile]").waitFor({ timeout: 15500 });
      await sleep(600);
      await snap("map");
      console.log(
        "tiles",
        await p.locator("[data-tile]").count(),
        await q(".result-summary").innerText(),
      );
      await click('.tile-open:has-text("Projects")');
      await q('.tile-open:has-text("Orchid")').waitFor();
      await click("[data-up]");
      await q('.tile-open:has-text("Projects")').waitFor();
      const categories = await p
        .locator("[data-category]")
        .evaluateAll((els) => els.map((e) => e.getAttribute("data-category")));
      assert.deepEqual(categories, [
        "map",
        "projects",
        "agents",
        "skills",
        "mcp",
        "plugins",
        "models",
        "docker",
        "folders",
        "cache",
      ]);
      assert.match(
        await q("[data-scan-totals]").innerText(),
        /Alpha.*7 个文件.*263.7 KiB/,
      );
      assert(
        !(await q("[data-scan-results]")
          .innerText()
          .then((s) => /NOT-SELECTED|Beta/.test(s))),
      );
      for (const key of [...categories, "map"]) {
        await click('[data-category="' + key + '"]');
        await q('[data-category="' + key + '"][aria-pressed=true]').waitFor();
        if (key === "projects" || key === "skills") await snap(key + "-tab");
      }
      await click('.tile-open:has-text("Projects")');
      await q('.tile-open:has-text("Orchid")').waitFor();

      await click("[data-review-folders]");
      await q('.recommended .workspace label:has-text("Orchid")').waitFor();
      assert.equal(await p.locator(".recommended input:checked").count(), 0);
      const chosen = q(
        '.recommended .workspace label:has-text("Orchid") input',
      );
      await chosen.press("Space");
      await q("[data-save-selected]").waitFor();
      await snap("review");
      await click("[data-save-selected]");
      console.log(dialog("decline"));
      await sleep(450);
      assert.equal(await p.locator(".choice").count(), 0);
      assert(await chosen.isChecked());
      await click("[data-save-selected]");
      console.log(dialog("save"));
      await q('.choice:has-text("Orchid")').waitFor();
      await snap("saved");
      await click(".subnav [aria-expanded]");
      await click("[data-grouped-nav]");
    } else {
      await q("#rail-local").waitFor();
      await rail("saved-folders");
    }
    await q('[data-folder-projects]:has-text("项目 1")').waitFor();
    assert.equal(await p.locator(".choice").count(), 1);
    assert.match(
      await q(".choice").innerText(),
      /Orchid[\s\S]*巡检 关.*自动清理 关/,
    );
    await click("[data-folder-projects]");
    await q(".discovered-row").waitFor();
    assert.equal(await p.locator(".discovered-row").count(), 1);
    const list = await q("[data-discovered]").innerText();
    assert(
      list.includes(path.join(root, "Projects", "Orchid")) &&
        !/Maple|Beta/.test(list),
    );
    assert.equal(await p.locator("[data-register-hit]").count(), 1);
    assert.match(list, /扫描 #1\b/);
    await snap("projects");
    await click("[data-discovered] .inv-bar button");
    await sleep(250);
    assert(
      await q("[data-folder-projects]").evaluate(
        (el) => document.activeElement === el,
      ),
    );
    await click("[data-maintain-folder]");
    await q('[data-maintenance] strong:has-text("巡检未启用")').waitFor();
    await snap("maintenance");
    await click('[data-maintain-patrol]');
    await q('[aria-describedby="patrol-hint"]:focus').waitFor();
    for (const page of ["policies","restore","report","protection","cleanup"]) {
      const link = '[data-maintain-page="'+page+'"]';
      await click(link);
      if (page==="policies" || page==="restore") {
        await q('[data-review-folder]:has-text("Orchid")').waitFor();
        await q('[data-recheck]:enabled').waitFor();
        if (page==="policies") await snap(page);
        await click("[data-storage-back]");
      } else {
        await q('.maintenance-source:has-text("Orchid")').waitFor();
        await click(".subnav button.text");
      }
      await q(link+":focus").waitFor();
    }
    if (phase==="hub") {
      const patrol = '[aria-describedby="patrol-hint"]';
      const cleanup = '[aria-describedby="tree-hint"]';
      await click("[data-maintain-patrol]");
      await click(patrol);
      dialog("patrol");
      await q(patrol+'[aria-checked=true]').waitFor();
      await click("[data-maintain-cleanup]");
      await q(cleanup+':focus').waitFor();
      assert.equal(await q(cleanup).getAttribute("aria-checked"), "false");
      await click(cleanup);
      dialog("decline-cleanup");
      await q(cleanup+":enabled").waitFor();
      assert.equal(await q(cleanup).getAttribute("aria-checked"), "false");
      await click(cleanup);
      dialog("cleanup");
      await q(cleanup+'[aria-checked=true]').waitFor();
      await q('[data-scope-counts]:has-text("全局自动清理覆盖 1")').waitFor();
      await snap("active");
      await click(cleanup);
      await q(cleanup+'[aria-checked=false]').waitFor();
      await click(patrol);
      await q(patrol+'[aria-checked=false]').waitFor();
      console.log("Patrol, cancellation, global cleanup, revoke OK");
    }
    await rail("files");
    if (!(await q("[data-scan-results]").isVisible()))
      await click(".inv-tabs button:first-child");
    await q(".canvas [data-tile]").waitFor();
    assert.match(await q("[data-scan-totals]").innerText(), /Alpha.*7 个文件/);
    await snap("revisit");
    if (phase === "restart") {
      await p.emulateMedia({ forcedColors: "active", reducedMotion: "reduce" });
      await q('[data-category="skills"]').press("Enter");
      await q('[data-category="skills"][aria-pressed=true]').waitFor();
      await snap("contrast");
    }
    assert.deepEqual(errors, []);
    console.log(phase, "7 files, 1 saved, 1 candidate, no registration");
  } catch (e) {
    if (p)
      await p
        .screenshot({
          path: path.join(out, phase + "-error.png"),
          scale: "css",
        })
        .catch(() => {});
    throw e;
  } finally {
    if (browser) await browser.close();
    if (proc.exitCode === null) proc.kill();
    await sleep(1300);
  }
}
async function run() {
  const checksums = () => {
    const base = path.dirname(root);
    return fs
      .readdirSync(base, { recursive: true, withFileTypes: true })
      .filter((d) => d.isFile())
      .map((d) => {
        const file = path.join(d.parentPath, d.name);
        return (
          file +
          require("node:crypto")
            .createHash("sha256")
            .update(fs.readFileSync(file))
            .digest("hex")
        );
      })
      .sort();
  };
  const initial = checksums();
  for (const phase of ["fresh", "restart", "hub"]) {
    await test(phase);
    assert.deepEqual(checksums(), initial);
  }
}
run().catch((e) => {
  console.error(e.message, e.stdout);
  process.exitCode = 1;
});
