import { nextTick, onMounted, onUnmounted } from "vue";
import { invoke } from "@tauri-apps/api/core";

export const workspacePages = ["overview","trees","sessions","pulls","usage","budget","repeat","workspaces"] as const;
export const mainPages = ["home","projects","new-task","tasks","tools","library","workflow","terminal","quota","monitor","processes","resident","files","cleanup","history","report","policies","protection","restore","ticket-review","external-index","device","settings","inbox","hub"] as const;
export type Page = typeof workspacePages[number] | typeof mainPages[number];
export type Destination = { page:Page; path?:string; id?:string; project?:string; request?:string; projectRoot?:number[] };
export function destination(raw:unknown): Destination | undefined {
  const d = (typeof raw === "string" ? {page:raw} : raw) as Destination;
  if (!d || ![...workspacePages,...mainPages].some(page=>page===d.page)) return;
  const text = (value:unknown)=>typeof value==="string" && value.length<=512 ? value : undefined;
  const {projectRoot} = d;
  return {page:d.page as Page, path:text(d.path), project:text(d.project), id:text(d.id), request:text(d.request),
    projectRoot:Array.isArray(projectRoot) && projectRoot.length===16 && projectRoot.every(v=>Number.isInteger(v)&&v>=0&&v<256) ? projectRoot : undefined};
}
export function useNavigation(workspace:boolean, local:(d:Destination)=>void, failed:()=>void) {
  async function go(raw:unknown) {
    const d = destination(raw);
    if(!d) return;
    if(workspace===workspacePages.some(p=>p===d.page)) return local(d);
    try {
      if(workspace) await invoke("deck_main",{target:d});
      else await invoke("worktree_manager",{action:"overview",values:d.page==="overview"?[]:[JSON.stringify(d)]});
    } catch { failed(); }
  }
  const receive = (e:Event)=>void go((e as CustomEvent).detail);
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
