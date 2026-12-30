// @vitest-environment jsdom
import {it,expect,vi} from "vitest";
import {mount} from "@vue/test-utils";
import Usage from "../src/WorkspaceUsage.vue";
it("limits tool increases and repeat links to the selected period and meter",async()=>{
  vi.useFakeTimers();
  vi.setSystemTime(new Date(2026,1,16,15));
  const row=(day:number,n:number,id:string,agent="A")=>{
    const start=new Date(2026,1,day,10).getTime()/1000;
    const events=[1,2,3].map(turn=>({turn,id:id+turn,at:"",manual:false,result:"success"}));
    return {agent,ref:id,title:id,usage:{meter:"m"+id,input:n,cached:5,output:0,start,end:start+40,evidence:{repeats:{testTurns:3,turns:3,tokens:null,sequences:[{kind:"test",events}]}}}};
  };
  const v=mount(Usage,{props:{project:"p",items:[row(16,96,"left"),row(15,40,"right"),row(9,99,"older"),row(16,20,"other","B")]}});
  try {
    await v.get('[aria-label="用量工具"]').setValue("A");
    const tool=v.get("[data-tools-period]");
    expect(tool.text()).toContain("+56");
    expect(tool.text()).not.toContain("right");
    await tool.get("[data-period-meter]").trigger("click");
    expect(v.emitted("meter")?.[0]).toEqual(["mleft","left",[]]);
    await tool.get(".repeat-review button").trigger("click");
    expect(v.emitted("meter")?.[1]).toEqual(["mleft","left",["left1"]]);
    await v.get('[aria-label="统计周期"]').setValue("7");
    expect(tool.text()).not.toContain("今天");
    expect(tool.text()).toContain("right");
    expect(tool.text()).toContain("+37");
    expect(tool.text()).not.toContain("older");
  }finally{v.unmount();vi.useRealTimers()}
});
