<script setup lang="ts">
import { onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { Wrench } from "@lucide/vue";
import { language } from "./messages";
import { DeckButton, DeckNotice } from "./design";
const t = (zh: string, en: string) => (language() === "en-US" ? en : zh);
type Binding = {
  choice: "default" | "codex" | "disabled";
  revision: number;
  state: string;
  executor: string | null;
  version: string | null;
  expires_at: number | null;
};
const current = ref<Binding>();
const busy = ref(false);
const unknown = ref(false);
const labels: Record<string, string> = {
  disabled: t("已停用 AI 修复", "AI repair is off"),
  analysis_only: t(
    "默认 AI 没有可用的修复工具",
    "The default AI has no repair tools",
  ),
  executor_unavailable: t(
    "检查受支持的 Codex 版本和本机登录",
    "Check the supported Codex version and local sign-in",
  ),
  permission_required: t("尚未允许使用修复工具", "Tool access is off"),
  expired: t("修复权限已到期", "Repair permission expired"),
  identity_changed: t(
    "执行者或登录环境有变，原授权已失效",
    "The agent or login changed. Previous permission is invalid.",
  ),
  authorized: t(
    "可修正已授权的本机工作目录引用",
    "Can repair approved local working directory references",
  ),
};
async function refresh(action?: string) {
  if (busy.value) return;
  busy.value = true;
  try {
    const change =
      action && current.value
        ? {
            action,
            revision: current.value.revision,
            request_id: Array.from(crypto.getRandomValues(new Uint8Array(16))),
          }
        : null;
    const next = await invoke<Binding>("repair_agent", { change });
    if (!next || !(next.state in labels)) throw new Error();
    current.value = next;
    unknown.value = false;
  } catch {
    unknown.value = true;
  } finally {
    busy.value = false;
  }
}
onMounted(() => refresh());
</script>
<template>
  <div class="wu-row repair-agent" :aria-busy="busy">
    <Wrench aria-hidden="true" />
    <div class="wu-grow">
      <b>{{ t("本机自动修复", "Local automatic repair") }}</b>
      <p role="status">
        {{
          busy
            ? t("正在核对本机设置…", "Checking local settings…")
            : unknown
              ? t(
                  "设置结果未确认，请重新读取。",
                  "Settings unconfirmed. Read them again.",
                )
              : labels[current?.state || ""]
        }}
      </p>
      <p>
        {{
          t(
            "程序修复始终可用。切换执行者会清除原有修复权限。",
            "Program repairs remain available. Switching agents clears previous permission.",
          )
        }}
      </p>
    </div>
    <select
      :aria-label="t('修复执行者', 'Repair agent')"
      :disabled="busy || !current || unknown"
      :value="current?.choice"
      @change="
        refresh(
          ($event.target as HTMLSelectElement).value === 'disabled'
            ? 'disable'
            : ($event.target as HTMLSelectElement).value,
        )
      "
    >
      <option value="default">{{ t("跟随默认 AI", "Use default AI") }}</option>
      <option value="codex">Codex · OpenAI</option>
      <option value="disabled">
        {{ t("停用 AI 修复", "Disable AI repair") }}
      </option>
    </select>
    <DeckButton kind="quiet" :disabled="busy" @click="refresh()">{{
      t("重新读取", "Refresh")
    }}</DeckButton>
    <div v-if="current?.executor && !unknown" class="details">
      <DeckNotice>
        {{ current.executor }} {{ current.version }} ·
        {{
          t(
            "使用本机登录。去敏后的故障信息将发送给 OpenAI，可能消耗账号额度。仅限已授权的工作目录引用，不含远程操作。",
            "Uses local sign-in. Redacted evidence goes to OpenAI and may use your quota. Only authorized folder references can change. No remote actions.",
          )
        }}
        <span v-if="current.expires_at === 253402214400">{{ t("持续使用，直到撤销","Until revoked") }}</span>
        <span v-else-if="current.expires_at && current.state === 'authorized'"
          >{{ t("有效期至 ", "Expires ")
          }}{{ new Date(current.expires_at * 1000).toLocaleString() }}</span
        >
      </DeckNotice>
      <DeckButton
        v-if="
          current.state === 'permission_required' ||
          current.state === 'expired' ||
          current.state === 'identity_changed'
        "
        :disabled="busy"
        @click="refresh('allow_continuous')"
        >{{ t("持续允许修复引用", "Allow reference repairs until revoked") }}</DeckButton>
      <DeckButton v-if="['permission_required','expired','identity_changed'].includes(current.state)" :disabled="busy"
        @click="refresh('allow_day')"
        >{{
          t("允许修复引用 24 小时", "Allow reference repairs for 24 hours")
        }}</DeckButton
      >
      <DeckButton
        v-if="current.expires_at"
        kind="danger"
        :disabled="busy"
        @click="refresh('revoke')"
        >{{ t("撤销修复权限", "Revoke repair permission") }}</DeckButton
      >
    </div>
  </div>
</template>
<style scoped>
.repair-agent {
  flex-wrap: wrap;
  gap: 12px;
}
.repair-agent .wu-grow {
  flex: 1 1 240px;
  min-width: 0;
}
.repair-agent select {
  max-width: 100%;
}
.details {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px;
  flex: 1 0 100%;
  min-width: 0;
}
.details :deep(.dk-notice) {
  flex: 1 1 330px;
}
</style>
