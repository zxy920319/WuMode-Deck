// @vitest-environment jsdom
import { beforeEach, afterEach, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { mount, flushPromises } from "@vue/test-utils";
import { invoke } from "@tauri-apps/api/core";
import { nextTick } from "vue";
import { useInventory } from "../src/inventory";
import { preferences } from "../src/discoveryState";
import DiscoveryRegister from "../src/DiscoveryRegister.vue";
import DiscoveryHome from "../src/DiscoveryHome.vue";
import DiscoveryObservers from "../src/DiscoveryObservers.vue";
import Queue from "../src/DiscoveryQueue.vue";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const call = vi.mocked(invoke);
const pref = "wumode.deck.home.layout";
beforeEach(() => {
  call.mockReset();
  setActivePinia(createPinia());
  localStorage.removeItem(pref);
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  localStorage.removeItem(pref);
});
it("migrates a prior default tab without overwriting other settings or treating corrupt data as a preference", () => {
  localStorage.setItem(pref, JSON.stringify({ tab: 1, compact: true }));
  expect(preferences()).toEqual({ first: 1, compact: true });
  localStorage.setItem(pref, JSON.stringify({ first: 0, tab: 1 }));
  expect(preferences().first).toBe(0);
  localStorage.setItem(pref, "bad");
  expect(preferences()).toEqual({ first: 0, compact: false });
  localStorage.setItem(pref, JSON.stringify({ first: 9, compact: "yes" }));
  expect(preferences()).toEqual({ first: 0, compact: false });
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
    throw Error();
  });
  expect(preferences()).toEqual({ first: 0, compact: false });
});
it("requires a real local read before selecting the empty scene", async () => {
  call
    .mockRejectedValueOnce(Error())
    .mockResolvedValueOnce({ items: [], choices: [], tasks: [] });
  const home = mount(DiscoveryHome, { props: { online: false } });
  await flushPromises();
  expect(home.find(".starter").exists()).toBe(false);
  await home.get("[role=alert] button").trigger("click");
  await flushPromises();
  expect(home.findAll(".start-row")).toHaveLength(3);
  expect(call.mock.calls.map(([op]) => op)).toEqual([
    "project_index",
    "project_index",
  ]);
  home.unmount();
});
it("offers only a read-only route for an observed local session", async () => {
  call.mockResolvedValueOnce({
    items: [
      {
        ref: "readonly-1",
        agent: "External",
        state: "running",
        title: "external session",
      },
    ],
  });
  const navigate = vi.fn();
  window.addEventListener("deck-go", navigate);
  const rows = mount(DiscoveryObservers, { props: { empty: true } });
  await flushPromises();
  expect(rows.text()).toContain("只读");
  expect(rows.findAll("button")).toHaveLength(1);
  await rows.get("button").trigger("click");
  expect(navigate.mock.calls[0][0].detail).toEqual({
    page: "sessions",
    id: "readonly-1",
  });
  expect(call.mock.calls).toEqual([["workspace_read", { source: "sessions" }]]);
  window.removeEventListener("deck-go", navigate);
  rows.unmount();
});
function mountReview(seconds: number) {
  const inv = useInventory();
  inv.state.sequence = 1;
  inv.state.proposal = {
    phase: "review",
    project: "project",
    ticket: "W-1",
    request: "one",
    revision: 2,
    codex: true,
    native: true,
    text_task: true,
    execution: "run",
    prompt: "check me",
    preview: {
      proof: "one",
      expires: Math.floor(Date.now() / 1000) + seconds,
      device: "test",
      epoch: "2",
      version: "pinned",
    },
  };
  const q = mount(Queue, {
    props: { online: true },
    global: {
      stubs: {
        DeckDialog: {
          template: "<aside><slot/><slot name='actions'/></aside>",
        },
      },
    },
  });
  return { inv, q };
}
it("invalidates the active approval on expiry, stale binding or a changed proof, with no background decision", async () => {
  vi.useFakeTimers();
  const { inv, q } = mountReview(2);
  await q.get(".priority").trigger("click");
  expect(q.find("aside").exists()).toBe(true);
  await q.setProps({ stale: true });
  expect(q.find("aside").exists()).toBe(false);
  expect(q.text()).not.toContain("check me");
  await q.setProps({ stale: false });
  await q.get(".priority").trigger("click");
  inv.state.proposal!.preview!.proof = "new";
  await nextTick();
  expect(q.find("aside").exists()).toBe(false);
  await q.get(".priority").trigger("click");
  await vi.advanceTimersByTimeAsync(3000);
  await nextTick();
  expect(q.find("aside").exists()).toBe(false);
  expect(q.get(".priority").attributes("disabled")).toBeDefined();
  expect(call).not.toHaveBeenCalled();
  q.unmount();
});

it("discards a late decision receipt after disconnect and reconnect", async () => {
  const { inv, q } = mountReview(120);
  const refresh = vi.spyOn(inv, "refresh").mockResolvedValue(undefined);
  let reply!: (ok: boolean) => void;
  call.mockResolvedValueOnce(inv.state).mockImplementationOnce(
    () => new Promise<boolean>(resolve => { reply = resolve; }),
  );
  await q.get(".priority").trigger("click");
  const decline = q.findAll("aside button").find(b => b.text() === "拒绝")!;
  await decline.trigger("click");
  await flushPromises();
  expect(call.mock.calls.map(([op]) => op)).toEqual(["snapshot", "stop_proposal"]);
  await q.setProps({ online: false });
  inv.state.proposal = { ...inv.state.proposal!, request: "two", ticket: "W-2" };
  await q.setProps({ online: true });
  await flushPromises();
  const refreshes = refresh.mock.calls.length;
  reply(true);
  await flushPromises();
  const state = (q.vm as unknown as { s: { decisions: unknown[]; receipt: string } }).s;
  expect(state.decisions).toEqual([]);
  expect(state.receipt).toBe("");
  expect(refresh.mock.calls.length).toBe(refreshes);
  expect(q.text()).toContain("W-2");
  q.unmount();
});

it("does not submit an old review when the same request reappears after reconnect", async () => {
  const { inv, q } = mountReview(120);
  vi.spyOn(inv, "refresh").mockResolvedValue(undefined);
  let reply!: (snapshot: typeof inv.state) => void;
  call.mockImplementationOnce(() => new Promise(resolve => { reply = resolve; }));
  await q.get(".priority").trigger("click");
  await q.findAll("aside button").find(b => b.text() === "拒绝")!.trigger("click");
  await q.setProps({ online: false });
  await q.setProps({ online: true });
  await q.get(".priority").trigger("click");
  expect(q.find("aside").exists()).toBe(true);
  reply(inv.state);
  await flushPromises();
  expect(call.mock.calls.map(([op]) => op)).toEqual(["snapshot"]);
  expect(q.find("aside").exists()).toBe(true);
  q.unmount();
});

it("exposes offline starters and their restrictions without starting work", async () => {
  call.mockResolvedValueOnce({ items: [], choices: [], tasks: [] });
  const home = mount(DiscoveryHome, { props: { online: false } });
  await flushPromises();
  expect(home.get(".opening h2").text()).toBe("从常用目录开始");
  expect(home.find(".ongoing, .resume-line, [role=progressbar]").exists()).toBe(false);
  const rows = home.findAll(".start-row");
  const targets = ["monitor", "scan", "newTask"];
  expect(rows.map(row => row.attributes("data-start"))).toEqual(targets);
  for (const [i, row] of rows.entries()) {
    expect(row.attributes("aria-label")).toBe(row.get("strong").text());
    const hint = row.get("#" + row.attributes("aria-describedby"));
    expect(hint.text()).toContain(["手动开始", "不移动文件", "确认后在独立目录"][i]);
    await row.get([".symbol", "strong", "svg:last-child"][i]).trigger("click");
  }
  for (const button of home.findAll(".more button")) await button.trigger("click");
  expect(home.emitted("go")).toEqual(
    [...targets, "register", "tools", "all"].map(id => [id]),
  );
  expect(call.mock.calls.map(([op]) => op)).toEqual(["project_index"]);
  home.unmount();
});

it("keeps local scan results and maintenance reachable when revisiting home", async () => {
  const store=useInventory();
  store.history=[{id:7,started:1,status:"complete",files:2,bytes:1024,allocated:null,links:0,excluded:0,offline:0,errors:0}];
  Object.assign(store.state,{sequence:3,patrol_enabled:true,capacity_notice:"剩余空间不足"});
  call.mockResolvedValue({items:[],tasks:[],choices:[]});
  const home=mount(DiscoveryHome,{props:{online:false,active:true}});
  await flushPromises();
  expect(home.get("[data-home-folders]").text()).toContain("继续选择");
  expect(home.get("[data-home-result]").text()).toContain("#7");
  await home.get("[data-home-drives]").trigger("click");
  await home.get("[data-home-folders]").trigger("click");
  await home.get("[data-home-projects]").trigger("click");
  await home.get("[data-home-notice]").trigger("click");
  expect(home.emitted("folders")).toEqual([["drives"],[]]);
  expect(home.emitted("localProjects")).toHaveLength(1);
  expect(home.emitted("go")).toEqual([["report"]]);
  await home.setProps({active:false});
  call.mockResolvedValue({items:[],tasks:[],choices:[{id:[1],label:"D:/Demo"}]});
  await home.setProps({active:true});
  await flushPromises();
  expect(home.get("[data-home-folders]").text()).toContain("1");
  expect(call.mock.calls.map(([op])=>op)).toEqual(["project_index","project_index"]);
  home.unmount();
});

it("offers three folder routes with no automatic scan, import or save", async () => {
  call.mockResolvedValue({ items: [], choices: [], tasks: [] });
  const home = mount(DiscoveryHome, {props: {online: false}});
  await flushPromises();
  await home.get("[data-find-folders]").trigger("click");
  await home.get("[data-choose-folder]").trigger("click");
  await home.get("[data-import-folders]").trigger("click");
  expect(home.emitted("folders")).toEqual([["drives"], ["import"]]);
  expect(home.emitted("go")).toEqual([["scan"]]);
  expect(call.mock.calls).toEqual([["project_index", {action: {kind: "home"}}]]);
  home.unmount();
});

it("skips the folder introduction without changing startup preferences or reading a drive", async () => {
  const key = "wumode.deck.home.folders.skipped";
  const layout = JSON.stringify({ first: 1, compact: true });
  localStorage.setItem(pref, layout);
  call.mockResolvedValue({ items: [], choices: [], tasks: [] });
  const open = () => mount(DiscoveryHome, { props: { online: false } });
  try {
    const first = open();
    await flushPromises();
    await first.get("[data-skip-folders]").trigger("click");
    expect(first.find(".first-folders").exists()).toBe(false);
    first.unmount();
    const home = open();
    await flushPromises();
    expect(home.find(".first-folders").exists()).toBe(false);
    await home.get("[data-home-activity]").trigger("click");
    await home.get("[data-home-folders]").trigger("click");
    expect(home.emitted("go")).toEqual([["sessions"]]);
    expect(home.emitted("folders")).toHaveLength(1);
    expect(localStorage.getItem(pref)).toBe(layout);
    expect(call.mock.calls).toEqual(Array(2).fill(["project_index", {action: {kind: "home"}}]));
    home.unmount();
  } finally { localStorage.removeItem(key); }
});

it("keeps measured zero separate from missing resources and drops the stopped snapshot", async () => {
  call.mockResolvedValue({items: [], choices: [{id: [1], label: "D:/a"}], tasks: []});
  const home = mount(DiscoveryHome, {props: {
    online: false,
    resources: {at: Date.now(), cpu: 0, memory: 51, free: 0, vram: null},
  }});
  await flushPromises();
  expect(home.find(".first-folders").exists()).toBe(false);
  expect(home.get(".metrics").text()).toContain("0.0 GiB");
  expect(home.get(".metrics").text()).toContain("显存—");
  expect(home.get(".metrics").text()).toContain("CPU0%");
  await home.setProps({resources: undefined});
  expect(home.find(".metrics").exists()).toBe(false);
  expect(call).toHaveBeenCalledTimes(1);
  home.unmount();
});

it("uses the most recently updated branch even when the index is unordered", async () => {
  const task = { repo: "D:/repo", phase: "pending", codex: false, result: "", path: "D:/copies" };
  const tasks = [
    { ...task, branch: "old", title: "Older task", updated: 100 },
    { ...task, branch: "fresh", title: "Latest task", updated: 300 },
    { ...task, branch: "middle", title: "Another task", updated: 200 },
  ];
  call.mockResolvedValueOnce({
    items: [{ id: [4], root: [6], name: "Local", archived: false, location: task.repo }],
    choices: [],
    tasks,
  });
  const home = mount(DiscoveryHome, { props: { online: false } });
  await flushPromises();
  expect(home.get(".task-title h2").text()).toBe("Latest task");
  expect(home.get("[data-project-id] .row-branch").text()).toBe("fresh");
  expect(tasks.map(t => t.branch)).toEqual(["old", "fresh", "middle"]);
  home.unmount();
});

it("blocks blank authority and scope fields without sending a decision", async () => {
  const { inv, q } = mountReview(120);
  const preview = inv.state.proposal!.preview!;
  preview.device = "   ";
  await nextTick();
  await q.get(".priority").trigger("click");
  const approve = q.findAll("aside button").find(b => b.text() === "仅允许本次")!;
  expect(approve.attributes("disabled")).toBeDefined();
  expect(q.text()).toContain("范围或结果去向未核实");
  preview.proof = " ";
  await nextTick();
  expect(q.find("aside").exists()).toBe(false);
  expect(q.get(".priority").attributes("disabled")).toBeDefined();
  expect(call).not.toHaveBeenCalled();
  q.unmount();
});

it("never suggests a partial character when changing registration folders", async () => {
  const names = ["a".repeat(59) + "📂", "b".repeat(58) + "📂"];
  call.mockResolvedValueOnce({
    items: [],
    choices: names.map((name, i) => ({ id: [i], label: "D:/" + name })),
    tasks: [],
  });
  const form = mount(DiscoveryRegister, {
    global: { stubs: { DeckDialog: { template: "<div><slot/></div>" } } },
  });
  await flushPromises();
  expect(form.find("input").exists()).toBe(false);
  const folders = form.findAll(".entry");
  await folders[0].trigger("click");
  expect(form.get("input").element.value).toBe("a".repeat(59));
  await folders[1].trigger("click");
  expect(form.get("input").element.value).toBe(names[1]);
  expect(call.mock.calls.map(([op]) => op)).toEqual(["project_index"]);
  form.unmount();
});
