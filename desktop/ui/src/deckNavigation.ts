import { nextTick, onMounted, onUnmounted } from "vue";
import { invoke } from "@tauri-apps/api/core";

export const workspacePages = ["overview","trees","sessions","pulls","usage","budget","repeat","workspaces","cache","appdata","automation"] as const;
export const mainPages = ["home","all","register","layout","model","check","update","waza","docker","storage","scan","dupes","scanHistory","projects","new-task","tasks","tools","library","workflow","terminal","quota","monitor","processes","resident","savedFolders","files","cleanup","history","report","policies","protection","restore","ticket-review","external-index","device","settings","inbox","hub"] as const;
export type Page = typeof workspacePages[number] | typeof mainPages[number];
const destinations:Record<string,Page>={newTask:"new-task",external:"external-index",reviewTicket:"ticket-review"};
export function featurePage(id:string):Page {return Object.hasOwn(destinations,id)?destinations[id]:id as Page}
export function featureId(page:string){return Object.keys(destinations).find(k=>destinations[k]===page)??page}
export type Destination = { page:Page; path?:string; id?:string; project?:string; request?:string; projectRoot?:number[] };
export function destination(raw:unknown): Destination | undefined {
  const source = (typeof raw === "string" ? {page:raw} : raw) as Destination;
  if(typeof source?.page!=="string")return;
  const d={...source,page:featurePage(source.page)};
  if (!d || ![...workspacePages,...mainPages].some(page=>page===d.page)) return;
  const text = (value:unknown)=>typeof value==="string" && value.length<=512 ? value : undefined;
  const {projectRoot} = d;
  return {page:d.page as Page, path:text(d.path), project:text(d.project), id:text(d.id), request:text(d.request),
    projectRoot:Array.isArray(projectRoot) && projectRoot.length===16 && projectRoot.every(v=>Number.isInteger(v)&&v>=0&&v<256) ? projectRoot : undefined};
}
export function useNavigation(workspace:boolean, local:(d:Destination)=>unknown, failed:()=>void, permitted?:(d:Destination)=>boolean) {
  async function go(raw:unknown) {
    const d = destination(raw);
    if(!d || permitted?.(d)===false) return false;
    try {
      if(workspace===workspacePages.some(p=>p===d.page)) return (await local(d))!==false;
      if(workspace) await invoke("deck_main",{target:d});
      else await invoke("worktree_manager",{action:"overview",values:d.page==="overview"&&!d.project&&!d.projectRoot&&!d.id?[]:[JSON.stringify(d)]});
    } catch { failed(); return false; }
    return true;
  }
  const receive = (e:Event)=>{
    const event=e as CustomEvent & {onOpened?:()=>void};
    void go(event.detail).then(ok=>{if(ok)event.onOpened?.()});
  };
  onMounted(()=>window.addEventListener("deck-go",receive));
  onUnmounted(()=>window.removeEventListener("deck-go",receive));
  return go;
}

// Revealing a destination must never submit a form or trigger an action.
export async function reveal(page:Page) {
  await nextTick();
  const element=document.querySelector<HTMLElement>('[data-ux="'+page+'"]');
  if(!element) return false;
  for(let el:HTMLElement|null=element;el;el=el.parentElement)
    if(el.tagName==="DETAILS") (el as HTMLDetailsElement).open=true;
  const focus=element.querySelector<HTMLElement>("summary,h1,h2") || element;
  if(!focus.matches("button,input,summary")) focus.tabIndex=-1;
  focus.focus({preventScroll:true});
  focus.scrollIntoView?.({block:"center"});
  return true;
}
