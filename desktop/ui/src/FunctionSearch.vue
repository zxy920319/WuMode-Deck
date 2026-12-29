<script setup lang="ts">
import {ref, onMounted,onUnmounted,nextTick,computed,watch} from "vue";
import { Search } from "@lucide/vue";
import {locale} from "./i18n";
import FeatureFinder from "./FeatureFinder.vue";
import {useFeatureAccess} from "./catalogue";
const props=defineProps<{active?:boolean;full?:boolean;hiddenTrigger?:boolean}>();
const emit=defineEmits<{opening:[]}>();
const {allowed,grants}=useFeatureAccess();
const en=computed(()=>locale.value==="en-US");
const label=computed(()=>en.value?"Find a feature":"搜索功能");
const openState=ref(false);
const recent=ref<string[]>([]);
let origin:HTMLElement|null=null;
let identity=0;
watch(grants,(current,previous)=>{
 if(current.hub!==previous.hub){identity++; recent.value=[];}
 else if(recent.value.some(id=>!allowed(id)))recent.value=recent.value.filter(allowed);
},{flush:'sync'});
function open(){
 if(!props.active||openState.value||document.querySelector("dialog[open]:not([data-storage-center])"))return;
 emit("opening");
 origin=document.activeElement as HTMLElement;
 openState.value=true;
}
function close(id?:string){
 openState.value=false;
 const el=origin;
 const owner=identity;
 origin=null;
 nextTick(()=>{
   if(!props.active || owner!==identity)return;
   if(el?.isConnected && el.getClientRects().length)el.focus({preventScroll:true});
   else Array.from(document.querySelectorAll<HTMLElement>(".priority,[data-find-feature],main h1,.subnav button"))
     .find(node=>node.getClientRects().length)?.focus({preventScroll:true});
   if(!id||!allowed(id))return;
   window.dispatchEvent(Object.assign(new CustomEvent("deck-go",{detail:id}),{
     onOpened(){
       if(owner===identity&&allowed(id)&&!["home","all"].includes(id))recent.value=[id,...recent.value.filter(x=>x!==id)].slice(0,4);
     }
   }));
 });
}
watch(()=>props.active,v=>{if(!v){identity++; if(openState.value)close()}});
function key(e:KeyboardEvent){
 if(!props.active||e.defaultPrevented||e.isComposing||e.altKey||e.shiftKey||!e.ctrlKey||e.key.toLowerCase()!=="k")return;
 e.preventDefault();
 if(!e.repeat)open();
}
defineExpose({open});
onMounted(()=>{window.addEventListener("keydown",key);window.addEventListener("deck-search",open)});
onUnmounted(()=>{identity++; window.removeEventListener("keydown",key);window.removeEventListener("deck-search",open)});
</script>
<template>
 <button v-if="!hiddenTrigger" data-find-feature :class="full?'find-start':'compact-find'" :aria-label="label" aria-keyshortcuts="Control+k" @click="open">
 <Search/><span>{{ full?(en?'Search features, try “VRAM”, “duplicates” or “PR”':'搜索功能，试试「显存不足」「重复文件」或「PR」'):label }}</span><kbd>Ctrl K</kbd></button>
 <Teleport to="body"><div v-if="openState" class="discovery-skin dk-surface"><FeatureFinder :recent="recent" @pick="close" @close="close()"/></div></Teleport>
</template>
<style scoped>
.compact-find{display:flex;align-items:center;gap:6px;white-space:nowrap}
.compact-find kbd{font-size:11px;opacity:.85}
</style>
