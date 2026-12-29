<script setup lang="ts">
import {computed,nextTick,onMounted,onUnmounted,ref,watch} from "vue";
import { Search } from "@lucide/vue";
import { locale } from "./i18n";
import { matches } from "./functionSearch";
import type { Page } from "./deckNavigation";
const props=defineProps<{active?:boolean}>();
import {useFeatureAccess} from "./catalogue";
const {grants}=useFeatureAccess();
// Only offer routes rendered by this shell until the full directory is mounted.
const available = new Set([
  "home","overview","trees","pulls","sessions","usage","budget","repeat","tasks","new-task",
  "ticket-review","external-index","inbox","tools","quota","settings","device","hub",
  "library","workflow","monitor","resident","processes","report","policies","restore",
  "cleanup","protection","register","scan","scanHistory","projects"
]);
const en=computed(()=>locale.value==="en-US");
const label=computed(()=>en.value?"Find a feature":"搜索功能");
const dialog=ref<HTMLDialogElement>(), field=ref<HTMLInputElement>();
const query=ref(""), selected=ref(0);
const rows=computed(()=>matches(query.value,en.value,grants.value).filter(row=>available.has(row.page)));
watch(rows,()=>selected.value=0);
let origin:HTMLElement|null;
function open(){
  if(!props.active||document.querySelector("dialog[open]")) return;
  origin=document.activeElement as HTMLElement;
  query.value="";
  selected.value=0;
  dialog.value?.showModal();
  field.value?.focus();
}
function close(page?:Page){
  dialog.value?.close();
  if(origin?.isConnected) origin.focus({preventScroll:true});
  origin=null;
  if(page && rows.value.some(row=>row.page===page)) window.dispatchEvent(new CustomEvent("deck-go",{detail:page}));
}
function keys(e:KeyboardEvent){
  if(e.isComposing || e.defaultPrevented || !props.active) return;
  if(e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey && e.key.toLowerCase()==="k"){
    if(document.querySelector("dialog[open]") && !dialog.value?.open) return;
    e.preventDefault();
    if(!e.repeat) open();
    return;
  }
  if(!dialog.value?.open)return;
  if(e.key==="Escape"){e.preventDefault();close();return;}
  if(!rows.value.length)return;
  if(e.key==="Enter" && e.target===field.value){
    e.preventDefault();
    if(!e.repeat) close(rows.value[selected.value]?.page);
  } else if(e.key==="ArrowUp" || e.key==="ArrowDown"){
    e.preventDefault();
    const length=rows.value.length;
    selected.value=(selected.value+(e.key==="ArrowUp"?-1:1)+length)%length;
    nextTick(()=>dialog.value?.querySelector('[aria-selected=true]')?.scrollIntoView?.({block:"nearest"}));
  }
}
onMounted(()=>window.addEventListener("keydown",keys));
onUnmounted(()=>window.removeEventListener("keydown",keys));
</script>
<template>
  <button data-find-feature aria-keyshortcuts="Control+k" @click="open"><Search :size="16"/>{{ label }} <kbd>Ctrl K</kbd></button>
  <Teleport to="body">
    <dialog v-if="active" class="feature-search" ref="dialog" :aria-label="label" @cancel.prevent="close()">
      <header><input ref="field" role="combobox" autocomplete="off" v-model="query" :placeholder="label" :aria-label="label" aria-controls="feature-options" aria-expanded="true" :aria-activedescendant="rows.length?'feature-'+selected:undefined"/>
        <button @click="close()">{{ en?'Close':'关闭' }} · Esc</button></header>
      <div id="feature-options" role="listbox" :aria-label="label">
        <button v-for="(row,i) in rows" :key="row.page" :id="'feature-'+i" :data-result="row.page" role="option" :aria-selected="selected===i" @click="close(row.page)">
          <strong>{{ row.label }}</strong><span>{{ row.scope }} · {{ row.window }}</span>
          <small v-if="row.condition">{{ row.condition }}</small>
        </button>
        <p v-if="!rows.length">{{ en?'No matching features':'没有匹配的功能' }}</p>
      </div>
    </dialog>
  </Teleport>
</template>
<style scoped>
[data-find-feature]{display:flex;align-items:center;gap:6px;white-space:nowrap}
kbd{font-size:11px;opacity:.85}
.feature-search{width:min(540px,90vw);border:1px solid #d6d1de;padding:12px;border-radius:14px;background:white;color:#282236;margin:auto}
.feature-search::backdrop{background:#1b112854}
header{display:flex;gap:10px;padding:4px 2px 12px}
header input{flex:1;min-width:0;padding:10px;border:1px solid #817090;border-radius:8px}
[role=listbox]{max-height:58vh;overflow:auto}
[role=option]{width:100%;display:grid;grid-template-columns:1fr auto;gap:4px 12px;padding:12px;text-align:left;background:white;border-radius:8px;color:#332448}
[role=option] span,small{font-size:13px;color:#594b69}
small{grid-column:1/-1}
[aria-selected=true],[role=option]:hover{background:#eee8fa}
</style>
