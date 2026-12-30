import {reactive} from "vue";
import {windowSession} from "./scanSession";

export type Link={document?:number;graph:number;node:number;matches:string[];downstream:number[]};
export type Capacity={memory:number|null;vram:number|null;at:number;until:number};
type Review={id:number;rows:Link[];input?:string;incomplete:boolean;hostGiB?:number;gpuGiB?:number};
export const useTrial=windowSession(()=>reactive<{
  review?:Review; sample?:Capacity; returning?:boolean;
}>({}));

export function headroom(free:number|null|undefined,total:number|null|undefined){
  return free!=null && total!=null && Number.isFinite(total) && total>0 && free>=0 && free<=total ? free : null;
}
export function advise(reading:Capacity|undefined,now:number,review:Review) {
  if(!reading || reading.at>now+1000 || now>=reading.until)return "stale";
  const {memory,vram}=reading;
  if(memory==null || vram==null)return "unknown";
  const measured=(n:unknown):n is number=>typeof n==="number" && Number.isFinite(n) && n>0;
  if(!measured(review.hostGiB)||!measured(review.gpuGiB))return "history";
  if(memory<=review.hostGiB*2**30 || vram<=review.gpuGiB*2**30)return "tight";
  if(review.incomplete || !review.rows.length || review.rows.some(r=>r.matches.length!==1))return "dependencies";
  return "trial";
}
