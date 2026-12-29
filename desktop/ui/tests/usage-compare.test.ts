// @vitest-environment jsdom
import { mount,flushPromises } from "@vue/test-utils";
import {it,expect,vi} from "vitest";
import UsageCompare from "../src/UsageCompare.vue";
const invoke=vi.hoisted(()=>vi.fn());
vi.mock("@tauri-apps/api/core",()=>({invoke}));
it("scopes a pair and clears results on refresh",async()=>{
 const items=["A","B"].map(ref=>({ref,projectId:"p",project:"repo",tickets:[ref],key:ref}));
 const data={scope:"s",items};
 const w=mount(UsageCompare,{props:{data,project:""}});
 const side={done:true,measured:1,members:["A"],agents:["codex"],models:["demo"],attempts:1,total:150,unassigned:0};
 invoke.mockResolvedValue({a:side,b:{...side,members:["B"],total:120},delta:30,percent:25});
 const menus=w.findAll("select");await menus[0].setValue("A");await menus[2].setValue("B");
 await w.get("button").trigger("click");await flushPromises();
 expect(w.text()).toContain("25.0%");
 expect(invoke).toHaveBeenCalledWith("token_meter",{request:expect.objectContaining({action:"compare",a:"A",b:"B",scope:"s"})});
 await w.setProps({data:{scope:"other",items:[]}});expect(w.text()).not.toContain("25.0%");w.unmount();
});

it("widens a comparison without rewriting the active filter or splitting shared records",async()=>{
  const items=["A","B","C"].map(ref=>({ref,projectId:"p",agent:"dsh",project:"repo",execution:"exec-"+ref,tickets:[ref],key:ref,meterState:ref==="C"?"shared":undefined}));
  const visibleRefs=["A"];
  const w=mount(UsageCompare,{props:{data:{scope:"s",items},project:"repo",executions:true,visibleRefs}});
  expect(w.text()).toContain("至少需要两项");
  await w.findAll("input")[1].setValue(true);
  expect(w.text()).not.toContain("至少需要两项");
  expect(w.text()).toContain("无法拆分");
  expect(w.findAll("select")[0].findAll("option")).toHaveLength(3);
  expect(w.findAll("select")[0].text()).toContain("dsh");
  expect(visibleRefs).toEqual(["A"]);
  w.unmount();
});
