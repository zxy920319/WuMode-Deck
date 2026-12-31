<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { computed, onBeforeUnmount, ref } from "vue";
import { language, tr } from "./messages";
import { restoreFocus } from "./focus";
import type { Project } from "./hubProjects";

interface Route {
  key: string;
  project: Project;
  label: string;
  checked: number;
  previous: string | null;
}
interface Report {
  origin: string;
  remembered: boolean;
  partial?: boolean;
  remaining?: number;
  hub?: string;
  project?: string;
  products?: Record<string, string>;
}
type Action = "check" | "remember" | "apply" | "memory" | "deck" | "vault_check" | "vault";
const props = defineProps<{ disabled: boolean }>();
const emit = defineEmits<{ advanced: []; refresh: [] }>();
const open = ref(false), busy = ref(false), routes = ref<Route[]>([]);
const key = ref(""), target = ref(""), error = ref("");
const route = computed(() => routes.value.find(r => r.key === key.value));
const report = ref<Report>(), health = ref<Record<string,string>>();
const trigger = ref<HTMLButtonElement>();
const submit = ref<HTMLButtonElement>();
const addressInput = ref<HTMLInputElement>();
const resultPanel = ref<HTMLElement>();
let timer: ReturnType<typeof setTimeout> | undefined;
let generation = 0;
const states: Record<string, string> = {
  verified: "已核实", registered: "已登记，等待任务", checking: "等待接单回执",
  not_configured: "未配置", different_binding: "属于其他连接", not_selected: "未选中",
  applied: "已换址", unchanged: "无需更改", verified_preview: "预览通过",
  client: "需要更新匹配的 Deck 和 CLI 才能使用换址。",
  unsupported: "需要更新匹配的 Deck 和 CLI 才能使用换址。",
  origin: "请使用仅含主机和端口的新 HTTPS 地址。",
  offline: "目标离线或网络不可用。", certificate: "HTTPS 证书验证失败，请核对域名和证书。",
  identity: "无法确认原 Hub 身份，请停止换址并核对。",
  inactive: "凭据已停用，请到 Hub 核对设备状态。",
  restricted: "当前权限不足，请核对项目和设备的访问范围。",
  unauthorized: "目标服务拒绝访问，请核对已有授权。",
  anchor: "未保存原 Hub 身份。请在原机在线时保存，或通过可信渠道重新配对。",
  pending: "有待同步写入，请先核对原任务记录。", changed: "连接已变化，请重新核对。",
  busy: "有任务正在运行，请稍后重试。", assistant: "未能验证接单设备，请检查原设备授权。",
  cancelled: "已取消，未更改连接。", probe: "无法验证目标，请检查网络、证书与 Hub 版本。",
  verification_unavailable: "暂时无法核实目标连接，请检查网络。",
  unsafe_path: "配置路径未通过核验，已保留原配置。",
  incompatible_profile: "无法读取当前配置，请核对设备与项目。",
  concurrent_change: "配置已变化，请刷新后再试。",
  write_failed: "未能写入新地址，请核对配置文件。",
  verify_disk: "无法确认写入结果，请重新读取配置。",
  vault_verified: "原授权可用，本次只读核对。",
};
function describe(state: string) {
  return tr(Object.hasOwn(states, state) ? states[state] : "未通过，请重新核对连接。");
}
function reset() {
  generation++;
  clearTimeout(timer);
  report.value = undefined;
  health.value = undefined;
  error.value = "";
}
onBeforeUnmount(reset);
function request<T>(kind: string, extra = {}) {
  return invoke<T>("hub_relocation", { request: { kind, ...extra } });
}
async function load() {
  const prior = route.value;
  routes.value = await request<Route[]>("routes");
  key.value = (routes.value.find(r => r.key === key.value) ??
    routes.value.find(r => prior && r.project.device_id === prior.project.device_id &&
      r.project.project_id === prior.project.project_id &&
      r.project.workspace_id === prior.project.workspace_id &&
      r.project.use_device_flag === prior.project.use_device_flag) ?? routes.value[0])?.key ?? "";
}
async function toggle() {
  reset();
  open.value = !open.value;
  if (!open.value) return;
  busy.value = true;
  try { await load(); }
  catch (e) { error.value = describe(String(e)); }
  finally {
    busy.value = false;
    void restoreFocus(() => trigger.value);
  }
}
async function poll(seq: number, tries = 10) {
  try {
    const value = await request<Record<string,string>>("health", { key: key.value });
    if (seq !== generation) return;
    health.value = value;
    if (value.receiver === "checking" && tries > 0)
      timer = setTimeout(() => void poll(seq, tries - 1), 2500);
  } catch {
    if (seq === generation) health.value = { receiver: "unavailable", permission: "unavailable" };
  }
}
async function run(kind: Action) {
  if (busy.value || props.disabled || !route.value) return;
  const address = target.value.trim().replace(/\/$/, "");
  if (kind === "apply" && !address) return;
  const retry = kind === "vault_check" ? "vault" : ["vault","memory","deck"].includes(kind) ? kind : null;
  if (retry) {
    error.value = "";
    if (report.value?.products) delete report.value.products[retry];
  } else reset();
  const seq = generation;
  busy.value = true;
  try {
    const result = await request<Report>("run", {
      key: key.value, action: { kind, ...(kind === "apply" ? { target: address } : {}) },
    });
    if (seq !== generation) return;
    if (retry && !result.partial) {
      const state = result.products?.[retry];
      report.value = {
        ...report.value, ...result,
        products: { ...report.value?.products,
          [retry]: kind === "vault_check" && state === "verified_preview" ? "vault_verified" : state || "unavailable" },
      };
      if (retry !== "deck") return;
    } else {
      report.value = result;
      await load();
    }
    if (kind === "apply" || result.partial || kind === "deck" || kind === "check") emit("refresh");
    if (key.value) void poll(seq);
  } catch (e) { error.value = describe(String(e)); }
  finally {
    busy.value = false;
    if (seq === generation)
      void restoreFocus(() => (error.value ? addressInput.value : resultPanel.value) ?? trigger.value,
        kind === "apply" ? submit.value : undefined);
  }
}
</script>
<template>
  <div class="move">
    <button ref="trigger" class="wu-link" :aria-expanded="open" :disabled="busy || disabled" @click="toggle">
      {{ tr("更改 Hub 地址") }}
    </button>
    <div v-if="open" class="details">
      <template v-if="route">
        <label>{{ tr("选择已核对的项目") }}
          <select v-model="key" :disabled="busy" @change="reset(); target = ''">
            <option v-for="r in routes" :key="r.key" :value="r.key">{{ r.label }} · {{ r.project.origin }} · {{ r.project.device_id.slice(0,8) }}</option>
          </select>
        </label>
        <strong>{{ route.project.origin }}</strong>
        <p>{{ tr("项目 {0} · 设备 {1}", route.project.project_id, route.project.device_id) }}</p>
        <p>{{ tr("上次成功核对项目 {0}", new Date(route.checked * 1000).toLocaleString(language())) }}</p>
        <div class="controls">
          <button class="outline" :disabled="busy || disabled" @click="run('check')">{{ tr("重新核对连接") }}</button>
          <button class="wu-link" :disabled="busy || disabled" @click="run('remember')">{{ tr("保存 Hub 身份") }}</button>
        </div>
        <label>{{ tr("新 Hub 地址") }}
          <input ref="addressInput" v-model="target" type="url" autocomplete="off" spellcheck="false" placeholder="https://hub.example.com" :disabled="busy" @input="reset"/>
        </label>
        <p>{{ tr("仅同步同一设备、工作区和 Hub 下已核对的项目，不会增加权限。") }}</p>
        <button ref="submit" class="outline" :disabled="!target.trim() || busy || disabled" @click="run('apply')">{{ tr("预览并确认换址") }}</button>
        <div v-if="report" ref="resultPanel" role="status" tabindex="-1">
          <p>{{ report.remembered ? tr("已保存 Hub 身份") : tr("未保存 Hub 身份") }}</p>
          <p v-if="report.remaining" class="wu-warn">{{ tr("还有 {0} 个项目未完成同步", report.remaining) }}</p>
          <p v-else-if="report.partial" class="wu-warn">{{ tr("CLI 已换址。请核对项目连接并重试未完成的同步。") }}</p>
          <dl>
            <template v-if="report.hub"><dt>Hub</dt><dd>{{ describe(report.hub) }}</dd></template>
            <template v-if="report.project"><dt>{{ tr("项目连接") }}</dt><dd>{{ describe(report.project) }}</dd></template>
            <template v-for="(state, name) in report.products" :key="name">
              <dt>{{ name === "cli" ? "CLI" : name === "deck" ? "Deck" : name === "memory" ? "Memory" : "Vault" }}</dt><dd>{{ describe(state) }}</dd>
            </template>
            <template v-if="health">
              <dt>{{ tr("任务接收") }}</dt><dd>{{ describe(health.receiver) }}</dd>
              <dt>{{ tr("本机许可") }}</dt><dd>{{ describe(health.permission) }}</dd>
            </template>
          </dl>
        </div>
        <div v-if="route.previous" class="controls">
          <button class="wu-link" :disabled="busy || disabled" @click="run('deck')">{{ tr("仅重试 Deck") }}</button>
          <button class="wu-link" :disabled="busy || disabled" @click="run('memory')">{{ tr("仅重试 Memory") }}</button>
          <button class="wu-link" :disabled="busy || disabled" @click="run('vault_check')">{{ tr("只读核对保险库") }}</button>
          <button class="wu-link" :disabled="busy || disabled" @click="run('vault')">{{ tr("仅重试保险库") }}</button>
        </div>
        <p v-if="route.previous">{{ tr("只使用保险库已有授权。不会新增目录、盘点或清理文件。") }}</p>
      </template>
      <p v-else-if="!busy && !error">{{ tr("先在连接正常时选中项目并保存 Hub 身份。") }}</p>
      <p v-if="busy" role="status">{{ tr("正在核对连接…") }}</p>
      <p v-if="error" role="alert" class="wu-warn">{{ error }}</p>
      <div class="controls">
        <button class="wu-link" :disabled="busy" @click="emit('advanced')">{{ tr("本机连接诊断") }}</button>
      </div>
    </div>
  </div>
</template>
<style scoped>
.move { padding: 12px 16px; }
.details { display: grid; gap: 10px; min-width: 0; margin-top: 12px; overflow-wrap: anywhere; }
.details > * { min-width: 0; justify-self: start; }
.details strong { font-size: 16px; }
.details > p { margin: 0; }
.details [tabindex="-1"]:focus-visible { outline: 2px solid var(--wu-accent); outline-offset: 2px; }
.details label, .details [role=status] { width: 100%; }
.details [tabindex="-1"] { padding: 12px; box-sizing: border-box; background: #f6f3fc; border-radius: 8px; }
.details [tabindex="-1"] p { margin: 0 0 6px; }
.details dl { margin-bottom: 0; }
.details input, .details select { display: block; width: 100%; margin-top: 6px; box-sizing: border-box; }
.controls { display: flex; flex-wrap: wrap; gap: 12px; }
dl { display: grid; grid-template-columns: auto 1fr; gap: 6px 16px; }
dd { margin: 0; }
</style>
