// @vitest-environment jsdom
import { beforeEach, afterEach, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { flushPromises, mount } from "@vue/test-utils";
import { useInventory, type Scan } from "../src/inventory";
import StorageCenter from "../src/StorageCenter.vue";
import DeletionReview from "../src/DeletionReview.vue";
import InventoryMap from "../src/InventoryMap.vue";
import { reviewKnown } from "../src/storageReview";
const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
const choice = { id: Array(16).fill(1), label: "D:\\Saved" };
const sample: Scan = {
  id: 1,
  started: 1,
  status: "complete",
  files: 3,
  bytes: 15,
  allocated: null,
  links: 0,
  excluded: 0,
  offline: 0,
  errors: 0,
  available: true,
  ranges: [choice.label],
};
beforeEach(() => {
  setActivePinia(createPinia());
  const store = useInventory();
  store.stale = false;
  store.state.ready = true;
  store.state.sequence = 1;
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  invoke.mockReset().mockImplementation(async (op: string) => {
    if (op === "scan_choices") return [choice];
    if (op === "snapshot") return { ...store.state };
    if (op === "pick_inventory_folder")
      return { receipt: 10, label: "D:\\Other" };
    if (op === "start_inventory_folder")
      return { id: 2, label: choice.label, remembered: true };
    if (op === "inventory_map") return { id: 1, groups: [], rows: [] };
  });
});
afterEach(() => vi.restoreAllMocks());
const open = async (page: string) => {
  const w = mount(StorageCenter, { props: { page, size: String } });
  await flushPromises();
  return w;
};
it("registration alone cannot supply an index and opening or cancelling the picker starts nothing", async () => {
  const w = await open("dupes");
  expect(w.text()).toContain("需要一份文件索引");
  expect(invoke).not.toHaveBeenCalled();
  await w.setProps({ page: "scan" });
  await flushPromises();
  expect(w.get("[data-start-folder]").attributes("disabled")).toBeDefined();
  invoke.mockResolvedValueOnce(null);
  await w.get("[data-pick]").trigger("click");
  await flushPromises();
  expect(w.get("[data-start-folder]").attributes("disabled")).toBeDefined();
  await w.get("[data-pick]").trigger("click");
  await flushPromises();
  await w.get("[data-storage-back]").trigger("click");
  expect(invoke.mock.calls.map(([op]) => op)).toEqual([
    "scan_choices",
    "pick_inventory_folder",
    "pick_inventory_folder",
  ]);
  w.unmount();
});
it("ignores a folder picker that returns after leaving and reopening the scan drawer", async () => {
  const w = await open("scan");
  let reply!: (row: unknown) => void;
  invoke.mockImplementationOnce(() => new Promise(resolve => { reply = resolve; }));
  await w.get("[data-pick]").trigger("click");
  await w.setProps({ page:"home" });
  await flushPromises();
  await w.setProps({ page:"scan" });
  await flushPromises();
  reply({ receipt: 42, label: "D:\\Earlier" });
  await flushPromises();
  expect(w.find("[data-picked]").exists()).toBe(false);
  expect(w.get("[data-start-folder]").attributes("disabled")).toBeDefined();
  expect(invoke.mock.calls.some(([op]) => op === "start_inventory_folder")).toBe(false);
  w.unmount();
});

it("clears the previous saved choice and opt-in when starting a different visit", async () => {
  const w = await open("scan");
  await w.get("[data-choice]").trigger("click");
  await w.findAll('input[type="radio"]')[1].setValue();
  await w.setProps({page:"storage"});
  await flushPromises();
  await w.setProps({page:"scan"});
  await flushPromises();
  expect(w.find("[data-picked]").exists()).toBe(false);
  expect(w.get("[data-start-folder]").attributes("disabled")).toBeDefined();
  expect((w.findAll('input[type="radio"]')[0].element as HTMLInputElement).checked).toBe(true);
  w.unmount();
});

it("sends a native receipt only after an explicit scan and only saves on opt-in", async () => {
  const w = await open("scan");
  await w.get("[data-pick]").trigger("click");
  await flushPromises();
  await w.findAll('input[type="radio"]')[1].setValue();
  invoke.mockResolvedValueOnce(null);
  await w.get("[data-start-folder]").trigger("click");
  await flushPromises();
  expect(invoke).toHaveBeenLastCalledWith("start_inventory_folder", {
    choice: null,
    receipt: 10,
    remember: true,
  });
  expect(w.find(".storage-map").exists()).toBe(false);
  w.unmount();
});
it.each(["partial", "cancelled", "failed", "mismatch", "offline", "errors"])(
  "never turns %s into a complete index or uses another run",
  async (status) => {
    const store = useInventory();
    const w = await open("scan");
    await w.get("[data-choice]").trigger("click");
    await w.get("[data-start-folder]").trigger("click");
    await flushPromises();
    store.history = [
      { ...sample, id: 3 },
      {
        ...sample,
        id: 2,
        ranges: [status === "mismatch" ? "D:\\External" : choice.label],
        status: ["mismatch", "offline", "errors"].includes(status)
          ? "complete"
          : status,
        offline: status === "offline" ? 1 : 0,
        errors: status === "errors" ? 1 : 0,
      },
    ];
    await flushPromises();
    expect(w.find(".storage-map").exists()).toBe(false);
    expect(w.get('[role="alert"]').text()).toMatch(/取消|完整索引/);
    expect(invoke.mock.calls.some(([op]) => op === "check_duplicates")).toBe(
      false,
    );
    w.unmount();
  },
);
it("does not silently retarget an expired selection", async () => {
  const store = useInventory();
  store.history = [sample];
  const w = await open("dupes");
  expect(w.find("[data-start-check]").exists()).toBe(true);
  store.history = [{ ...sample, id: 5 }];
  await flushPromises();
  expect(w.find("[data-start-check]").exists()).toBe(false);
  expect(w.get('[role="alert"]').text()).toContain("索引已失效");
  w.unmount();
});
it("filters out empty and invalid groups and never emits a non-finite percentage", async () => {
  const w = mount(InventoryMap, {
    props: { scan: sample, size: String, filter: "all", eligible: true },
  });
  await flushPromises();
  expect(w.text()).toContain("没有可显示");
  invoke.mockResolvedValueOnce({
    id: 1,
    groups: [
      { key: "other", count: 2, bytes: 0 },
      { key: "cache", count: 1, bytes: NaN },
      { key: "models", count: 1, bytes: 1 },
      { key: "projects", count: 1, bytes: 1e10 },
    ],
    rows: [],
  });
  await w.setProps({ filter: "models" });
  await flushPromises();
  expect(w.findAll("[data-block]")).toHaveLength(2);
  expect(w.text()).toContain("<1%");
  expect(w.text()).not.toContain("NaN");
  w.unmount();
});
it("separates global deletion from patrol, project grants, unknown and recovery", async () => {
  const plan = {
    roots: ["D:\\work"],
    global: false,
    scheduled: true,
    paused: false,
    hour: 9,
    running: true,
    budgets: [],
    projects: [
      {
        repo: "D:\\work\\A",
        status: "ready",
        grant: {
          automatic: true,
          hours: 24,
          types: ["Python 字节码"],
          keep: 2,
        },
      },
    ],
  };
  expect(reviewKnown(plan)).toBe(true);
  expect(reviewKnown({ ...plan, roots: [" "] })).toBe(false);
  const item = plan.projects[0];
  for (const change of [{ keep: -1 }, { types: [" "] }, { keep: 0.5 }]) {
    const projects = [{ ...item, grant: { ...item.grant, ...change } }];
    expect(reviewKnown({ ...plan, projects })).toBe(false);
  }
  for (const cap of [-1, 0.5, Number.MAX_SAFE_INTEGER + 1]) {
    const budgets = [{ ...item, grant: { ...item.grant, cap, reserve: 0 } }];
    expect(reviewKnown({ ...plan, budgets })).toBe(false);
  }
  for (const key of Object.keys(plan))
    expect(reviewKnown({ ...plan, [key]: undefined })).toBe(false);
  invoke
    .mockResolvedValueOnce(plan)
    .mockRejectedValueOnce("error")
    .mockResolvedValueOnce({ ...plan, paused: true });
  const w = mount(DeletionReview, { props: { policies: true, size: String } });
  await flushPromises();
  expect(w.text()).toContain("已达到条件");
  await w.get("[data-recheck]").trigger("click");
  await flushPromises();
  expect(w.text()).toContain("当前是否执行未知");
  expect(w.text()).not.toContain("已达到条件");
  expect(w.get(".rule-summary").text()).not.toContain("已关闭");
  await w.get("[data-recheck]").trigger("click");
  await flushPromises();
  expect(w.text()).toContain("巡检暂停或关闭");
  expect(w.text()).toContain("远端离线");
  await w.get("[data-storage-link=restore]").trigger("click");
  expect(w.emitted("navigate")).toEqual([["restore"]]);
  expect(invoke.mock.calls.map(([op]) => op)).toEqual(
    Array(3).fill("deletion_summary"),
  );
  w.unmount();
});

it("filters independent rules by directory boundary without changing global grants", async () => {
  invoke.mockResolvedValueOnce({
    global: true, scheduled: true, hour: 1, paused: false, running: false,
    roots: ["D:/Saved"], budgets: [],
    projects: ["D:/Saved/repo", "D:/Saved-other/repo"].map(repo=>({repo,status:"unapproved",grant:null})),
  });
  const w = mount(DeletionReview, {props:{policies:true,size:String,folder:"d:\\saved"}});
  await flushPromises();
  expect(w.text()).toContain("D:/Saved/repo");
  expect(w.text()).not.toContain("Saved-other");
  await w.get("[data-all-records]").trigger("click");
  expect(w.text()).toContain("Saved-other");
  expect(invoke.mock.calls).toEqual([["deletion_summary"]]);
  w.unmount();
});

it("blocks stale history after a failed refresh and retries without switching scopes", async () => {
  const store = useInventory();
  store.history = [sample];
  const w = await open("dupes");
  expect(w.find("[data-start-check]").exists()).toBe(true);
  invoke.mockResolvedValueOnce({ ...store.state, sequence: 2 })
    .mockRejectedValueOnce(new Error("offline"));
  await store.refresh();
  await flushPromises();
  expect(w.find("[data-start-check]").exists()).toBe(false);
  expect(w.text()).not.toContain(choice.label);
  invoke.mockResolvedValueOnce({ ...store.state })
    .mockResolvedValueOnce([{ ...sample, id: 8, ranges: ["D:\\Other"] }]);
  await w.get("[data-retry-history]").trigger("click");
  await flushPromises();
  expect(w.get('[role="alert"]').text()).toContain("索引已失效");
  expect(w.find("[data-start-check]").exists()).toBe(false);
  await w.get("select").setValue("8");
  expect(w.find("[data-start-check]").exists()).toBe(true);
  expect(invoke.mock.calls.some(([op]) => op === "check_duplicates")).toBe(false);
  w.unmount();
});

it("requires a fresh selection when the same index number is reused", async () => {
  const store = useInventory();
  store.history = [sample];
  const w = await open("dupes");
  store.history = [{ ...sample, started: sample.started + 1 }];
  await flushPromises();
  expect(w.find("[data-start-check]").exists()).toBe(false);
  expect(w.get('[role="alert"]').text()).toContain("索引已失效");
  w.unmount();
});
