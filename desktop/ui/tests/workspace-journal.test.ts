// @vitest-environment jsdom
import { mount, flushPromises } from "@vue/test-utils";
import { it, expect, vi, beforeEach, afterEach } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import WorkspaceOverview from "../src/WorkspaceOverview.vue";
import {
  journal,
  since,
  maskFor,
  type Snapshot,
} from "../src/workspaceJournal";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const call = vi.mocked(invoke);
const now = new Date(2026, 1, 1, 1, 0, 0);
const time = now.getTime() / 1000;
const snapshot = (n = 1): Snapshot => ({
  scope: "test",
  fetchedAt: time,
  items: [{ id: "one", project: "example/app", branch: "release" }],
  partial: false,
  events: Array.from({ length: n }, (_, i) => ({
    id: String(i),
    token: String(i).padStart(64, "0"),
    ref: "one",
    project: "example/app",
    time: time - i * 60,
    actor: "未知",
    title: "work " + i,
    seen: 0,
  })),
});
beforeEach(() => {
  call.mockReset();
  vi.spyOn(document, "hasFocus").mockReturnValue(true);
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  vi.useRealTimers();
});
it("uses calendar days, filters independently and retains concurrent events unless full commit identity matches", () => {
  const trees = snapshot(3);
  trees.events[1].time = time;
  trees.events[0].seen = maskFor("", "");
  trees.events[2].time = since("day", now) - 1;
  const sessions = snapshot();
  sessions.events[0].device = "work";
  expect(journal({ trees }, "", "", "new", now)).toHaveLength(2);
  expect(journal({ trees }, "example/app", "", "new", now)).toHaveLength(3);
  expect(journal({ trees, sessions }, "", "work", "day", now)).toHaveLength(1);
  expect(journal({ trees, sessions }, "", "", "day", now)).toHaveLength(3);
  sessions.events[0].commit = trees.events[0].commit = "b".repeat(40);
  const merged = journal({ trees, sessions }, "", "", "week", now);
  expect(merged).toHaveLength(3);
  expect(merged.find((e) => e.commit)?.origins).toEqual(["sessions", "trees"]);
  expect(since("month", now)).toBe(new Date(2026, 0, 3).getTime() / 1000);
});
it("requires explicit remote reads and rejects late responses after hiding", async () => {
  let finish!: (s: Snapshot) => void;
  call.mockImplementation(async (_, args: any) => {
    if (args.source === "trees") return snapshot();
    if (args.source === "pulls")
      return new Promise<Snapshot>((r) => (finish = r));
    throw "授权不可用";
  });
  const v = mount(WorkspaceOverview, { props: { active: true } });
  await flushPromises();
  expect(v.text()).toContain("授权不可用");
  expect(v.text()).toContain("work 0");
  expect(call).toHaveBeenCalledTimes(3);
  await v
    .findAll("button")
    .find((b) => b.text().includes("读取 GitHub"))!
    .trigger("click");
  expect(call).toHaveBeenCalledWith("workspace_read", { source: "pulls" });
  await v.setProps({ active: false });
  const secret = snapshot();
  secret.events[0].title = "old account";
  finish(secret);
  await flushPromises();
  expect(v.text()).not.toContain("old account");
  expect(v.text()).toContain("work 0");
  await v.setProps({active:true});
  await flushPromises();
  expect(call.mock.calls.filter(([cmd,args])=>cmd==="workspace_read" && (args as any).source==="trees")).toHaveLength(1);
  v.unmount();
});
it("marks only rendered foreground rows and never marks a failed or background page", async () => {
  vi.useFakeTimers();
  let observe!: (entries: any[]) => void;
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      constructor(cb: any) {
        observe = cb;
      }
      observe() {}
      disconnect() {}
    },
  );
  call.mockImplementation(async (_, args: any) =>
    args?.source === "trees" ? snapshot(20) : null,
  );
  const v = mount(WorkspaceOverview, { props: { active: true } });
  await flushPromises();
  expect(v.findAll("[data-entry]")).toHaveLength(8);
  const entry = v.get('[data-entry="1"]');
  const show = () => observe([{ target: entry.element, intersectionRatio: 1 }]);
  show();
  vi.mocked(document.hasFocus).mockReturnValue(false);
  await vi.advanceTimersByTimeAsync(500);
  expect(call).toHaveBeenCalledTimes(3);
  vi.mocked(document.hasFocus).mockReturnValue(true);
  show();
  await vi.advanceTimersByTimeAsync(500);
  expect(call).toHaveBeenCalledWith("workspace_viewed", {
    mask: 1,
    tokens: ["1".padStart(64, "0")],
  });
  expect(call).toHaveBeenCalledTimes(4);
  v.unmount();
});

it("reorders, resizes and hides panels without acknowledging a hidden journal", async () => {
  let layout: any;
  call.mockImplementation(async (op, args: any) => {
    if (op === "workspace_layout") return layout = args.update || layout;
    if (op === "workspace_read") return snapshot();
  });
  const create = () => mount(WorkspaceOverview, {props:{active:true}});
  let v = create();
  const edit = async () => {
    expect(v.find(".ws-option").exists()).toBe(false);
    await v.get(".ws-options button").trigger("click");
    await v.get(".ws-option").trigger("click");
  };
  await flushPromises();
  await edit();
  await v.get('[data-tile="journal"]').setValue(false);
  await v.get('[data-tile="decisions"]').setValue(false);
  const row = v.findAll(".ws-layout > div")[2];
  await row.findAll("input")[1].setValue(true);
  await row.findAll("button")[1].trigger("click");
  await v.get("form").trigger("submit"); await flushPromises();
  v.unmount(); v = create(); await flushPromises();
  expect(v.find(".ws-feed").exists()).toBe(false);
  expect(v.get(".ws-grid").findAll(".ws-preview")[1].classes()).toContain("ws-full");
  expect(v.text()).toContain("待处理事项");
  expect(call.mock.calls.some(([op]) => op === "workspace_viewed")).toBe(false);
  await edit(); await v.get(".ws-layout > div:last-child button").trigger("click");
  await v.get("form").trigger("submit"); await flushPromises();
  expect(v.get(".ws-feed").exists()).toBe(true);
  v.unmount();
});

it("switches 70 project scopes without rescanning or inferring Hub links from a duplicate name",async()=>{
  const registrations=Array.from({length:70},(_,n)=>({key:"local:"+n,tree:String(n),name:"same",root:[n],path:"D:/"+n}));
  const items=registrations.map((r,n)=>({id:r.tree,main:true,path:r.path,project:"same",repoId:String(n),branch:"test-"+n}));
  call.mockImplementation(async(_,args:any)=>{
    if(args.source==="trees") return {...snapshot(0),registrations,items};
    throw "未读取";
  });
  const w=mount(WorkspaceOverview,{props:{active:true}});
  await flushPromises();
  const select=w.get(".ws-actions select");
  const calls=call.mock.calls.length;
  for(const n of [0,53,69,4]){
    await select.setValue("local:"+n);
    expect(w.get(".project-overview").text()).toContain("D:/"+n);
    expect(w.get(".project-overview").findAll("button[title]")).toHaveLength(1);
    expect(w.get(".project-overview").text()).not.toContain("查看 PR");
  }
  await select.setValue("");
  expect(w.find(".project-overview").exists()).toBe(false);
  expect(call).toHaveBeenCalledTimes(calls);
  w.unmount();
});

it("opens only an exact current request and clears the previous session when authorization changes",async()=>{
  const items=["req-1","req-10"].map(request=>({request,ref:"local/"+request,agent:"codex",device:"local",project:"app",tickets:[],state:"unknown",contact:time,time,source:"本机",title:request}));
  call.mockImplementation(async(_,args:any)=>args?.source==="sessions"?{...snapshot(0),items}:snapshot(0));
  const w=mount(WorkspaceOverview,{props:{active:true}});
  await flushPromises();
  await w.vm.locateSession("req-1");
  await flushPromises();
  expect(w.get(".session.expanded").text()).toContain("req-1");
  expect(w.get(".session.expanded").text()).not.toContain("req-10");
  call.mockRejectedValue(Error());
  await w.vm.locateSession("req-1");
  expect(w.find(".session.expanded").exists()).toBe(false);
  expect(w.text()).not.toContain("req-1");
  w.unmount();
});
