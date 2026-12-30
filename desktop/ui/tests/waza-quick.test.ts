// @vitest-environment jsdom
import { mount, flushPromises } from "@vue/test-utils";
import { vi, it, expect } from "vitest";
import Quick from "../src/WazaQuick.vue";
const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
it("denies unavailable workspaces, recovers from clipboard contention and reports lost focus", async () => {
  let online = false,
    locked = true;
  invoke.mockImplementation(async (op: string, p: any) => {
    if (op === "quick_active") return 11;
    expect(p.epoch).toBe(11);
    if (op === "quick_load") {
      if (!online) throw "restricted";
      return "ws";
    }
    if (op === "quick_search")
      return [
        {
          title: "Example",
          id: "id",
          version: 3,
          snippet: "Short preview",
          effect: false,
        },
      ];
    if (op === "quick_finish") {
      if (locked) throw "clipboard";
      return false;
    }
    throw Error(op);
  });
  const view = mount(Quick);
  await flushPromises();
  expect(view.text()).toContain("授权");
  expect(view.find(".pick").exists()).toBe(false);
  online = true;
  await view.get(".result button").trigger("click");
  await flushPromises();
  await view.get(".pick").trigger("click");
  await flushPromises();
  expect(view.text()).toContain("剪贴板写入失败");
  expect(localStorage.getItem("waza.ws.recent")).toBeNull();
  locked = false;
  await view.get("input").trigger("keydown", { key: "Enter" });
  await flushPromises();
  expect(invoke).toHaveBeenLastCalledWith("quick_finish", {
    epoch: 11,
    choice: ["id", 3],
    restore: true,
  });
  expect(localStorage.getItem("waza.ws.recent")).toBe('["id"]');
  expect(view.text()).toContain("已复制，请切回输入框粘贴");
  expect(view.text()).not.toContain("Short preview");
  view.unmount();
});
it("issues a code only by explicit action and removes it on Escape", async () => {
  invoke.mockClear();
  invoke.mockImplementation(async (op: string, p: any) => {
    if (op === "quick_active") return 7;
    if (op === "quick_load") return "paired-space";
    if (op === "quick_search") return [];
    if (op === "quick_finish") return true;
    if (op === "waza_pair")
      return p.action === "start"
        ? [1, "example-only", "https://hub.example"]
        : [0, "", ""];
    throw Error(op);
  });
  const view = mount(Quick);
  await flushPromises();
  await view.get("footer button").trigger("click");
  await flushPromises();
  expect(invoke).toHaveBeenLastCalledWith("waza_pair", {
    epoch: 7,
    action: "status",
  });
  await view.get("footer button").trigger("click");
  await flushPromises();
  expect(view.get("input").element.value).toBe("example-only");
  await view.get("input").trigger("keydown", { key: "Escape" });
  await flushPromises();
  expect(invoke).toHaveBeenLastCalledWith("quick_finish", {
    epoch: 7,
    choice: null,
    restore: true,
  });
  expect(view.find("input[readonly]").exists()).toBe(false);
  expect(JSON.stringify(localStorage)).not.toContain("example-only");
  view.unmount();
});
