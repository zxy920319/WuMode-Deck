<script setup lang="ts">
import {onUnmounted,ref} from "vue";
import {useFeatureAccess} from "./catalogue";
import {language} from "./messages";
import {useReminders,type Kind} from "./reminders";
const {allowed}=useFeatureAccess();
const prefs=useReminders();
const t=(zh:string,en:string)=>language()==="en-US"?en:zh;
const now=ref(Date.now());
const tick=window.setInterval(()=>now.value=Date.now(),30000);
onUnmounted(()=>clearInterval(tick));
const kinds:Kind[]=["reply","failure","budget"];
function label(k:Kind) {
  return k==="reply"?t("需要我审批或回答","Approval or reply needed"):
    k==="failure"?t("委托失败","Delegation failed"):t("接近或达到已设上限","Near or at a saved limit");
}
function quiet(ms:number){
  now.value=Date.now();
  prefs.save({...prefs.options,quietUntil:ms?now.value+ms:0});
}
</script>
<template>
  <h2 class="wu-title">{{t("提醒与静默","Reminders")}}</h2>
  <div class="wu-panel" data-reminders>
    <p>{{t("默认只在工作台显示。勾选后，新事件可发 Windows 通知，只提示回到工作台查看。","Dashboard only by default. Select events for a generic Windows notice to check the dashboard.")}}</p>
    <template v-for="k in kinds" :key="k">
      <label v-if="k!=='budget'||allowed('budget')">
        <input type="checkbox" :data-remind="k" :checked="prefs.options[k]"
          @change="prefs.save({...prefs.options,[k]:($event.target as HTMLInputElement).checked})" />
        {{label(k)}}
      </label>
    </template>
    <p v-if="prefs.options.quietUntil>now" role="status">{{t("静默至","Quiet until")}} {{new Date(prefs.options.quietUntil).toLocaleString(language())}}</p>
    <p v-else>{{t("处理任务时不弹出通知。静默期间仍可在工作台查看，不补发。","No pop-ups while handling tasks. Silenced events remain on the dashboard and won't be replayed.")}}</p>
    <div>
      <button v-if="prefs.options.quietUntil>now" class="outline" data-unmute @click="quiet(0)">{{t("结束静默","End quiet time")}}</button>
      <template v-else>
        <button v-for="n in [1,8]" :key="n" class="outline" :data-mute="n" @click="quiet(n*3600000)">{{t("静默 "+n+" 小时","Mute for "+n+" h")}}</button>
      </template>
    </div>
    <p v-if="prefs.error" role="alert">{{prefs.error==="save"?t("未能保存，本次仅在工作台显示。","Not saved. Dashboard only for this session."):t("系统通知不可用，请在工作台查看。","Windows notifications unavailable. Check the dashboard.")}}</p>
  </div>
</template>
<style scoped>
[data-reminders]{padding:14px 16px;display:grid;gap:10px}
p{margin:0;color:var(--wu-muted)}
label, [data-reminders]>div{display:flex;align-items:center;gap:8px;flex-wrap:wrap}
</style>
