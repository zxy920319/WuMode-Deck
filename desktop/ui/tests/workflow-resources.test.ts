// @vitest-environment jsdom
import {it,expect,vi} from "vitest";
import {mount,flushPromises} from "@vue/test-utils";
import {ref} from "vue";
import {invoke} from "@tauri-apps/api/core";
import ModelReview from "../src/ModelReview.vue";
import {advise,headroom} from "../src/trial";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
it("requires fresh memory and comparable history even after a match",()=>{
 const review={id:1,rows:[{graph:1,node:1,downstream:[],matches:["a"]}],incomplete:false,hostGiB:4,gpuGiB:6};
 const sample={memory:8*2**30,vram:8*2**30,at:0,until:20};
 expect(headroom(-1,5)).toBeNull();
 expect(advise(undefined,1,review)).toBe("stale");
 expect(advise(sample,20,review)).toBe("stale");
 expect(advise({...sample,vram:null},1,review)).toBe("unknown");
 expect(advise(sample,1,{...review,gpuGiB:undefined})).toBe("history");
 expect(advise({...sample,memory:500},1,review)).toBe("tight");
 expect(advise(sample,1,{...review,incomplete:true})).toBe("dependencies");
 expect(advise(sample,1,review)).toBe("trial");
});
it("restores opted-in input after a scan and reuses only same-scan links on return",async()=>{
 const call=vi.mocked(invoke).mockResolvedValue([{graph:1,node:2,matches:[],downstream:[]}]);
 const v=mount({components:{ModelReview},setup:()=>({scan:ref(1),visible:ref(true)}),
   template:'<ModelReview v-if="visible" :key="scan" :id="scan" shortcuts :files="[]"/>'});
 await v.get("[data-keep-workflow]").setValue(true);
 await v.get("textarea").setValue("fixture");
 await v.get("[data-analyze]").trigger("click");
 await flushPromises();
 v.vm.scan=2;
 await flushPromises();
 expect(v.get("textarea").element.value).toBe("fixture");
 expect(v.find("li").exists()).toBe(false);
 await v.get("[data-analyze]").trigger("click");
 await flushPromises();
 v.vm.visible=false;await flushPromises();v.vm.visible=true;await flushPromises();
 expect(v.get("li").text()).toContain("未匹配");
 await v.get("[data-focus-art]").trigger("click");
 expect(call.mock.calls.map(([op])=>op)).toEqual(["model_review","model_review","focus_drawing_window"]);
 v.unmount();
});
