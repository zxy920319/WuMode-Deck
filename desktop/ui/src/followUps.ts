import { reactive } from "vue";
import { windowSession } from "./scanSession";

export type FollowUp = {
  key: string; source: "Hub"|"local"; done: boolean; title: string; next: string;
  page: string; request?: string; proposal?: boolean;
};
// Remember only the most recent records observed in this window. Reading a
// notice never changes the state of the operation it references.
export const useFollowUps = windowSession(()=>reactive({
  audits: [] as {id:number; outcome:string}[],
  receipts: [] as {request:string; delivered:boolean; tool:string}[],
  resident: "" as ""|"released"|"unconfirmed"|"busy"|"changed",
}));
export function uniqueNotices(rows:FollowUp[]) {
  const keys=new Set<string>();
  return rows.filter(r=>{
    if(keys.has(r.key)) return false;
    keys.add(r.key);
    return true;
  });
}
