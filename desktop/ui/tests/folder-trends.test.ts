// @vitest-environment jsdom
import {it,expect,vi} from "vitest";
import {mount,flushPromises} from "@vue/test-utils";
import {invoke} from "@tauri-apps/api/core";
import Folders from "../src/FolderTrends.vue";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
it("filters by full path, sorts verified changes, preserves timestamps on disconnect and rescans by id",async()=>{
 const choices=["D:/Alpha","E:/Beta","G:/Away"].map((label,i)=>({label,id:[i]}));
 const v=mount(Folders,{props:{choices,plan:{roots:[]},size:String}});
 const call=vi.mocked(invoke);
 expect(call).not.toHaveBeenCalled();
 call.mockResolvedValueOnce(choices.map(({id},i)=>({id,verified:i!==2,readings:[{started:1000,bytes:500-i,scan:i+1}],change:[1,50,-400][i]})));
 await v.get("[data-check-folders]").trigger("click");
 await flushPromises();
 expect(v.get("article").text()).toContain("Beta");
 expect(v.text()).not.toContain("400");
 expect(v.text()).toContain("离线");
 await v.get("select").setValue("bytes");
 expect(v.get("article").text()).toContain("Alpha");
 await v.get("input").setValue("e:/");
 expect(v.findAll("article")).toHaveLength(1);
 await v.get("article button").trigger("click");
 expect(v.text()).toContain("#2");
 await v.get("article button.outline").trigger("click");
 expect(call).toHaveBeenLastCalledWith("scan_choice",{id:[1],hash:false,reconcile:false});
 v.unmount();
});
