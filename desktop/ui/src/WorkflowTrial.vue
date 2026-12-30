<script setup lang="ts">
import {computed,ref,onBeforeUnmount} from "vue";
import {invoke} from "@tauri-apps/api/core";
import {useTrial,advise} from "./trial";
import {language} from "./messages";
const session=useTrial();
const props=defineProps<{scan:number}>();
const review=computed(()=>session.review?.id===props.scan?session.review:undefined);
const clock=ref(Date.now());
const timer=window.setInterval(()=>clock.value=Date.now(),1000);
onBeforeUnmount(()=>clearInterval(timer));
const sample=computed(()=>session.sample && clock.value<session.sample.until && session.sample.at<=clock.value+1000 ? session.sample:undefined);
const t=(a:string,b:string)=>language()==="en-US"?b:a;
const fmt=(n:number|null|undefined)=>n==null?t("未知","Unknown"):(n/2**30).toFixed(1)+" GiB";
const hint=computed(()=>review.value && ({
  stale:t("监控已暂停或读数过期，请检查资源。","Monitoring paused or stale. Check resources."),
  unknown:t("显存或内存缺测，余量未知。","Missing memory or VRAM data. Headroom unknown."),
  history:t("同配置历史峰值未知，无法判断余量。","No comparable peaks. Headroom unknown."),
  tight:t("内存或显存余量紧张，请核对驻留模型后复测。","Memory or VRAM is tight. Review resident models and retest."),
  dependencies:t("仍有依赖待核对，先确认节点与权重。","Check unresolved nodes and weights first."),
  trial:t("当前余量高于所填峰值。请在原工具确认节点、权重与显卡分配后低分辨率试跑，结果不保证。","Available memory exceeds the entered peaks. Verify nodes, weights and GPU assignment in the original tool before a low-resolution trial. Success is uncertain.")
})[advise(session.sample,clock.value,review.value)]);
function go(page:string){
  session.returning=true;
  window.dispatchEvent(new CustomEvent("deck-go",{detail:{page,id:"workflow-memory"}}));
}
const focusHint=ref("");
async function locate(){
  let focused=false;
  try {focused=await invoke<boolean>("focus_drawing_window")}catch{}
  focusHint.value=focused?t("已定位已有窗口。","Existing window focused."):t("未定位到独立 ComfyUI 窗口。请用 Alt+Tab 切回原窗口或浏览器标签。","No standalone ComfyUI window found. Switch to the existing window or browser tab with Alt+Tab.");
}
</script>
<template>
  <section v-if="review" data-trial>
    <h3>{{t("试跑前核对","Before a trial")}}</h3>
    <p>{{t("文件匹配不改变设备余量。全机可用内存","File matches do not change capacity. Available system memory")}} · {{fmt(sample?.memory)}} · {{t("全机显存余量","System GPU headroom")}} · {{fmt(sample?.vram)}} {{sample?new Date(sample.at).toLocaleTimeString():""}}</p>
    <details>
      <summary>{{t("同配置历史峰值（手填）","Comparable historical peaks (manual)")}}</summary>
      <p>{{t("仅填写本机同一工作流、模型、分辨率和批量上次实测的额外占用。没有可比记录请留空。","Use measured additional usage on this machine with the same workflow, models, resolution and batch. Leave blank if unknown.")}}</p>
      <label>{{t("内存","Memory")}} GiB <input type="number" step="any" min="0" v-model.number="review.hostGiB"/></label>
      <label>{{t("显存","VRAM")}} GiB <input type="number" step="any" min="0" v-model.number="review.gpuGiB"/></label>
    </details>
    <p role="status">{{hint}}</p>
    <button class="outline" type="button" @click="go('monitor')">{{t("检查资源","Check resources")}}</button>
    <button class="outline" type="button" @click="go('resident')">{{t("核对驻留","Check residency")}}</button>
    <button class="outline" type="button" data-focus-art @click="locate">{{t("回绘画工具","Return to drawing tool")}}</button>
    <p>{{t("仅切换已有窗口，不加载模型、不排队。","Only switch windows. No model load or queue request.")}} {{focusHint}}</p>
  </section>
</template>
<style scoped>
section{border-top:1px solid var(--wu-divider);margin-top:12px}
input{max-width:90px}
button,label{margin:4px}
</style>
