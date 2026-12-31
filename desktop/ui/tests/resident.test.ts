// @vitest-environment jsdom
import { expect, vi, it } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { invoke } from "@tauri-apps/api/core";
import Resident from "../src/Resident.vue";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
it("waits for a fresh read before reporting an unload delta",async()=>{
  const call=vi.mocked(invoke);
  const v=mount(Resident,{props:{size:String}});
  call.mockResolvedValueOnce([7,[{name:"a",digest:"x",size:9,size_vram:8}]])
    .mockResolvedValueOnce(["released",[8,[]]])
    .mockResolvedValueOnce([9,[{name:"b",digest:"y",size:5,size_vram:3}]]);
  for(const key of ["resident","unload"]) {
    await v.get("[data-"+key+"]").trigger("click"); await flushPromises();
  }
  expect(v.get("[data-unload-effect]").text()).toContain("等待重新查询");
  expect(v.text()).toContain("保留磁盘权重");
  await v.get("[data-resident]").trigger("click"); await flushPromises();
  expect(v.get("[data-unload-effect]").text()).toContain("−5");
  v.unmount(); call.mockReset();
});
it("queries on demand, handles outages and submits just the selected slot once", async () => {
  const v = mount(Resident, { attachTo: document.body, props: { size: String } });
  const call = vi.mocked(invoke);
  expect(call).not.toHaveBeenCalled();
  call
    .mockRejectedValueOnce(new Error("private"))
    .mockResolvedValueOnce([
      7,
      ["a", "b"].map((name) => ({
        name,
        digest: "abc",
        size: 4,
        size_vram: 2,
      })),
    ])
    .mockResolvedValueOnce(["changed", null]);
  const read = async () => {
    await v.get("[data-resident]").trigger("click");
    await flushPromises();
  };
  await read();
  expect(v.text()).toContain("未响应");
  expect(v.text()).not.toContain("private");
  await read();
  expect(v.text()).toContain("未获取推理证据");
  const locate = v.findAll("[data-locate-model]")[1];
  await locate.trigger("click");
  expect(document.activeElement).toBe(v.get('[data-model-name="b"]').element);
  await v.get("[data-back-model]").trigger("click");
  expect(document.activeElement).toBe(locate.element);
  const unload = v.findAll("[data-unload]")[1];
  expect(unload.attributes("aria-label")).toContain("b");
  (unload.element as HTMLButtonElement).focus();
  await unload.trigger("click");
  await flushPromises();
  expect(call).toHaveBeenLastCalledWith("unload_model", {
    generation: 7,
    index: 1,
  });
  expect(v.text()).toContain("模型已变化");
  expect(document.activeElement).toBe(v.get("[data-resident]").element);
  call
    .mockResolvedValueOnce([
      8,
      [{ name: "test", digest: "test", size: 1, size_vram: 1 }],
    ])
    .mockResolvedValueOnce(["busy", [9, [{ name: "test", digest: "test", size: 1, size_vram: 1 }]]]);
  await read();
  await v.get("[data-unload]").trigger("click");
  await flushPromises();
  expect(v.get('[role="alert"]').text()).toContain("无法卸载");
  expect(v.find("table").exists()).toBe(true);
  v.unmount();
});

it("retains models across cancellation and only removes a confirmed release, across elapsed time", async () => {
  vi.useFakeTimers({toFake: ["setTimeout", "clearTimeout"]});
  const v = mount(Resident, {props: {size: String}});
  try {
    const rows = ["left-model", "right-model"].map(name => ({name, digest: "abc", size: 4, size_vram: 2}));
    const call = vi.mocked(invoke).mockReset()
      .mockResolvedValueOnce([3, rows])
      .mockResolvedValueOnce(["cancelled", [4, rows]])
      .mockResolvedValueOnce(["released", [5, rows.slice(1)]]);
    await v.get("[data-resident]").trigger("click");
    await flushPromises();
    await vi.advanceTimersByTimeAsync(45000);
    await v.get("[data-unload]").trigger("click");
    await flushPromises();
    expect(v.findAll("[data-unload]")).toHaveLength(2);
    await v.get("[data-unload]").trigger("click");
    await flushPromises();
    expect(call).toHaveBeenLastCalledWith("unload_model", {generation: 4, index: 0});
    expect(v.text()).not.toContain("left-model");
    expect(v.text()).toContain("right-model");
    await vi.advanceTimersByTimeAsync(15001);
    expect(v.get("[data-unload]").attributes("disabled")).toBeUndefined();
  } finally { v.unmount(); vi.useRealTimers(); }
});
