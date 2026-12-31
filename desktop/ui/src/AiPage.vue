<script lang="ts">
import { ref, reactive } from "vue";
import { windowSession } from "./scanSession";
const useChecks = windowSession(() => ({
  installed: new Map<string,Promise<boolean>>(),
  results: reactive<Record<string,string>>({}),
  probing: ref(""),
}));
</script>
<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import Feedback from "./Feedback.vue";
import DataDestinations from "./DataDestinations.vue";
import ToolInstances from "./ToolInstances.vue";
import RelatedFeatures from "./RelatedFeatures.vue";
import { reveal } from "./deckNavigation";
import { onMounted, computed, nextTick, inject, type Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { Terminal, Monitor, ListChecks, Layers, X } from "@lucide/vue";
import { Bot } from "@lucide/vue";
import ModelChange from "./ModelChange.vue";
const change = ref<InstanceType<typeof ModelChange>>();
const showRepair = ref(false);
import ModelSettings from "./ModelSettings.vue";
import DoctorPanel from "./DoctorPanel.vue";
import RepairAgent from "./RepairAgent.vue";
import InstallCheck from "./InstallCheck.vue";
const t = (zh: string, en: string) => language() === "en-US" ? en : zh;
const hubConfigured = inject<Ref<boolean>>("hubConfigured", ref(true));
function openLibrary() { window.dispatchEvent(new CustomEvent("deck-go", {detail:"library"})); }
const uses = ["default", "explain", "ticket_review"] as const;
type Use = (typeof uses)[number];
type Profile = {
  preference: null | {
    model: string;
    endpoint: string;
    credential: string;
    protocol: string;
    timeout_seconds?: number;
  };
  revision: number;
  invalid: boolean;
  last_call?: {
    protocol: string;
    revision: number;
    version: string;
    model: string | null;
    recorded_at: number;
    outcome: string;
  } | null;
};
const saved = ref<Partial<Record<Use, Profile>>>({});
const rows = [
  { id: "explain", label: "本机分析", icon: Monitor },
  { id: "ticket_review", label: "工单审核", icon: ListChecks },
] as const;
const followers = computed(() => {
  if (rows.some(r => !saved.value[r.id] || changes.value[r.id] === "unknown")) return "跟随默认的用途尚未核对";
  const names = rows.filter(r => !saved.value[r.id]?.preference && !saved.value[r.id]?.invalid).map(r => displayMessage(r.label));
  return names.length ? tr('跟随默认的用途：{0}', names.join(language() === 'en-US' ? ', ' : '、')) : tr('各用途已单独配置');
});
const tools = [
  {
    protocol: "codex", name: "Codex", service: "OpenAI",
    unavailable: "请检查受支持的 Codex 版本，并在本机登录。",
    notice: " 使用 Codex 时，所选用途的内容会通过本机命令行发送给 OpenAI，可能消耗账号额度。跟随默认的用途也会一起切换。 ",
  },
  {
    protocol: "dsh", name: "DeepSeek Harness", service: "DeepSeek",
    unavailable: "请检查受支持的 DeepSeek Harness 版本。",
    notice: " 使用本机登录账号调用 deepseek-flash，内容会发送给 DeepSeek，可能消耗额度。登录失效时需重新登录，不会自动切换 API Key。 ",
  },
  {
    protocol: "agy", name: "Antigravity", service: "Google",
    unavailable: "请检查受支持的 Antigravity 版本。",
    notice: " 使用本机登录账号和 Antigravity 命令行默认模型，内容会发送给 Google，可能消耗额度。 ",
  },
  {
    protocol: "grok", name: "Grok", service: "xAI",
    unavailable: "请检查受支持的 Grok 版本。",
    notice: " 使用 Grok 时，所选用途的内容会通过本机命令行发送给 xAI，可能消耗账号额度。跟随默认的用途也会一起切换。 ",
  },
  {
    protocol: "codebuddy", name: "CodeBuddy", service: "腾讯",
    unavailable: "请检查 CodeBuddy 命令行是否安装并登录。",
    notice: " 使用 CodeBuddy 时，所选用途的内容会通过本机命令行发送给 腾讯，可能消耗账号额度。跟随默认的用途也会一起切换。 ",
  },
].map(tool => {
  const { protocol, name, service } = tool;
  const provider = protocol === "codebuddy" ? "Tencent" : service;
  return reactive({
    ...tool,
    model: {
      protocol,
      endpoint: protocol + "://local",
      model: name + " (" + provider + ")",
      credential: "anonymous",
      timeout_seconds: 90,
    },
    ready: undefined as boolean | undefined,
    failed: false,
    checking: false,
    chosen: computed(() => uses.filter(k => saved.value[k]?.preference?.protocol === protocol)),
  });
});
type LocalTool = typeof tools[number];
const native = new Map(tools.map(tool => [tool.protocol, tool]));
async function checkTool(tool: LocalTool, force = true) {
  if (tool.checking) return;
  tool.checking = true;
  tool.failed = false;
  if (force) delete results[probeKey(tool.model)];
  try {
    if(force || !installed.has(tool.protocol)) {
      installed.set(tool.protocol,invoke<boolean>(tool.protocol + "_available").then(v=>v===true));
    }
    tool.ready = await installed.get(tool.protocol)!;
  } catch {
    tool.failed = true;
    installed.delete(tool.protocol);
  } finally {
    tool.checking = false;
  }
}
function toggleUse(event: Event, tool: LocalTool, purpose: Use) {
  const input = event.target as HTMLInputElement;
  input.checked = !input.checked;
  const clear = purpose !== "default" && tool.chosen.includes(purpose);
  void choose(purpose, clear ? "-1" : tool.protocol);
}
function purposeList(tool: LocalTool) {
  if (tool.chosen.length) return tool.chosen.map(k => tr(useNames[k])).join("、");
  return tool.protocol === "dsh" ? tr("分析与审核") : tr("开发、分析与审核");
}
function selectable(m: Model) {
  const cli = native.get(m.protocol);
  return m.credential === "anonymous" && (!cli || cli.ready === true);
}
function describe(m: Model) {
  const cli = native.get(m.protocol);
  if (!cli) return m.endpoint;
  const route =
    m.protocol === "dsh"
      ? "本机账号 · deepseek-flash · 不自动切换 API Key"
      : "本机登录 · 命令行默认模型";
  return tr('{0} · 发送给 {1}，可能消耗额度', tr(route), displayMessage(cli.service));
}
function supportsReview(m: Model) {
  return (
    native.has(m.protocol) ||
    (m.credential === "anonymous" &&
      /^http:\/\/(127\.0\.0\.1|localhost)([:/]|$)/.test(m.endpoint))
  );
}
function effective(p: Use) {
  const own = saved.value[p];
  return own?.invalid || own?.preference ? own : saved.value.default;
}
const { probing, results, installed } = useChecks();
const probeMessages: Record<string,string> = {
  ok: "连接成功",
  login: "请在本机工具中登录后重试",
  missing: "未找到程序，请检查安装位置",
  installation: "无法核验程序来源或安装文件，请检查安装",
  unsupported: "当前工具缺少所需命令，请检查安装",
  timeout: "连接超时，请重试",
  offline: "无法连接，请检查网络或服务地址",
  credential: "缺少凭据，请检查密钥配置",
  settings: "配置已变化，请重新检查",
  changed: "配置或窗口状态已变化，请重试",
  busy: "另一个连接测试正在进行",
  invalid: "服务已响应，但返回格式不兼容",
  provider: "调用失败，请检查服务或账号后重试",
  signing: "请在 Codex 完成登录，然后重新检查",
};
function probeKey(m: Model) {
  const purpose=active(m);
  return JSON.stringify([m.protocol,m.endpoint,m.model,m.credential,m.timeout_seconds,purpose,purpose&&saved.value[purpose]?.revision]);
}
function result(m: Model) {return results[probeKey(m)]}
function probeText(m: Model) {
  if(!probing.value && result(m)==="login" && m.protocol!=="codex" && native.has(m.protocol))
    return "请在 "+native.get(m.protocol)!.name+" 中重新登录，完成后点“重新测试”。";
  return probing.value===probeKey(m) ? "正在测试连接…" : probeMessages[result(m)] || "";
}
async function probe(m: Model) {
  if(probing.value||busy.value)return;
  const key=probeKey(m);
  probing.value=key;
  try {
    await invoke("test_ai_connection",{preference:{...m},purpose:active(m)??null});
    results[key]="ok";
    const tool=native.get(m.protocol);
    if(tool){tool.failed=false;tool.ready=true;installed.set(tool.protocol,Promise.resolve(true));}
  }catch(e){
    const reason=String(e);
    const tool=native.get(m.protocol);
    if(tool){
      if (["login","missing","installation","unsupported"].includes(reason)) tool.ready=false;
      installed.delete(tool.protocol);
    }
    if(reason!=="denied")results[key]=Object.hasOwn(probeMessages,reason)?reason:
      ["fields","truncated","format"].includes(reason)?"invalid":"provider";
  }finally{probing.value=""}
}
const installation = ref<InstanceType<typeof InstallCheck>>();
async function locate(tool:LocalTool){
  await open("tool");
  await nextTick();
  await installation.value?.locate(tool.protocol);
}
async function login(tool:LocalTool){
  const key=probeKey(tool.model);
  try{await invoke("login_codex");results[key]="signing"}catch{results[key]="installation"}
}
const connection = computed(() => {
  const profile = saved.value.default;
  if (!profile?.preference) return "";
  if (probeText(profile.preference)) return probeText(profile.preference);
  const cli = native.get(profile.preference.protocol);
  if (cli?.ready === false) return "命令行不可用，请检查安装和登录";
  const recent = rows.filter(r => effective(r.id) === profile && callHistory(r.id))
    .map(r => saved.value[r.id]!.last_call!).sort((a,b) => b.recorded_at - a.recorded_at)[0];
  return recent ? callResults[recent.outcome] || callResults.unconfirmed : "连接未验证";
});
const callResults: Record<string, string> = {
  success: "上次调用成功",
  login: "上次登录验证失败，请重新登录",
  offline: "上次未能连接模型服务，请检查网络",
  timeout: "上次响应超时，请稍后重试",
  length: "上次输入超限，请精简内容",
  format: "上次回复格式异常，请重试",
  interrupted: "上次调用中断，请核对授权和连接",
  delivery: "上次报告未确认送达，请到 Hub 核对",
  failed: "上次调用失败，请检查服务",
  unconfirmed: "最近一次调用尚未确认完成",
};
function callHistory(p: Use) {
  const call = saved.value[p]?.last_call;
  const profile = effective(p);
  if (
    !call ||
    !profile?.preference ||
    call.protocol !== profile.preference.protocol ||
    call.revision !== profile.revision ||
    !native.get(call.protocol)?.ready
  )
    return "";
  const time = new Date(call.recorded_at * 1000).toLocaleString(language());
  return [
    displayMessage(callResults[call.outcome] || callResults.unconfirmed),
    time,
    "CLI " + call.version,
    call.model ?? tr('命令行默认模型（具体型号未上报）'),
  ].join(" · ");
}
const reviewRoute = computed(() => {
  const profile = effective("ticket_review");
  const model = profile?.preference;
  if (!model || profile?.invalid || !supportsReview(model) || changes.value.ticket_review === "unknown" || changes.value.default === "unknown")
    return displayMessage(purposeInfo("ticket_review"));
  return model.model + " · " + describe(model);
});
function purposeInfo(p: Use) {
  const profile = effective(p);
  if (profile?.invalid) return "配置无效，请重新选择。";
  const model = profile?.preference;
  if (!model) return "尚未选择模型";
  const cli = native.get(model.protocol);
  if (cli) {
    if (cli.ready === undefined) return cli.checking ? "正在检查本机命令行…" : t("尚未检查，请在本机工具检查中开始检查。","Run a local tool check to verify availability.");
    if (!cli.ready)
      return "命令行检查未通过，请检查安装和登录。不会自动切换模型。";
    const consent =
      p === "ticket_review" ? "在 Hub 确认后发送" : "核对摘要后发送";
    return tr('{0}。{1}，实际调用时验证权限。', describe(model), tr(consent));
  }
  if (p === "ticket_review" && !supportsReview(model))
    return "此接口不能用于 Hub 审核。请选择本机命令行或免密的本机 HTTP 模型。";
  return p === "ticket_review"
    ? "本机 HTTP 服务 · 连接后检查模型列表"
    : "核对服务地址与摘要后发送";
}
function same(a?: Model | null, b?: Model | null) {
  return a && native.has(a.protocol)
    ? a.protocol === b?.protocol
    : a?.protocol === b?.protocol && a?.model === b?.model &&
      a?.endpoint === b?.endpoint && a?.credential === b?.credential &&
      a?.timeout_seconds === b?.timeout_seconds;
}
type Model = NonNullable<Profile["preference"]>;
const library = ref<Model[]>([]);
const models = computed(() => {
  const list: Model[] = [];
  for (const m of [
    ...uses.map((p) => saved.value[p]?.preference),
    ...library.value,
    ...tools.filter(t => t.ready || t.chosen.length).map(t => t.model),
  ]) {
    if (m && !list.some((item) => same(m, item))) list.push(m);
  }
  return list;
});
function active(m: Model) {
  return uses.find((p) => same(saved.value[p]?.preference, m));
}
function selected(p: Use) {
  return models.value.findIndex((m) => same(m, saved.value[p]?.preference));
}
const removing = ref<Model>();
const removalFailed = ref<Model>();
async function remove(m: Model) {
  if (active(m) || removing.value || busy.value || removalFailed.value) return;
  removing.value = m;
  busy.value = true;
  ++generation;
  try {
    const updated = await bounded(invoke<Model[]>("ai_catalog", { remove: m }));
    if (!Array.isArray(updated) || updated.some(item => same(item, m)))
      throw new Error("unconfirmed");
    library.value = updated;
  } catch {
    removalFailed.value = m;
  } finally {
    removing.value = undefined;
    busy.value = false;
  }
  if (!removalFailed.value) await read();
}
const profileEditor = ref<InstanceType<typeof ModelSettings>>();
function dismissEditor() {
  if (profileEditor.value) profileEditor.value.beforeLeave(() => dialog.value?.close());
  else dialog.value?.close();
}
const dialog = ref<HTMLDialogElement>(),
  mode = ref(""),
  purpose = ref<Use>("default"),
  message = ref(""),
  busy = ref(false);
const useNames = { default: "默认 AI", explain: "本机分析", ticket_review: "工单审核" };
type SaveState = "pending" | "saved" | "unknown" | "checked" | "reading";
const changes = ref<Partial<Record<Use, SaveState>>>({});
const toolUse = ref<Use>();
function feedback(p: Use) {
  const state = changes.value[p];
  const label = useNames[p];
  const current = p !== "default" && !saved.value[p]?.preference && !saved.value[p]?.invalid
    ? "跟随默认 · " + name("default") : name(p);
  switch (state) {
    case "pending": return { tone: "info", title: "正在保存" + label + "设置…" } as const;
    case "reading": return { tone: "info", title: "正在读取" + label + "设置…" } as const;
    case "saved": return { tone: "success", title: label + "已保存在本机 · " + current, detail: "尚未验证连接。" } as const;
    case "checked": return { tone: "info", title: label + "当前设置 · " + current, detail: "已重新读取本机配置，尚未验证连接。" } as const;
    default: return { tone: "warning", title: label + "的模型更改尚未确认", detail: "请重新读取本机配置，核对当前生效的选项。" } as const;
  }
}
async function bounded<T>(request: Promise<T>) {
  let timer = 0;
  try {
    return await Promise.race([request, new Promise<never>((_, reject) => {
      timer = window.setTimeout(() => reject(new Error("timeout")), 6000);
    })]);
  } finally {
    clearTimeout(timer);
  }
}
async function checkUse(p: Use) {
  if (busy.value) return;
  busy.value = true;
  ++generation;
  changes.value[p] = "reading";
  try {
    const profile = await bounded(invoke<Profile>("model_settings_read", { purpose: p }));
    if (!profile || !Number.isInteger(profile.revision)) throw new Error("unconfirmed");
    saved.value[p] = profile;
    changes.value[p] = "checked";
  } catch {
    changes.value[p] = "unknown";
  } finally {
    busy.value = false;
  }
}
let generation = 0;
async function read() {
  if (busy.value) return;
  const id = ++generation;
  try {
    const profiles = await bounded(Promise.all(
      uses.map((purpose) =>
        invoke<Profile>("model_settings_read", { purpose }),
      ),
    ));
    const catalog = await bounded(invoke<Model[]>("ai_catalog", { remove: null }));
    if (!Array.isArray(catalog)) throw new Error("unconfirmed");
    if (id === generation) {
      library.value = catalog;
      removalFailed.value = undefined;
      saved.value = Object.fromEntries(uses.map((p, i) => [p, profiles[i]]));
      if (message.value === "无法读取 AI 设置，请重新检查。") message.value = "";
      for (const p of uses) {
        if (changes.value[p] === "saved" || changes.value[p] === "checked") delete changes.value[p];
      }
    }
  } catch {
    if (id === generation) message.value = "无法读取 AI 设置，请重新检查。";
  }
}
function refreshTools(force = true) {
  void read();
  for (const tool of tools) void checkTool(tool,force);
}
onMounted(() => void read());
const checked = computed(() => tools.some(tool => tool.ready !== undefined));
function name(p: Use) {
  const s = saved.value[p];
  return s?.invalid
    ? tr("配置需要检查")
    : s?.preference?.model || (p === "default" ? tr("尚未选择 AI") : tr("跟随默认"));
}
async function open(view: string, p: Use = "default") {
  if (view === "tool") toolUse.value = uses.find((k) => changes.value[k] === "unknown");
  mode.value = view;
  purpose.value = p;
  await nextTick();
  if (!dialog.value?.open) dialog.value?.showModal();
  else {
    dialog.value.scrollTop = 0;
    dialog.value.querySelector<HTMLButtonElement>(".wu-dialog-close")?.focus({ preventScroll: true });
  }
}
function add() {
  open("add");
}
defineExpose({ add });
async function assign(p: Use, event: Event) {
  const select = event.target as HTMLSelectElement;
  const source = select.value;
  select.value = String(selected(p));
  if (source === "edit") {
    open("model", p);
    return;
  }
  await choose(p, source);
}
async function choose(p: Use, source: string) {
  const profile = saved.value[p];
  if (!profile || busy.value || changes.value[p] === "unknown") return;
  busy.value = true;
  try {
    const preference =
      native.get(source)?.model ?? models.value[Number(source)];
    if (
      source !== "-1" &&
      (!preference ||
        !selectable(preference) ||
        (p === "ticket_review" && !supportsReview(preference)))
    )
      return;
    if (!profile.invalid && same(profile.preference, preference) && source !== "-1") return;
    ++generation;
    const target = source === "-1" ? tr('跟随默认') : preference.model;
    const scope = tr('{0}将改为「{1}」。{2}', displayMessage(useNames[p]), target, p === "default" ? displayMessage(followers.value) : "");
    const decision = await change.value?.review(p,scope);
    if (!decision || decision === "cancelled" || !change.value) return;
    changes.value[p] = "pending";
    if (mode.value === "tool") toolUse.value = p;
    const update = (acknowledged = false) => bounded(invoke<Profile | null>("model_settings_update", {
      ...(acknowledged ? { acknowledged } : {}),
      purpose: p,
      expected: profile.revision,
      edit:
        source !== "-1" ? { action: "save", preference } : { action: "clear" },
    }));
    let updated = await update(decision === "confirmed");
    if (updated === null) {
      if (!(await change.value?.confirm(scope))) {
        delete changes.value[p];
        return;
      }
      updated = await update(true);
    }
    if (!updated || updated.invalid || updated.revision !== profile.revision + 1) throw new Error("unconfirmed");
    saved.value[p] = updated;
    changes.value[p] = "saved";
    if (mode.value === "tool") dialog.value?.close();
  } catch {
    changes.value[p] = "unknown";
  } finally {
    busy.value = false;
  }
}
</script>
<template>
  <div class="ai-discovery" data-ux="tools">
    <h2>{{ t("我的 AI","My AI") }}</h2>
    <button class="wu-link" @click="reveal('model')">{{ t("默认模型配置","Default model settings") }} →</button>
  </div>
  <p>{{ t("选择默认 AI 不会变更已创建任务的工具或权限。","Selecting a default AI keeps existing tasks and permissions unchanged.") }}</p>
  <div class="wu-lead model-lead" data-ux="model">
    <Bot class="model-icon" :size="48" aria-hidden="true" />
    <div class="wu-grow">
      <h2>{{ tr('默认 AI · {0}', name("default")) }}</h2>
      <p>{{ tr('整次盘点解释和手动粘贴工单审核各自设置本机模型，不跟随这里的默认 AI。') }}</p>
      <p>
        {{ saved.default?.preference ? displayMessage(describe(saved.default.preference)) : tr('选择用于分析和审核的模型') }}
      </p>
      <p v-if="saved.default?.preference && !saved.default.invalid && changes.default !== 'unknown'">{{ tr('已保存 · {0}', displayMessage(connection)) }}</p>
      <p>{{ tr('{0}。更改配置可能使未完成的结果失效。 ', displayMessage(followers)) }}</p>
      <p>{{ t('功能单独指定的模型优先。整次盘点、粘贴审核和开发执行不跟随默认 AI。','Feature overrides take precedence. Whole scans, pasted reviews and development tasks keep separate settings.') }}</p>
    </div>
    <div class="default-controls">
      <select
        v-if="models.length"
        :aria-label="tr('默认 AI')"
        :disabled="busy || !saved.default || changes.default === 'unknown'"
        :value="selected('default')"
        @change="assign('default', $event)"
      >
        <option disabled value="-1">{{ tr('选择默认 AI') }}</option>
        <option
          v-for="(m, i) in models"
          :key="i"
          :value="i"
          :disabled="!selectable(m)"
        >
          {{ m.model }} ·
          {{ native.has(m.protocol) ? tr('本机命令行') : m.endpoint }}
        </option></select
      ><button
        class="outline"
        data-model-settings
        :aria-expanded="mode === 'model'"
        @click="open('model')"
      >
        {{ models.length ? tr('配置模型') : tr('切换默认 AI') }}
      </button>
    </div>
  </div>
  <Feedback v-if="changes.default && mode !== 'tool'" v-bind="feedback('default')" reveal class="use-feedback">
    <button v-if="changes.default === 'unknown'" :disabled="busy" @click="checkUse('default')">{{ tr('重新读取') }}</button>
  </Feedback>
  <Feedback v-if="message && !mode" class="use-feedback" tone="warning" :title="displayMessage(message)" reveal>
    <button :disabled="busy" @click="read()">{{ tr('重新读取') }}</button>
  </Feedback>
  <DataDestinations :revision="JSON.stringify(uses.map(k => saved[k]?.revision))" :review="reviewRoute" :hub="hubConfigured"
    :base="changes.default==='unknown' ? tr('未核对') : name('default')"
    :analysis="changes.explain==='unknown' ? tr('未核对') : name('explain')" />
  <h2 class="wu-title">{{ tr('按用途选择') }}</h2>
  <div class="wu-panel">
    <div class="wu-row">
      <Terminal />
      <div class="wu-grow">
        <b>{{ tr('开发任务') }}</b>
        <p v-if="!hubConfigured">{{ t("本机工作树任务按次选择工具，登录和执行授权需单独核对。","Choose a CLI per local task. Verify login and execution permissions separately.") }}</p>
        <p v-else>{{ tr(' 本机工作树任务可选择 Codex、DeepSeek Harness、Antigravity、Grok 或 CodeBuddy。Hub 受托任务沿用手机上选择的工具。 ') }}</p>
      </div>
      <button class="wu-link" @click="open('tool')">{{ tr('管理本机工具') }}</button>
    </div>
    <details class="repair-settings" @toggle="showRepair=($event.target as HTMLDetailsElement).open">
      <summary>{{ t("WuMode Doctor · 自动修复与权限","WuMode Doctor · Automatic repairs and permissions") }}</summary>
      <DoctorPanel v-if="showRepair" />
      <RepairAgent v-if="showRepair" :key="saved.default?.revision" />
    </details>
    <template v-for="r in rows" :key="r.id">
    <div class="wu-row">
      <component :is="r.icon" />
      <div class="wu-grow">
        <b>{{ displayMessage(r.label) }}</b>
        <p v-if="r.id === 'explain'">{{ tr('解释 CPU 采样和空间地图中的文件、目录') }}</p>
        <p :data-purpose="r.id">{{ displayMessage(purposeInfo(r.id)) }}</p>
        <p v-if="callHistory(r.id)" class="wu-muted" :data-last-call="r.id">
          {{ displayMessage(callHistory(r.id)) }}
        </p>
      </div>
      <select
        :aria-label="displayMessage(r.label)"
        :disabled="busy || !saved[r.id] || changes[r.id] === 'unknown'"
        :value="selected(r.id)"
        @change="assign(r.id, $event)"
      >
        <option value="-1">{{ tr('跟随默认 · {0}', name("default")) }}</option>
        <option
          v-for="(m, i) in models"
          :key="i"
          :value="i"
          :disabled="
            !selectable(m) || (r.id === 'ticket_review' && !supportsReview(m))
          "
        >
          {{ m.model }} ·
          {{ native.has(m.protocol) ? tr('本机命令行') : m.endpoint }}
        </option>
        <option value="edit">{{ tr('单独配置…') }}</option>
      </select>
    </div>
    <Feedback v-if="changes[r.id] && mode !== 'tool'" :data-purpose-feedback="r.id"
      v-bind="feedback(r.id)" reveal class="use-feedback">
      <button v-if="changes[r.id] === 'unknown'" :disabled="busy" @click="checkUse(r.id)">{{ tr('重新读取') }}</button>
    </Feedback>
    </template>
  </div>
  <h2 class="wu-title ai-heading" tabindex="-1" data-ux="check">{{ t("本机工具检查","Check local tools") }}<button class="wu-link" @click="add">{{ tr('添加 AI') }}</button><button
      class="wu-link" data-check-tools :disabled="tools.some(tool=>tool.checking)"
      @click="
        message = '';
        refreshTools();
      "
    >{{ checked ? tr(' 重新检查 ') : t("开始检查","Start check") }}</button>
  </h2>
  <h3>{{ t('命令行开发工具','Development CLIs') }}</h3>
  <p>{{ t('沿用各工具的本机登录。安装、保存配置和连接测试均不会授予开发执行权限。','Uses each tool’s local login. Installation, saved preferences and connection tests do not grant permission to execute tasks.') }}</p>
  <div class="wu-panel">
    <div v-for="tool in tools" :key="tool.protocol" class="wu-row">
      <Terminal />
      <div class="wu-grow">
        <b>{{ tool.name }}</b>
        <ToolInstances v-if="tool.protocol === 'agy'" account-only :tools="{agy:'AGY'}" />
        <p v-if="probeText(tool.model)" role="status" :class="result(tool.model)==='ok'?'wu-ok':'wu-muted'">{{ tr(probeText(tool.model)) }}</p>
        <p v-else>{{ displayMessage(describe(tool.model)) }}{{ language() === 'en-US' ? '. ' : '。' }}{{ purposeList(tool) }}</p>
      </div>
      <span :class="tool.ready ? 'wu-ok' : 'wu-muted'">{{
        tool.checking ? tr('检查中') : tool.failed ? t("检查失败","Check failed") : tool.ready === undefined ? t("未检查","Not checked") : tool.protocol === 'codex'
          ? tool.ready ? tr('可用') : tr('需检查安装或登录')
          : tool.ready ? tr('已安装') : tr('需检查安装')
      }}</span>
      <label v-if="tool.ready" class="wu-default">
        <input
          type="checkbox"
          :aria-label="tr('将本机 ' + tool.name + ' 设为默认 AI')"
          :checked="tool.chosen.includes('default')"
          :disabled="busy || !saved.default || changes.default === 'unknown' || tool.chosen.includes('default')"
          @change="toggleUse($event, tool, 'default')"
        />{{ tr('设为默认') }}
      </label>
      <button v-if="tool.failed" class="wu-link" @click="checkTool(tool)">{{tr('重新检测')}}</button>
      <button v-else-if="tool.protocol==='codex' && result(tool.model)==='login'" class="primary" @click="login(tool)">{{tr('去登录')}}</button>
      <button v-else-if="['missing','installation'].includes(result(tool.model))" class="wu-link" @click="locate(tool)">{{tr('检查安装位置')}}</button>
      <button v-else-if="['unsupported','signing'].includes(result(tool.model))" class="wu-link" @click="checkTool(tool)">{{tr('重新检测')}}</button>
      <button class="wu-link" :aria-label="tr('测试连接')+' · '+tool.name" :disabled="busy || !!probing || tool.checking" @click="probe(tool.model)">{{result(tool.model) && result(tool.model)!=="ok" ? tr("重新测试") : tr("测试连接")}}</button>
      <button class="wu-link" @click="open('tool')">{{ tr('管理') }}</button>
    </div>
  </div>
  <h3>{{ t('分析服务','Analysis services') }}</h3>
  <p>{{ t('本机或兼容接口可配置为分析默认。工单审核仅支持本机免密 HTTP 或受支持的命令行。','Set a local or compatible service for analysis. Ticket review requires local anonymous HTTP or a supported CLI.') }}</p>
  <div class="wu-panel">
    <div
      class="wu-row"
      v-for="(m, i) in models.filter((x) => !native.has(x.protocol))"
      :key="i"
    >
      <Layers />
      <div class="wu-grow">
        <b>{{ m.model }}</b>
        <p v-if="probeText(m)" role="status" :class="result(m)==='ok'?'wu-ok':'wu-muted'">{{tr(probeText(m))}}</p>
        <p>
          {{ m.endpoint }} · {{ m.credential === 'anonymous' ? t('免密','Anonymous') : t('已配置凭据','Stored credential') }} · {{ supportsReview(m) ? tr('分析与审核') : tr('仅分析') }}
        </p>
      </div>
      <button class="wu-link" :aria-label="tr('测试连接')+' · '+m.model" :disabled="busy || !!probing || !!removing" @click="probe(m)">{{ result(m)&&result(m)!=='ok'?tr('重新连接'):tr('测试连接') }}</button>
      <span class="wu-muted">{{ active(m) ? tr('已配置') : tr('已保存') }}</span>
      <button
        v-if="active(m)"
        class="wu-link"
        @click="open('model', active(m))"
      >{{ result(m) && result(m)!=='ok' ? tr('检查配置') : tr(' 管理 ') }}</button>
      <button v-else class="wu-link" :disabled="busy || !!removing || !!removalFailed" @click="remove(m)">
        {{ removing && same(removing, m) ? tr('正在移除…') : tr('移除') }}
      </button>
      <Feedback v-if="removalFailed && same(removalFailed, m)" class="removal-error"
        tone="warning" :title="tr('移除结果尚未确认，请重新读取模型列表。')" reveal>
        <button :disabled="busy" @click="read()">{{ tr('重新读取') }}</button>
      </Feedback>
    </div>
    <div class="wu-row">
      <Terminal />
      <div class="wu-grow">
        <b>{{ tr('本机工具检查') }}</b>
        <p>{{ tr('DSH、AGY 等 · 检查安装或选择其他程序') }}</p>
      </div>
      <button class="wu-link" @click="open('tool')">{{ tr('管理') }}</button>
    </div>
  </div>
  <h3>{{ t('模型文件','Model files') }}</h3>
  <button class="outline" @click="openLibrary">{{ t('打开本机模型库','Open local model library') }}</button>
  <RelatedFeatures page="tools" />
  <dialog
    class="wu-dialog"
    :class="{ 'wu-dialog--model': mode === 'model' }"
    ref="dialog"
    aria-labelledby="ai-dialog-title"
    @cancel.prevent="dismissEditor"
    @close="mode = ''"
  >
    <header>
      <div class="wu-dialog-heading">
        <h2 id="ai-dialog-title">
          {{ mode === "tool" ? tr('命令行工具') : mode === "model" ? tr('配置模型') : tr('添加 AI') }}
        </h2>
        <p v-if="mode === 'model'">{{ tr('选择用于分析与审核的服务和模型。') }}</p>
      </div>
      <button
        class="wu-dialog-close"
        type="button"
        :aria-label="tr('关闭')"
        @click="dismissEditor"
      >
        <X aria-hidden="true" />
      </button>
    </header>
    <template v-if="mode === 'add'">
      <div class="wu-row">
        <Terminal />
        <div>{{ t('命令行开发工具 · 使用本机登录','Development CLIs · local login') }}<p>{{ tr('Codex、DSH、Antigravity、Grok、CodeBuddy 等开发工具') }}</p>
        </div>
        <button class="outline" @click="open('tool')">{{ tr('选择工具') }}</button>
      </div>
      <div class="wu-row">
        <Layers />
        <div>{{ t('分析服务 · 本机模型或兼容接口','Analysis services · local models or compatible endpoints') }}<p>{{ tr('Ollama、llama.cpp、OpenAI 兼容接口') }}</p>
        </div>
        <button class="primary" @click="open('model')">{{ tr('配置模型') }}</button>
      </div></template
    >
    <template v-if="mode === 'tool'">
      <template v-for="tool in tools" :key="tool.protocol">
        <div class="wu-row">
          <Terminal />
          <div class="wu-grow">
            <b>{{ tr('本机 ' + tool.name) }}</b>
            <p>{{
              tool.checking ? tr('正在检查…') : tool.ready===undefined ? t("未检查","Not checked") : !tool.ready ? tr(tool.unavailable)
                : tool.protocol === 'codex' ? tr('已核验安装和登录状态') : tr('已核验安装 · 首次调用时验证账号')
            }}</p>
          </div>
          <button class="outline" @click="checkTool(tool)" :disabled="tool.checking">{{ tr(' 重新检查 ') }}</button>
        </div>
        <p>{{ tr(tool.notice) }}</p>
        <label class="wu-row" v-for="k in uses" :key="k">
          <input
            type="checkbox"
            :aria-label="tool.name + ' · ' + tr(useNames[k])"
            :checked="tool.chosen.includes(k)"
            :disabled="
              busy || !saved[k] || changes[k] === 'unknown' ||
              (!tool.ready && !tool.chosen.includes(k)) ||
              (k === 'default' && tool.chosen.includes(k))
            "
            @change="toggleUse($event, tool, k)"
          />
          <span class="wu-grow">{{ {
            default: tr('设为默认 AI'),
            explain: tr('单独用于本机分析'),
            ticket_review: tr('单独用于工单审核'),
          }[k] }}</span><small>{{ name(k) }}</small>
        </label>
      </template>
      <p v-if="message" role="status">{{ displayMessage(message) }}</p>
      <Feedback v-if="toolUse && changes[toolUse]" v-bind="feedback(toolUse)" class="tool-feedback" reveal>
        <button v-if="changes[toolUse] === 'unknown'" :disabled="busy" @click="checkUse(toolUse)">{{ tr('重新读取') }}</button>
      </Feedback>
      <InstallCheck ref="installation" /></template>
    <ModelSettings ref="profileEditor"
      :followers="followers"
      v-if="mode === 'model'"
      :initial-purpose="purpose"
      @changed="read"
      @manage-tools="open('tool')"
    />
  </dialog>
  <ModelChange ref="change" />
</template>

<style scoped>
.ai-discovery {display:flex; flex-wrap:wrap; align-items:center; justify-content:space-between; gap:12px;}
.ai-discovery h2 {margin:0; font-size:18px;}
.ai-heading + .wu-panel p[role="status"] { display:block; margin-top:4px; white-space:normal; }
.ai-heading { display:flex; align-items:center; gap:12px; }
.ai-heading button:first-of-type { margin-left:auto; }
.ai-heading button { margin:0; }
.ai-heading + .wu-panel .wu-row { flex-wrap:wrap; gap:12px; }
.ai-heading + .wu-panel .wu-grow { min-width:min(200px,100%); }

.repair-settings summary { cursor:pointer; padding: 14px 16px; font-weight:600; }
.model-lead .model-icon { flex-shrink:0; width:48px; height:48px; padding:10px; background:#f0ebff; border-radius:14px; color:#6545b9; margin:0 4px; }
.use-feedback { margin-block: 10px; }
.removal-error { flex-basis: 100%; }
.wu-panel .use-feedback { margin: 0 14px 14px; }
.tool-feedback { position: sticky; bottom: 0; z-index: 1; }
.model-lead .default-controls {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  align-items: center;
}
.model-lead .default-controls select { margin: 0; text-overflow: ellipsis; }
.model-lead h2 { font-size: 20px; }
@media (max-width: 980px) {
  .wu-lead.model-lead > .default-controls { flex-basis: 100%; max-width: 100%; padding-left: 88px; }
}
.wu-dialog:not(.wu-dialog--model) {
  padding: 0 22px 18px;
  scroll-padding: 80px 0 100px;
}
.wu-dialog:not(.wu-dialog--model) > header {
  position: sticky;
  top: 0;
  z-index: 2;
  background: white;
  padding: 14px 0;
  margin: 0;
  border-bottom: 1px solid var(--wu-divider);
}
.wu-dialog > label.wu-row { margin: 0; padding: 10px 14px; }
.wu-dialog > label:has(input:enabled):hover { background: #faf8fe; }
.wu-dialog > label > small { padding: 0; margin: 0; color: var(--wu-muted); }
.wu-dialog > p { font-size: 14px; line-height: 1.65; color: var(--wu-muted); margin: 6px 12px 12px; }
.wu-dialog > div.wu-row { padding: 16px 12px 10px; }
</style>
