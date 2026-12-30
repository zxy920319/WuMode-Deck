// @vitest-environment jsdom
import { expect, vi, it } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { invoke } from "@tauri-apps/api/core";
import Docker from "../src/Docker.vue";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
it("requires a fresh read per action and keeps cleanup separate from removal", async () => {
  const v = mount(Docker);
  const call = vi.mocked(invoke);
  expect(call).not.toHaveBeenCalled();
  const report = [
    8,
    {
      totals: [["Images", "31", "2GB", "0"]],
      rows: Array.from({ length: 31 }, (_, i) => ({
        id: String(i),
        kind: "image",
        name: "sample",
        eligible: i > 0,
      })),
    },
  ];
  call
    .mockRejectedValueOnce(new Error("secret"))
    .mockResolvedValueOnce(report)
    .mockResolvedValueOnce({ status: "cancelled", report: null })
    .mockResolvedValueOnce(report)
    .mockResolvedValueOnce({
      status: "pruned",
      before: [["Build Cache", "2", "500MB", "0"]],
      report: [9, { rows: [], totals: [["Build Cache", "1", "120MB", "0"]] }],
    });
  const click = async (selector: string) => {
    await v.get(selector).trigger("click");
    await flushPromises();
  };
  await click("[data-docker]");
  expect(v.text()).toContain("不可用");
  expect(v.text()).not.toContain("secret");
  await click("[data-docker]");
  expect(v.get("[data-remove]").element.hasAttribute("disabled")).toBe(true);
  await click("footer button:last-child");
  await click("[data-remove]");
  expect(call).toHaveBeenLastCalledWith("docker_action", {
    generation: 8,
    action: { kind: "remove", index: 30 },
  });
  expect(v.text()).toContain("已取消");
  expect(v.find("table").exists()).toBe(true);
  await click("[data-docker]");
  await click("[data-prune]");
  expect(call).toHaveBeenLastCalledWith("docker_action", {
    generation: 8,
    action: { kind: "prune_cache" },
  });
  expect(v.text()).toContain("卷清单未变");
  expect(v.text()).toContain("500MB → 120MB");
  call.mockResolvedValueOnce({ status: "cancelled", report: null });
  await click("[data-prune]");
  expect(call).toHaveBeenLastCalledWith(
    "docker_action",
    expect.objectContaining({ generation: 9 }),
  );
  v.unmount();
});

it("follows a neighboring resource after removal, then disables stale actions", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  const v = mount(Docker);
  try {
    const rows = Array.from({ length: 32 }, (_, i) => ({
      id: String(i),
      kind: "image",
      name: "img-" + i,
      eligible: true,
    }));
    const after = rows.filter((r) => r.id !== "30");
    vi.mocked(invoke)
      .mockReset()
      .mockResolvedValueOnce([4, { rows, totals: [] }])
      .mockResolvedValueOnce({
        status: "removed",
        before: [["Images", "32", "3GB", "0"]],
        report: [5, { rows: after, totals: [["Images", "31", "2GB", "0"]] }],
      });
    for (const selector of [
      "[data-docker]",
      "footer button:last-child",
      "[data-remove]",
    ]) {
      await v.get(selector).trigger("click");
      await flushPromises();
    }
    expect(v.get('[role="status"]').text()).toContain("img-30");
    expect(v.text()).toContain("3GB → 2GB");
    expect(v.get("[data-remove]").element.hasAttribute("disabled")).toBe(false);
    expect(v.text()).toContain("img-31");
    expect(v.text()).not.toContain("img-29");
    await vi.advanceTimersByTimeAsync(120001);
    expect(v.get("[data-remove]").element.hasAttribute("disabled")).toBe(true);
  } finally {
    v.unmount();
    vi.useRealTimers();
  }
});

it("keeps the same Docker page through protection and cancellation without extending expiry", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
  const call = vi.mocked(invoke).mockReset();
  const v = mount(Docker);
  try {
    const rows = Array.from({length: 31}, (_, i) => ({
      id: String(i), name: "container-" + i, kind: "container", protected: true, eligible: true,
    }));
    const updated = rows.map((r, i) => ({...r, protected: i !== 30}));
    let finish!: (result: unknown) => void;
    call.mockResolvedValueOnce([7, {rows, totals: []}])
      .mockImplementationOnce(() => new Promise(resolve => { finish = resolve; }))
      .mockResolvedValueOnce({status: "cancelled", before: [], report: [9, {rows: updated, totals: []}]});
    await v.get("[data-docker]").trigger("click");
    await flushPromises();
    await v.get("footer button:last-child").trigger("click");
    const table = v.findAll("table")[1].element;
    await vi.advanceTimersByTimeAsync(90000);
    await v.get("[data-protect]").trigger("click");
    expect(v.text()).toContain("container-30");
    expect(v.get("[data-protect]").attributes("disabled")).toBeDefined();
    finish({status: "updated", before: [], report: [8, {rows: updated, totals: []}]});
    await flushPromises();
    expect(v.findAll("table")[1].element).toBe(table);
    expect(v.get("[data-protect]").text()).toBe("保护");
    expect(v.get("[data-remove]").attributes("disabled")).toBeUndefined();
    await v.get("[data-protect]").trigger("click");
    await flushPromises();
    expect(call).toHaveBeenLastCalledWith("docker_action", {
      generation: 8, action: {kind: "protect", index: 30, locked: true},
    });
    expect(v.text()).toContain("已取消");
    expect(v.text()).toContain("container-30");
    expect(call).toHaveBeenCalledTimes(3);
    await vi.advanceTimersByTimeAsync(30001);
    expect(v.get("[data-protect]").attributes("disabled")).toBeDefined();
  } finally { v.unmount(); vi.useRealTimers(); }
});

it("shares in-flight reads across remounts and retains previous rows and expiry on cancel or failure",async()=>{
  vi.useFakeTimers();
  const call=vi.mocked(invoke).mockReset();
  let resolve!:(r:unknown)=>void;
  call.mockImplementationOnce(()=>new Promise(r=>resolve=r));
  const v=mount({components:{Docker},data:()=>({show:true}),template:'<div><Docker v-if="show" auto/><Docker v-else auto :key="2"/></div>'});
  try{
    await v.setData({show:false});
    expect(call).toHaveBeenCalledTimes(1);
    resolve([1,{totals:[],rows:[{name:"persist",kind:"image",id:"a",eligible:true}]}]);
    await flushPromises();
    await vi.advanceTimersByTimeAsync(110000);
    call.mockResolvedValueOnce(null).mockRejectedValueOnce("offline");
    for(let i=0;i<2;i++){
      await v.get("[data-docker]").trigger("click");
      await flushPromises();
      expect(v.text()).toContain("persist");
      expect(v.get("[data-remove]").attributes("disabled")).toBeUndefined();
    }
    await vi.advanceTimersByTimeAsync(10001);
    expect(v.get("[data-remove]").attributes("disabled")).toBeDefined();
    expect(v.text()).toContain("persist");
    await v.setData({show:true});
    expect(call).toHaveBeenCalledTimes(3);
    expect(v.text()).toContain("persist");
  }finally{v.unmount();vi.useRealTimers();}
});

it("shares identity and container links across sources without actions or filter loss", async () => {
  const id = "a".repeat(64), parent = "b".repeat(64);
  const call = vi.mocked(invoke).mockReset().mockResolvedValueOnce([7, { totals:[], rows:[
    { kind:"image", id, name:"linked", references:[parent.slice(0,12)], eligible:false },
    { kind:"container", id:parent, name:"owner", state:"running", protected:true, eligible:false },
    { kind:"image", id:"c".repeat(64), name:"free", references:[], eligible:true },
  ] }]);
  const v=mount({components:{Docker},template:'<div><Docker source="processes"/><Docker source="inventory"/><Docker source="cleanup" :initial-days="7"/></div>'});
  await v.get("[data-docker]").trigger("click");
  await flushPromises();
  for (const [i, panel] of v.findAllComponents(Docker).entries()) {
    const scope=panel.get("[data-docker-scope]");
    expect(scope.text()).toContain("超过 7 天");
    expect(scope.text()).toContain("超过 30 天");
    expect(scope.text()).toContain("不与文件盘点");
    const details=panel.findAll("td [data-docker-detail]");
    await details[0].get("summary").trigger("click");
    expect(details[0].text()).toContain(id);
    expect(details[0].text()).toContain("owner · " + parent);
    expect(details[0].text()).toContain("不可移除");
    expect(details[2].text()).toContain("未发现容器引用");
    expect(details[2].text()).toContain("不会进入隔离区");
    await details[0].get("summary").trigger("click");
    expect(panel.get("select").element.value).toBe(i===2 ? "7" : "30");
  }
  expect(call.mock.calls.map(([op])=>op)).toEqual(["read_docker"]);
  call.mockRejectedValueOnce("changed");
  await v.findAll("[data-remove]")[2].trigger("click");
  await flushPromises();
  expect(v.text()).toContain("重新读取后核对");
  expect(v.findAll("[data-remove]")[2].attributes("disabled")).toBeDefined();
  v.unmount();
});
