<script setup lang="ts">
import {computed,ref,watch} from "vue";
import {language} from "./messages";
import type {Observation,ObserveAction,Folder} from "./observation";
const t=(a:string,b:string)=>language()==="en-US"?b:a;
const props=defineProps<{choices:Folder[], current?:Observation|null, blocked:boolean, replacing:boolean, paused?:boolean}>();
const emit=defineEmits<{apply:[action:ObserveAction]}>();
const selected=ref<string[]>([]);
const days=ref(1),idle=ref(5),duration=ref(0),threshold=ref(0);
const dialog=ref<HTMLDialogElement>();
const folders=computed(()=>props.choices.filter((c):c is Folder & {id:number[],label:string}=>!!c.label && c.id?.length===16));
const chosen=computed(()=>folders.value.filter(f=>selected.value.includes(f.id.join())));
watch(()=>props.current,p=>{
  dialog.value?.close?.();
  selected.value=p?.roots.map(r=>r.id.join())??[];
  threshold.value=p?.roots[0]?.threshold??0;
  days.value=p?.days??1;
  idle.value=p?.idle??5;
  duration.value=p && p.expires!==253402214400 ?(p.expires-p.since)/86400:0;
},{immediate:true});
const unavailable=computed(()=>props.blocked || (!chosen.value.length && !props.current));
function apply(){
  if(unavailable.value)return;
  dialog.value?.close();
  emit("apply",chosen.value.length ? {kind:"observe",days:days.value,idle:idle.value,duration:duration.value,
    roots:chosen.value.map(f=>({id:f.id,threshold:threshold.value}))} : {kind:"unobserve"});
}
const go=()=>window.dispatchEvent(new CustomEvent("deck-go",{detail:"policies"}));
</script>
<template>
  <details data-observation :open="!!current">
    <summary>{{t("只读巡检","Read-only checks")}} · {{ current ? (paused?t("已暂停","Paused"):t("已设置","Scheduled")) : t("未开启","Off") }}</summary>
    <p>{{t("只盘点所选目录，恢复操作时暂停。不会恢复项目自动清理或新增删除授权。","Check selected folders while idle. Activity pauses the check. This neither resumes cleanup nor grants deletion.")}}
      <button class="wu-link" type="button" @click="go">{{t("逐项核对项目授权","Review project grants")}}</button>
    </p>
    <p v-if="replacing">{{t("保存后仅按所选目录只读巡检，原自动清理计划将停止。","Saving replaces the current plan with read-only checks and stops scheduled cleanup.")}}</p>
    <p v-if="current">{{ t("生效范围","Active scope") }} · {{ current.roots.length }} · {{ current.days===1?t("每天","Daily"):t("每周","Weekly") }} · {{current.idle}} min · {{ current.roots[0]?.threshold ? current.roots[0].threshold+" GiB": t("不提醒","No alerts") }} · {{ current.expires===253402214400?t("直到撤销","Until revoked"):new Date(current.expires*1000).toLocaleString() }}</p>
    <fieldset :disabled="blocked">
      <legend>{{t("范围与提醒","Scope and alerts")}}</legend>
      <div class="folders">
        <label v-for="f of folders" :key="f.id.join()"><input type="checkbox" v-model="selected" :value="f.id.join()" /> {{ f.label }}</label>
        <span v-if="!folders.length">{{t("请先添加常用目录","Save a folder first")}}</span>
      </div>
      <div class="options">
        <label>{{t("频率","Frequency")}} <select v-model="days"><option :value="1">{{t("每天","Daily")}}</option><option :value="7">{{t("每周","Weekly")}}</option></select></label>
        <label>{{t("空闲","Idle")}} <select v-model="idle"><option v-for="m in [5,15,30]" :key="m" :value="m">{{m}} min</option></select></label>
        <label>{{t("有效天数","Days valid")}} <select v-model="duration"><option :value="0">{{t("直到撤销","Until revoked")}}</option><option v-for="d in [7,30,90]" :key="d" :value="d">{{d}}</option></select></label>
        <label>{{t("增长提醒","Growth alert")}} <select v-model="threshold"><option :value="0">{{t("不提醒","Off")}}</option><option v-for="g in [1,5,10,20]" :key="g" :value="g">{{g}} GiB</option></select></label>
      </div>
      <p>{{ t("以保存后首次完整盘点为基线。只在工作台提醒。全部取消后保存即停止。","Compare with the first complete scan after saving. Dashboard alerts only. Clear all folders and save to stop.") }}</p>
      <button class="outline" type="button" data-review-observation :disabled="unavailable" @click="dialog?.showModal()">{{t("核对巡检设置","Review schedule")}}</button>
    </fieldset>
    <dialog ref="dialog" aria-labelledby="review-read-plan">
      <h2 id="review-read-plan">{{chosen.length?t("替换全部只读巡检范围","Replace the entire read-only scope"):t("停止只读巡检","Stop read-only checks")}}</h2>
      <p v-if="chosen.length">{{days===1?t("每天","Daily"):t("每周","Weekly")}} · {{t("空闲","Idle")}} {{idle}} min · {{duration ? duration+t("天"," days"):t("直到撤销","Until revoked")}} · {{threshold?threshold+" GiB":t("不提醒","No alerts")}}</p>
      <p v-if="replacing">{{t("会停止现有自动清理计划。","The current automatic cleanup plan will stop.")}}</p>
      <ul><li v-for="f of chosen" :key="f.id.join()">{{f.label}}</li></ul>
      <p>{{t("不更改项目授权，不恢复自动删除。","Project grants are unchanged. Automatic deletion stays off.")}}</p>
      <button type="button" class="outline" autofocus @click="dialog?.close()">{{t("取消","Cancel")}}</button>
      <button type="button" class="primary" data-save-observation :disabled="unavailable" @click="apply">{{chosen.length?t("保存只读巡检","Save read-only checks"):t("停止巡检","Stop checks")}}</button>
    </dialog>
  </details>
</template>
<style scoped>
details{padding:14px 0;overflow-wrap:anywhere}
summary{cursor:pointer;font-weight:600}
fieldset{min-width:0;border:1px solid var(--wu-divider);border-radius:12px;padding:12px}
.folders,ul{max-height:24vh;overflow:auto}
.folders label{display:block;padding:5px}
.options{display:flex;flex-wrap:wrap;gap:12px;margin-top:12px}
dialog{max-width:min(90vw,480px);max-height:85vh;border:0;border-radius:16px;padding:20px}
dialog::backdrop{background:#21183466}
</style>
