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
