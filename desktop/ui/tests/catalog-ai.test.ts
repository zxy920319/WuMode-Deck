// @vitest-environment jsdom
import { mount, flushPromises } from "@vue/test-utils";
import { vi, it, expect, beforeEach, afterEach } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import Catalog from "../src/ScanCatalog.vue";
const call = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: call, Channel: class {} }));
const kinds = [
  "projects",
  "models",
  "agents",
  "skills",
  "mcp",
  "plugins",
  "folders",
  "cache",
];
const labels = [
  "项目与工作树",
  "模型与绘画",
  "Agents",
  "Skills",
  "MCP",
  "插件",
  "目录与小文件",
  "开发工具缓存",
];
beforeEach(() => {
  setActivePinia(createPinia());
  Object.assign(HTMLDialogElement.prototype, {
    showModal: vi.fn(),
    close: vi.fn(),
  });
  call.mockReset().mockImplementation(async (op: string) => {
    if (op === "discover")
      return {
        groups: kinds.map((kind) => ({
          kind,
          path: "D:\\private\\" + kind,
          relative: kind,
          marker: "项目标记",
          files: 1,
          bytes: 15,
          models: 0,
          small: 0,
          flows: 0,
        })),
        omitted: 0,
      };
    if (op === "space_panel")
      return { choices: [{ id: "local", label: "本机模型", destination:"回环服务，可能转发", preferred:true }], cached: null };
    if (op === "explain_space")
      return { answer: { decision: "本机解释" }, model: "test", generated: 1 };
    if (op === "read_docker")
      return [
        9,
        {
          rows: [
            {
              kind: "image",
              name: "test",
              id: "12345",
              size: "42",
              state: "stopped",
            },
          ],
          totals: [],
        },
      ];
  });
});
afterEach(() => vi.restoreAllMocks());
it.each(labels)(
  "reviews a selected %s item via the native catalog",
  async (label) => {
    const v = mount(Catalog, { props: { id: 3, size: String } });
    await flushPromises();
    await v
      .findAll("nav button")
      .find((b) => b.text() === label)!
      .trigger("click");
    const icon = v.get('.group button[title="这是什么"]');
    await icon.trigger("click");
    await flushPromises();
    expect(call).toHaveBeenCalledWith("explain_space", {
      id: 3,
      path: ":group:" + labels.indexOf(label),
      folder: true,
      choice: "local",
    });
    expect(v.text()).toContain("本机解释");
    expect(JSON.stringify(call.mock.calls)).not.toContain("private");
    v.unmount();
  },
);
it("uses the current Docker snapshot without triggering a Docker action", async () => {
  const v = mount(Catalog, { props: { id: 3, size: String } });
  await flushPromises();
  await v
    .findAll("nav button")
    .find((b) => b.text() === "Docker")!
    .trigger("click");
  await v.get("[data-docker]").trigger("click");
  await flushPromises();
  await v.get('td button[title="这是什么"]').trigger("click");
  await flushPromises();
  expect(call).toHaveBeenCalledWith(
    "explain_space",
    expect.objectContaining({ path: ":docker:9:0" }),
  );
  expect(call).not.toHaveBeenCalledWith("docker_action", expect.anything());
  v.unmount();
});

import RegisteredTrees from "../src/RegisteredTrees.vue";
it("reuses the current scan across remounts but reloads another scan",async()=>{
 const mountAt=(id:number)=>mount(Catalog,{props:{id,size:String}});
 const a=mountAt(7);
 a.unmount();
 const b=mountAt(7);
 await flushPromises();
 expect(call.mock.calls.filter(([op])=>op==="discover")).toHaveLength(1);
 await b.setProps({id:9});
 await flushPromises();
 expect(call.mock.calls.filter(([op])=>op==="discover")).toHaveLength(2);
 b.unmount();
});
it("allows manual selection of unmerged linked trees, preserves cancelled selections and opens separately",async()=>{
 const fact={merged:true,head:"tip",time:Math.floor(Date.now()/1000)-3*86400};
 const items=[["D:/root","main",false,fact],["D:/old","topic",false,fact],["D:/locked","x",true,fact],["D:/new","new",false,{...fact,merged:false}]];
 const v=mount(RegisteredTrees,{props:{items,size:String,catalog:[3,0]}});
 expect(v.text()).toContain("3 天前");
 expect(v.findAll("input[type=checkbox]")).toHaveLength(2);
 const press=async(label:string)=>v.findAll("button").find(b=>b.text().includes(label))!.trigger("click");
 await press("打开文件夹");
 expect(call.mock.calls[0][1].request.action).toBe("open");
 await press("只选已合并");
 expect(v.findAll("input:checked")).toHaveLength(1);
 await press("取消选择");
 await press("全选本批");
 expect(v.findAll("input:checked")).toHaveLength(2);
 await v.findAll("input[type=checkbox]")[1].setValue(false);
 call.mockResolvedValueOnce(null);
 await press("永久删除所选");
 await flushPromises();
 expect(call.mock.calls[1][1].request.rows).toEqual([["D:/old","topic","tip"]]);
 expect((v.get("input[type=checkbox]").element as HTMLInputElement).checked).toBe(true);
 expect(v.text()).toContain("已取消");
 call.mockResolvedValueOnce(["D:/old"]);
 await press("永久删除所选");
 await flushPromises();
 expect(v.text()).toContain("已删除 1 个工作树");
 expect(v.text()).not.toContain("D:/old");
 expect(v.text()).toContain("D:/locked");
 v.unmount();
});

it("selects only confirmed stale records in one request beyond the worktree limit",async()=>{
 const fact={merged:false,head:"tip"};
 const items=[["D:/root","main",false,fact,true,false],["D:/offline","offline",false,fact,false,false],["D:/locked","locked",true,fact,false,true],...Array.from({length:24},(_,i)=>["D:/gone"+i,"gone"+i,false,fact,false,true])];
 const v=mount(RegisteredTrees,{props:{items,size:String,catalog:[3,0]}});
 const press=async(label:string)=>v.findAll("button").find(b=>b.text().includes(label))!.trigger("click");
 await press("失效登记");await press("全选失效登记");
 expect(v.findAll("input:checked")).toHaveLength(24);
 call.mockResolvedValueOnce(items.slice(3).map(r=>r[0]));
 await press("清理所选登记");await flushPromises();
 expect(call.mock.calls).toHaveLength(1);
 expect(call.mock.calls[0][1].request).toMatchObject({action:"retire",rows:items.slice(3).map(r=>[r[0],r[1],"tip"])});
 expect(v.text()).toContain("已清理 24 条");
 await press("暂不可用"); expect(v.text()).toContain("D:/offline");expect(v.text()).toContain("D:/locked");
 v.unmount();
});
it("reports partial deletion and keeps failed rows selected",async()=>{
 const fact={merged:true,head:"tip"};
 const v=mount(RegisteredTrees,{props:{items:["main","ok","busy"].map(b=>["D:/"+b,b,false,fact,true]),size:String,catalog:[3,0]}});
 await v.get(".select").trigger("click");
 call.mockResolvedValueOnce({done:["D:/ok"],failures:[["D:/busy","文件占用"]]});
 await v.get(".submit").trigger("click");await flushPromises();
 expect(v.text()).toContain("另有 1 项未完成");expect(v.text()).toContain("文件占用");
 expect(v.findAll("input:checked")).toHaveLength(1);
 v.unmount();
});

it("keeps Agent statistics and cache checks only on their own tabs",async()=>{
  const v=mount(Catalog,{props:{id:3,size:String}});
  await flushPromises();
  const open=async(label:string)=>{
    await v.findAll("nav.catalog button").find(b=>b.text()===label)!.trigger("click");
    await flushPromises();
  };
  try{
    await open("Skills");
    expect(v.find(".live-agent").exists()).toBe(false);
    await open("Agents");
    call.mockResolvedValueOnce([{name:"agent-only",files:1,sessions:1,skills:0,plugins:0,configs:0,bytes:13}]);
    await v.get(".live-agent button").trigger("click");
    await flushPromises();
    expect(v.text()).toContain("agent-only");
    await open("开发工具缓存");
    call.mockResolvedValueOnce({files:37,bytes:42,tool_found:true});
    await v.findAll(".tools-list button").find(b=>b.text()==="核对缓存")!.trigger("click");
    await flushPromises();
    expect(v.text()).toContain("37 个文件");
    for(const label of ["Skills","MCP","插件","目录与小文件","模型与绘画","项目与工作树","Docker","空间地图"]){
      await open(label);
      expect(v.find(".live-agent").exists()).toBe(false);
      expect(v.find(".tools-list").exists()).toBe(false);
      expect(v.text()).not.toContain("agent-only");
    }
    await open("Agents");
    expect(v.text()).toContain("agent-only");
    await open("开发工具缓存");
    expect(v.text()).toContain("37 个文件");
    for(const cmd of ["agent_usage","cache_preview"]) expect(call.mock.calls.filter(([op])=>op===cmd)).toHaveLength(1);
  }finally{v.unmount();}
});

it("retries classification alone, preserves the folder and opens authorized sessions", async () => {
  call.mockRejectedValueOnce("index unavailable");
  const { useInventory } = await import("../src/inventory");
  useInventory().mapDirs = ["Models"];
  const v = mount(Catalog, {props:{ id:4, size:String }});
  await flushPromises();
  expect(v.text()).toContain("目录分类未读出");
  await v.get(".category-warning button").trigger("click");
  await flushPromises();
  expect(call.mock.calls.map(([op]) => op)).toEqual(["discover", "discover"]);
  expect(v.find(".category-warning").exists()).toBe(false);
  const event = vi.fn();
  window.addEventListener("deck-go",event,{once:true});
  expect(v.find(".catalog details").exists()).toBe(false);
  await v.findAll(".catalog button").find(b=>b.text()==="Agents")!.trigger("click");
  expect(v.get("[data-category=agents]").attributes("aria-pressed")).toBe("true");
  await v.get(".live-agent .inv-link").trigger("click");
  expect(event.mock.calls[0][0].detail).toBe("sessions");
  expect(useInventory().mapDirs).toEqual(["Models"]);
  v.unmount();
});

it("keeps per-tab filters and separates same-name folders on two drives", async () => {
  const { useInventory } = await import("../src/inventory");
  const store = useInventory();
  store.history = [{id:15, status:"complete", ranges:["C盘 · C:\\", "D盘 · D:\\"]} as any];
  const groups = ["C","D"].map(drive=>({
    kind:"skills", marker:"Skill", path:drive+":\\Tools\\"+drive+"-skill",
    bytes:20, files:1, small:1, models:0, flows:0
  }));
  call.mockResolvedValueOnce({groups,omitted:0,problems:[["C:\\Tools\\restricted","拒绝访问"]]});
  const v=mount(Catalog,{props:{id:15,size:String}});
  try {
    await flushPromises();
    expect(v.findAll(".catalog button")).toHaveLength(10);
    store.mapDirs=["C盘","Tools"];
    await v.get("[data-category=skills]").trigger("click");
    expect(v.text()).toContain("C-skill");
    expect(v.text()).not.toContain("D-skill");
    expect(v.text()).toContain("拒绝访问");
    await v.get('.tools input[type=search]').setValue("C-skill");
    await v.get("[data-category=mcp]").trigger("click");
    expect(v.text()).toContain("另有位置未能检查");
    store.mapDirs=["D盘","Tools"];
    await v.get("[data-category=skills]").trigger("click");
    expect(v.get<HTMLInputElement>('.tools input[type=search]').element.value).toBe("C-skill");
    expect(v.text()).toContain("当前范围没有匹配项");
    await v.get('.tools input[type=search]').setValue("");
    expect(v.text()).toContain("D-skill");
    expect(v.text()).not.toContain("C-skill");
    expect(call.mock.calls.filter(([op])=>op==="discover")).toHaveLength(1);
    expect(call.mock.calls.some(([op])=>["scan_disks","agent_usage","scan_suggestions"].includes(op))).toBe(false);
  } finally {v.unmount()}
});
