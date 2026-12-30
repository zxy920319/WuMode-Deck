// @vitest-environment jsdom
import { shallowMount, flushPromises, mount } from "@vue/test-utils";
import { ref } from "vue";
import { expect, it, vi } from "vitest";
import Access from "../src/AccessSettings.vue";
import Waza from "../src/WazaSettings.vue";
const invoke = vi.hoisted(() => vi.fn().mockResolvedValue(null));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
it("deep-links to advanced setup only after connecting and does not register anything",async()=>{
  const hubConfigured = ref(false);
  const v=shallowMount(Access,{props:{startTab:2},global:{provide:{hubConfigured}}});
  expect(v.find("[data-terminal-link]").exists()).toBe(false);
  expect(v.text()).toContain("可选功能");
  hubConfigured.value=true;
  await flushPromises();
  await v.get("[data-terminal-link]").trigger("click");
  await flushPromises();
  expect(v.get<HTMLDetailsElement>('[data-ux="terminal"]').element.open).toBe(true);
  expect(invoke.mock.calls.some(([op])=>op==="uri_entry")).toBe(false);
  v.unmount();
});
it("keeps the selected preview origin available without dispatching a task",async()=>{
  invoke.mockClear();
  const v=mount(Waza);
  const select=v.get<HTMLSelectElement>(".preview-origin select");
  expect(Array.from(select.element.options, o=>o.text)).toEqual(["Hub","Deck","Harness"]);
  expect(v.get("#"+select.attributes("aria-describedby")).text()).toContain("不发送任务");
  await select.setValue("harness");
  expect(select.element.selectedOptions[0].text).toBe("Harness");
  expect(invoke).not.toHaveBeenCalled();
  v.unmount();
});
