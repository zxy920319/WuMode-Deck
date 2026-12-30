// Run after npm run patterns:build using the same Edge + Playwright setup as journeys.browser.cjs.
const { chromium } = require("playwright-core");
const { pathToFileURL } = require("node:url");
const { join } = require("node:path");
const assert = require("node:assert/strict");
(async () => {
  const b = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH || undefined,
    headless: true,
  });
  const failures = [];
  try {
    const page = await b.newPage({ locale: "zh-CN", reducedMotion: "reduce" });
    page.setDefaultTimeout(3500);
    page.on("pageerror", (e) => failures.push(e.message));
    page.on("console", (m) => {
      if (m.type() === "error") failures.push(m.text());
    });
    page.on("request", (r) => {
      if (!/^(file|data):/.test(r.url())) failures.push(r.url());
    });
    const url = pathToFileURL(
      join(__dirname, "../patterns-dist/Deck.html"),
    ).href;
    await page.goto(url);
    const click = (name) =>
      page.getByRole("button", { name, exact: true }).click();
    const see = (text) =>
      page
        .getByText(text, { exact: false })
        .filter({ visible: true })
        .first()
        .waitFor({ state: "visible" });
    async function go(id) {
      const el = page.locator('a[href="#' + id + '"]');
      if (!(await el.isVisible())) await click("切换导航");
      await el.click();
      await page
        .locator('a[href="#' + id + '"][aria-current="page"]')
        .waitFor({ state: "attached" });
    }
    async function layout(tag) {
      const bad = await page.evaluate(() =>
        [
          document.documentElement,
          ...document.querySelectorAll(
            "main, .sheet, nav, .paper, dialog[open]",
          ),
        ]
          .filter((e) => e.clientWidth && e.scrollWidth > e.clientWidth + 1)
          .map((e) => [e.className, e.scrollWidth, e.clientWidth]),
      );
      assert.deepEqual(bad, [], tag);
      const actions = page.locator(".dk-primary:visible");
      assert.ok((await actions.count()) <= 1, tag + " competing actions");
      for (const action of await actions.all())
        assert.ok((await action.boundingBox()).height >= 44);
    }
    for (const [width, height] of [
      [1140, 760],
      [840, 570],
      [672, 456],
    ]) {
      await page.setViewportSize({ width, height });
      await page.emulateMedia({
        forcedColors: width === 672 ? "active" : "none",
      });
      for (const id of [
        "home",
        "list",
        "files",
        "setup",
        "settings",
        "progress",
        "confirm",
        "states",
        "tokens",
        "quick",
        "controls",
      ]) {
        await go(id);
        await layout(width + " " + id);
        if(id==="quick"){
          const search=page.locator(".waza-picker input");
          await search.press("ArrowDown");
          await search.press("Enter");
          await see("模拟复制 整理待办");
          await search.fill("关键风险");
          assert.equal(await page.locator(".waza-picker .pick").count(),1);
          await search.press("Escape");
          await see("已取消");
          await search.fill("");
        }
        if (process.env.DECK_CAPTURE && width === 1140)
          await page.screenshot({ path: "patterns-dist/" + id + ".png" });
      }
      await click("范例说明");
      await layout("drawer");
      await page.keyboard.press("Escape");
      assert.equal(
        await page.evaluate(() => document.activeElement.textContent.trim()),
        "范例说明",
      );
    }
    await page.setViewportSize({ width: 840, height: 570 });
    await click("打开对话框");
    const focused = () => page.evaluate(() => document.activeElement.textContent.trim());
    assert.equal(await focused(), "关闭");
    await page.keyboard.press("Tab");
    assert.ok(await page.locator(".dk-dialog-title button:focus").count());
    await page.keyboard.press("Shift+Tab");
    assert.equal(await focused(), "关闭");
    await click("查看详细说明");
    assert.equal(await focused(), "返回");
    await page.keyboard.press("Escape");
    await page.locator("dialog dialog").waitFor({state:"detached"});
    assert.equal(await focused(), "查看详细说明");
    await page.keyboard.press("Escape");
    await page.locator("dialog[open]").waitFor({state:"detached"});
    assert.equal(await focused(), "打开对话框");
    await go("home");
    await click("已连接 Hub");
    await click("查看请求");
    await click("允许一次");
    await see("已批准本次检查");
    await click("首次使用");
    await click("登记本机项目");
    await click("下一步");
    await see("先选择一个");
    await page.getByRole("radio").first().check();
    await click("下一步");
    const name =
      "具有非常长的中文名和英文标识的项目-EnterpriseDesktopClient-RenderingRegression";
    await page.getByRole("textbox").fill(name);
    await click("上一步");
    await click("下一步");
    assert.equal(await page.getByRole("textbox").inputValue(), name);
    await click("下一步");
    await click("确认登记");
    await click("返回工作台");
    await see(name);
    await layout("long project");
    await page.getByText(name, { exact: true }).click();
    await see(name);
    await click("项目列表");
    const search = page.getByRole("searchbox");
    await search.fill("orion");
    await page.locator(".picker>button").click();
    await click("项目列表");
    assert.equal(await search.inputValue(), "orion");
    assert.equal(
      await page.evaluate(() =>
        document.activeElement.getAttribute("aria-pressed"),
      ),
      "true",
    );
    await search.fill("not-found");
    await click("清空搜索");
    await go("files");
    await page.getByText("models", { exact: true }).click();
    await page.getByText("embedding-v3.gguf", { exact: true }).click();
    await see("文件位置");
    await click("返回上级");
    await see("2,629");
    await go("settings");
    const port = page.getByRole("textbox");
    await port.fill("999999");
    await click("保存配置");
    await see("65535");
    await port.fill("8080");
    await go("list");
    await go("settings");
    assert.equal(await port.inputValue(), "8080");
    await click("保存配置");
    await click("测试已保存的连接");
    await see("此端口没有示例服务");
    await port.fill("11434");
    await click("保存配置");
    await click("测试已保存的连接");
    await see("示例连接成功");
    await go("home");
    await click("继续任务");
    await click("暂停");
    await click("继续任务");
    await click("停止检查");
    await see("还剩");
    await go("confirm");
    await click("永久删除 2 项…");
    assert.equal(
      await page.evaluate(() => document.activeElement.textContent.trim()),
      "取消",
    );
    await page.keyboard.press("Escape");
    await see("已取消");
    assert.equal(
      await page.evaluate(() => document.activeElement.textContent.trim()),
      "永久删除 2 项…",
    );
    for (const [choice, expected] of [
      ["部分成功", "成功 1 项，失败 1 项"],
      ["全部失败", "成功 0 项，失败 2 项"],
      ["全部成功", "成功 2 项，失败 0 项"],
    ]) {
      await click(choice);
      await click("永久删除 2 项…");
      await click("永久删除 2 项");
      await see(expected);
    }
    await go("states");
    for (const choice of ["加载中", "部分失败", "离线", "无权限", "读取失败"]) {
      await click(choice);
      await layout(choice);
    }
    await click("重新读取");
    await see("已重新读取");
    await click("重置全部示例");
    await click("重置示例");
    await go("home");
    assert.equal(await page.locator(".project").count(), 4);
    assert.deepEqual(failures, []);
    console.log(
      "PASS 11 pages at 3 desktop sizes, keyboard, offline and interactive journeys",
    );
  } finally {
    await b.close();
  }
})().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
