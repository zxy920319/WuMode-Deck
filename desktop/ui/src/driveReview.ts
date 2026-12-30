type Item = {path:string; active:boolean; protected:boolean; held:boolean; facts?:{busyUnits?:number}};
export function driveReview<T extends Item>(rows:T[], eligible:T[], cache:(item:T)=>boolean) {
  const groups=new Map<string,{protected:number;busy:number;review:number;cache:number;unknown:number}>();
  const possible=new Set(eligible);
  for(const row of rows) {
    const drive=/^[a-z]:/i.exec(row.path)?.[0].toUpperCase() ?? "—";
    const g=groups.get(drive) ?? {protected:0,busy:0,review:0,cache:0,unknown:0};
    if(row.protected) g.protected++;
    else if(row.active || row.held) g.busy++;
    else if(possible.has(row)) {
      if(cache(row)) g.cache++;
      else g.review++;
    } else if(row.facts?.busyUnits) g.busy++;
    else g.unknown++;
    groups.set(drive,g);
  }
  return [...groups].sort(([a],[b])=>a.localeCompare(b));
}
