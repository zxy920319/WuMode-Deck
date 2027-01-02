import type { Scan } from "./inventory";
import type { Candidate } from "./suggestions";

export type SavedRoot = {id:number[]; label:string|null};
export type ProjectHit = Candidate & {owner:SavedRoot; scan:number};
export const folderKey = (p:string) => p.replaceAll("/", "\\").replace(/\\+$/,"").toLowerCase()+"\\";
export function folderProjects(roots:SavedRoot[], groups:Candidate[], scan?:number) {
  const owners = new Map(roots.filter(r=>r.label).map(r=>[folderKey(r.label!),r]));
  const hits = new Map<string,ProjectHit>();
  if (scan == null) return [];
  for (const g of groups) {
    if (g.kind!=="projects" || g.marker.includes("受保护")) continue;
    const key=folderKey(g.path);
    // Walk up by complete path components. The closest saved root owns the row.
    for(let k=key;k.length>3;k=k.slice(0,k.lastIndexOf("\\",k.length-2)+1)) {
      const owner=owners.get(k);
      if (!owner) continue;
      if (!hits.has(key) || g.marker.startsWith("Git ")) hits.set(key,{...g,owner,scan});
      break;
    }
  }
  return [...hits.values()];
}

export function evidence(label:string|null, history:Scan[], source?:number) {
  if (!label) return {offline:true,complete:false};
  const key=folderKey(label);
  const scope=(s:Scan)=>s.ranges?.map(p=>folderKey(p.replace(/^[a-z]盘(?:-\d+)? · /i,"")));
  const matches=history.filter(s=>["complete","partial","offline"].includes(s.status)
    && scope(s)?.some(p=>key.startsWith(p)));
  const last=matches[0];
  const scan=source!=null && source<0 ? matches.find(s=>s.available && scope(s)?.some(p=>p.length===3)) :
    matches.find(s=>s.id===source);
  const offline=last?.status==="offline" || last?.available===false;
  // A volume delta cannot be attributed to one of its subdirectories.
  const delta=last?.ranges?.length===1 && scope(last)?.[0]===key && last.status==="complete"
    ? last.change?.delta : undefined;
  return {last,delta,offline,complete:!!scan && scan.status==="complete" && !scan.errors && !scan.offline && !offline};
}
