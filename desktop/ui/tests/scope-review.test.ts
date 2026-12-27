// @vitest-environment jsdom
import { mount, flushPromises } from "@vue/test-utils";
import { vi, it, expect } from "vitest";
import RunExpectations from "../src/RunExpectations.vue";
const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
it("checks current run before a manual scope handoff and clears on denial or offline", async () => {
  const run = { request: "a", execution: "b", turn: 1 };
  const rules = {
    snapshot: "v",
    conflict: false,
    rules: { full: true, clauses: [] },
    levels: [],
    effective: {},
  };
  const preview = "请回到原工单目标";
  const entry = {
    source: "scope",
    token: "proof",
    turn: 2,
    changes: 1,
    tokens: 25,
    at: 1,
    expiry: Math.floor(Date.now() / 1000) + 60,
    preview,
    targets: [{ id: "id" }],
  };
  const view = { clause: "模型重构", goal: "只改显示", items: [entry] };
  const copy = vi.fn();
  Object.defineProperty(navigator, "clipboard", {
    value: { writeText: copy },
    configurable: true,
  });
  const w = mount(RunExpectations, { props: { run } });
  try {
    invoke.mockResolvedValueOnce(rules).mockResolvedValueOnce(view);
    await w.get("button").trigger("click");
    await flushPromises();
    await w.get(".scope-review button").trigger("click");
    await flushPromises();
    expect(w.text()).toContain("只改显示");
    expect(w.text()).toContain("25 Token");
    expect(copy).not.toHaveBeenCalled();
    invoke.mockResolvedValueOnce({ sent: false, preview });
    await w.get(".handoff button").trigger("click");
    await flushPromises();
    expect(invoke.mock.calls.at(-1)?.[1].request).toEqual({
      ...run,
      action: "scope_feedback",
      target: "id",
      expiry: entry.expiry,
      confirm: true,
      mode: "copy",
      token: "proof",
    });
    expect(copy).toHaveBeenCalledWith(preview);
    invoke.mockRejectedValueOnce(Error("revoked"));
    await w.get(".handoff button").trigger("click");
    await flushPromises();
    expect(w.text()).not.toContain("只改显示");
    expect(copy).toHaveBeenCalledTimes(1);
    invoke.mockResolvedValueOnce(rules).mockResolvedValueOnce(view);
    await w.get("button").trigger("click");
    await flushPromises();
    await w.get(".scope-review button").trigger("click");
    await flushPromises();
    window.dispatchEvent(new Event("offline"));
    await flushPromises();
    expect(w.text()).not.toContain("模型重构");
    expect(w.find(".handoff").exists()).toBe(false);
  } finally {
    w.unmount();
    Reflect.deleteProperty(navigator, "clipboard");
  }
});
