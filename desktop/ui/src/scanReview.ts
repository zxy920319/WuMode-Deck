import type { Scan } from "./inventory";
type Group = { kind:string; path:string; bytes:number };
// Categories can overlap. Compare their individual footprints, never add
// the categories together. A directory includes its nested groups.
export function largestCategory(groups:Group[], root:string) {
  const key=(s:string)=>s.toLowerCase().replaceAll("/","\\").replace(/\\+$/,"")+"\\";
  const prefix=root && key(root);
  const seen=new Map<string,Set<string>>();
  const totals=new Map<string,number>();
  for (const g of [...groups].sort((a,b)=>a.path.length-b.path.length)){
    const path=key(g.path);
    if (!g.path || !path.startsWith(prefix) || g.bytes<=0 || !Number.isFinite(g.bytes)) continue;
    const paths=seen.get(g.kind) ?? new Set<string>();
    if(paths.has(path)) continue;
    let covered=false;
    for(let i=path.indexOf("\\"); i>=0; i=path.indexOf("\\",i+1)){
      if(paths.has(path.slice(0,i+1))){covered=true;break;}
    }
    if(covered) continue;
    paths.add(path);
    seen.set(g.kind,paths);
    totals.set(g.kind,(totals.get(g.kind)??0)+g.bytes);
  }
  return [...totals].sort((a,b)=>b[1]-a[1])[0];
}
export function coverage(scan:Scan,en:boolean) {
  const missing=(scan.errors??0)+(scan.offline??0);
  if(scan.status==="partial" || missing)
    return en ? "Partial coverage. Unreadable or offline: "+missing : "覆盖不完整，无法读取或离线 "+missing+" 项";
  if(scan.status!=="complete") return "";
  if(!scan.change) return en?"No comparable change data":"暂无可比变化";
  return en?"Compared with the last complete scan of the same scope":"已与上次同范围完整记录比较";
}
