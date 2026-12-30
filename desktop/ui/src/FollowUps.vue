<script setup lang="ts">
import {computed,ref} from "vue";
import { entries,unreadable } from "./discoveryRequests";
import { useInventory } from "./inventory";
import { useDevelopment } from "./development";
import { t,useDiscovery } from "./discoveryState";
import { objectKey } from "./attention";
import { useFeatureAccess } from "./catalogue";
import { budgetWarning } from "./reminders";
const {allowed}=useFeatureAccess();
import { uniqueNotices,useFollowUps,type FollowUp } from "./followUps";
const props=defineProps<{online:boolean; stale?:boolean}>();
const emit=defineEmits<{open:[item:FollowUp]}>();
const inventory=useInventory(), dev=useDevelopment(), memory=useFollowUps();
const {state:s}=useDiscovery();
const source=ref(""), selected=ref("");
const notices=computed(()=>{
  const list:FollowUp[]=[];
  if(props.online && !props.stale && !inventory.stale && !unreadable(inventory.state)){
    for(const {card} of entries(inventory.state)) list.push({
      key:objectKey(card),source:"Hub",done:false,request:card.request,proposal:true,page:"tasks",
      title:[card.ticket,card.project].filter(Boolean).join(" · ") || t("待审批","Approval needed"),
      next:t("核对本机请求","Review request here"),
    });
  }
  if(props.online && !props.stale && !dev.error && dev.checkedAt){
    for(const run of dev.rows){
      const failed=run.phase==="failed";
      const limit=budgetWarning(run,allowed("budget"));
      if(run.phase!=="needs_input" && !run.lastAnswer && !failed && !limit) continue;
      const done=run.phase!=="needs_input" && !failed && !limit;
      list.push({key:objectKey(run),source:"Hub",done,request:run.request,page:"tasks",
        title:[run.key,run.agent,done&&t("已记录回答","Answer recorded"),run.phase==="needs_input"&&t("等我回复","Awaiting my reply"),
          failed&&t("委托失败","Delegation failed"),limit&&t("接近或达到上限","Near or at limit")].filter(Boolean).join(" · "),
        next:t("回看原委托","Review delegation")});
    }
  }
  if(props.online) for(const d of s.decisions){
    list.push({key:"request:"+d.id.slice(0,d.id.lastIndexOf(":")),source:"Hub",done:true,title:d.title,
      next:t("回看本次决定","Review decision"),page:"requestHistory"});
  }
  for(const item of memory.receipts) list.push({
    key:objectKey(item),source:"local",done:item.delivered,page:"tasks",request:item.request,
    title:item.tool+" · "+(item.delivered?t("回执已送达","Receipt delivered"):t("送达待核实","Delivery unconfirmed")),
    next:t("查本机回执","Check local receipt"),
  });
  const last=inventory.latest;
  if(!inventory.stale && (inventory.state.capacity_notice || last?.status==="partial")){
    const partial=last?.status==="partial";
    list.push({key:"capacity",source:"local",done:false,page:partial?"files":"storage",
      title:inventory.state.capacity_notice || t("盘点覆盖不完整","Incomplete coverage"),
      next:partial?t("核对漏扫范围","Check missed locations"):t("查看剩余空间和候选","Check space and candidates")});
  }
  if(memory.resident) list.push({key:"resident",source:"local",done:memory.resident==="released",page:"resident",
    title:memory.resident==="released"?t("模型已从驻留列表移除","Model unloaded"):t("模型卸载未核实","Unload unconfirmed"),
    next:t("重新查询驻留列表","Check loaded models")});
  for(const a of memory.audits) list.push({key:"audit:"+a.id,source:"local",
    done:["verified","cancelled"].includes(a.outcome),page:"restore",
    title:t("清理记录","Cleanup")+" #"+a.id+" · "+(a.outcome==="verified"?t("已核验","Verified"):
      a.outcome==="cancelled"?t("已取消","Cancelled"):a.outcome==="failed"?t("失败","Failed"):t("待核实","Unconfirmed")),
    next:t("按操作号核对","Look up operation")});
  return uniqueNotices(list);
});
const groups=computed(()=>[false,true].map(done=>({
  done, label:done?t("已核实","Verified"):t("仍需留意","Needs attention"),
  rows:notices.value.filter(r=>r.done===done && (!source.value || r.source===source.value)),
})));
function open(row:FollowUp){
  selected.value=row.key;
  if(row.proposal && row.request) s.selectedRequest=row.request;
  emit("open",row);
}
</script>
<template>
  <details v-if="notices.length" data-follow-ups>
    <summary>{{ t("提醒与回访","Follow-up") }} · {{ t("仍需留意","Needs attention") }} {{ notices.filter(r=>!r.done).length }}</summary>
    <select v-model="source" :aria-label="t('提醒来源','Notice source')">
      <option value="">{{ t("所有来源","All sources") }}</option>
      <option value="local">{{ t("本机","Local") }}</option>
      <option value="Hub">Hub</option>
    </select>
    <small>{{ t("本窗口最近核对的记录","Recently checked in this window") }}</small>
    <div class="columns">
      <section v-for="group in groups" :key="String(group.done)">
        <strong>{{ group.label }} · {{ group.rows.length }}</strong>
        <button v-for="item in group.rows" :key="item.key" :aria-pressed="selected===item.key" @click="open(item)">
          <span>{{ item.source==='local'?t('本机','Local'):'Hub' }} · {{ item.title }}</span>
          <small>{{ item.next }} →</small>
        </button>
      </section>
    </div>
  </details>
</template>
<style scoped>
details { margin-block: 10px; }
summary { cursor:pointer; font-weight:600; }
select { margin: 10px 12px 10px 0; }
.columns { display:grid; grid-template-columns: repeat(auto-fit,minmax(min(100%,260px),1fr)); gap:16px; }
section {min-width:0}
button {display:grid; width:100%; text-align:start; padding:9px 6px; border-bottom:1px solid var(--wu-divider); overflow-wrap:anywhere; }
small,button[aria-pressed=true] { color:var(--wu-accent); }
</style>
