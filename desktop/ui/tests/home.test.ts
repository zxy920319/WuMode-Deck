// @vitest-environment jsdom
import {it, expect, vi} from "vitest";
import {mount,flushPromises} from "@vue/test-utils";
import {initialPage, startKey} from "../src/startPage";
import WorkspaceOverview from "../src/WorkspaceOverview.vue";
vi.mock("@tauri-apps/api/core",()=>({Channel: class {},invoke:vi.fn(async(cmd:string,args:any)=>{
 if(cmd==="workspace_read")return {scope:"local",items:[],events:[],decisions:[],fetchedAt:123};
 if(cmd==="workspace_layout" && args.update)return args.update;
})}));
it("starts on Home, preserves a supported start choice and rejects unknown targets",()=>{
 localStorage.removeItem(startKey);
 expect(initialPage()).toBe("home");
 localStorage.setItem(startKey,"files");expect(initialPage()).toBe("files");
 localStorage.setItem(startKey,"edits");expect(initialPage()).toBe("home");
 localStorage.removeItem(startKey);
});
it("offers local actions, retains layout drafts and never covers other pages",async()=>{
 const v=mount(WorkspaceOverview,{props:{active:true,embedded:true},attachTo:document.body});
 await flushPromises();
 expect(v.findAll("[data-quick]")).toHaveLength(5);
 await v.get('[data-quick="projects"]').trigger("click");
 expect(v.emitted("open")?.[0]).toEqual(["projects"]);
 await v.get(".ws-options button").trigger("click");
 await v.get(".ws-option").trigger("click");
 await v.get('[data-tile="trees"]').setValue(false);
 window.dispatchEvent(new KeyboardEvent("keydown",{key:"Escape"}));
 await flushPromises();
 expect(v.find(".ws-layout").exists()).toBe(false);
 expect(v.get("[data-layout-draft]").text()).toContain("未保存");
 await v.findAll("button").find(b=>b.text()==="继续编辑布局")!.trigger("click");
 expect((v.get('[data-tile="trees"]').element as HTMLInputElement).checked).toBe(false);
 await v.setProps({active:false});
 expect(v.find(".ws-layout").exists()).toBe(false);
 v.unmount();
});
