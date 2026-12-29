// @vitest-environment jsdom
import {mount} from "@vue/test-utils";
import {defineComponent,ref} from "vue";
import {invoke} from "@tauri-apps/api/core";
import {accessible,features,independent} from "../src/catalogue";
import {useNavigation,featureId} from "../src/deckNavigation";
import { describe,expect,it,vi } from "vitest";
import { destination,workspacePages,mainPages,reveal } from "../src/deckNavigation";
describe("Deck destinations",()=>{
  it("only routes known pages and bounded locator values",()=>{
    for(const page of [...workspacePages,...mainPages]) expect(destination(page)?.page).toBe(page);
    for(const page of ["edits","relocation","clean","run","__proto__"]) expect(destination({page})).toBeUndefined();
    expect(destination({page:"new-task",projectRoot:[0],execute:true})).toEqual({page:"new-task"});
    expect(destination({page:"trees",project:"A",id:"X".repeat(513)})).toEqual({page:"trees",project:"A"});
  });
  it("expands and focuses without executing controls",async()=>{
    document.body.innerHTML='<details><details data-ux="workflow"><summary>Help</summary><button>Execute</button></details></details>';
    let clicked=false;
    document.querySelector("button")!.onclick=()=>clicked=true;
    await reveal("workflow");
    expect(document.querySelectorAll("details[open]")).toHaveLength(2);
    expect(document.activeElement?.textContent).toBe("Help");
    expect(clicked).toBe(false);
    document.body.innerHTML="";
  });
});

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));

it("only dispatches navigation and rejects stale links before crossing windows",async()=>{
  const grants=ref({hub:true,budget:true,terminal:true,configuration:true});
  const local=vi.fn(), failed=vi.fn();
  const view=mount(defineComponent({
    setup(){
      return { go:useNavigation(false,local,failed,d=>{
        const f=features.find(f=>f.id===featureId(d.page));
        return !!f && accessible(f,grants.value);
      }) };
    },template:"<div/>"
  }));
  try {
    for(const f of features){
      vi.clearAllMocks();
      expect(await view.vm.go({page:f.id,execute:true,refresh:true})).toBe(true);
      if(f.workspace){
        expect(invoke).toHaveBeenCalledTimes(1);
        expect(invoke).toHaveBeenCalledWith("worktree_manager",{
          action:"overview",values:f.id==="overview"?[]:[JSON.stringify({page:f.id})]
        });
        expect(local).not.toHaveBeenCalled();
      }else{
        expect(local).toHaveBeenCalledWith(destination(f.id));
        expect(invoke).not.toHaveBeenCalled();
      }
    }
    vi.clearAllMocks();
    grants.value={...independent,configuration:false};
    for(const page of ["budget","terminal","hub"]){
      expect(await view.vm.go({page,request:"previous"})).toBe(false);
    }
    expect(local).not.toHaveBeenCalled();
    expect(invoke).not.toHaveBeenCalled();
    expect(failed).not.toHaveBeenCalled();
  }finally{view.unmount()}
});
