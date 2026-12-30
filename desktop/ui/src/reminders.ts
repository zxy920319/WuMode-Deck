import { computed, ref, watch } from "vue";
import { defineStore } from "pinia";
import { invoke } from "@tauri-apps/api/core";
import { entries, unreadable } from "./discoveryRequests";
import { useInventory } from "./inventory";
import { useDevelopment, type Run } from "./development";

export type Kind = "reply" | "failure" | "budget";
export type Options = Record<Kind, boolean> & { quietUntil: number };
type Event = { kind: Kind; id: string };
const key = "wumode.deck.reminders.v1";
const defaults = (): Options => ({reply:false, failure:false, budget:false, quietUntil:0});
function preferences(): Options {
  try {
    const v = JSON.parse(localStorage.getItem(key) || "null");
    if (v && Number.isSafeInteger(v.quietUntil) && v.quietUntil >= 0)
      return {reply:v.reply===true, failure:v.failure===true, budget:v.budget===true, quietUntil:v.quietUntil};
  } catch { /* Dashboard only. */ }
  return defaults();
}

export function budgetWarning(run: Run, allowed: boolean) {
  return allowed && !!run.request && !!run.execution && !!run.budget?.some(b =>
    !b.missing && (b.limit>0 || b.remote>0 || b.cents>0) &&
    (b.status==="near" || b.status==="reached"));
}
export function runEvents(runs:Run[], budget:boolean): Event[] {
  const events:Event[]=[];
  for (const r of runs) {
    if (!r.request) continue;
    if (r.phase==="needs_input" || r.phase==="failed")
      events.push({kind:r.phase==="failed"?"failure":"reply",id:r.request+":"+r.turn});
    if (budgetWarning(r,budget)) events.push({kind:"budget",id:r.request+":"+r.execution});
  }
  return events;
}

export const useReminders = defineStore("deck-reminders",()=>{
  const options=ref(preferences());
  const error=ref<""|"save"|"notify">("");
  function save(next:Options) {
    try {
      localStorage.setItem(key,JSON.stringify(next));
      options.value=next;
      error.value="";
    } catch {
      options.value=defaults();
      error.value="save";
    }
  }
  return {options,save,error};
});

// Keep event fingerprints only. A silent arrival is consumed too, never queued
// to interrupt the user when quiet hours end or the task view closes.
export function watchReminders(active:()=>boolean, budget:()=>boolean, handling:()=>boolean) {
  const store=useInventory(), dev=useDevelopment(), prefs=useReminders();
  const events=computed(()=>{
    if (!active()) return [];
    const rows:Event[]=[];
    if (!store.stale && !unreadable(store.state))
      for (const {card} of entries(store.state)) rows.push({kind:"reply",id:card.request+":approval"});
    if (!dev.error && dev.checkedAt) rows.push(...runEvents(dev.rows,budget()));
    return rows;
  });
  const seen=new Set<string>();
  const ids=(e:Event)=>e.kind+":"+e.id;
  const ledger=key+".seen";
  let prior:string[]=[];
  try {
    const saved=JSON.parse(localStorage.getItem(ledger)||"[]");
    if(Array.isArray(saved)) prior=saved.filter(v=>typeof v==="string").slice(-512);
  } catch { /* In-memory deduplication remains available. */ }
  watch(events, async rows=>{
    const fresh=rows.filter(e=>{
      const id=ids(e);
      if(seen.has(id)) return false;
      seen.add(id);
      return prefs.options[e.kind];
    });
    if(!fresh.length) return;
    const muted=handling() || Date.now()<prefs.options.quietUntil;
    const fingerprints=await Promise.all(fresh.map(async e=>{
      if(!globalThis.crypto?.subtle) return "";
      const bytes=await crypto.subtle.digest("SHA-256",new TextEncoder().encode(ids(e)));
      return Array.from(new Uint8Array(bytes),n=>n.toString(16).padStart(2,"0")).join("");
    }));
    const send=fresh.some((e,i)=>!prior.includes(fingerprints[i]) && prefs.options[e.kind] &&
      events.value.some(row=>ids(row)===ids(e)));
    prior=[...new Set([...prior,...fingerprints.filter(Boolean)])].slice(-512);
    try { localStorage.setItem(ledger,JSON.stringify(prior)); } catch { /* session only */ }
    if(!send || muted || !active() || handling() || Date.now()<prefs.options.quietUntil) return;
    try {
      // No request, title, project, message or amounts cross the IPC boundary.
      await invoke("followup_notice");
      if(prefs.error==="notify") prefs.error="";
    } catch { prefs.error="notify"; }
  },{immediate:true});
}
