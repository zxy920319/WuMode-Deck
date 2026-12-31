// @vitest-environment jsdom
import { beforeEach, expect, it, vi, afterEach } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { invoke } from "@tauri-apps/api/core";
import Processes from "../src/Processes.vue";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const call = vi.mocked(invoke);
const view = (birth = "99999999999999999") => ({
  generation: 3,
  report: {
    ports_complete: false,
    rows: Array.from({ length: 42 }, (_, pid) => ({
      pid,
      birth,
      name: "sample",
      parent: null,
      ports: pid === 1 ? [3030] : [],
      known: pid === 4,
      reason: pid ? null : "host",
      memory: 0,
    })),
  },
});
beforeEach(() => {
  call.mockReset();
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
});
afterEach(() => vi.useRealTimers());
function open() {
  return mount(Processes, { props: { size: String } });
}
async function read(v: ReturnType<typeof open>, data = view()) {
  call.mockResolvedValueOnce(data);
  await v.get("[data-read-processes]").trigger("click");
  await flushPromises();
}
it("uses a minimal page grant and abandons it on background",async()=>{
  const v=open();
  const focus=vi.spyOn(document,"hasFocus").mockReturnValue(true);
  await v.get("[data-continuous]").trigger("click");
  await read(v);
  expect(call).toHaveBeenCalledWith("read_processes",{continuous:true,ports:false,chain:false,resume:false});
  call.mockResolvedValueOnce(view());
  await vi.advanceTimersByTimeAsync(10000);
  expect(call).toHaveBeenLastCalledWith("read_processes",expect.objectContaining({resume:true}));
  window.dispatchEvent(new Event("blur"));
  await vi.advanceTimersByTimeAsync(120000);
  expect(call).toHaveBeenLastCalledWith("close_processes");
  expect(call.mock.calls.filter(([op])=>op==="read_processes")).toHaveLength(2);
  await read(v);
  await v.setProps({active:false});
  expect(call).toHaveBeenLastCalledWith("close_processes");
  await v.setProps({active:true});
  await vi.advanceTimersByTimeAsync(20000);
  expect(call.mock.calls.filter(([op])=>op==="read_processes")).toHaveLength(3);
  focus.mockRestore();
  v.unmount();
});
it("keeps all three snapshot pages idle until an explicit read", async () => {
  const v=open();
  for (const [page,selector] of [["processes","[data-read-processes]"],["resident","[data-resident]"],["docker","[data-docker]"]] as const) {
    v.vm.select(page);
    await flushPromises();
    expect(v.get("main").attributes("data-ux")).toBe(page);
    expect(v.get(selector).text()).toBe("读取本机状态");
    expect(v.text()).toContain("尚未读取当前状态");
    expect(call).not.toHaveBeenCalled();
  }
  v.unmount();
});
it("recovers independent process, Docker and Ollama snapshots without sampling or changing services",async()=>{
  const v=open();
  const click=async(selector:string)=>{
    await v.get(selector).trigger("click");
    await flushPromises();
  };
  const select=async(page:"docker"|"processes"|"resident")=>{
    v.vm.select(page);
    await flushPromises();
    expect(v.get("main").attributes("data-ux")).toBe(page);
  };
  const process="[data-read-processes]";
  const failure=()=>call.mockRejectedValueOnce(new Error("redacted_failure"));
  try {
    failure();
    await click(process);
    expect(v.text()).toContain("无法读取进程");
    call.mockResolvedValueOnce(null);
    await click(process);
    expect(v.text()).toContain("已取消读取");
    await read(v);
    expect(v.text()).not.toContain("无法读取进程");
    await v.get("[data-filter]").setValue("3030");
    await select("resident");
    failure();
    await click("[data-resident]");
    expect(v.text()).toContain("本机服务未响应");
    call.mockResolvedValueOnce([7,[]]);
    await click("[data-resident]");
    expect(v.text()).toContain("当前没有驻留模型");
    expect(v.find("[data-unload]").exists()).toBe(false);
    call.mockResolvedValueOnce([8,[{name:"model-A",digest:"one",size:125,size_vram:25}]]);
    await click("[data-resident]");
    expect(v.text()).not.toContain("当前没有驻留模型");
    expect(v.get('[data-model-name="model-A"]').text()).toContain("125");
    call.mockResolvedValueOnce(null);
    await click("[data-resident]");
    expect(v.text()).toContain("已取消刷新");
    expect(v.get("[data-unload]").attributes("disabled")).toBeDefined();
    await select("docker");
    failure();
    await click("[data-docker]");
    expect(v.text()).toContain("本机 Docker 不可用");
    call.mockResolvedValueOnce([9,{rows:[],totals:[["Images","2","3GB","0"],["Containers","1","2MB","0"],["Local Volumes","1","1GB","0"]]}]);
    await click("[data-docker]");
    expect(v.text()).not.toContain("本机 Docker 不可用");
    expect(v.text()).toMatch(/3GB.*2MB.*1GB/);
    await select("processes");
    expect(v.get<HTMLInputElement>("[data-filter]").element.value).toBe("3030");
    expect(v.get("button.name").text()).toContain("sample");
    expect(v.text()).not.toContain("redacted_failure");
    expect(call.mock.calls.map(([op])=>op)).toEqual([
      "read_processes","read_processes","read_processes",
      "read_models","read_models","read_models","read_models",
      "read_docker","read_docker",
    ]);
  } finally {v.unmount();}
});
it("limits selections, invalidates recycled PIDs and persists across pages", async () => {
  const v = open();
  expect(call).not.toHaveBeenCalled();
  await read(v);
  const boxes = v.findAll("input[type=checkbox]");
  expect(boxes[0].element.hasAttribute("disabled")).toBe(true);
  for (const box of boxes.slice(1, 11)) await box.setValue(true);
  expect(boxes[11].element.hasAttribute("disabled")).toBe(true);
  const refreshed = view("2");
  refreshed.report.rows.splice(1, 11);
  await read(v, refreshed);
  expect(v.text()).not.toContain("3030");
  const disabled = () =>
    v.get("[data-stop-selected]").element.hasAttribute("disabled");
  expect(disabled()).toBe(true);
  await read(v, view("3"));
  await v.findAll("input[type=checkbox]")[1].setValue(true);
  await v.findAll("footer button")[1].trigger("click");
  expect(disabled()).toBe(false);
  v.unmount();
});
it("sends only exact IDs, preserves cancelled selection and reports outcome", async () => {
  const v = open();
  await read(v);
  await v.get("[data-filter]").setValue("3030");
  expect(v.findAll("tbody tr")).toHaveLength(1);
  await v.get("input[type=checkbox]").setValue(true);
  call.mockResolvedValueOnce({ changed: false });
  await v.get("[data-stop-selected]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenLastCalledWith("process_action", {
    generation: 3,
    action: { kind: "stop", targets: [{ pid: 1, birth: "99999999999999999" }] },
  });
  call.mockResolvedValueOnce({
    changed: true,
    results: [{ pid: 1, status: "exited" }],
  });
  await v.get("[data-stop-selected]").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("已确认退出");
  expect(v.find("table").exists()).toBe(true);
  v.unmount();
});
it("keeps metadata past 60 seconds and discards late reads after leaving", async () => {
  const v = open();
  await read(v);
  await v.get("select").setValue("known");
  expect(v.findAll("tbody tr")).toHaveLength(1);
  await vi.advanceTimersByTimeAsync(60001);
  expect(v.find("table").exists()).toBe(true);
  expect(call).toHaveBeenCalledTimes(1);
  let release!: () => void;
  call.mockReturnValueOnce(
    new Promise((resolve) => {
      release = () => resolve(view());
    }),
  );
  await v.get("[data-read-processes]").trigger("click");
  v.unmount();
  release();
  await flushPromises();
  expect(call).toHaveBeenLastCalledWith("close_processes");
});
it("retains filters, selections, details and sibling panels across expiry and refresh", async () => {
  const v = open();
  await read(v);
  await v.get("[data-filter]").setValue("3030");
  await v.get("input[type=checkbox]").setValue(true);
  await v.get("button.name").trigger("click");
  const tabs = v.findAll(".tabs button");
  await tabs[1].trigger("click");
  call.mockResolvedValueOnce([
    1,
    [{ name: "fixture", digest: "abc", size: 10, size_vram: 5 }],
  ]);
  await v.get("[data-resident]").trigger("click");
  await flushPromises();
  await tabs[2].trigger("click");
  call.mockResolvedValueOnce([2, { rows: [], totals: [] }]);
  await v.get("[data-docker]").trigger("click");
  await flushPromises();
  await vi.advanceTimersByTimeAsync(120001);
  await tabs[0].trigger("click");
  await read(v);
  expect(v.get("[data-unload]").attributes("disabled")).toBeUndefined();
  expect(v.get("[data-prune]").attributes("disabled")).toBeUndefined();
  expect(v.get("button.name").attributes("aria-expanded")).toBe("true");
  expect(v.get("[data-stop-selected]").text()).toContain("1");
  expect(v.text()).toContain("fixture");
  v.unmount();
});
it("sorts measured GPU values and matches only direct task evidence", async () => {
  const v = open(),
    data = view();
  Object.assign(data.report.rows[3], { gpu: 83, vram: 1050, task: "FA12" });
  Object.assign(data.report.rows[4], { parent: 3, gpu: 0 });
  await read(v, data);
  await v.findAll("th button")[2].trigger("click");
  expect(v.findAll("tbody tr")[0].text()).toContain("83.0%");
  expect(v.text()).toContain("疑似 AI");
  await v.get("select").setValue("ai");
  expect(v.findAll("tbody tr")).toHaveLength(1);
  await v.get("button.name").trigger("click");
  expect(v.text()).toContain("FA12");
  v.unmount();
});
it("does not discard a delayed result or resubmit when crossing the minute", async () => {
  const v = open();
  await read(v);
  await v.findAll("input[type=checkbox]")[1].setValue(true);
  await vi.advanceTimersByTimeAsync(59000);
  let finish!: (r: unknown) => void;
  call.mockReturnValueOnce(new Promise((resolve) => (finish = resolve)));
  const stop = v.get("[data-stop-selected]");
  await stop.trigger("click");
  await stop.trigger("click");
  await vi.advanceTimersByTimeAsync(2000);
  finish({ changed: true, results: [{ pid: 1, status: "timeout" }] });
  await flushPromises();
  expect(v.text()).toContain("确认已超时");
  expect(stop.text()).toContain("1");
  expect(call).toHaveBeenCalledTimes(2);
  call.mockRejectedValueOnce(new Error());
  await v.get("[data-read-processes]").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("仍显示上次");
  expect(stop.text()).toContain("1");
  await vi.advanceTimersByTimeAsync(300000);
  expect(v.text()).toContain("确认已超时");
  expect(v.text()).toContain("3030");
  v.unmount();
});

it("asks about the exact process on a filtered row without sending the table or stopping anything", async () => {
  const v = open();
  await read(v);
  await v.get("[data-filter]").setValue("3030");
  call.mockResolvedValueOnce([
    {id:"model", label:"AI", destination:"local", preferred:true},
    {id:"other", label:"Other", destination:"external", preferred:false},
  ])
    .mockResolvedValueOnce({search:"未联网搜索", sources:[],
      answer:{decision:"Example purpose", evidence:"Example source", limits:"Example risk", next:"Verify"}});
  await v.get("[data-ask-process]").trigger("click");
  await flushPromises();
  expect(call.mock.calls.map(([cmd]) => cmd)).toEqual(["read_processes", "analysis_sources"]);
  await v.get("dialog select").setValue("other");
  await v.get("dialog input[type=checkbox]").setValue(false);
  await flushPromises();
  expect(call.mock.calls.map(([cmd]) => cmd)).toEqual(["read_processes", "analysis_sources"]);
  await v.get("[data-analyze-process]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenLastCalledWith("explain_process", {
    generation:3, target:{pid:1,birth:"99999999999999999"},choice:"other",online:false,
  });
  expect(v.get("dialog").text()).toContain("Example risk");
  expect(v.get("dialog").text()).toContain("未联网搜索");
  await v.get("dialog header button").trigger("click");
  expect(v.find("dialog").exists()).toBe(false);
  expect(v.findAll("[data-ask-process]")).toHaveLength(1);
  expect(call).not.toHaveBeenCalledWith("process_action", expect.anything());
  v.unmount();
});

it("opening and closing a process question with a default model never starts a lookup", async () => {
  const v = open();
  await read(v);
  call.mockResolvedValueOnce([{id:"preferred", label:"AI", destination:"local", preferred:true}]);
  await v.get("[data-ask-process]").trigger("click");
  await flushPromises();
  expect((v.get("dialog select").element as HTMLSelectElement).value).toBe("preferred");
  await v.get("dialog header button").trigger("click");
  await flushPromises();
  expect(call.mock.calls.map(([cmd]) => cmd)).toEqual(["read_processes", "analysis_sources"]);
  v.unmount();
});
