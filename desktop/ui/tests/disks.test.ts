// @vitest-environment jsdom
import { beforeEach, it, expect, vi } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { invoke } from "@tauri-apps/api/core";
import { useInventory } from "../src/inventory";
import DiskScan from "../src/DiskScan.vue";
import ScanStatus from "../src/ScanStatus.vue";
it("retries only the incomplete drive without changing the saved selection",async()=>{
  const store=useInventory();
  store.history=[{id:7,status:"partial"} as any];
  store.state.disk_retry=[7,[["D","d1"]]];
  store.draftDrives=["Cc1","Dd1"];
  const v=mount(ScanStatus);
  call.mockResolvedValueOnce(false);
  await v.get("[data-retry-drives]").trigger("click");
  expect(call).toHaveBeenCalledWith("scan_disks",{selection:[["D","d1"]],quick:true,hash:false,reconcile:false});
  expect(store.draftDrives).toEqual(["Cc1","Dd1"]);
  store.state.disk_retry=[6,[["C","c1"]]];
  await flushPromises();
  expect(v.find("[data-retry-drives]").exists()).toBe(false);
  v.unmount();
});
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const call = vi.mocked(invoke),
  rows = ["C", "D"].map((letter) => ({
    letter,
    token: letter + "1",
    total: 100,
    free: 60,
  }));
it("never restores removable volumes or includes them in bulk selection", async () => {
  localStorage.setItem("inventory.drives.v1", JSON.stringify(["EE1"]));
  call.mockResolvedValueOnce([...rows, {...rows[1], letter:"E", token:"E1", removable:true}]);
  const v = mount(DiskScan, { props: { hash:false, reconcile:true, size:String } });
  await flushPromises();
  expect(v.get("[data-start-disks]").attributes("disabled")).toBeDefined();
  await v.get("[data-all]").trigger("click");
  const external = v.findAll<HTMLInputElement>(".disk-grid input")[2];
  expect(external.element.checked).toBe(false);
  await external.setValue(true);
  await v.get("[data-all]").trigger("click");
  expect(external.element.checked).toBe(true);
  call.mockResolvedValueOnce(false);
  await v.get("[data-start-disks]").trigger("click");
  expect(call).toHaveBeenLastCalledWith("scan_disks", expect.objectContaining({selection:[["E","E1"]]}));
  v.unmount();
});
async function open() {
  call.mockResolvedValueOnce(rows);
  if (localStorage.getItem("inventory.plan.v1"))
    call.mockResolvedValueOnce([{ id: Array(16).fill(3), label: "extra" }]);
  const v = mount(DiskScan, {
    props: { hash: false, reconcile: true, size: String },
  });
  await flushPromises();
  return v;
}
beforeEach(() => {
  localStorage.clear();
  call.mockReset();
  setActivePinia(createPinia());
  useInventory().state.ready = true;
});
it("defaults to C, runs only after a click and restores confirmed disk selection", async () => {
  const v = await open();
  expect(call).toHaveBeenCalledTimes(1);
  expect(v.get("input").element.checked).toBe(true);
  await v.get("[data-all]").trigger("click");
  call.mockResolvedValueOnce(true).mockResolvedValueOnce({ sequence: -1 });
  await v.get("[data-start-disks]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenCalledWith("scan_disks", {
    selection: [
      ["C", "C1"],
      ["D", "D1"],
    ],
    quick: true,
    hash: false,
    reconcile: false,
  });
  v.unmount();
  const next = await open();
  expect(next.findAll(".disk-grid input").every((x) => x.element.checked)).toBe(
    true,
  );
  next.unmount();
});
it("rejects stale disks and never starts if none selected", async () => {
  localStorage.setItem("inventory.drives.v1", JSON.stringify(["Cprevious"]));
  const v = await open();
  expect(v.text()).toContain("已更换");
  expect(v.get("[data-start-disks]").attributes("disabled")).toBeDefined();
  v.unmount();
});

it("combines disks and saved folders and remembers independent model choices", async () => {
  const v = await open();
  await v.setProps({ hash: true });
  expect(v.text()).not.toContain("查重");
  const id = Array(16).fill(3);
  call.mockResolvedValueOnce([{ id, label: "extra" }]);
  await v.get("[data-settings]").trigger("click");
  await flushPromises();
  await v.get("[data-extra-choice]").setValue(true);
  call.mockResolvedValueOnce(false);
  await v.get("[data-start-disks]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenCalledWith("scan_disks", {
    selection: [["C", "C1"]],
    hash: false,
    reconcile: false,
    quick: true,
    extra: [id],
  });
  await v.get("select").setValue("models");
  expect(v.get("[data-start-disks]").attributes("disabled")).toBeDefined();
  await v.get("[data-extra-choice]").setValue(true);
  expect(v.find("[data-model-hash]").exists()).toBe(false);
  v.unmount();
  const again = await open();
  await again.get("select").setValue("models");
  call.mockResolvedValueOnce(false);
  await again.get("[data-start-disks]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenLastCalledWith("scan_disks", {
    selection: [],
    hash: false,
    reconcile: false,
    collection: "models",
    extra: [id],
  });
  again.unmount();
});

it("ignores obsolete hash settings on folder picks", async () => {
  const v = await open();
  await v.setProps({ hash: true });
  expect(v.text()).not.toContain("查重");
  call.mockResolvedValue(false);
  await useInventory().start(true);
  expect(call).toHaveBeenLastCalledWith("pick_scan", {
    excludePrivate: false,
    hash: false,
    reconcile: false,
  });
  await useInventory().start(false);
  expect(call).toHaveBeenLastCalledWith("pick_scan", {
    excludePrivate: false,
    hash: false,
    reconcile: false,
  });
  v.unmount();
});

it("requests MFT only for one explicit scan on a capable drive", async () => {
  call.mockResolvedValueOnce(rows.map((r) => ({ ...r, mft: true })));
  const v = mount(DiskScan, {
    props: { hash: false, reconcile: false, size: String },
  });
  await flushPromises();
  expect(v.get("[data-mft]").element).toHaveProperty("checked", false);
  await v.get("[data-mft]").setValue(true);
  await v.get("[data-all]").trigger("click");
  expect(v.find("[data-mft]").exists()).toBe(false);
  expect(v.get("[data-mft-reset]").text()).toContain("一个磁盘");
  await v.findAll("input")[1].setValue(false);
  expect(v.get("[data-mft-reset]").text()).toContain("重新勾选");
  expect(v.get("[data-mft]").element).toHaveProperty("checked", false);
  await v.get("[data-mft]").setValue(true);
  call.mockResolvedValueOnce(false);
  await v.get("[data-start-disks]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenCalledWith(
    "scan_disks",
    expect.objectContaining({ quick: true, mft: true }),
  );
  expect(v.get("[data-mft]").element).toHaveProperty("checked", false);
  v.unmount();
});

it("lists only workflow directories without scanning and retains the draft across navigation", async () => {
  const v = await open();
  await v.get("[data-all]").trigger("click");
  call.mockResolvedValueOnce([{ id: [7], label: "F:/Flows" }]);
  await v.get("select").setValue("flows");
  await flushPromises();
  expect(v.text()).toContain("不读对话或密钥");
  expect(v.text()).toContain("F:/Flows");
  expect(v.find(".disk-grid").exists()).toBe(false);
  await v.get("[data-start-disks]").trigger("click");
  expect(call.mock.calls.map(([op]) => op)).toEqual(["list_disks","scan_choices"]);
  await v.get("select").setValue("files");
  v.unmount();
  const back = await open();
  expect(back.findAll(".disk-grid input").filter(i => i.element.checked)).toHaveLength(2);
  back.unmount();
});
