<script setup lang="ts">
import { tr, displayMessage } from "./messages";
import BindingStatus from "./BindingStatus.vue";
import { computed, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { useInventory } from "./inventory";
const store = useInventory();
const task = computed(() => store.state.schedule);
const pending = ref(false),
  message = ref("");
const lastRequest = ref("");
const binding = computed(() => store.state.binding_event?.state);
const uncertain = computed(() => binding.value === "disconnect_pending" || binding.value === "still_bound");
const blocked = computed(() => pending.value || store.state.pairing || store.state.paused);
async function act(command: "pair_local" | "disconnect_local" | "dispatch", restore = false) {
  const plan = task.value;
  if (!plan || blocked.value) return;
  lastRequest.value = plan.request;
  pending.value = true;
  message.value = "";
  const disconnect = command === "disconnect_local";
  try {
    const ok = await invoke<boolean>(command, {
      request: plan.request,
      ...(restore ? { restore: true } : {}),
    });
    if (disconnect) message.value = ok ? "Hub 已撤销本次授权，本机加密记录已保留。" : "未执行断开。";
    else if (!ok) message.value = "操作未开始，请核对任务是否仍有效。";
  } catch (e) {
    message.value = disconnect ? "未确认断开，请到 Hub 核对授权状态。" :
      typeof e === "string" ? e : "无法完成操作，请检查独立 Client 和配对状态。";
  } finally {
    await store.refresh();
    if (disconnect && uncertain.value) message.value = "";
    pending.value = false;
  }
}
</script>
<template>
  <section>
    <h2>{{ tr('配对与调度') }}</h2>
    <BindingStatus v-if="!store.state.failure" />
    <p v-if="store.state.handoff_check" role="status">{{ tr(' 交接核验 · {0}', {
          checking: tr('正在查询接收方归属…'),
          matched: tr('启动时已确认分配给当前会话，尚未启动执行。'),
          mismatch: tr('接收会话、快照或版本不一致，未接管。'),
          unavailable: tr('无法核对，请检查授权或依赖。'),
        }[store.state.handoff_check]) }}
    </p>
    <template v-if="task">
      <b>{{ tr('{0} · 工单 {1}', task.tool, task.ticket) }}</b>
      <p>{{ tr(' 项目 ') }}{{ task.project }}<br />{{ tr('设备 ') }}{{ task.device || tr('待核验') }}<br />{{ tr('执行 ') }}{{ task.execution }}
      </p>
      <p v-if="task.origin">
        {{ task.origin }} ·
        {{ task.paired_locally ? tr('已匹配本机配对。首次连接请在 Hub 核对指纹和设备。') : tr('等待本机确认') }}
      </p>
      <p v-else>{{ tr('使用本次执行已有的独立配对，连接时由 Hub 核验。') }}</p>
      <button
        v-if="task.origin && !task.paired_locally && !uncertain"
        class="outline"
        :disabled="blocked"
        @click="act('pair_local')"
      >{{ tr(' 创建本机配对 ') }}</button>
      <button
        v-if="task.origin && !uncertain"
        data-restore-binding
        :disabled="blocked"
        @click="act('pair_local', true)"
      >{{ task.paired_locally ? tr('核对配对指纹') : tr(' 核对已有配对 ') }}</button>
      <button
        v-if="!uncertain && (!task.origin || task.paired_locally)"
        data-dispatch
        class="primary"
        :disabled="blocked"
        @click="act('dispatch')"
      >{{ tr(' 请求一次调度 ') }}</button>
      <button
        v-if="task.origin && task.paired_locally && binding !== 'disconnect_pending'"
        data-disconnect
        :disabled="blocked"
        @click="act('disconnect_local')"
      >{{ tr(' 断开本次配对 ') }}</button>
      <p>{{ tr('Hub 决定是否派发。收到任务后，仍需单独批准执行。') }}</p>
    </template>
    <p v-else-if="store.state.schedule_error" role="alert">{{ tr(' 无法核验原生计划，请从可信启动器重新发起。 ') }}</p>
    <p v-else>
      {{ store.state.proposal ? tr('本次调度状态见执行卡片。') : tr('暂无单独调度计划。Hub 开发任务请在任务中心上方查看。') }}
    </p>
    <p v-if="message && (!task || task.request === lastRequest)" role="status">
      {{ displayMessage(message) }}
    </p>
  </section>
</template>
<style scoped>
section {
  padding: 18px 22px;
  margin-bottom: 16px;
  overflow-wrap: anywhere;
}
h2 {
  margin-bottom: 10px;
}
p {
  font-size: 14px;
  color: #625a73;
  margin-bottom: 6px;
}
</style>
