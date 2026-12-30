// @vitest-environment jsdom
import { expect, vi, it } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { invoke } from "@tauri-apps/api/core";
import ModelLibrary from "../src/ModelLibrary.vue";
import { useInventory, type Scan } from "../src/inventory";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
it("distinguishes no scan, missing folders and unmatched files without touching the map", async () => {
  setActivePinia(createPinia());
  const store = useInventory();
  store.filter = "map";
  const v = mount(ModelLibrary);
  expect(v.text()).toContain("尚未加载");
  await v.get("[data-model-folders]").trigger("click");
  expect(v.emitted("modelFolders")).toHaveLength(1);
  expect(v.text()).toContain("卸载驻留释放内存");
  const call = vi.mocked(invoke);
  expect(call).not.toHaveBeenCalled();
  call
    .mockResolvedValueOnce([])
    .mockResolvedValueOnce({ groups: [] })
    .mockResolvedValueOnce([])
    .mockResolvedValueOnce([]);
  store.history = [
    {
      id: 9,
      status: "complete",
      ranges: ["demo"],
      content_check: false,
    } as Scan,
  ];
  await flushPromises();
  expect(v.text()).toContain("demo");
  expect(v.text()).toContain("未识别模型文件");
  await v.get("[data-by-folder]").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("未识别工具目录");
  await v.get("[data-by-file]").trigger("click");
  await v.get("input").setValue("missing");
  await flushPromises();
  expect(v.text()).toContain("没有匹配项");
  expect(store.filter).toBe("map");
  await v.get("[data-review-kind=weight]").trigger("click");
  expect(v.text()).toContain("没有启用内容检测");
  expect(v.find("[data-weight]").exists()).toBe(false);
  await v.get("[data-review-kind=workflow]").trigger("click");
  const input = JSON.stringify({
    "3": {
      class_type: "CheckpointLoaderSimple",
      inputs: { ckpt_name: "missing.safetensors" },
    },
  });
  call.mockResolvedValueOnce([
    { graph: 0, node: 3, matches: [], downstream: [] },
  ]);
  await v.get("textarea").setValue(input);
  await v.get("[data-analyze]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenLastCalledWith("model_review", {
    id: 9,
    request: { kind: "workflow", input },
  });
  expect(v.text()).toContain("缺少模型");
  expect(v.text()).toContain("核对工作流中的权重名称");
  v.unmount();
});

it("ignores a previous scan reply and retries only the current model directory", async () => {
  setActivePinia(createPinia());
  const store = useInventory();
  const call = vi.mocked(invoke).mockReset();
  let resolveOld!: (rows: unknown[]) => void;
  call.mockReturnValueOnce(new Promise(resolve => { resolveOld = resolve; }))
    .mockRejectedValueOnce(Error("unavailable"))
    .mockResolvedValueOnce([]);
  const scan = (id: number) => ({
    id, status: "complete", ranges: ["folder-" + id], content_check: false,
  } as Scan);
  store.history = [scan(1)];
  const v = mount(ModelLibrary);
  await flushPromises();
  store.history = [scan(2)];
  await flushPromises();
  expect(v.get("[role=alert]").text()).toContain("未能加载");
  resolveOld([]);
  await flushPromises();
  await v.get("[role=alert] button").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("folder-2");
  expect(v.text()).toContain("未识别模型文件");
  expect(call.mock.calls.map(([op, args]) => [op, (args as { id: number }).id]))
    .toEqual([["results", 1], ["results", 2], ["results", 2]]);
  v.unmount();
});
