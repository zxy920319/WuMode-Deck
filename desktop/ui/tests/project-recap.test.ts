// @vitest-environment jsdom
import {mount,flushPromises} from "@vue/test-utils";
import {it,expect,vi} from "vitest";
import ProjectRecap from "../src/ProjectRecap.vue";
const invoke=vi.hoisted(()=>vi.fn());vi.mock("@tauri-apps/api/core",()=>({invoke}));
it("shows a verified PR separately from deployment and forgets it on denial",async()=>{
 const url="https://github.com/demo/repo/pull/42";
 invoke.mockResolvedValueOnce({project:"p",repo:"demo/repo",branch:"main",checked:1,changes:[{pr:42,url,commit:"abc",tickets:[{id:"ticket",key:"T-1",units:[]}]}]}).mockRejectedValueOnce(Error());
 const w=mount(ProjectRecap,{props:{projectId:"p",trees:[{github:"other",head:"PRIVATE"}]}});
 expect(invoke).not.toHaveBeenCalled();await w.get("button").trigger("click");await flushPromises();
 expect(w.text()).not.toContain("PRIVATE");expect(w.text()).toContain("构建与运行未知");
 await w.findAll("button")[1].trigger("click");expect(w.emitted("open")).toEqual([[url]]);
 await w.get("button").trigger("click");await flushPromises();expect(w.text()).not.toContain("T-1");w.unmount();
});
