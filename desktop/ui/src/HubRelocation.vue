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
  target?: string;
  partial?: boolean;
  hub?: string;
  project?: string;
  products?: Record<string, string>;
}
type Action = "check" | "remember" | "preview" | "apply" | "memory" | "deck" | "vault_check" | "vault";
const props = defineProps<{ disabled: boolean }>();
const emit = defineEmits<{ pair: []; advanced: []; refresh: [] }>();
const open = ref(false), busy = ref(false), routes = ref<Route[]>([]);
const key = ref(""), target = ref(""), error = ref("");
const route = computed(() => routes.value.find(r => r.key === key.value));
const report = ref<Report>(), health = ref<Record<string,string>>();
const preview = ref("");
const trigger = ref<HTMLButtonElement>();
const addressInput = ref<HTMLInputElement>();
const resultPanel = ref<HTMLElement>();
function discard() {
  reset();
  void restoreFocus(() => addressInput.value);
}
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
  inactive: "授权已失效或被拒绝，请核对原授权。", unauthorized: "授权已失效或被拒绝，请核对原授权。",
  anchor: "未保存原 Hub 身份。请在原机在线时保存，或通过可信渠道重新配对。",
  pending: "有待同步写入，请先核对原任务记录。", changed: "连接已变化，请重新核对。",
  busy: "有任务正在运行，请稍后重试。", assistant: "未能验证接单设备，请检查原设备授权。",
  cancelled: "已取消，未更改连接。", probe: "无法验证目标，请检查网络、证书与 Hub 版本。",
  compatibility_conflict: "保险库绑定冲突，已保留原配置。",
  retry_compatibility: "兼容连接尚未同步，请仅重试保险库。",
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
  error.value = preview.value = "";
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
  if (kind === "apply" && (!preview.value || preview.value !== address)) return;
  const move = kind === "preview" || kind === "apply";
  const vault = kind === "vault_check" || kind === "vault";
  if (vault) {
    error.value = "";
    if (report.value?.products) delete report.value.products.vault;
  } else reset();
  const seq = generation;
  busy.value = true;
  try {
    const result = await request<Report>("run", {
      key: key.value, action: { kind, ...(move ? { target: address } : {}) },
    });
    if (seq !== generation) return;
    if (vault) {
      const state = result.products?.vault;
      report.value = {
        ...result, ...report.value, hub: result.hub,
        products: { ...report.value?.products,
          vault: kind === "vault_check" && state === "verified_preview" ? "vault_verified" : state || "unavailable" },
      };
      return;
    }
    report.value = result;
    if (kind === "preview" && result.target === address && result.hub === "verified") {
      preview.value = address;
      return;
    }
    await load();
    if (kind === "apply" || result.partial || kind === "deck" || kind === "check") emit("refresh");
    if (key.value) void poll(seq);
  } catch (e) { error.value = describe(String(e)); }
  finally {
    busy.value = false;
    if (seq === generation)
      void restoreFocus(() => (error.value ? addressInput.value : resultPanel.value) ?? trigger.value);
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
          <button v-if="!report?.remembered" class="wu-link" :disabled="busy || disabled" @click="run('remember')">{{ tr("保存 Hub 身份") }}</button>
        </div>
        <label>{{ tr("新 Hub 地址") }}
          <input ref="addressInput" v-model="target" type="url" autocomplete="off" spellcheck="false" placeholder="https://hub.example.com" :disabled="busy" @input="reset"/>
        </label>
        <p>{{ tr("仅同步此项目已有的连接，不会增加权限。") }}</p>
        <button v-if="!preview" class="outline" :disabled="!target.trim() || busy || disabled" @click="run('preview')">{{ tr("测试并预览") }}</button>
        <div v-if="report" ref="resultPanel" role="status" tabindex="-1">
          <p>{{ report.remembered ? tr("已保存 Hub 身份") : tr("未保存 Hub 身份") }}</p>
          <p v-if="report.partial" class="wu-warn">{{ tr("CLI 已换址，请分别重试其他连接。") }}</p>
          <template v-if="preview">
            <strong>{{ tr("可信身份已匹配。请核对项目和设备。") }}</strong>
            <p>{{ route.label }} · {{ route.project.workspace_id }}</p>
            <p>{{ report.origin }} → {{ preview }}</p>
          </template>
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
        <div v-if="preview" class="controls">
          <button class="primary" :disabled="busy || disabled" @click="run('apply')">{{ tr("确认换址") }}</button>
          <button class="outline" @click="discard">{{ tr("放弃预览") }}</button>
        </div>
        <div v-else-if="route.previous" class="controls">
          <button class="wu-link" :disabled="busy || disabled" @click="run('deck')">{{ tr("仅重试 Deck") }}</button>
          <button class="wu-link" :disabled="busy || disabled" @click="run('memory')">{{ tr("仅重试 Memory") }}</button>
          <button class="wu-link" :disabled="busy || disabled" @click="run('vault_check')">{{ tr("只读核对保险库") }}</button>
          <button class="wu-link" :disabled="busy || disabled" @click="run('vault')">{{ tr("仅重试保险库") }}</button>
        </div>
        <p v-if="route.previous && !preview">{{ tr("只使用保险库已有授权。不会新增目录、盘点或清理文件。") }}</p>
      </template>
      <p v-else-if="!busy && !error">{{ tr("先在连接正常时选中项目并保存 Hub 身份。没有可信记录时，请重新配对。") }}</p>
      <p v-if="busy" role="status">{{ tr("正在核对连接…") }}</p>
      <p v-if="error" role="alert" class="wu-warn">{{ error }}</p>
      <div class="controls">
        <button class="wu-link" :disabled="busy || disabled" @click="emit('pair')">{{ tr("重新配对") }}</button>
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
