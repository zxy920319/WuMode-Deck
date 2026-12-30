import {it,expect} from "vitest";
import {usagePeriod} from "../src/usagePeriod";
const now=new Date(2026,1,16,15);
function row(day:number,n:number,id:string,agent="a"){
 const start=new Date(2026,1,day,10).getTime()/1000;
 return {agent,ref:id,usage:{meter:id,input:n,cached:n/2,output:n/2,start,end:start+50}};
}
it("counts cache once, deduplicates a meter and omits percentages for a zero base",()=>{
 const a=row(16,80,"m");
 const s=usagePeriod([a,a,row(15,0,"n"),row(16,20,"k","b")],1,"a",now);
 expect(s).toMatchObject({total:120,base:0,cached:40,delta:120,percent:null});
});
it("excludes cross-window meters and uses a separate seven-day comparison",()=>{
 const old=row(9,40,"n"),today=row(16,80,"m"),mixed=row(9,90,"s");
 mixed.usage.end=today.usage.end;
 expect(usagePeriod([today,old,mixed],7,"",now)).toMatchObject({total:120,delta:60,percent:100,excluded:1});
 expect(usagePeriod([today,old],1,"",now).delta).toBeNull();
});
