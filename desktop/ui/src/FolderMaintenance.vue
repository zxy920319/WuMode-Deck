<script setup lang="ts">
import { computed, watch, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { language, displayMessage } from "./messages";
import { folderKey } from "./folderProjects";
import { useInventory } from "./inventory";
import type { Observation } from "./observation";

const props = defineProps<{ folder: string; idKey: string }>();
defineEmits<{ locate: ["patrol" | "cleanup"] }>();
const t = (zh: string, en: string) => language() === "en-US" ? en : zh;
const inventory = useInventory();
type Plan = { roots: {id:number[]}[]; observation?: Observation; restore_unverified?: boolean };
const plan = ref<Plan>();
const failed = ref(false);
async function read() {
  failed.value = false;
  try {
    const data = await invoke<{plan:Plan}>("patrol",{action:{kind:"summary"},period:"day"});
    plan.value = data.plan;
  } catch {
    failed.value = true;
  }
}
watch(()=>[inventory.state.patrol_enabled,inventory.state.patrol_observing,inventory.state.patrol_roots,inventory.stale],read,{immediate:true});
const scope = computed(() => {
  const p = plan.value;
  if (failed.value || p?.restore_unverified || inventory.stale) return t("状态未知，请在报告中核对","Unknown. Check reports.");
  if (!p) return t("读取中…","Loading…");
  const o = p.observation;
  if (o && o.expires <= Date.now()/1000) return t("只读计划已到期","Read-only plan expired");
  const included = (o?.roots ?? p.roots).some(r => r.id.join() === props.idKey);
  if (o) return included ? t("只读巡检，每 ","Read-only, every ") + o.days + t(" 天"," day(s)") : t("不在只读巡检范围内","Outside read-only scope");
  if (!p.roots.length) return t("巡检未启用","Patrol is off");
  return (included ? t("每日盘点 · ","Daily scan · ") : "") + t("工作区每小时空闲时巡检","Hourly workspace checks when idle");
});
const scans = computed(() => inventory.history.filter(s => s.ranges?.length===1 &&
  folderKey(s.ranges[0].replace(/^[a-z]盘(?:-\d+)? · /i,""))===folderKey(props.folder)));
const last = computed(()=>scans.value[0]);
function open(page:string) {
  window.dispatchEvent(new CustomEvent("deck-go",{detail:page}));
}
</script>
<template>
  <div :data-maintenance="folder">
    <strong>{{ scope }}</strong>
    <button v-if="failed" class="inv-link" @click="read">{{t("重试","Retry")}}</button>
    <p v-if="inventory.state.paused">{{ t("已暂停，请在设置中恢复。","Paused. Resume in settings.") }}</p>
    <p>{{t("此目录单独盘点","Single-folder scans")}} · {{ inventory.historyUnavailable ? "—" : scans.length }}
      <template v-if="last"> · #{{last.id}} · {{new Date(last.started*1000).toLocaleString(language())}} ·
        {{last.status==="complete"?t("完成","Complete"):last.status==="partial"?t("部分完成","Partial"):displayMessage(last.status)}}</template>
    </p>
    <p>{{ t("工作区自动清理覆盖全部常用目录，含后续新增。项目收尾和缓存预算按各自授权执行。","Workspace auto-clean covers all saved folders, including future additions. Project and cache rules use separate grants.") }}</p>
    <div class="inv-buttons">
      <button class="inv-link" data-maintain-patrol @click="$emit('locate','patrol')">{{t("自动巡检","Patrol")}}</button>
      <button class="inv-link" data-maintain-cleanup @click="$emit('locate','cleanup')">{{t("自动清理","Auto-clean")}}</button>
      <button v-for="[page,zh,en] in [['policies','自动删除规则','Deletion rules'],['restore','恢复记录','Recovery history'],['cleanup','清理与恢复','Cleanup and recovery'],['protection','保护与排除','Protection'],['report','报告与提醒','Reports and alerts']]"
        :key="page" type="button" class="inv-link" :data-maintain-page="page" @click="open(page)">{{t(zh,en)}}</button>
    </div>
  </div>
</template>
<style scoped>
[data-maintenance] { grid-column:1/-1; min-width:0; line-height:1.55; font-size:13px; overflow-wrap:anywhere; }
[data-maintenance] strong { font-size:14px; }
p { margin:4px 0; color:var(--wu-muted); }
.inv-buttons { display:flex; flex-wrap:wrap; gap:4px 12px; }
</style>
