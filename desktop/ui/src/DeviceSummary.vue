<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { ChevronRight, Monitor, RefreshCw } from "@lucide/vue";
import { DeckButton, DeckDialog } from "./design";
import { locale } from "./i18n";

const props = defineProps<{
  online: boolean;
  receiving?: boolean;
  paired?: boolean;
  paused?: boolean;
  restricted: boolean;
}>();
defineEmits<{ dismiss: []; inspect: []; configure: [] }>();
const t = (zh: string, en: string) => locale.value === "en-US" ? en : zh;
type Route = {
  workspace: string;
  device: string;
  agent: string;
  pending: boolean;
  workspace_access: boolean;
};
const machine = ref("");
const route = ref<Route>();
const reading = ref(false);
const failed = ref(false);
const unverified = computed(() => t("尚未核对", "Not verified"));
const label = computed(() => props.restricted ? t("授权待核对", "Check access")
  : props.online ? (props.receiving && !props.paused ? t("任务接收在线", "Receiver online") : t("Hub 已配对 · 任务接收离线", "Hub paired · Receiver offline"))
  : props.paired ? t("Hub 已离线", "Hub offline")
  : t("独立运行", "Local mode"));
const lastScope = computed(() => {
  if (!route.value) return unverified.value;
  return route.value.workspace_access ? t("工作区授权", "Workspace access")
    : t("项目授权", "Project access");
});

let generation = 0;
async function refresh() {
  const request = ++generation;
  route.value = undefined;
  failed.value = false;
  reading.value = true;
  try {
    const [status, identity] = await Promise.all([
      invoke<{computer?:string}>("access_status"),
      props.online && !props.restricted ? invoke<Route | null>("deck_device_summary") : null,
    ]);
    if (request !== generation) return;
    machine.value = status?.computer || "";
    if (props.online && !props.restricted && identity?.device && identity.workspace && identity.agent)
      route.value = identity;
  } catch {
    if (request === generation) failed.value = true;
  } finally {
    if (request === generation) reading.value = false;
  }
}
watch(() => [props.online, props.restricted, props.paired], refresh);
onMounted(() => {
  window.addEventListener("focus", refresh);
  void refresh();
});
onUnmounted(() => {
  generation++;
  window.removeEventListener("focus", refresh);
});
</script>
<template>
  <DeckDialog data-ux="device" drawer :title="t('设备连接', 'Device connection')" @dismiss="$emit('dismiss')">
    <div class="stack device-summary">
      <div class="machine"><Monitor aria-hidden="true" /><div>
        <h3>{{ machine || t('这台电脑', 'This computer') }}</h3>
        <span role="status">{{ label }}</span>
      </div></div>
      <p v-if="!paired">{{ t('本机项目、文件夹扫描和本机任务可以独立使用。需要处理远端请求时，可在 Hub 核对设备指纹并完成配对。','Projects, scans and local tasks work independently. To review remote requests, verify the device fingerprint in Hub and pair this computer.') }}</p>
      <p v-else-if="!online">{{ t('远端请求已暂停，本机工作不受影响。重新连接后需再次核对原有授权。','Remote requests are paused. Continue local work and recheck access after reconnecting.') }}</p>
      <template v-else>
        <DeckButton data-initial @click="$emit('configure')">{{ t('Hub 连接配置','Hub connection settings') }}<ChevronRight /></DeckButton>
        <dl>
          <div><dt>{{ t('工作区','Workspace') }}</dt><dd>{{ route?.workspace || unverified }}</dd></div>
          <div><dt>{{ t('设备代号','Device ID') }}</dt><dd>{{ route?.device || unverified }}</dd></div>
          <div><dt>Agent</dt><dd>{{ route?.agent || unverified }}</dd></div>
          <div><dt>{{ t('上次核对范围','Last checked scope') }}</dt><dd>{{ lastScope }}</dd></div>
          <div><dt>{{ t('项目同步','Project sync') }}</dt><dd>{{ !route ? unverified : route.pending ? t('等待同步','Pending') : t('上次已同步','Previously synced') }}</dd></div>
        </dl>
        <p class="note">{{ t('这里只显示上次核对的项目身份。请在设备设置中选择项目并重新核对，操作前会再次验证权限。','This is the last checked project identity. Select a project in device settings to recheck. Actions require a fresh permission check.') }}</p>
      </template>
      <p v-if="paused" role="status">{{ t("Deck 已暂停接收新任务。可在接收设置恢复，不会重新派发旧任务。","New requests paused. Resume in reception settings without resending old work.") }}</p>
      <p v-else-if="route?.pending">{{ t("配对保留。在设备设置中同步项目即可。","Your pairing is retained. Sync the project in device settings.") }}</p>
      <p v-if="failed" role="alert">{{ t('暂时无法读取本机记录。','Local records are unavailable.') }}
        <DeckButton kind="quiet" :busy="reading" @click="refresh"><RefreshCw />{{ t('重试','Retry') }}</DeckButton>
      </p>
      <DeckButton :kind="online?'secondary':'primary'" :data-initial="!online||undefined" data-device-settings @click="$emit('inspect')">
        {{ online || restricted ? t('查看设备设置','Device settings') : paired ? t('重新连接','Reconnect') : t('设置 Hub 连接','Set up Hub') }}
        <ChevronRight />
      </DeckButton>
    </div>
  </DeckDialog>
</template>
<style scoped>
.device-summary { min-width: 0; gap: 16px; }
.machine { display:flex; align-items:center; gap:12px; }
.machine > svg { color:var(--wu-accent); width:24px; height:24px; flex:none; }
.machine > div { min-width:0; overflow-wrap:anywhere; }
.machine h3, .device-summary p, dl, dd { margin:0; }
.machine span, .note { color:var(--wu-muted); font-size:13px; }
.device-summary p { line-height:1.6; }
dl { padding:4px 16px; border-radius:12px; background:var(--deck-canvas); }
dl > div { display:flex; gap:16px; justify-content:space-between; padding:12px 0; align-items:baseline; }
dl > div + div { border-top:1px solid var(--wu-divider); }
dt { flex:none; }
dd { text-align:right; overflow-wrap:anywhere; color:var(--wu-muted); font-size:13px; }
</style>
