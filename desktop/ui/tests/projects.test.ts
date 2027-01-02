// @vitest-environment jsdom
import { it, expect, vi } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { invoke } from "@tauri-apps/api/core";
import Projects from "../src/Projects.vue";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
it("binds searches to a registered revision rather than an editable directory", async () => {
  const base = {
    items: [{ id: [2], version: 4, name: "alpha", root: [1] }],
    choices: [{ id: [1], label: "sample" }],
  };
  const call = vi
    .mocked(invoke)
    .mockResolvedValueOnce(base)
    .mockResolvedValueOnce({
      ...base,
      page: {
        device: "fixture",
        files: [{ path: "test.txt", bytes: 1 }],
        folders: [],
      },
    });
  const v = mount(Projects, { props: { scan: 12 } });
  await v.get("button").trigger("click");
  await flushPromises();
  await v
    .findAll("button")
    .find((x) => x.text().includes("alpha"))!
    .trigger("click");
  await v.get("[data-query]").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("test.txt");
  expect(call.mock.calls[1][1]).toEqual({
    action: {
      kind: "search",
      query: {
        rev: { id: [2], version: 4 },
        scan: 12,
        offset: 0,
        filter: "",
        duplicates: false,
        folders: false,
      },
    },
  });
  await v.findAll("input")[1].setValue("x");
  expect(v.text()).not.toContain("test.txt");
});
it("separates same-name registrations and prevents queries on unsaved changes", async () => {
  const base = {
    items: [1, 2].map((n) => ({
      id: [n],
      version: 1,
      name: "same",
      root: [n],
    })),
    choices: [1, 2].map((n) => ({ id: [n], label: String(n) })),
  };
  const call = vi.mocked(invoke).mockReset().mockResolvedValue(base);
  const v = mount(Projects, { props: { scan: 12 } });
  await v.get("button").trigger("click");
  await flushPromises();
  const btns = v.findAll("button").filter((x) => x.text().includes("same"));
  expect(btns[0].text()).not.toEqual(btns[1].text());
  await btns[1].trigger("click");
  await v.get("[data-query]").trigger("click");
  await flushPromises();
  expect(call.mock.calls[1][1]).toMatchObject({
    action: { query: { rev: { id: [2], version: 1 } } },
  });
  await v.get("input").setValue("rename");
  expect(v.find("[data-query]").exists()).toBe(false);
  v.unmount();
});

it("allows archiving a disconnected project, rebinding and scanning after save", async () => {
  const project = { name: "sample", root: [1], id: [3], version: 1 };
  const choices = [{ id: [2], label: "new root" }];
  const call = vi
    .mocked(invoke)
    .mockReset()
    .mockResolvedValueOnce({ items: [project], choices: [] })
    .mockResolvedValueOnce({items:[project],choices,picked:[2]})
    .mockResolvedValueOnce({
      items: [{ ...project, root: [2], version: 2 }],
      choices,
    })
    .mockResolvedValueOnce(true);
  const v = mount(Projects, { props: { scan: 7 } });
  const click = async (text: string) => {
    await v
      .findAll("button")
      .find((b) => b.text().includes(text))!
      .trigger("click");
    await flushPromises();
  };
  await click("刷新");
  await click("sample");
  expect(v.text()).toContain("改绑");
  expect(v.find("[data-query]").exists()).toBe(false);
  expect(
    v.findAll("button").find((b) => b.text() === "归档")!.element.disabled,
  ).toBe(false);
  await click("添加目录");
  await click("保存并扫描");
  expect(call).toHaveBeenLastCalledWith("scan_choice", {
    id: [2],
    hash: false,
    reconcile: false,
  });
  expect(v.emitted("refresh")).toHaveLength(1);
  v.unmount();
});
it.each([true, false])(
  "binds duplicate review to a matching project, digest=%s",
  async (content) => {
    const items = [{ name: "sample", root: [1], id: [3], version: 1 }],
      choices = [{ id: [1], label: "root" }];
    const call = vi
      .mocked(invoke)
      .mockReset()
      .mockResolvedValueOnce({ items, choices })
      .mockResolvedValueOnce({
        items,
        choices,
        page: { files: [], folders: [] },
      });
    const v = mount(Projects, { props: { scan: 7, content } });
    await v.get("button").trigger("click");
    await flushPromises();
    await v
      .findAll("button")
      .find((b) => b.text().includes("sample"))!
      .trigger("click");
    await v.findAll("select")[1].setValue("duplicates");
    await v.get("[data-query]").trigger("click");
    await flushPromises();
    expect(call.mock.calls[1][1]).toMatchObject({
      action: { query: { duplicates: content, scan: 7 } },
    });
    expect(v.text()).toContain(content ? "没有匹配项" : "单独授权");
    expect(call).toHaveBeenCalledTimes(2);
    v.unmount();
  },
);

it("registers without an inventory and explains duplicate selections",async()=>{
  const base={items:[],choices:[{id:[2],label:"D:/Studio"}]};
  const call=vi.mocked(invoke).mockReset().mockResolvedValueOnce(base)
    .mockRejectedValueOnce("已取消选择，未登记项目。").mockResolvedValueOnce({...base,picked:[2]})
    .mockResolvedValueOnce({...base,items:[{id:[5],name:"Studio",root:[2],version:1}]});
  const v=mount(Projects,{props:{scan:null}});
  await v.vm.registerProject();
  const click=async (label:string)=>{
    await v.findAll("button").find(b=>b.text().includes(label))!.trigger("click");
    await flushPromises();
  };
  await click("添加目录");
  expect(v.text()).toContain("已取消选择");
  await click("添加目录");
  expect(v.text()).toContain("不会重复保存");
  await click("保存登记为本机项目");
  expect(call.mock.calls.map(([op,a]:any)=>[op,a.action.kind])).toEqual(
    ["list","pick","pick","register"].map(kind=>["project_index",kind]));
  expect(call.mock.calls.at(-1)?.[1]).toMatchObject({action:{name:"Studio",root:[2]}});
  v.unmount();
});

import { evidence, folderProjects } from "../src/folderProjects";
it("keeps drive, nested repo and worktree identities and uses the closest confirmed root",async()=>{
  const owners=[{id:[1],label:"C:\\Dev"},{id:[2],label:"D:\\Dev"},{id:[3],label:"D:\\Dev\\Kit"}];
  const groups=["C:\\Dev\\Kit","D:\\Dev\\Kit","D:\\Dev\\Kit\\Child","D:\\Dev\\Second","D:\\Developer\\Other","D:\\Dev\\KIT","C:\\Dev\\trees\\Kit"].map((path,index)=>({
    path,index,kind:"projects",bytes:1,marker:index===6?"Git 工作树或子模块":index===5?"项目标记":"Git 仓库"
  }));
  const hits=folderProjects(owners,groups,8);
  expect(hits.map(h=>h.owner.id[0])).toEqual([1,3,3,2,1]);
  expect(hits[1].index).toBe(1);
  expect(hits.at(-1)?.marker).toContain("工作树");
  expect(folderProjects(owners.slice(0,1),groups,8)).toHaveLength(2);
  const base={items:[{id:[9],version:4,name:"My Kit",location:hits[0].path,root:[7]}],choices:owners};
  const call=vi.mocked(invoke).mockReset().mockResolvedValue(base);
  const v=mount(Projects,{props:{scan:8,hits}});
  await v.get("button").trigger("click"); await flushPromises();
  expect(v.findAll(".discovered-row")).toHaveLength(5);
  expect(v.findAll("[data-register-hit]")).toHaveLength(4);
  expect(call).toHaveBeenCalledTimes(1);
  v.vm.showIndex("3"); await flushPromises();
  expect(v.findAll(".discovered-row")).toHaveLength(2);
  await v.get("[data-register-hit]").trigger("click"); await flushPromises();
  expect(call).toHaveBeenLastCalledWith("project_index",{action:{kind:"discovered",position:1,scan:8,owner:[3],name:"Kit"}});
  await v.setProps({stale:true});
  expect(v.get("[data-register-hit]").attributes("disabled")).toBeDefined();
  await v.setProps({hits:[]});
  expect(v.findAll(".discovered-row")).toHaveLength(0);
  expect(v.text()).toContain("My Kit");
  v.unmount();
});
it("never assigns drive growth to a child or claims absence from partial or offline data",()=>{
  const scan={id:2,ranges:["D:\\"],status:"complete",available:true,change:{delta:20}} as any;
  expect(evidence("D:\\Projects",[scan],2)).toMatchObject({complete:true,delta:undefined});
  expect(evidence("D:\\Projects",[{...scan,status:"partial"}],2).complete).toBe(false);
  expect(evidence("D:\\Projects",[{...scan,available:false}],2).offline).toBe(true);
  expect(evidence("D:\\Projects",[{...scan,ranges:["D:\\Projects"]}],2).delta).toBe(20);
});
