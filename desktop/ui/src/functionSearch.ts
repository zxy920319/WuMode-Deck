import { accessible, byLocale, lookup, type Grants } from "./catalogue";
import { featurePage } from "./deckNavigation";
export function matches(query:string,en:boolean,access:boolean|Grants){
 const grants = typeof access==="boolean"?{hub:access,budget:access,terminal:access}:access;
 return lookup(query,byLocale(en).filter(f=>accessible(f,grants))).map(f=>({
   page:featurePage(f.id), label:f.title, condition:f.hint,
   scope:f.kind==="H"||f.kind==="B"?"Hub":en?"Local":"本机",
   window:f.workspace?(en?"Workspace":"工作区窗口"):(en?"Main":"主窗口")
 }));
}
