// @vitest-environment jsdom
import { expect, it, vi } from "vitest";
import { ref } from "vue";
import { flushPromises, mount } from "@vue/test-utils";
import { invoke } from "@tauri-apps/api/core";
import MonitorSources from "../src/MonitorSources.vue";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
it("opens only identified trees and limits delegation reads to configured workspaces", async () => {
  const call = vi.mocked(invoke),
    hubConfigured = ref(false),
    go = vi.fn();
  const v = mount(MonitorSources, { global: { provide: { hubConfigured } } });
  expect(call).not.toHaveBeenCalled();
  call.mockResolvedValueOnce({
    items: [
      { project: "example", branch: "fix", id: "tree-123" },
      { project: "invalid", id: "bad", tree_unverified: true },
    ],
  });
  window.addEventListener("deck-go", go);
  await v.get("button").trigger("click");
  await flushPromises();
  expect(call.mock.calls).toEqual([["workspace_read", { source: "trees" }]]);
  expect(v.text()).not.toContain("invalid");
  await v.get("li button").trigger("click");
  expect(go.mock.calls[0][0].detail).toEqual({ page: "trees", id: "tree-123" });
  hubConfigured.value = true;
  await flushPromises();
  call
    .mockResolvedValueOnce({ items: [] })
    .mockResolvedValueOnce({
      items: [{ project: "p", agent: "codex", request: "r" }],
    });
  await v.get("button").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenLastCalledWith("tool_instances", { refresh: false });
  await v.get("li button").trigger("click");
  expect(go.mock.calls[1][0].detail).toEqual({ page: "tasks", request: "r" });
  hubConfigured.value = false;
  await flushPromises();
  expect(v.findAll("li")).toHaveLength(0);
  window.removeEventListener("deck-go", go);
  v.unmount();
});

it("keeps a stable filter but retires expired evidence without splitting machine totals", async()=>{
  vi.useFakeTimers();
  const call=vi.mocked(invoke).mockReset();
  const v=mount(MonitorSources,{props:{processCount:23,services:["Shared"]},global:{provide:{hubConfigured:ref(false)}}});
  const a={id:"tree1",repoId:"a",project:"Same",branch:"left"};
  const b={id:"tree2",repoId:"b",project:"Same",branch:"right"};
  call.mockResolvedValueOnce({items:[a,b]}).mockResolvedValueOnce({items:[b]});
  try {
    await v.get("input").setValue(true);
    await flushPromises();
    await v.get("select").setValue("repo:b");
    await v.get("select").setValue("repo:a");
    expect(v.get("li").text()).toContain("left");
    await vi.advanceTimersByTimeAsync(15000);
    await flushPromises();
    expect(v.findAll("li")).toHaveLength(0);
    expect(v.get("select").element.value).toBe("repo:a");
    expect(v.text()).toContain("23");
    expect(v.text()).toContain("Shared");
    await v.get("input").setValue(false);
    await vi.advanceTimersByTimeAsync(16000);
    expect(call).toHaveBeenCalledTimes(2);
  } finally {v.unmount();vi.useRealTimers()}
});

it("distinguishes malformed source snapshots from confirmed empty lists", async () => {
  const call = vi.mocked(invoke).mockReset();
  const v = mount(MonitorSources, { global: { provide: { hubConfigured: ref(true) } } });
  call.mockResolvedValueOnce({}).mockResolvedValueOnce({
    items: [{ project: "demo", request: "task", agent: "codex" }],
  });
  await v.get("button").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("部分来源未能核对");
  expect(v.findAll("li")).toHaveLength(1);
  call.mockResolvedValueOnce({ items: [] }).mockResolvedValueOnce(null);
  await v.get("button").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("部分来源未能核对");
  call.mockResolvedValueOnce({ items: [] }).mockResolvedValueOnce({ items: [] });
  await v.get("button").trigger("click");
  await flushPromises();
  expect(v.text()).not.toContain("部分来源未能核对");
  expect(v.findAll("li")).toHaveLength(0);
  expect(call.mock.calls.map(([op]) => op)).toEqual(
    Array(3).fill(["workspace_read", "tool_instances"]).flat(),
  );
  v.unmount();
});
