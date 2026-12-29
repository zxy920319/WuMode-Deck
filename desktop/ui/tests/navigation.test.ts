// @vitest-environment jsdom
import { describe,expect,it } from "vitest";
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
