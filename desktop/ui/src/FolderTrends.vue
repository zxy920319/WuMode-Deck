<script setup lang="ts">
import {ref,computed,watch,onBeforeUnmount} from "vue";
import {invoke} from "@tauri-apps/api/core";
import {language} from "./messages";
const t=(a:string,b:string)=>language()==="en-US"?b:a;
type Rule={id:number[],threshold:number};
type Plan={roots:Rule[],days?:number,expires?:number};
type Reading={scan:number,started:number,bytes:number|null};
type Trend={id:number[],verified:boolean,readings:Reading[],change:number|null};
const props=defineProps<{
  choices:{id?:number[],label:string|null}[];
  plan:{roots:unknown[],observation?:Plan|null};
  size:(n:number)=>string;
}>();
const emit=defineEmits<{manage:[],refresh:[]}>();
const results=ref<Trend[]>([]), query=ref(""), order=ref("change"), selected=ref("");
const busy=ref(false), status=ref(""), checked=ref(0);
let turn=0;
function reset(){
  turn++;
  results.value=[];
  checked.value=0;
  busy.value=false;
  status.value="";
}
watch(()=>props.choices,reset);
onBeforeUnmount(reset);
async function read(id?:number[]){
  if(busy.value) return;
  reset();
  const ticket=turn;
  busy.value=true;
  try {
    if(id){
      const started=await invoke<boolean>("scan_choice",{id,hash:false,reconcile:false});
      if(ticket!==turn)return;
      status.value=started?t("复查已开始，完成后请重新核对记录。","Scan started. Recheck history when complete."):t("已取消复查。","Scan cancelled.");
      emit("refresh");
    }else{
      const data=await invoke<Trend[]>("folder_history");
      if(ticket!==turn)return;
      results.value=data;
      checked.value=Date.now();
    }
  }catch{
    if(ticket===turn)status.value=t("未能核对，请检查目录或刷新。","Could not verify. Check the folder or refresh.");
  }finally{if(ticket===turn)busy.value=false}
}
const rows=computed(()=>{
  const byID=new Map(results.value.map(r=>[r.id.join(),r]));
  const plan=props.plan.observation;
  const rules=plan?.roots??props.plan.roots as Rule[];
  const items=props.choices.flatMap(c=>{
    if(!c.id || !c.label || !c.label.toLowerCase().includes(query.value.trim().toLowerCase()))return [];
    const key=c.id.join(), entry=byID.get(key);
    const rule=rules?.find(r=>r.id?.join()===key);
    const point=entry?.readings[0];
    const verified=!!entry?.verified;
    return [{id:c.id,key,label:c.label,name:c.label.split(/[\\/]/).filter(Boolean).at(-1)??c.label,
      entry,point,verified,rule,bytes:verified?point?.bytes:null,
      change:verified && point?.bytes!=null?entry?.change:null}];
  });
  return items.sort((a,b)=>{
    const sort=order.value;
    if(sort==="name")return a.name.localeCompare(b.name);
    const key=sort==="bytes"?"bytes":"change";
    return (b[key]??-Infinity)-(a[key]??-Infinity)||a.label.localeCompare(b.label);
  });
});
const time=(s:number)=>new Date(s*1000).toLocaleString();
const go=(detail:string)=>window.dispatchEvent(new CustomEvent("deck-go",{detail}));
</script>
<template>
  <details data-folder-trends>
    <summary>{{t("常用目录变化","Saved folder changes")}}</summary>
    <p>{{t("仅比较同一设备和范围内的完整盘点。差值相对第一条完整记录，提醒以巡检设置为准。","Only complete readings on the same device and scope are comparable. Change is relative to the first complete reading. Alerts follow schedule settings.")}}</p>
    <div class="tools">
      <input type="search" v-model="query" :placeholder="t('名称或路径','Name or path')" :aria-label="t('搜索常用目录','Search saved folders')" />
      <select v-model="order" :aria-label="t('目录排序','Sort folders')">
        <option value="change">{{t("增长最多","Most growth")}}</option>
        <option value="bytes">{{t("占用最大","Largest")}}</option>
        <option value="name">{{t("按名称","Name")}}</option>
      </select>
      <button class="outline" type="button" data-check-folders :disabled="busy" @click="read()">{{ t("核对目录身份与历史","Check folder identity and history") }}</button>
    </div>
    <p v-if="busy || status || checked" role="status">{{busy?t("核对中…","Checking…"):status || t("核对时间","Checked at")+" · "+new Date(checked).toLocaleTimeString()}}</p>
    <p v-if="!rows.length">{{t("没有匹配的目录","No matching folders")}} <button class="wu-link" @click="query=''">{{t("清空搜索","Clear search")}}</button></p>
    <div class="history-list">
      <article v-for="r in rows" :key="r.key">
        <button type="button" class="wu-link" :aria-expanded="selected===r.key" @click="selected=selected===r.key?'':r.key">
          {{r.name}} · {{r.label}}
        </button>
        <p>{{r.point?.bytes==null?"—":size(r.point.bytes)}} · {{ r.point?time(r.point.started):t("未读到记录","No reading") }}
          · {{r.change==null?t("暂不比较","No comparison"):(r.change<0?"−":"+")+size(Math.abs(r.change))}}
          <span v-if="checked && !r.verified">{{ t(" · 离线或身份未核实，旧记录仅供参考"," · Offline or unverified. Historical values only.") }}</span>
        </p>
        <p v-if="r.rule">{{ plan.observation?.days===7?t("每周","Weekly"):t("每天","Daily") }} · {{r.rule.threshold?r.rule.threshold+" GiB":t("仅记录","History only")}}</p>
        <div v-if="selected===r.key">
          <p v-for="p of r.entry?.readings" :key="p.scan">#{{p.scan}} · {{time(p.started)}} · {{p.bytes==null?t("记录不完整","Incomplete"):size(p.bytes)}}</p>
          <div class="tools">
            <button type="button" class="outline" :disabled="busy" @click="read(r.id)">{{ t("立即复查","Rescan folder") }}</button>
            <button class="wu-link" @click="go('scanHistory')">{{t("盘点记录","Scan history")}}</button>
            <button class="wu-link" @click="go('protection')">{{t("查看保护清单","Protection")}}</button>
            <button class="wu-link" @click="emit('manage')">{{t("管理或移除常用目录","Manage or remove saved folders")}}</button>
          </div>
        </div>
      </article>
    </div>
  </details>
</template>
<style scoped>
details{padding:14px 0;overflow-wrap:anywhere}
summary{font-weight:600;cursor:pointer}
.tools{display:flex;flex-wrap:wrap;gap:8px;align-items:center}
.tools input{min-width:0;max-width:100%}
.history-list{max-height:48vh;overflow:auto}
article{border-top:1px solid var(--wu-divider);padding:10px 0}
article p{margin:4px 0}
article button{white-space:normal;overflow-wrap:anywhere;text-align:left;max-width:100%}
</style>
