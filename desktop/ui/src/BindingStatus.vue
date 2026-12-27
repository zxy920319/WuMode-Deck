<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import { computed, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { useInventory } from "./inventory";
const store = useInventory();
const pending = ref(false);
const notice = ref("");
const request = ref("");
const plan = computed(() => store.state.schedule);
const event = computed(() => store.state.binding_event);
const label = {
  confirmed: "上次核对时 Hub 已确认绑定",
  unconfirmed: "上次未能确认绑定，可能离线或授权已变化",
  revoked: "Hub 已确认撤销本次绑定",
  disconnect_pending: "未确认断开，已暂停调度。请只读核对绑定或到 Hub 查看。",
  still_bound: "回查时仍处于绑定状态。请核对后决定是否再次断开。",
};
async function probe() {
  const target = plan.value;
  if (
    !target?.origin ||
    !target.paired_locally ||
    store.state.paused ||
    store.state.pairing ||
    pending.value
  )
    return;
  pending.value = true;
  notice.value = "";
  request.value = target.request;
  try {
    if (!(await invoke<boolean>("probe_local", { request: target.request })))
      notice.value = "未执行核对。";
  } catch {
    notice.value = "未确认，未重新申请授权。";
  } finally {
    await store.refresh();
    pending.value = false;
  }
}
</script>
<template>
  <div v-if="plan || event" data-binding>
    <p v-if="store.state.paused">{{ tr('已暂停新任务，暂不核对 Hub。') }}</p>
    <p v-if="event">
      {{ displayMessage(label[event.state]) }} ·
      {{ new Date(event.at * 1000).toLocaleString(language()) }}
    </p>
    <p v-else-if="plan?.paired_locally">{{ tr('仅已核对本机配对，Hub 状态未知。') }}</p>
    <p v-else>{{ tr('尚未核对本次 Hub 绑定。') }}</p>
    <p v-if="plan?.origin && plan.paired_locally">
      {{ plan.origin }} · {{ tr('仅向此 Hub 发送本次计划的身份、能力与摘要以核对绑定。不发送任务正文，不申请租约或派发。') }}
    </p>
    <button
      class="outline"
      v-if="plan?.origin && plan.paired_locally"
      data-probe
      :disabled="pending || store.state.paused || store.state.pairing"
      @click="probe"
    >{{ tr(' 只读核对 Hub 绑定 ') }}</button>
    <p role="status" v-if="plan?.request === request && (notice || pending)">
      {{ pending ? tr('等待确认或核对…') : displayMessage(notice) }}
    </p>
  </div>
</template>
<style scoped>
[data-binding] {
  display: grid;
  justify-items: start;
  gap: 8px;
  margin-block: 10px 16px;
  overflow-wrap: anywhere;
}
[data-binding] p { margin: 0; line-height: 1.5; }
[data-binding] [role="status"] { color: #594971; font-weight: 600; }
</style>
