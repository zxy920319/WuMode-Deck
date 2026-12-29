// @vitest-environment jsdom
import { it, expect, vi } from "vitest";
import { ref } from "vue";
import { mount, flushPromises } from "@vue/test-utils";
import Budget from "../src/ExecutionBudget.vue";
import Run from "../src/DevelopmentRun.vue";
const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
const row = {scope:"scope-a", request:"a", level:"run", label:"a", version:1, policy:{tokens:10,cents:0,pause:false,price:null}, remote:30, tokens:10, usd:null, models:[]};
const items = [row,{...row,scope:"scope-b",request:"b",label:"b"}];
async function open(props = {}) {
  const view = mount(Budget,{props});
  const details = view.get("details");
  details.element.open=true;
  await details.trigger("toggle");
  await flushPromises();
  return view;
}
it("restores only unsaved drafts in the same scope and checks the native saved version",async()=>{
  invoke.mockResolvedValue({items});
  let v = await open();
  await v.get("input").setValue("12345");
  await v.get("select").setValue("scope-b");
  expect(v.get("input").element.value).toBe("10");
  v.unmount();
  v=await open({request:"a"});
  expect(v.get("input").element.value).toBe("12345");
  expect(v.text()).toContain("尚未生效");
  await v.get("form").trigger("submit");
  await flushPromises();
  expect(v.text()).not.toContain("预算已保存");
  expect(v.get("input").element.value).toBe("12345");
  invoke.mockResolvedValueOnce({items:[{...row,version:2,policy:{...row.policy,tokens:12345}}]});
  await v.get("form").trigger("submit");
  await flushPromises();
  expect(v.text()).toContain("预算已保存");
  expect(v.text()).not.toContain("尚未生效");
  v.unmount();
});
it("routes the exact request, never selects unrelated runs and hides the panel without Hub",async()=>{
  const go = vi.fn();
  window.addEventListener("deck-go",go,{once:true});
  const v=mount(Run,{props:{run:{ticket:"task",request:"a",phase:"waiting",turn:1}}});
  await v.get("[data-open-budget]").trigger("click");
  expect(go.mock.calls[0][0].detail).toEqual({page:"budget",request:"a"});
  invoke.mockResolvedValue({items});
  const missing=await open({request:"missing"});
  expect(missing.find("form").exists()).toBe(false);
  expect(missing.text()).toContain("无适用");
  const noHub=mount(Budget,{global:{provide:{hubConfigured:ref(false)}}});
  expect(noHub.find("details").exists()).toBe(false);
  const mismatch=await open({repository:"wrong/project"});
  expect(mismatch.find("form").exists()).toBe(false);
});