// @vitest-environment jsdom
import { invoke } from "@tauri-apps/api/core";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
import { mount, flushPromises } from "@vue/test-utils";
import { describe, it, expect, vi } from "vitest";
import OverviewSessions from "../src/OverviewSessions.vue";

const timestamp = 1_780_000_000;
it("links a measured session to the selected local record only", async () => {
  const item = {...create(1),usage:{meter:"b".repeat(64),start:timestamp-10,end:timestamp,groups:[{category:"修复",tokens:120}],input:100,output:20,total:120,cached:80,reasoning:5,model:"gpt-5",partial:false}};
  const w = mount(OverviewSessions,{props:{...props,focusRef:item.ref,data:{scope:"local",items:[item]}}});
  expect(w.text()).toContain("修复 120");
  expect(w.text()).toContain("查看逐轮用量");
  await w.get(".measure button").trigger("click");
  expect(w.emitted("meter")).toEqual([[item.usage.meter,item.ref]]);
  w.unmount();
});
const create = (i: number) => ({
  ref: "hub/" + i,
  project: i % 2 ? "example/app" : "example/cli",
  agent: i % 2 ? "codex" : "dsh",
  title: "等待答复",
  state: "waiting",
  device: i % 2 ? "laptop" : "pc",
  contact: timestamp - i,
  time: timestamp - 10 - i,
  source: "Hub",
  tickets: [],
  action: "等待用户答复",
  session: "s" + i,
});
const props = {
  data: {
    scope: "device",
    items: Array.from({ length: 25 }, (_, i) => create(i)),
  },
  project: "",
  focusRef: "",
  related: {},
};
it("keeps a reply across navigation and resolves only a matching newer event", async () => {
  const wait = {...create(1), waitingFor:"user", request:"a"};
  const items = [wait,{...wait, ref:"second"}, {...wait,ref:"third"}, create(2)];
  const v=mount(OverviewSessions,{props:{...props,data:{items}}});
  const summary=()=>v.get("[data-session-attention]").text();
  expect(summary()).toContain("等我回复 1 · 待审批 0 · 需回原工具核实 1");
  expect(v.findAll("[data-awaiting-reply]")).toHaveLength(1);
  await v.get(".summary").trigger("click");
  expect(summary()).toContain("等我回复 1");
  await v.setProps({data:{items:[...items,{...wait,ref:"new",time:wait.time+1,state:"running"}]}});
  expect(summary()).toContain("等我回复 0 · 待审批 0 · 需回原工具核实 1");
  expect(v.findAll(".summary")).toHaveLength(5);
  await v.setProps({data:{items:[create(2)],partial:true}});
  expect(summary()).toContain("等我回复 —");
  v.unmount();
});
it("filters by reply and project, including unlinked sessions, then clears on scope change",async()=>{
  const question={...create(1),project:"",turn:3,request:"abc",waitingFor:"user"};
  const items=[question, create(2)];
  const v=mount(OverviewSessions,{props:{...props,data:{scope:"a",items}}});
  await v.get("[data-session-project]").setValue(":unlinked");
  await v.get("[data-attention-filter]").setValue("reply");
  expect(v.findAll(".summary")).toHaveLength(1);
  await v.get(".summary").trigger("click");
  expect(v.get("[data-summary-only]").text()).toContain("问题正文");
  expect((v.get("[data-session-fallback]").element as HTMLInputElement).value).toBe("abc");
  await v.setProps({data:{scope:"b",items}});
  expect(v.findAll(".summary")).toHaveLength(2);
  expect(v.find("[data-session-fallback]").exists()).toBe(false);
  await v.get("[data-attention-filter]").setValue("check");
  expect(v.findAll(".summary")).toHaveLength(1);
  v.unmount();
});
describe("Recent sessions", () => {
  it("only sends the selected project and ticket to the authorized opener", async () => {
    const r = {
      ...create(1),
      board: true,
      projectId: "abc",
      tickets: ["def"],
      ticketLabels: ["DEMO-21"],
    };
    const v = mount(OverviewSessions, {
      props: { ...props, focusRef: r.ref, data: { scope: "a", items: [r] } },
    });
    const buttons = v.findAll(".board-links button");
    expect(buttons[1].text()).toBe("DEMO-21");
    for (const b of buttons) await b.trigger("click");
    expect(v.emitted("board")).toEqual([
      ["abc", ""],
      ["abc", "def"],
    ]);
    v.unmount();
  });
  it("filters by active scope and pages all data, including an off-screen child", async () => {
    const wrapper = mount(OverviewSessions, { props });
    expect(wrapper.findAll(".summary")).toHaveLength(5);
    await wrapper.get('[aria-label="会话条数"]').setValue("10");
    expect(wrapper.findAll(".summary")).toHaveLength(10);
    await wrapper.get('[aria-label="会话设备"]').setValue("pc");
    expect(wrapper.text()).toContain("0 / 13");
    await wrapper.get('[aria-label="会话 Agent"]').setValue("codex");
    expect(wrapper.text()).toContain("没有符合筛选");
    await wrapper.setProps({ focusRef: "hub/24" });
    expect(wrapper.findAll(".summary")).toHaveLength(5);
    expect(wrapper.text()).toContain("s24");
    expect(wrapper.text()).toContain("暂无已核实的工单");
    await wrapper.setProps({ project: "example/app" });
    expect(wrapper.text()).not.toContain("s24");
    expect(wrapper.text()).not.toContain("dsh");
    await wrapper.setProps({ data: { scope: "other", items: [] } });
    expect(wrapper.text()).not.toContain("example/app");
    expect(wrapper.text()).toContain("暂无可显示");
    wrapper.unmount();
  });
  it("shows measured zero separately from missing usage and links only matching commits", async () => {
    const first = {
      ...create(0),
      usage: {
        input: 0,
        output: 0,
        cached: null,
        reasoning: null,
        partial: true,
        model: "demo",
        groups: [],
        total: 0,
      },
      request: "request",
      key: "TASK-1",
      head: "abcd",
      branch: "branch",
      prUrl: "url",
    };
    const related = {
      trees: {
        items: [
          {
            id: "work",
            head: "other",
            branch: "branch",
            github: first.project,
          },
        ],
      },
      pulls: { items: [{ id: "pull", url: first.prUrl, head: first.head }] },
    };
    const wrapper = mount(OverviewSessions, {
      props: { ...props, data: { items: [first, create(1)] }, related },
    });
    expect(wrapper.text()).toContain("0 Token");
    expect(wrapper.text()).toContain("1 / 2");
    expect(wrapper.text()).toContain("用量未知");
    await wrapper.get(".summary").trigger("click");
    expect(wrapper.text()).toContain("部分计量");
    expect(wrapper.text()).not.toContain("查看工作树");
    expect(wrapper.emitted("task")).toBeUndefined();
    await wrapper.findAll(".actions button")[0].trigger("click");
    expect(wrapper.emitted("task")).toEqual([["request"]]);
    await wrapper.findAll(".actions button")[1].trigger("click");
    expect(wrapper.emitted("jump")).toEqual([["pulls", "pull"]]);
    wrapper.unmount();
  });
  it("expires transient activity in place without relaunching a session", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(timestamp * 1000);
    try {
      const wrapper = mount(OverviewSessions, {
        props: {
          ...props,
          data: { items: [{ ...create(0), expiry: timestamp + 1 }] },
        },
      });
      expect(wrapper.text()).toContain("等待答复");
      await vi.advanceTimersByTimeAsync(2000);
      expect(wrapper.text()).toContain("状态过期");
      expect(wrapper.emitted("task")).toBeUndefined();
      wrapper.unmount();
    } finally {
      vi.useRealTimers();
    }
  });
});

it("revalidates only the exact waiting target and never opens deferred, observed or pending items",async()=>{
  const item = {...create(1), request:"request"};
  const decision = {source:"hub",token:"one",targets:[{ref:item.ref,request:item.request,id:"exact"}],later:0,expiry:Date.now()/1000+120};
  const data = {items:[item],decisions:[decision]};
  const w = mount(OverviewSessions,{props:{...props,focusRef:item.ref,data}});
  vi.mocked(invoke).mockRejectedValueOnce(Error());
  await w.get(".wait-action button").trigger("click");
  await flushPromises();
  expect(invoke).toHaveBeenCalledWith("decision_open",{source:"hub",token:"one",target:"exact"});
  expect(w.emitted("refreshHandoff")).toHaveLength(1);
  for(const [sample,message] of [
    [{...data,decisions:[{...decision,later:decision.expiry}]},"已暂缓"],
    [{...data,decisions:[]},"仅观察到等待"],
    [{...data,items:[{...item,pendingReceipt:true}]},"回执待核对"],
    [{...data,items:[{...item,expiry:1}]},"等待已过期"],
  ] as const){
    await w.setProps({data:sample});
    expect(w.find(".wait-action button").exists()).toBe(false);
    expect(w.text()).toContain(message);
  }
  w.unmount();
});

it("never offers a run control for an unbound local observation",async()=>{
  const item={...create(0),state:"unknown",source:"外部观察",observation:"b".repeat(64),session:undefined,project:"",action:"查看授权计量，不控制原工具"};
  const v=mount(OverviewSessions,{props:{...props,focusRef:item.ref,data:{items:[item]}}});
  expect(v.get(".summary").text()).toContain("外部观察");
  expect(v.find(".handoff").exists()).toBe(false);
  await v.findAll("button").find(b=>b.text()==="查看逐轮用量")!.trigger("click");
  expect(v.emitted("meter")).toEqual([[item.observation,item.ref]]);
  expect(v.emitted("task")).toBeUndefined();
  v.unmount();
});

it("drills through a verified repeat while retaining the originating session filter",async()=>{
  const meter="a".repeat(64);
  const events=[{turn:1,id:"first",result:"failed"},{turn:2,id:"last",result:"ok"}];
  const repeats={turns:2,testTurns:2,tokens:120,sequences:[{events,kind:"test",recovered:true}]};
  const item={...create(1),usage:{meter,total:120,input:100,output:20,cached:80,reasoning:5,model:"demo",partial:false,groups:[],evidence:{repeats}}};
  const w=mount(OverviewSessions,{props:{...props,data:{scope:"local",items:[item,create(2)]}}});
  await w.get('[aria-label="会话 Agent"]').setValue("codex");
  await w.get(".summary").trigger("click");
  await w.findAll('[data-ux="repeat"] button')[1].trigger("click");
  expect(w.emitted("meter")).toEqual([[meter,item.ref,["last"]]]);
  expect(w.findAll(".summary")).toHaveLength(1);
  w.unmount();
});
