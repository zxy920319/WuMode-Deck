<script setup lang="ts">
import { computed, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { language } from "./messages";
import { useInventory } from "./inventory";
const store = useInventory();
const t = (zh:string,en:string) => language()==="en-US" ? en : zh;
const sample = computed(()=>store.state.progress);
const retry = computed(()=>{
  const info = store.state.disk_retry;
  return info && !store.state.busy && store.last?.id===info[0] && store.latest?.id===info[0] ? info[1] : [];
});
const pending = ref(false);
const failed = ref(false);
async function retryFailed() {
  if (!retry.value.length || pending.value || store.state.paused || store.stale) return;
  pending.value = true;
  failed.value = false;
  try {
    if (await invoke("scan_disks",{quick:true,selection:retry.value,hash:false,reconcile:false})) await store.refresh();
  } catch { failed.value = true; }
  finally { pending.value = false; }
}
</script>
<template>
  <span v-if="store.state.busy && sample" data-coverage>
    {{ sample.mft_directories != null ? "MFT" : sample.quick ? t("文件索引","Indexing") : t("完整盘点","Full scan") }}
    · {{ t("跳过","Skipped") }} {{ sample.excluded + sample.links }}
    · {{ t("离线","Offline") }} {{ sample.offline }}
    · {{ t("读取失败","Read errors") }} {{ sample.errors }}
    <template v-if="store.state.remaining_roots"> · {{ t("待处理位置","Pending locations") }} {{ store.state.remaining_roots }}</template>
  </span>
  <div v-else-if="retry.length" class="retry-volumes">
    <button class="outline" data-retry-drives :disabled="pending || store.stale || store.state.paused" @click="retryFailed">
      {{ t("只补扫未完整覆盖的盘","Rescan incomplete drives only") }} · {{ retry.map(([letter])=>letter).join(", ") }}
    </button>
    <small>{{ t("其余盘的记录保留在扫描历史。","Other results remain in scan history.") }}</small>
    <span v-if="failed" role="alert">{{ t("无法开始，请核对原磁盘。","Could not start. Check the original drives.") }}</span>
  </div>
</template>
