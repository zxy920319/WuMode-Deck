import type { Snapshot } from "./workspaceJournal";
export function usagePeriod(items:Snapshot["items"],days:number,agent:string, now=new Date()){
  const start=new Date(now);
  start.setHours(0,0,0,0);
  start.setDate(start.getDate()-days+1);
  const previous=new Date(start); previous.setDate(previous.getDate()-days);
  const cut=start.getTime()/1000, since=previous.getTime()/1000;
  const through=new Date(now); through.setDate(through.getDate()-days);
  const rows=items.filter(r=>!agent || r.agent===agent);
  const seen=new Set<string>();
  const current:typeof rows=[], prior:typeof rows=[];
  let excluded=0,partial=false;
  for(const row of rows){
    const u=row.usage;
    if(!u || !u.start || u.end<u.start || !u.end || row.meterState==="shared" ||
       ![u.input,u.output].every(n=>Number.isSafeInteger(n)&&n>=0)){excluded++;continue}
    const id=u.meter || row.ref;
    if(!id || seen.has(id))continue;
    seen.add(id);
    if(u.start>=cut && u.end<=now.getTime()/1000)current.push(row);
    else if(u.start>=since && u.end<=through.getTime()/1000)prior.push(row);
    else {excluded++;continue}
    if(u.partial)partial=true;
  }
  const sum=(list:typeof rows)=>list.reduce((s,r)=>s+r.usage.input+r.usage.output,0);
  const total=sum(current),base=sum(prior);
  const input=current.reduce((s,r)=>s+r.usage.input,0);
  const cached=current.every(({usage:u})=>Number.isSafeInteger(u.cached)&&u.cached>=0&&u.cached<=u.input)
    ?current.reduce((s,r)=>s+r.usage.cached,0):null;
  const comparable=current.length>0&&prior.length>0&&!partial;
  return {current,prior,excluded,partial,total,base,input,cached,
    delta:comparable?total-base:null, percent:comparable&&base>0?Math.round((total-base)*100/base):null};
}
