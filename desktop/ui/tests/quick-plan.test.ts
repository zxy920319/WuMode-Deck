// @vitest-environment jsdom
import { setLanguage } from "../src/i18n";
import { it, expect, vi, beforeEach } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { invoke } from "@tauri-apps/api/core";
import Quick from "../src/QuickPlan.vue";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), Channel: class {} }));
const mock = vi.mocked(invoke);
const props = { recent: false, days: 3, disabled: false };
const report = {
  files: {
    number: 77,
    rows: [
      {
        relative: "one.log",
        entry: 3,
        bytes: 1024,
        idle_seconds: 320000,
        created_seconds: 1,
        kind: "review",
      },
      {
        relative: "two.tmp",
        entry: 4,
        idle_seconds: 5,
        created_seconds: 864000,
        kind: "low",
        bytes: 12,
      },
    ],
  },
  partial: false,
  caches: [
    ["pip", { files: 8, bytes: 512, tool_found: true }, true],
    ["uv", { files: 8, bytes: 512, tool_found: true }, false],
  ],
};
const image = {
  kind: "image",
  eligible: true,
  name: "ok",
  size: "2 GB",
  id: "sha256:example",
};
const docker = [
  33,
  {
    totals: [["Build Cache", "246", "14GB"]],
    rows: [
      { ...image, kind: "container", protected: true, name: "never" },
      { ...image, name: "locked", protected: true, id: "p" },
      image,
      { ...image, kind: "volume", name: "vault" },
      { ...image, eligible: false, name: "used", id: "f" },
    ],
  },
];
beforeEach(() => {
  mock.mockReset();
  mock.mockImplementation(
    async (n) =>
      ({
        quick_inventory: report,
        read_docker: docker,
        cleanup_hold: { items: [], skipped: 0, free_delta: null },
        quick_docker: ["pruned", "removed"],
        cache_apply: { code: 0, before: 500, after: 0 },
      })[n as string],
  );
});
async function ready() {
  const v = mount(Quick, { props });
  for (const id of ["build", "tools", "images"])
    await v.get('[data-want="' + id + '"]').setValue(true);
  await v.get("[data-quick-preview]").trigger("click");
  await flushPromises();
  return v;
}
it("previews only, excluding protected images, volumes, containers, and in-use resources", async () => {
  const v = await ready();
  expect(mock.mock.calls.map((c) => c[0])).toEqual([
    "quick_inventory",
    "read_docker",
  ]);
  expect(v.text()).toContain("one.log");
  for (const x of ["two.tmp", "never", "locked", "vault", "used"])
    expect(v.text()).not.toContain(x);
  expect(v.text()).toContain("已选 1 项");
  for (const key of ["build:3", "tpip", "i:sha256:example"])
    await v.get('[data-item="' + key + '"]').setValue(true);
  expect(v.text()).toContain("已选 4 项");
  await v.get("[data-quick-run]").trigger("click");
  await flushPromises();
  expect(mock).toHaveBeenCalledWith("cleanup_hold", {
    number: 77,
    entries: [3],
  });
  expect(mock).toHaveBeenCalledWith("quick_docker", {
    generation: 33,
    images: [2],
    days: 3,
  });
  expect(mock).toHaveBeenCalledWith("cache_apply", { kind: "pip" });
  expect(mock).not.toHaveBeenCalledWith("cache_apply", { kind: "uv" });
  v.unmount();
});
it("cancellation stops subsequent commands and mode changes invalidate the preview", async () => {
  const v = await ready();
  mock.mockResolvedValueOnce(null);
  await v.get("[data-quick-run]").trigger("click");
  await flushPromises();
  expect(
    mock.mock.calls.some((c) => ["cache_apply", "quick_docker"].includes(c[0])),
  ).toBe(false);
  expect(v.text()).toContain("已停止");
  v.unmount();
  const w = await ready();
  await w.setProps({ recent: true });
  await flushPromises();
  expect(w.find('[data-item="build:3"]').exists()).toBe(false);
  expect(w.get("[data-want=build]").attributes("disabled")).toBeDefined();
  w.unmount();
});
it("does not preselect empty temp files", async () => {
  mock.mockResolvedValueOnce({
    ...report,
    files: { number: 91, rows: [{ ...report.files.rows[0], bytes: 0 }] },
  });
  const v = mount(Quick, { props });
  await v.get("[data-quick-preview]").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("均为空文件");
  expect(v.get("[data-quick-run]").attributes("disabled")).toBeDefined();
  v.unmount();
});
it("deselects an entire category without losing other checks", async () => {
  const v = await ready();
  await v.get(".part input").setValue(false);
  expect(v.text()).toContain("已选 0 项");
  await v.get('[data-item="tpip"]').setValue(true);
  expect(v.text()).toContain("已选 1 项");
  await v.get("[data-quick-run]").trigger("click");
  await flushPromises();
  expect(mock.mock.calls.some((c) => c[0] === "cleanup_hold")).toBe(false);
  v.unmount();
});

it("remembers exclusions across a fresh preview and never carries an unrestricted operation into a new period", async () => {
  const v = await ready();
  const pip = () => v.get('[data-item="tpip"]');
  await pip().setValue(true);
  await pip().setValue(false);
  await v.get('[data-item^="f:"]').setValue(false);
  await v.get("[data-quick-preview]").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("已选 0 项");
  await pip().setValue(true);
  await v.setProps({ days: 7 });
  expect((pip().element as HTMLInputElement).checked).toBe(false);
  v.unmount();
});
it("runs selected outputs and trees with snapshot indices only, stops on cancellation", async () => {
  const v = mount(Quick, { props });
  for (const id of ["files", "artifacts", "ai", "trees"])
    await v.get('[data-want="' + id + '"]').setValue(id !== "files");
  mock.mockResolvedValueOnce({
    revision: 2,
    trees: [{ path: "linked", branch: "feature", locked: false }],
    outputs: ["ai", "artifacts"].map((kind) => ({
      kind,
      path: kind,
      bytes: 23,
      idle_seconds: 400000,
    })),
  });
  await v.get("[data-quick-preview]").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("已选 0 项");
  for (const key of ["o:ai", "o:artifacts", "w:linked"])
    await v.get('[data-item="' + key + '"]').setValue(true);
  expect(v.get("[data-quick-run]").attributes("disabled")).toBeUndefined();
  await v.get(".ticket").setValue("WI-040");
  mock
    .mockResolvedValueOnce({ items: [], skipped: 0, free_delta: null })
    .mockResolvedValueOnce(null);
  await v.get("[data-quick-run]").trigger("click");
  await flushPromises();
  expect(mock).toHaveBeenCalledWith("quick_outputs", {
    revision: 2,
    indices: [1, 0],
  });
  expect(mock).toHaveBeenCalledWith("quick_tree", {
    revision: 2,
    index: 0,
    ticket: "WI-040",
  });
  expect(v.text()).toContain("已停止");
  v.unmount();
});

it("shares one preview across Git and Docker and batches manual holds", async () => {
  const v = mount(Quick, { props });
  for (const id of ["files", "trees", "images"])
    await v.get('[data-want="' + id + '"]').setValue(id !== "files");
  mock.mockResolvedValueOnce({
    revision: 7,
    trees: ["a", "b"].map((path) => ({
      path,
      branch: "feature",
      locked: false,
      bytes: 1073741824,
    })),
    outputs: [],
    docker,
  });
  await v.get("[data-quick-preview]").trigger("click");
  await flushPromises();
  expect(mock).toHaveBeenCalledTimes(1);
  expect(v.text()).toContain("2.00 GiB");
  for (const path of ["a", "b"])
    await v.get('[data-item="w:' + path + '"]').setValue(true);
  mock.mockResolvedValueOnce({
    items: [true, true],
    skipped: 0,
    free_delta: null,
  });
  await v.get("[data-quick-run]").trigger("click");
  await flushPromises();
  expect(mock).toHaveBeenCalledWith("quick_local_trees", {
    revision: 7,
    indices: [0, 1],
    allowUnmerged: false,
  });
  v.unmount();
});

it("requires explicit selection and combines target and checkout removal", async () => {
  const v = mount(Quick, { props });
  for (const id of ["files", "artifacts", "trees"])
    await v.get('[data-want="' + id + '"]').setValue(id !== "files");
  mock.mockResolvedValueOnce({
    revision: 8,
    outputs: [],
    trees: [{ path: "a", bytes: 100, locked: false, branch: "work" }],
    targets: [
      { path: "target/debug", bytes: 85 * 1073741824, selectable: true },
      { path: "target/cargo", bytes: 0, selectable: false },
    ],
  });
  await v.get("[data-quick-preview]").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("85.00 GiB");
  expect(v.find("[data-target='1']").exists()).toBe(false);
  expect(v.get("[data-excluded-targets]").text()).toContain("target/cargo");
  expect(v.get("[data-quick-run]").attributes("disabled")).toBeDefined();
  await v.get("[data-item='w:a']").setValue(true);
  await v.get("[data-target='0']").setValue(true);
  await v.get("[data-erase-trees]").setValue(true);
  mock.mockResolvedValueOnce(null);
  await v.get("[data-quick-run]").trigger("click");
  await flushPromises();
  expect(mock).toHaveBeenLastCalledWith("quick_local_trees", {
    revision: 8,
    indices: [0],
    targets: [0],
    permanent: true,
    allowUnmerged: false,
  });
  expect(v.text()).toContain("已取消目录操作");
  v.unmount();
});

it("streams temp batches without losing selections or mixing skipped files with candidates", async () => {
  const v = mount(Quick, { props });
  const rows = Array.from({ length: 51 }, (_, i) => ({
    ...report.files.rows[0],
    entry: i + 1,
    relative: i + ".tmp",
    bytes: 300 * 1024 * 1024,
  }));
  let send!: (value: unknown) => void;
  mock
    .mockResolvedValueOnce({
      files: { number: 88, rows },
      caches: [],
      page: { visited: 512, more: true, skipped: [["held.tmp", "busy", 7]] },
    })
    .mockImplementationOnce(() => new Promise((resolve) => (send = resolve)));
  await v.get("[data-quick-preview]").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("正在检查");
  expect(v.text()).toContain("held.tmp");
  expect(v.text()).toContain("正被占用");
  expect(v.findAll("[data-item]")).toHaveLength(50);
  expect(v.find("[data-quick-run]").exists()).toBe(false);
  await v.get('[data-item="f:0.tmp"]').setValue(false);
  await v.get("[data-next-files]").trigger("click");
  await v.get('[data-item="f:50.tmp"]').setValue(true);
  send({
    files: {
      number: 88,
      rows: [{ ...rows[0], entry: 52, relative: "last.tmp" }],
    },
    page: {
      more: false,
      visited: 540,
      skipped: [["denied.log", "denied", null]],
    },
  });
  await flushPromises();
  expect(v.text()).toContain("无访问权限");
  expect(v.text()).toContain("last.tmp");
  expect(v.text()).toContain("大文件");
  expect(
    (v.get('[data-item="f:50.tmp"]').element as HTMLInputElement).checked,
  ).toBe(true);
  expect(v.text()).toContain("已选 1 项");
  v.unmount();
});
it("discards a cancelled cursor and ignores a late page", async () => {
  const v = mount(Quick, { props });
  let send!: (value: unknown) => void;
  mock
    .mockResolvedValueOnce({
      ...report,
      page: { more: true, visited: 512, skipped: [] },
    })
    .mockImplementationOnce(() => new Promise((resolve) => (send = resolve)));
  await v.get("[data-quick-preview]").trigger("click");
  await flushPromises();
  await v
    .findAll("button")
    .find((b) => b.text() === "取消检查")!
    .trigger("click");
  send({ ...report, page: { more: false, visited: 700, skipped: [] } });
  await flushPromises();
  expect(mock).toHaveBeenCalledWith("cleanup_discard", { number: 77 });
  expect(v.find("[data-quick-run]").exists()).toBe(false);
  expect(v.text()).toContain("已取消预览");
  v.unmount();
});

it("selects 355 matching files across eight pages and confirms once", async () => {
  const v = mount(Quick, { props });
  const rows = Array.from({ length: 355 }, (_, i) => ({
    ...report.files.rows[0],
    entry: i + 1,
    relative: i + ".tmp",
    bytes: i,
    kind: "low",
  }));
  mock.mockResolvedValueOnce({
    files: { number: 88, rows: [...rows, report.files.rows[1]] },
    caches: [],
  });
  await v.get("[data-quick-preview]").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("全选 355 项（跨页）");
  await v.get("[data-all-files]").trigger("click");
  expect(v.text()).toContain("已选 355 项");
  for (let i = 0; i < 7; i++) await v.get("[data-next-files]").trigger("click");
  await v.get('[data-item="f:354.tmp"]').setValue(false);
  expect(v.text()).toContain("已选 354 项");
  await v.get("[data-all-files]").trigger("click");
  expect(v.text()).toContain("已选 355 项");
  await v.get("[data-quick-run]").trigger("click");
  await flushPromises();
  expect(mock.mock.calls.filter(([name]) => name === "cleanup_hold")).toEqual([
    [
      "cleanup_hold",
      {
        number: 88,
        progress: expect.anything(),
        entries: rows.map((r) => r.entry),
      },
    ],
  ]);
  v.unmount();
});

it("links a lost result to records without running another cleanup",async()=>{
  const v=mount(Quick,{props});
  mock.mockResolvedValueOnce({files:{number:91,rows:[{...report.files.rows[0],kind:"low"}]},caches:[]});
  await v.get("[data-quick-preview]").trigger("click");
  await flushPromises();
  mock.mockRejectedValueOnce("lost");
  await v.get("[data-quick-run]").trigger("click");
  await flushPromises();
  expect(v.find(".cleanup-result").exists()).toBe(false);
  await v.get("[data-check-original]").trigger("click");
  expect(v.emitted("records")).toHaveLength(1);
  expect(mock.mock.calls.filter(([op])=>op==="cleanup_hold")).toHaveLength(1);
  v.unmount();
});
it("counts confirmed files separately from skips, failures and free space", async () => {
  const v = mount(Quick, { props });
  const rows = [1, 2, 3].map((entry) => ({
    ...report.files.rows[0],
    entry,
    relative: entry + ".tmp",
    kind: "low",
  }));
  mock.mockResolvedValueOnce({ files: { number: 91, rows }, caches: [] });
  await v.get("[data-quick-preview]").trigger("click");
  await flushPromises();
  const permanent = v
    .findAll("label")
    .find((l) => l.text().includes("永久清除所选低风险临时文件"))!;
  await permanent.get("input").setValue(true);
  mock.mockResolvedValueOnce({ items: [2, 3], skipped: 1, free_delta: -1024 });
  await v.get("[data-quick-run]").trigger("click");
  await flushPromises();
  const text = v.get(".cleanup-result").text();
  expect(text).toContain("已删除 1 个文件");
  expect(text).toContain("跳过 1 · 失败或未确认 1");
  expect(text).toContain("可用空间减少 1 KiB");
  expect(text).toContain("其他程序同时写入");
  const summary = v.get(".actions .plan-result");
  expect(summary.attributes("data-tone")).toBe("warning");
  expect(summary.text()).toContain("跳过 1 项，失败或未确认 1 项");
  await summary.get("button").trigger("click");
  expect(v.get(".result-log").attributes("open")).toBeDefined();
  v.unmount();
});

it("keeps a failed preview beside the retry action without applying anything", async () => {
  const v = mount(Quick, { props });
  mock.mockRejectedValueOnce("读取失败");
  await v.get("[data-quick-preview]").trigger("click");
  await flushPromises();
  expect(v.get(".actions [role=alert]").text()).toContain("尚未清理文件");
  expect(v.get(".actions [role=alert]").text()).toContain("临时文件与日志");
  expect(v.get("[data-quick-preview]").text()).toContain("重新预览");
  await v.get("[data-quick-preview]").trigger("click");
  await flushPromises();
  expect(mock.mock.calls.map(([op]) => op)).toEqual(["quick_inventory", "quick_inventory"]);
  expect(v.find(".actions [role=alert]").exists()).toBe(false);
  v.unmount();
});

it("renders an English preview without executing cleanup", async () => {
  setLanguage("en-US");
  try {
    const v = await ready();
    expect(v.text()).toContain("one.log");
    expect(v.text()).toContain("Items selected: 1");
    expect(mock.mock.calls.map(([name]) => name)).toEqual(["quick_inventory", "read_docker"]);
    v.unmount();
  } finally { setLanguage("zh-CN"); }
});

it.each([42, 43])("rechecks expired build selections before native confirmation (%i bytes)", async bytes => {
  vi.useFakeTimers();
  const v = mount(Quick, { props });
  try {
    await v.get('[data-want="files"]').setValue(false);
    await v.get('[data-want="artifacts"]').setValue(true);
    const batch = { revision: 1, outputs: [], trees: [], partial: false };
    const target = { path: "worktree/target/debug", bytes: 42, selectable: true };
    mock.mockResolvedValueOnce({ ...batch, targets: [target] });
    await v.get("[data-quick-preview]").trigger("click");
    await flushPromises();
    await v.get("[data-target='0']").setValue(true);
    expect(v.get("[data-quick-run]").text()).toContain("永久删除构建目录");
    await vi.advanceTimersByTimeAsync(270001);
    mock.mockResolvedValueOnce({ ...batch, revision: 2, partial: true, notes: ["project_limit"], targets: [{ ...target, bytes }] });
    if (bytes === 42) mock.mockResolvedValueOnce(null);
    await v.get("[data-quick-run]").trigger("click");
    await flushPromises();
    const calls = mock.mock.calls.filter(([name]) => name === "quick_local_trees");
    expect(calls.length).toBe(bytes === 42 ? 1 : 0);
    if (bytes === 42) expect(calls[0][1]).toMatchObject({revision: 2, targets: [0], indices: []});
  } finally { v.unmount(); vi.useRealTimers(); }
});

it("keeps only the explicitly chosen scope for a worktree and its build folder", async () => {
  const v = mount(Quick, { props });
  try {
    await v.get('[data-want="files"]').setValue(false);
    await v.get('[data-want="artifacts"]').setValue(true);
    await v.get('[data-want="trees"]').setValue(true);
    mock.mockResolvedValueOnce({
      revision: 4, outputs: [], partial: false,
      targets: [{ path: "\\\\?\\D:\\work\\target\\debug", bytes: 42, selectable: true }],
      trees: [{ path: "D:/Work", bytes: 50, locked: false, branch: "work" }],
    });
    await v.get("[data-quick-preview]").trigger("click");
    await flushPromises();
    await v.get("[data-target='0']").setValue(true);
    await v.get("[data-item='w:D:/Work']").setValue(true);
    expect(v.text()).not.toContain("选择范围重复");
    expect((v.get("[data-target='0']").element as HTMLInputElement).checked).toBe(false);
    await v.get("[data-target='0']").setValue(true);
    expect((v.get("[data-item='w:D:/Work']").element as HTMLInputElement).checked).toBe(false);
    expect(v.get("[data-quick-run]").text()).toContain("永久删除构建目录");
    expect(v.get("[data-quick-run]").attributes("disabled")).toBeUndefined();
  } finally { v.unmount(); }
});

it("keeps eligible folders by path after expiration without running cleanup", async () => {
  vi.useFakeTimers();
  const v = mount(Quick, { props });
  try {
    await v.get('[data-want="files"]').setValue(false);
    await v.get('[data-want="artifacts"]').setValue(true);
    const keep = { path: "target/debug", bytes: 42, selectable: true };
    const other = { path: "target/release", bytes: 51, selectable: true };
    const blocked = { path: "target/private", bytes: 200, selectable: false,
      partial: true, reason: "包含隐私保护项" };
    const batch = { revision: 1, outputs: [], trees: [], partial: true };
    mock.mockResolvedValueOnce({ ...batch, targets: [blocked, keep, other] });
    await v.get("[data-quick-preview]").trigger("click");
    await flushPromises();
    expect(v.get("[data-excluded-targets]").text()).toContain("包含隐私保护项");
    expect(v.get("[data-excluded-targets]").find("input").exists()).toBe(false);
    await v.get("[data-target='1']").setValue(true);
    await v.get("[data-target='2']").setValue(true);
    await vi.advanceTimersByTimeAsync(270001);
    expect(v.get("[data-quick-preview]").text()).toContain("重新核对");
    mock.mockResolvedValueOnce({ ...batch, revision: 2, targets: [keep, { ...other, bytes: 60 }] });
    await v.get("[data-quick-preview]").trigger("click");
    await flushPromises();
    expect((v.get("[data-target='0']").element as HTMLInputElement).checked).toBe(true);
    expect((v.get("[data-target='1']").element as HTMLInputElement).checked).toBe(false);
    expect(v.get("[data-quick-run]").attributes("disabled")).toBeUndefined();
    expect(mock.mock.calls.map(([cmd]) => cmd)).toEqual(["quick_sources", "quick_sources"]);
  } finally {
    v.unmount();
    vi.useRealTimers();
  }
});

it("allows choosing cleanup categories during inventory and waits for explicit preview", async () => {
  const v = mount(Quick, { props: { ...props, scanStatus: "文件盘点进行中 · 已扫描 123 个文件" } });
  try {
    expect(v.get("[data-scan-status]").text()).toContain("123 个文件");
    const box = v.get("[data-want='trees']");
    expect(box.attributes("disabled")).toBeUndefined();
    await box.setValue(true);
    expect(v.get("[data-quick-preview]").attributes("disabled")).toBeDefined();
    await v.setProps({ scanStatus: undefined });
    expect(v.find("[data-scan-status]").exists()).toBe(false);
    expect((box.element as HTMLInputElement).checked).toBe(true);
    expect(v.get("[data-quick-preview]").attributes("disabled")).toBeUndefined();
    expect(mock).not.toHaveBeenCalled();
  } finally { v.unmount(); }
});

it("reuses inspected categories and excludes hidden targets from the batch without rescanning", async () => {
  const v = mount(Quick, {props});
  const group = (name:string) => v.get('[data-want="'+name+'"]');
  await group("files").setValue(false);
  await group("artifacts").setValue(true);
  await group("trees").setValue(true);
  mock.mockResolvedValueOnce({
    revision: 6, partial:true, notes:["project_limit"], outputs:[],
    targets:[{path:"A\\target\\debug",bytes:10,selectable:true},{path:"B\\target\\debug",bytes:10,selectable:false}],
    trees:Array.from({length:24},(_,i)=>({path:"C\\tree"+i,bytes:100,locked:i===0,branch:"work"})),
  });
  await v.get("[data-quick-preview]").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("32 个项目");
  await v.get("[data-all-targets]").trigger("click");
  await group("artifacts").setValue(false);
  expect(v.get("[data-quick-run]").attributes("disabled")).toBeDefined();
  await group("artifacts").setValue(true);
  expect((v.get("[data-target='0']").element as HTMLInputElement).checked).toBe(true);
  await v.get("[data-all-ready]").trigger("click");
  expect(v.findAll("[data-item]:checked")).toHaveLength(19);
  expect(v.findAll("[data-target]:checked")).toHaveLength(1);
  expect(v.get("[data-all-ready]").text()).toContain("取消全选");
  await v.get("[data-all-ready]").trigger("click");
  expect(v.findAll("[data-item]:checked")).toHaveLength(0);
  await v.get("[data-all-groups]").trigger("click");
  expect(v.get("[data-quick-preview]").text()).toContain("更新预览");
  expect(v.text()).toContain("尚未检查");
  expect(v.find("[data-target='0']").exists()).toBe(true);
  expect(mock.mock.calls.map(([cmd])=>cmd)).toEqual(["quick_sources"]);
  v.unmount();
});

it("continues independent choices after a file failure and a Docker error", async () => {
  const v=await ready();
  for(const key of ["build:3","tpip"]) await v.get('[data-item="'+key+'"]').setValue(true);
  mock.mockResolvedValueOnce({items:[3],skipped:0,free_delta:null}).mockRejectedValueOnce("expired");
  await v.get("[data-quick-run]").trigger("click");
  await flushPromises();
  expect(mock).toHaveBeenCalledWith("cache_apply",{kind:"pip"});
  expect(v.text()).toContain("部分项目未完成");
  expect(v.text()).not.toContain("已停止，后续操作未继续");
  v.unmount();
});
it("confirms all selected package caches in one native request",async()=>{
  mock.mockResolvedValueOnce({...report,caches:report.caches.map(([k,p])=>[k,p,true])});
  const v=await ready();
  for(const key of ["tpip","tuv"]) await v.get('[data-item="'+key+'"]').setValue(true);
  mock.mockResolvedValueOnce({items:[],skipped:0,free_delta:null}).mockResolvedValueOnce([{Err:"protected"},{Ok:{code:0,before:12,after:0}}]);
  await v.get("[data-quick-run]").trigger("click");
  await flushPromises();
  expect(mock).toHaveBeenCalledWith("cache_apply_batch",{kinds:["pip","uv"]});
  expect(v.text()).toContain("uv · 已维护");
  expect(v.text()).toContain("pip · 缓存受保护");
  v.unmount();
});

import DockerPanel from "../src/Docker.vue";
it("reuses a native Docker report during cleanup and marks the plan stale after another panel refreshes", async()=>{
  const v=mount({components:{Quick,DockerPanel},template:'<div><DockerPanel/><Quick :recent="false" :days="3" :disabled="false"/></div>'});
  try {
    await v.get("[data-docker]").trigger("click");
    await flushPromises();
    await v.get('[data-want="images"]').setValue(true);
    await v.get("[data-quick-preview]").trigger("click");
    await flushPromises();
    expect(mock.mock.calls.filter(([op])=>op==="read_docker")).toHaveLength(1);
    expect(v.find('[data-item="i:sha256:example"]').exists()).toBe(true);
    mock.mockResolvedValueOnce([44,docker[1]]);
    await v.get("[data-docker]").trigger("click");
    await flushPromises();
    expect(v.text()).toContain("执行前会重新核对");
    expect(v.find("[data-quick-run]").exists()).toBe(false);
  }finally{v.unmount();}
});
