<script setup lang="ts">
import { computed, ref, onMounted } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { language } from "./messages";
import { DeckButton } from "./design";
const t = (zh: string, en: string) => (language() === "en-US" ? en : zh);
type Route = { name: string; project: string; device: string; hub: boolean };
type Item = {
  operation: string;
  state: string;
  reason: string;
  rollback?: string;
  executor?: string;
  agent?: { calls: number; limit: number };
  next_action?: string;
  after?: Item;
  before?: Item;
};
type Run = {
  run_id: string;
  state: string;
  updated_at: number;
  items: Item[];
  success: number;
  pending: number;
  unverified: number;
  cancel_requested: boolean;
};
const routes = ref<Route[]>([]),
  project = ref(""),
  op = ref("skills"),
  run = ref<Run>(),
  check = ref<Item>(),
  history = ref<Run[]>([]),
  id = ref(""),
  busy = ref(false),
  notice = ref("");
const selected = computed(() =>
  routes.value.find((x) => x.project === project.value),
);
const local: Record<string, string> = {
  skills: t("官方技能", "Official skills"),
  "cursor.hook": "Cursor · Hook",
  cli: "CLI",
  "deck.capabilities": t("Deck 本机连接", "Deck connection"),
  "workspace.open": t("工作区引用", "Workspace folder"),
};
const projectOps: Record<string, string> = {
  "memory.local-charter": t("读取共享宪章", "Read shared charter"),
  "memory.status": t("记忆访问", "Memory access"),
  status: t("项目权限", "Project access"),
  repository: t("仓库保护", "Branch protection"),
  capabilities: t("服务能力", "Capabilities"),
};
const ops = computed(() => ({
  ...local,
  ...(project.value ? projectOps : {}),
}));
const labels: Record<string, string> = {
  complete: t("全部通过", "Complete"),
  partial: t("部分未恢复", "Partial"),
  running: t("进行中", "Running"),
  healthy: t("无需修复", "Healthy"),
  ready: t("可用", "Ready"),
  verified: t("已复验", "Verified"),
  failed: t("未恢复", "Failed"),
  blocked: t("受阻", "Blocked"),
  authorization_required: t("待授权", "Permission required"),
  waiting: t("等待恢复", "Waiting"),
  awaiting_event: t(
    "请在 Cursor 新建会话后继续复验",
    "Start a Cursor session, then resume",
  ),
  cancelled: t("已取消", "Cancelled"),
  unknown: t("暂时无法确认", "Unknown"),
  not_applicable: t("不适用", "Not applicable"),
  attention: t("需要检查", "Needs attention"),
  unverified: t("尚未验证", "Unverified"),
  restored: t("已回退", "Restored"),
  skipped_changed: t("目标已变化，未覆盖", "Changed, kept current version"),
};
let revision = 0;
function reset() {
  revision++;
  id.value = "";
  run.value = undefined;
  check.value = undefined;
  notice.value = "";
}
function routeChanged() {
  op.value = "skills";
  history.value = [];
  reset();
  void request("history");
}
async function request(action: string, operation = op.value, runId = id.value) {
  const control = ["cancel", "status"].includes(action);
  if (!control && busy.value) return;
  if (action === "repair") {
    reset();
    runId = id.value = crypto.randomUUID();
  } else if (action === "check") reset();
  else if (action === "status") {
    id.value = runId;
    check.value = undefined;
  }
  const epoch = revision;
  if (!control) busy.value = true;
  notice.value = "";
  try {
    const result = await invoke<any>("doctor", {
      query: {
        project: project.value,
        device: selected.value?.device || "",
        operation,
        action,
        run: runId,
      },
    });
    if (epoch !== revision) return;
    if (["routes", "enable", "disable"].includes(action)) {
      routes.value = result;
      return;
    }
    if (action === "history") {
      history.value = result;
      return;
    }
    if (action === "check") {
      check.value = result;
      return;
    }
    if (!result || result.run_id !== id.value || !Array.isArray(result.items))
      throw Error();
    run.value = result;
    history.value = [
      result,
      ...history.value.filter((x) => x.run_id !== result.run_id),
    ];
  } catch {
    if (epoch === revision)
      notice.value = t(
        "暂时无法核对。请检查本机 Client 的版本与授权，已有运行请按原编号查询。",
        "Unconfirmed. Check the trusted Client version and permission, then look up the original run.",
      );
  } finally {
    if (!control) busy.value = false;
  }
}
onMounted(async () => {
  await request("routes");
  await request("history");
});
</script>
<template>
  <section class="doctor" aria-label="WuMode Doctor">
    <h3>WuMode Doctor</h3>
    <div class="line">
      <select
        v-model="project"
        :aria-label="t('修复范围', 'Scope')"
        :disabled="busy"
        @change="routeChanged"
      >
        <option value="">{{ t("仅这台电脑", "This computer") }}</option>
        <option v-for="r in routes" :key="r.project" :value="r.project">
          {{ r.name }} · {{ r.device.slice(0, 8) }}
        </option>
      </select>
      <select
        v-model="op"
        :aria-label="t('原操作', 'Operation')"
        :disabled="busy"
        @change="reset"
      >
        <option v-for="(label, key) in ops" :key="key" :value="key">
          {{ label }}
        </option>
      </select>
      <DeckButton kind="quiet" :disabled="busy" @click="request('check')">{{
        t("仅检查", "Check only")
      }}</DeckButton>
      <DeckButton :disabled="busy" @click="request('repair')">{{
        t("修复此项", "Repair this")
      }}</DeckButton>
    </div>
    <p>
      {{
        t(
          "全部修复会检查下列范围，补全官方技能、恢复已保护的注册并重连受信服务。只有已授权的执行者可修改受保护的工作区引用。",
          "Repair all checks this scope, restores official skills and protected registrations, and reconnects trusted services. Only an authorized agent may change protected workspace references.",
        )
      }}
    </p>
    <p>{{ Object.values(ops).join(" · ") }}</p>
    <div class="line">
      <DeckButton
        kind="quiet"
        :disabled="busy"
        @click="request('repair', 'all')"
        >{{ t("自动修复全部", "Repair all") }}</DeckButton
      >
      <DeckButton kind="quiet" :disabled="busy" @click="request('history')">{{
        t("刷新记录", "Refresh history")
      }}</DeckButton>
    </div>
    <div v-if="selected" class="remote">
      <p>
        {{
          t(
            "允许此项目的 Hub 在本机检查或恢复已保护的 Cursor Hook，并读取去敏结果。需要有效的电脑连接和摘要权限。",
            "Allow this project's Hub to check or restore the protected Cursor hook and receive a redacted result. Requires a live link and summary access.",
          )
        }}
      </p>
      <DeckButton
        kind="quiet"
        :disabled="busy"
        @click="request(selected.hub ? 'disable' : 'enable')"
        >{{
          selected.hub
            ? t("关闭 Hub 修复", "Disable Hub repair")
            : t("允许 Hub 修复 Hook", "Allow Hub hook repairs")
        }}</DeckButton
      >
    </div>
    <p role="status">
      {{
        notice || (busy ? t("正在核对本机运行…", "Checking local run…") : "")
      }}
    </p>
    <p v-if="check">
      {{ labels[check.state] || check.state }} · {{ check.reason }}
      {{ check.next_action }}
    </p>
    <div v-if="id" class="line">
      <code>{{ id }}</code>
      <DeckButton kind="quiet" @click="request('status')">{{
        t("查看进度", "Check progress")
      }}</DeckButton>
      <DeckButton
        v-if="!busy && (!run || ['running', 'partial'].includes(run.state))"
        kind="quiet"
        @click="request('resume')"
        >{{ t("继续复验", "Resume") }}</DeckButton
      >
      <DeckButton
        v-if="busy || ['running', 'partial'].includes(run?.state || '')"
        kind="danger"
        @click="request('cancel')"
        >{{ t("取消并保留记录", "Cancel and keep record") }}</DeckButton
      >
    </div>
    <div v-if="run" class="result">
      <strong
        >{{ labels[run.state] || run.state }} ·
        {{ t("已通过 / 未决 / 未验证", "Passed / pending / unverified") }}
        {{ run.success }} / {{ run.pending }} / {{ run.unverified }}</strong
      >
      <p v-if="run.cancel_requested && run.state !== 'cancelled'">
        {{
          t("已请求取消，等待核对。", "Cancellation requested. Check status.")
        }}
      </p>
      <div v-for="item in run.items" :key="item.operation" class="item">
        <b>{{ ops[item.operation] || item.operation }}</b> ·
        {{ labels[item.state] || item.state }} · {{ item.executor }}
        <span v-if="item.agent">
          · {{ item.agent.calls }} / {{ item.agent.limit }}</span
        >
        <p v-if="item.rollback && item.rollback !== 'none'">
          {{ t("回退", "Rollback") }} ·
          {{ labels[item.rollback] || item.rollback }}
        </p>
        <p
          v-if="!['verified', 'healthy', 'not_applicable'].includes(item.state)"
        >
          {{ item.reason }} ·
          {{ item.after?.next_action || item.before?.next_action }}
        </p>
      </div>
    </div>
    <details v-if="history.length">
      <summary>
        {{ t("近期记录", "Recent runs") }} ({{ history.length }})
      </summary>
      <button
        v-for="row in history"
        :key="row.run_id"
        class="record"
        :disabled="busy"
        @click="request('status', '', row.run_id)"
      >
        {{ new Date(row.updated_at * 1000).toLocaleString() }} ·
        {{ labels[row.state] || row.state }} · {{ row.run_id }}
      </button>
    </details>
  </section>
</template>
<style scoped>
.doctor {
  padding: 16px;
  border-block-start: 1px solid #8884;
  overflow-wrap: anywhere;
  line-height: 1.55;
}
h3,
p {
  margin: 0 0 10px;
}
.line {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  align-items: center;
  margin-bottom: 12px;
}
select {
  max-width: 100%;
  min-height: 34px;
}
.remote,
.item,
.result {
  padding-block: 10px;
  border-block-start: 1px solid #8884;
}
.record {
  display: block;
  width: 100%;
  padding: 10px 0;
  text-align: start;
  background: none;
  color: inherit;
  white-space: normal;
  overflow-wrap: anywhere;
}
summary {
  cursor: pointer;
}
</style>
