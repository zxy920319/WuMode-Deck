// @vitest-environment jsdom
import { it, expect, vi } from "vitest";
import { mount } from "@vue/test-utils";
import { invoke } from "@tauri-apps/api/core";
import ExternalIndex from "../src/ExternalIndex.vue";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
async function start(scope = "11", tool = "Codex") {
  const v = mount(ExternalIndex);
  v.get("details").element.open = true;
  expect(v.find("textarea").exists()).toBe(false);
  expect(v.get("button").attributes("disabled")).toBeDefined();
  await v.get("select").setValue(tool);
  await v.get("input").setValue(scope);
  await v.get("button").trigger("click");
  return v;
}
const a = "Codex,11,31,41,101,1700000000",
  b = "Codex,22,32,41,102,1700000001";
it("shows six columns before granting, reports the invalid column without the data",async()=>{
  const v=mount(ExternalIndex);
  await v.get("select").setValue("DSH");
  expect(v.text()).toContain("DSH,11,31,41,101,1700000000");
  expect(v.text()).toContain("Unix");
  await v.get("input").setValue("11");
  await v.get("button").trigger("click");
  await v.get("textarea").setValue("DSH,11,31,41,private-item,1700000000");
  await v.findAll("button")[1].trigger("click");
  expect(v.text()).toContain("第 5 列");
  expect(v.text()).not.toContain("private-item");
  v.unmount();
});
it("shows only explicitly supplied aliases and discards all state on revocation", async () => {
  for (const [scope, line, id] of [
    ["11", a, "101"],
    ["22", b, "102"],
    ["11", a.replace("Codex", "DSH"), "101"],
  ]) {
    const v = await start(scope, line.split(",")[0]);
    await v.get("textarea").setValue(line + "\n" + line);
    await v.findAll("button")[1].trigger("click");
    expect(v.findAll("tbody tr")).toHaveLength(1);
    expect(v.findAll("td")[2].text()).toBe(id);
    expect(v.find("textarea").exists()).toBe(false);
    await v.get("button").trigger("click");
    expect(v.find("table").exists()).toBe(false);
    expect(v.get("input").element.value).toBe("");
    v.unmount();
  }
  expect(invoke).not.toHaveBeenCalled();
});
it("fails closed on a mixed scope, ambiguous link, raw content or overflow", async () => {
  for (const row of [
    b,
    a.replace("Codex", "DSH"),
    a.replace(",31,", ",32,"),
    a + ",body",
    a.replace(",101,", ",ticket,"),
    Array(100).fill(a).join("\n"),
  ]) {
    const v = await start();
    await v.get("textarea").setValue(a + "\n" + row);
    await v.findAll("button")[1].trigger("click");
    expect(v.find("table").exists()).toBe(false);
    expect(v.find("textarea").exists()).toBe(false);
    expect(v.get("input").element.value).toBe("");
    v.unmount();
  }
  expect(invoke).not.toHaveBeenCalled();
});
it("does not extend the grant after parsing, clears drafts when collapsed", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] });
  try {
    const v = await start();
    await vi.advanceTimersByTimeAsync(90000);
    await v.get("textarea").setValue(a);
    await v.findAll("button")[1].trigger("click");
    expect(v.find("table").exists()).toBe(true);
    await vi.advanceTimersByTimeAsync(30000);
    expect(v.find("table").exists()).toBe(false);
    expect(v.text()).toContain("到期");
    v.unmount();
    const next = await start();
    await next.get("textarea").setValue(a);
    next.get("details").element.open = false;
    await next.get("details").trigger("toggle");
    expect(next.find("textarea").exists()).toBe(false);
    next.unmount();
  } finally {
    vi.useRealTimers();
  }
  expect(invoke).not.toHaveBeenCalled();
});

it("summarizes only confirmed aliases in the current window and clears the summary on revocation", async()=>{
  const v=await start();
  expect(v.text()).toContain("会话摘要仅含项目代号");
  await v.get("textarea").setValue([a,a,a.replace(",101,",",102,")].join("\n"));
  expect(v.find(".index-summary").exists()).toBe(false);
  await v.findAll("button")[1].trigger("click");
  expect(v.get(".index-summary").text()).toContain("项目 11");
  expect(v.get(".index-summary").text()).toContain("2 条会话");
  expect(v.get(".index-summary").text()).toContain("最后更新");
  await v.get("button").trigger("click");
  expect(v.find(".index-summary").exists()).toBe(false);
  expect(invoke).not.toHaveBeenCalled();
  v.unmount();
});
