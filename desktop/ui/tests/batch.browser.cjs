const { chromium } = require("playwright-core");
const assert = require("node:assert/strict");
(async () => {
  const b = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
  });
  try {
    for (const [width, height] of [
      [1140, 760],
      [840, 570],
      [672, 456],
    ]) {
      const p = await b.newPage({
        viewport: { width, height },
        locale: "zh-CN",
      });
      p.setDefaultTimeout(4000);
      await p.goto("http://127.0.0.1:1421/patterns.html#files");
      const section = p.locator(".batch");
      await section.locator("button").first().press("Enter");
      const box = section.getByRole("checkbox");
      await box.press("Space");
      await section.getByText("已选 1 项 · 预计 50 GiB").waitFor();
      assert(
        await section.evaluate(
          (el) =>
            el.scrollWidth <= el.clientWidth + 1 &&
            el.getBoundingClientRect().right <= innerWidth,
        ),
      );
      await box.press("Escape");
      assert.equal(await box.count(), 0);
      await section.locator("button").first().press("Enter");
      assert(!(await box.isChecked()));
      await box.press("Space");
      await section.getByText("永久删除所选项").click();
      await section.getByText("成功 1 · 失败 0 · 未执行 0").waitFor();
      await section
        .getByText("预计 50 GiB · 卷可用空间变化 无法测量")
        .waitFor();
      console.log(width, height, "selection, keyboard, reset ok");
      await p.close();
    }
  } finally {
    await b.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
