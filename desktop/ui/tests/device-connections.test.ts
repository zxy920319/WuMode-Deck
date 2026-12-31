// @vitest-environment jsdom
import { mount, flushPromises } from "@vue/test-utils";
import { afterEach, expect, it, vi } from "vitest";
import DeviceConnections from "../src/DeviceConnections.vue";
import { selection } from "../src/hubProjects";
const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({
  invoke,
  Channel: class {
    onmessage?: (value: string) => void;
  },
}));
HTMLDialogElement.prototype.close = function () {
  this.open = false;
};
const project = {
  workspace_id: "one",
  device_id: "device",
  project_id: "spring",
  origin: "https://demo.invalid",
  name: "春季计划",
  business_access: true,
  access_pending: false,
  use_device_flag: true,
};
const view = {
  revision: 1,
  projects: [project],
  selected: project,
  folder: { path: "D:/Studio", binding: project },
};
function report(
  access = "workspace",
  connection = "online",
  action = "available",
  expires_at: number | null = null,
) {
  return {
    connection,
    last_verified: {
      access,
      action,
      checked_at: 1700000000,
      expires_at,
      access_pending: action === "occupied",
    },
  };
}
function open(
  read: () => unknown,
  check: string | undefined = "verified",
  catalog: Omit<typeof view, "selected"> & {selected: typeof project | null} = view,
) {
  invoke.mockImplementation(async (op) => {
    if (op === "hub_projects") return structuredClone(catalog);
    if (op === "workspace_access") return read();
    if (op === "assistant_connection")
      return { model: "fixture", projects: 1, development: "studio" };
    if (op === "open_workspace_access") return;
    throw Error(op);
  });
  return mount(DeviceConnections, {
    props: { computer: "书房电脑", check },
    attachTo: document.body,
  });
}
it("checks reception separately from project access and keeps local use visible", async () => {
  const v = open(() => report("workspace", "online", "occupied"));
  try {
    await flushPromises();
    const panel = v.get("[data-connection-facts]");
    expect(panel.text()).toContain("本机盘点");
    expect(panel.text()).toContain("组件版本已核验");
    expect(panel.text()).toContain("Skills");
    invoke.mockClear();
    await panel.get("[data-check-receiver]").trigger("click");
    await flushPromises();
    expect(invoke.mock.calls.map(([op])=>op)).toEqual(["assistant_connection"]);
    await v.setProps({paused:true});
    expect(panel.text()).toContain("已暂停接收新任务");
  } finally { v.unmount(); }
});
afterEach(() => {
  invoke.mockReset();
  vi.useRealTimers();
});
it("reads local settings when the status arrives after mount, and only sends the Hub origin to manage", async () => {
  const v = open(() => report("workspace", "online", "occupied"), "");
  await v.setProps({ check: "verified" });
  await flushPromises();
  expect(v.get(".workspace-lead").text()).toContain("书房电脑已授权");
  expect(v.text()).toContain("任务正由其他会话处理");
  expect(v.text()).toContain("项目待同步");
  expect(v.text()).toContain("已允许手机开发派发");
  await v.get(".workspace-lead button").trigger("click");
  expect(invoke).toHaveBeenCalledWith("open_workspace_access", {
    origin: project.origin,
  });
  expect(invoke.mock.calls.map((c) => c[0])).not.toContain(
    "mobile_development",
  );
  v.unmount();
});
it("revalidates after sleep without opening local settings or repeating pairing", async () => {
  const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(false);
  const catalog = { ...view, access: report() };
  const v = open(() => report(), "verified", catalog);
  try {
    await flushPromises();
    expect(v.get(".access-state").text()).toBe("已授权");
    hidden.mockReturnValue(true);
    document.dispatchEvent(new Event("visibilitychange"));
    await flushPromises();
    expect(v.get(".access-state").text()).toBe("待核实");
    catalog.access = report("revoked");
    hidden.mockReturnValue(false);
    document.dispatchEvent(new Event("visibilitychange"));
    await flushPromises();
    expect(v.get(".access-state").text()).toBe("已撤销");
    const calls = invoke.mock.calls.map(([op]) => op);
    expect(calls.filter(op => op === "hub_projects")).toHaveLength(2);
    expect(calls).not.toContain("pair_hub");
    expect(calls).not.toContain("model_settings_read");
  } finally {
    hidden.mockRestore();
    v.unmount();
  }
});
it("uses the current selection report once, then revalidates on reconnect", async () => {
  const catalog = { ...view, access: report() };
  const v = open(() => report("revoked"), "verified", catalog);
  await flushPromises();
  expect(v.get(".access-state").text()).toBe("已授权");
  expect(invoke.mock.calls.map(([op]) => op)).not.toContain("workspace_access");
  await v.setProps({ offline: true });
  expect(v.get(".access-state").text()).toBe("待核实");
  // A later catalog without a verified row must use the original live probe.
  Reflect.deleteProperty(catalog, "access");
  await v.setProps({ offline: false });
  await flushPromises();
  expect(v.get(".access-state").text()).toBe("已撤销");
  expect(invoke.mock.calls.filter(([op]) => op === "workspace_access")).toHaveLength(1);
  v.unmount();
});
it("never keeps an online grant after disconnect, then reflects revocation without clearing the folder or local permissions", async () => {
  let current = report();
  const v = open(() => current);
  await flushPromises();
  await v.setProps({ offline: true });
  expect(v.get(".access-state").text()).toBe("待核实");
  expect(v.text()).toContain("上次核对为「已授权」");
  current = report("revoked");
  await v.setProps({ offline: false });
  await flushPromises();
  expect(v.get(".access-state").text()).toBe("已撤销");
  expect(v.find(".project-picker").exists()).toBe(false);
  expect(v.text()).not.toContain("同步项目");
  expect(v.text()).not.toContain("D:/Studio");
  const picker = v.getComponent({ name: "HubProjectPicker" });
  expect(picker.emitted("selected")?.at(-1)?.[0]).toMatchObject({ directory: "D:/Studio" });
  expect(v.text()).toContain("已允许手机开发派发");
  expect(v.text()).not.toContain("进程已停");
  expect(
    invoke.mock.calls
      .filter(([op]) => op === "hub_projects")
      .every(([, args]) => args.request.kind === "list"),
  ).toBe(true);
  v.unmount();
});
it.each([
  ["credential_inactive", "凭据已失效"],
  ["client_unavailable", "无法核验本机 Client"],
  ["offline", "上次核对"],
])("treats %s as unverified, not revoked", async (connection, hint) => {
  const v = open(() => report("workspace", connection));
  await flushPromises();
  expect(v.get(".access-state").text()).toBe("待核实");
  expect(v.text()).toContain(hint);
  v.unmount();
});
it("ignores an earlier project's response and expires the current workspace scope", async () => {
  vi.useFakeTimers({ toFake: ["Date", "setTimeout", "clearTimeout"] });
  let resolve!: (data: unknown) => void;
  const first = new Promise((r) => (resolve = r));
  const v = open(
    vi
      .fn()
      .mockReturnValueOnce(first)
      .mockReturnValue(
        report("workspace", "online", "available", Date.now() / 1000 + 2),
      ),
  );
  await flushPromises();
  v.getComponent({ name: "HubProjectPicker" }).vm.$emit(
    "selected",
    selection({ ...view, selected: { ...project, project_id: "other" } }),
  );
  resolve(report());
  await flushPromises();
  expect(v.get(".access-state").text()).toBe("已授权");
  expect(v.text()).not.toContain("D:/Studio");
  expect(selection({ ...view, selected: { ...project, project_id: "other" } })?.directory).toBeUndefined();
  await vi.advanceTimersByTimeAsync(2100);
  expect(v.get(".access-state").text()).toBe("已过期");
  v.unmount();
});
it("removes a stale sync action on revocation, then rechecks when connectivity returns", async () => {
  const selected = { ...project, access_pending: true };
  let current = report("workspace", "online", "occupied");
  const v = open(() => current, "verified", {
    ...view,
    projects: [selected],
    selected,
  });
  await flushPromises();
  expect(v.get(".project-actions").text()).toContain("同步项目");
  current = report("revoked");
  window.dispatchEvent(new Event("online"));
  await flushPromises();
  expect(v.get(".access-state").text()).toBe("已撤销");
  expect(v.text()).not.toContain("同步项目");
  expect(
    invoke.mock.calls
      .filter(([op]) => op === "hub_projects")
      .every(([, args]) => args.request.kind === "list"),
  ).toBe(true);
  v.unmount();
});

async function disconnectedView() {
  const v = open(() => report());
  await flushPromises();
  expect(v.find(".workspace-lead .primary").exists()).toBe(false);
  await v.get(".disconnect").trigger("click");
  expect(invoke.mock.calls.some(([op])=>op==="disconnect_deck_hub")).toBe(false);
  invoke.mockImplementation(async op => {
    if(op==="hub_projects") throw "unconfigured";
    return null;
  });
  await v.get("[role=group] .primary").trigger("click");
  await flushPromises();
  expect(invoke).toHaveBeenCalledWith("disconnect_deck_hub",{device:null});
  expect(v.get(".workspace-lead .primary").text()).toBe("连接 Hub");
  return v;
}
it.each(["workspace", "expired", "revoked", "unknown"])("finishes pairing only for one verified ready target (%s)", async access => {
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  const v = await disconnectedView();
  await flushPromises();
  invoke.mockClear();
  invoke.mockImplementation(async op => op === "pair_hub" ? project.device_id : { ...view, access: report(access) });
  await v.get(".workspace-lead .primary").trigger("click");
  const dialog = v.get<HTMLDialogElement>(".connect-guide");
  await dialog.get("input").setValue(project.origin);
  await dialog.get("form").trigger("submit");
  await flushPromises();
  expect(dialog.element.open).toBe(access !== "workspace");
  expect(invoke.mock.calls.map(([op]) => op)).toEqual(["pair_hub", "hub_projects", "assistant_connection"]);
  v.unmount();
});
it("pairs from an HTTPS origin, then requires the new device in the refreshed list", async () => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  const v = await disconnectedView();
  await flushPromises();
  await v.get(".workspace-lead .primary").trigger("click");
  const dialog = v.get(".connect-guide");
  await dialog.get("input").setValue("https://user:pw@demo.invalid");
  await dialog.get("form").trigger("submit");
  expect(dialog.text()).toContain("HTTPS");
  let finish!: (id: string) => void;
  let newDevice = false;
  invoke.mockImplementation(async (op, args) => {
    if (op === "pair_hub") {
      expect(args.origin).toBe(project.origin);
      args.progress.onmessage("1234abcd5678");
      return new Promise<string>((resolve) => {
        finish = resolve;
      });
    }
    if (op === "hub_projects")
      return {
        ...view,
        projects: newDevice ? [{ ...project, device_id: "new" }] : [project],
      };
    if (op === "workspace_access") return report();
    if (op === "cancel_pairing") throw Error("offline");
    return null;
  });
  await dialog.get("input").setValue(project.origin + "/owner/");
  await dialog.get("form").trigger("submit");
  expect(dialog.text()).toContain("1234abcd5678");
  expect(dialog.find("button[type=submit]").exists()).toBe(false);
  await dialog.get(".wu-actions button").trigger("click");
  await flushPromises();
  expect(dialog.get("[role=alert]").text()).toContain("未能确认");
  expect(dialog.text()).toContain("1234abcd5678");
  finish("new");
  await flushPromises();
  expect(dialog.text()).toContain("无需重新配对");
  expect(dialog.find("[role=alert]").exists()).toBe(false);
  newDevice = true;
  await dialog.get("form").trigger("submit");
  await flushPromises();
  expect((dialog.element as HTMLDialogElement).open).toBe(false);
  expect(invoke.mock.calls.filter(([op]) => op === "pair_hub")).toHaveLength(1);
  v.unmount();
});

it("offers the existing Hub projects without requiring another pairing or a folder", async () => {
  const v = open(() => report(), "verified", {
    ...view, selected: null, projects: [project, {...project, device_id:"other"}],
  });
  await flushPromises();
  expect(v.get(".workspace-lead").text()).toContain("Hub 已连接");
  expect(v.get(".workspace-lead").text()).toContain("已找到 1 个项目");
  expect(v.text()).not.toMatch(/连接其他 Hub|当前工作目标/);
  expect(v.text()).toContain("更改 Hub 地址");
  expect(v.findAll("button").some(b => b.text() === "选择项目")).toBe(false);
  expect(v.get(".disconnect").text()).toBe("断开连接");
  expect(v.find(".directory").exists()).toBe(false);
  expect(invoke.mock.calls.map(([op])=>op)).not.toContain("pair_hub");
  v.unmount();
});

it("uses the current project's lease and recovers without pairing", async () => {
  let live = ["another"];
  invoke.mockReset().mockImplementation(async (op) => {
    if (op === "assistant_connection") return {managed:true, phase:"online", model:"fixture", projects:live.length, onlineProjects:live};
    if (op === "hub_projects") return {...view,selected:null,projects:[project]};
    if (op === "project_browser") return {state:"listed",projects:[project.project_id],business:true,receiver:true};
  });
  const v = mount(DeviceConnections,{ props:{check:"verified"} });
  await flushPromises();
  await v.get(".project-list button").trigger("click");
  await flushPromises();
  expect(v.get(".workspace-lead").text()).toContain("任务接收离线");
  live = [project.project_id];
  await v.get("[data-check-receiver]").trigger("click");
  await flushPromises();
  expect(v.get(".workspace-lead").text()).toContain("任务接收在线");
  expect(invoke.mock.calls.some(([op])=>op==="pair_hub" || op==="assistant_boards")).toBe(false);
  v.unmount();
});

it("takes the user directly to component diagnostics when the task client fails", async()=>{
  const v=open(()=>report(),"CLIENT_HASH_MISMATCH");
  await flushPromises();
  const action=v.findAll(".workspace-rows button").find(b=>b.text()==="检查组件");
  expect(action).toBeDefined();
  await action!.trigger("click");
  expect(v.emitted("advanced")).toHaveLength(1);
  expect(v.text()).toContain("版本不匹配");
  v.unmount();
});

it("browses workspace projects without a receiver or a per-project switch", async () => {
  invoke.mockReset();
  invoke.mockImplementation(async (op) => {
    if (op === "assistant_connection") return null;
    if (op === "hub_projects") return {...view, selected:null,projects:[project,{...project,name:null,project_id:"hidden-id"}]};
    if (op === "project_browser") return {state:"listed", projects:[project.project_id],business:true,receiver:false};
  });
  const v = mount(DeviceConnections,{ props:{check:"verified"} });
  await flushPromises();
  expect(v.get(".workspace-lead").text()).not.toContain("Hub 已连接");
  expect(v.get(".workspace-lead").text()).toContain("任务接收离线");
  expect(v.findAll(".project-browser")).toHaveLength(1);
  const browser = v.get(".project-browser");
  expect(browser.get(".project-list").text()).toContain("春季计划");
  expect(browser.get(".project-list").text()).not.toContain("hidden-id");
  expect(v.text()).toContain("另有 1 条本机记录");
  expect(invoke.mock.calls.some(([op])=>op==="project_browser")).toBe(false);
  await browser.get(".project-list button").trigger("click");
  await flushPromises();
  expect(invoke).toHaveBeenLastCalledWith("project_browser",expect.objectContaining({query:expect.objectContaining({device:project.device_id})}));
  expect(browser.get(".project-list").text()).toContain(project.name);
  invoke.mockImplementation(async op => {if(op==="hub_projects")throw "inactive";return null;});
  window.dispatchEvent(new Event("online"));
  await flushPromises();
  expect(v.find(".project-browser").exists()).toBe(false);
  expect(v.text()).not.toContain(project.name);
  v.unmount();
});

it("recovers a temporary access check and stops retrying on explicit revocation", async () => {
  vi.useFakeTimers({ toFake: ["Date","setTimeout","clearTimeout"] });
  const read=vi.fn().mockRejectedValueOnce(Error("offline"))
    .mockReturnValueOnce(report("workspace")).mockReturnValue(report("revoked"));
  const v=open(read);
  try {
    await flushPromises();
    expect(v.get(".access-state").text()).toBe("待核实");
    await vi.advanceTimersByTimeAsync(2000);
    await flushPromises();
    expect(v.get(".access-state").text()).toBe("已授权");
    v.getComponent({ name: "HubProjectPicker" }).vm.$emit("refresh");
    await flushPromises();
    expect(v.get(".access-state").text()).toContain("撤销");
    await vi.advanceTimersByTimeAsync(60000);
    expect(read).toHaveBeenCalledTimes(3);
  } finally { v.unmount(); vi.useRealTimers(); }
});
