// @vitest-environment jsdom
import { it, expect, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { mount, flushPromises } from "@vue/test-utils";
import { invoke } from "@tauri-apps/api/core";
import Cleanup from "../src/Cleanup.vue";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
it("requires a manual selection and sends no renderer file or URL", async () => {
  setActivePinia(createPinia());
  const call = vi.mocked(invoke);
  const data = {
    rules: [],
    holds: [],
    recoverable: [{ relative: "sample.gguf", bytes: 40, id: 3 }],
  };
  call.mockImplementation(async (op) =>
    op === "cleanup_records" ? data : null,
  );
  const v = mount(Cleanup);
  await flushPromises();
  expect(call.mock.calls.some(([op]) => op === "cleanup_pick")).toBe(false);
  await v.get("[data-recover-weight]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenCalledWith("cleanup_pick", {
    id: 3,
    action: "recover_weight",
  });
  expect(v.text()).toContain("已取消下载");
  expect(v.text()).toContain("sample.gguf");
  v.unmount();
});

it("goes straight to local recovery, keeps focus and skips remote checks", async () => {
  setActivePinia(createPinia());
  const call = vi.mocked(invoke).mockClear().mockImplementation(async op =>
    op === 'cleanup_records' ? {rules:[],holds:[]} : null);
  const v=mount(Cleanup,{attachTo:document.body});
  await flushPromises()
  await v.vm.openTreeRecovery()
  expect(v.get("[data-restore-panel]").text()).toContain("恢复工作树")
  expect(call.mock.calls.every(([op])=>op!=="completed_tree")).toBe(true)
  await v.get("[data-restore-panel]").trigger("keydown",{key:"Escape"})
  await flushPromises()
  expect(document.activeElement).toBe(v.get("[data-restore-tree]").element)
  await v.get('[data-ux="restore"]').trigger("click")
  for (const kind of ["tree","deps"]) {
    const source=v.get("[data-restore-"+kind+"]")
    await source.trigger("click")
    await flushPromises()
    const panel=v.get("[data-restore-panel]")
    expect(panel.text()).toContain("0 字节")
    expect(document.activeElement).toBe(panel.get("button").element)
    await panel.get("button").trigger("click")
    await flushPromises()
    await panel.trigger("keydown",{key:"Escape"})
    await flushPromises()
    expect(document.activeElement).toBe(source.element)
  }
  expect(call.mock.calls.filter(([op])=>op !== 'cleanup_records')).toEqual([
    ['completed_tree',{restore:true,ticket:'',url:''}],
    ['completed_dependencies',{restore:true,tool:'uv'}]
  ])
  v.unmount()
})
it("does not invalidate the current plan when allowing a candidate is canceled", async () => {
  setActivePinia(createPinia())
  const call=vi.mocked(invoke).mockClear().mockImplementation(async op =>
    op === 'cleanup_records' ? {rules:[],holds:[]} : null)
  const v=mount(Cleanup,{props:{protectionOnly:true}})
  await flushPromises()
  await v.findAll("button").find(b=>b.text()==="允许列为清理候选")!.trigger('click')
  await flushPromises()
  expect(v.emitted("changed")).toBeUndefined()
  expect(call.mock.calls.map(([op])=>op)).toEqual(['cleanup_records','cleanup_pick','cleanup_records'])
  v.unmount()
})
