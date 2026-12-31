<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import { receiverMessage, receptionReady } from "./receiver";
import { invoke } from "@tauri-apps/api/core";
import { ref, computed, onMounted, onUnmounted, watch } from "vue";
import { Monitor, Boxes, ShieldCheck, Cloud, Layers } from "@lucide/vue";
import DeviceArt from "./DeviceArt.vue";
import ProjectBrowser from "./ProjectBrowser.vue";
const props = defineProps<{ check?: string; paused?: boolean; collapsed?: boolean; workspaceBrowser?: boolean }>();
const emit = defineEmits<{ tasks: []; advanced: []; ai: []; refresh: [] }>();
const developmentAgent = ref("codex");
type Grant = { project: string; repository: string; agent: string; mode: "manual" | "draft" | "conditional"; revision: string; delivery: boolean };
type Link = {
  onlineProjects?: string[];
  managed?: boolean;
  grants?: Grant[];
  mergeMode?: "draft" | "manual" | "conditional";
  mergeRevision?: string;
  developmentAgent?: string;
  device: string;
  development?: string | null;
  phase?: string;
  reviewProblem?: string | null;
  origin: string;
  code: string;
  projects: number;
  model: string;
};
const reviewProblems: Record<string, string> = {
  login: "上次审核未完成，请在所选命令行工具中重新登录。",
  offline: "上次审核未能连接模型服务，请检查网络后重试。",
  timeout: "上次审核响应超时，请稍后重试。",
  format: "上次审核的工单或回复格式不完整，未提交报告。",
  length: "上次审核的输入超出命令行限制，请精简工单内容。",
  interrupted: "上次审核中断或超时，请检查模型登录和网络。",
  delivery: "上次审核未确认送达，请到 Hub 核对工单状态。",
};
const link = ref<Link | null>(),
  address = ref(""),
  error = ref(""),
  busy = ref(false),
  manual = ref(false),
  choices = ref<string[]>([]),
  checked = ref(""),
  details = ref(false),
  forget = ref(false);
const verified = computed(() => props.check === "verified"),
  connected = computed(() => !!link.value?.projects && (!link.value.phase || link.value.phase === "online"));
const managedDenied = computed(() => !!link.value?.managed && link.value.phase === "unconfirmed");
const ready = computed(
  () =>
    connected.value && receptionReady(props.check, link.value?.model) && !props.paused,
);
const pending = ref(false);
const resuming = computed(
  () => link.value?.phase === "recovering" || link.value?.phase === "checking",
);
const unavailable = computed(() => link.value?.phase === "unavailable");
const title = computed(() =>
  pending.value && link.value && !connected.value
    ? "请在 Hub 确认连接"
    : !verified.value
      ? "暂不能接收任务"
      : props.paused
        ? "新任务已暂停"
        : link.value === undefined
          ? "正在检查设备连接"
          : !link.value
            ? props.workspaceBrowser ? (language()==="en-US" ? "Receiver offline" : "任务接收离线") : "这台电脑还未连接 Hub"
            : managedDenied.value
              ? (language()==="en-US" ? "Receiver offline · Check access in Hub" : "任务接收离线 · 请在 Hub 核对授权")
            : unavailable.value
              ? "暂时无法核对 Hub 状态"
              : !connected.value
                ? resuming.value
                  ? link.value.phase === "checking"
                    ? "正在检查 Hub 连接"
                    : "正在恢复任务接收"
                  : "等待 Hub 确认连接"
                : !link.value.model
                  ? "已连接，选择审核模型"
                  : "这台电脑可以接收任务",
);
let timer = 0,
  live = true;
async function sync(action = "read") {
  if (busy.value || !props.check || (!verified.value && !["read","start","open","forget"].includes(action))) return;
  busy.value = true;
  clearTimeout(timer);
  try {
    if (action === "discover") {
      error.value = "";
      choices.value = await invoke<string[]>("assistant_boards");
      if (!live) return;
      if (choices.value.length !== 1) {
        address.value = "";
        manual.value = true;
        return;
      }
      address.value = choices.value[0];
      action = "start";
    }
    if (
      action === "start" &&
      !/[?&]project=[0-9a-f-]{36}(&|$)/i.test(address.value.trim())
    ) {
      error.value =
        "未找到 Hub 连接信息。请重试自动查找，或粘贴具体看板的完整链接，项目列表页无法用于手动连接。";
      return;
    }
    if (action === "pause") {
      await invoke("assistant_pause");
      emit("refresh");
    }
    link.value = await invoke<Link | null>("assistant_connection", {
      start: action === "start" ? address.value.trim() : null,
      forget: action === "forget" ? link.value?.device : null,
      open: action === "open",
    });
    if (connected.value || !link.value) pending.value = false;
    if (action === "start" && link.value && live) {
      pending.value = true;
      manual.value = false;
      action = "open";
      await invoke("assistant_connection", {
        start: null,
        forget: null,
        open: true,
      });
    }
    checked.value = new Date().toLocaleTimeString(language());
    if (action === "read" && connected.value) error.value = "";
    if (action !== "read") {
      error.value = "";
      manual.value = false;
      forget.value = false;
    }
  } catch {
    if (action === "read") link.value = undefined;
    if (action === "discover") {
      manual.value = true;
      choices.value = [];
    }
    error.value =
      action === "open"
        ? "未能打开浏览器，请点击「打开 Hub 核对」重试。"
        : action === "discover"
          ? "暂时无法查找 Hub，请检查网络后重试。"
          : action === "start"
            ? "无法建立连接，请检查完整的 HTTPS 看板链接。"
            : "未能读取设备连接状态，请稍后重试。";
    if (action === "start") manual.value = true;
  } finally {
    busy.value = false;
    if (live && !document.hidden) timer = window.setTimeout(() => sync(), 4000);
  }
}
const configuring = ref(false);
const grants = computed<Grant[]>(() => link.value?.grants ?? (link.value?.development ? [{
  project: "", repository: link.value.development, agent: link.value.developmentAgent || "codex",
  mode: link.value.mergeMode || "manual", revision: link.value.mergeRevision || "", delivery: !!link.value.mergeMode,
}] : []));
const modes = [
  ["manual", "我来合并", "我在 GitHub 审核并合并，Deck 确认后关闭工单。"],
  ["draft", "只交草稿", "AI 创建草稿后停止。合并和关闭工单都由我处理。"],
  ["conditional", "通过检查和审核后自动合并", "派发时还需允许自动合并。目标分支须受保护，最新提交通过检查和审核后，Deck 合并并关闭工单。"],
] as const;
const agentLabel = (id: string) => (new Map([["codex","Codex"],["dsh","DeepSeek Harness"],["agy","Antigravity"],["grok","Grok"],["codebuddy","CodeBuddy"]])).get(id) || id;
const selectedMode = (mode: string) => tr(modes.find(m => m[0] === mode)?.[1] || "我来合并");
const grantNote = ref("");
async function setMergeMode(grant: Grant, mode: string) {
  const current = link.value;
  if (!current || configuring.value || busy.value || mode === grant.mode) return;
  grantNote.value = "";
  configuring.value = true;
  developmentError.value = "";
  try {
    await invoke("project_merge_policy", {
      device: current.device, repository: grant.repository, revision: grant.revision, mode,
    });
    await sync();
    const saved = grants.value.find(g => g.repository === grant.repository);
    grantNote.value = saved?.mode === mode ? tr("已保存交付方式") : tr("交付方式未更改");
  } catch {
    developmentError.value = "合并策略变更未确认，请核对当前项目和权限。";
  } finally {
    configuring.value = false;
  }
}
const developmentError = ref("");
const developmentHints = new Map<string, string>([
  ["duplicate", "此项目已开启手机开发，无需重复添加。"],
  ["repository", "请选择本机 Git 主仓库的根目录。还没建仓库时，可先在 Hub 管理工单。"],
  ["remote", "请核对 origin，开发授权需要 https://github.com/组织/仓库.git 格式。"],
  ["origin", "读不到仓库的远程地址，请先设置 Git 远程仓库 origin。"],
  ["client", "无法从任务 Client 读取项目。请检查设备连接与 Client 状态。"],
  ["access", "未能匹配仓库，部分项目核验失败。请检查 Hub 连接与项目执行权限。"],
  ["project", "未找到匹配的项目。请核对 Hub 绑定仓库和本机 Client 的项目授权。"],
  ["ambiguous", "多个项目匹配此仓库。请在 Hub 核对重复绑定。"],
  ["tool_install", "未能验证所选工具。请检查本机安装路径、版本和工具可用性。"],
  ["tool_login", "所选工具未就绪。请检查工具登录状态与命令行支持。"],
  ["storage", "无法保存开发授权。请检查本机数据目录是否可写。"],
]);
async function configureDevelopment(remove?: Grant, project?: string, agent = developmentAgent.value) {
  if (!link.value || configuring.value || busy.value) return;
  configuring.value = true;
  developmentError.value = "";
  try {
    grantNote.value = "";
    const before = grants.value.length;
    await invoke("mobile_development", {
      device: link.value.device,
      enable: !remove, agent,
      ...(project ? { project } : {}),
      ...(remove ? { repository: remove.repository, revision: remove.revision } : {}),
    });
    await sync();
    if (link.value && grants.value.length !== before)
      grantNote.value = remove ? tr("已停止接收该项目的开发任务") : tr("已开启手机开发");
  } catch (error) {
    developmentError.value =
      (typeof error === "string" && developmentHints.get(error)) ||
      "未能更改开发授权。请重新检查设备连接后再试。";
  } finally {
    configuring.value = false;
  }
}
defineExpose({ sync, ready, connected, configureDevelopment, grants, configuring,
  onlineProjects: computed(() => link.value?.onlineProjects),
  managedDenied,
  device: computed(() => link.value?.device),
  origin: computed(() => link.value?.origin),
  projects: computed(() => link.value?.projects),
  missing: computed(() => link.value === null),
  resuming, unavailable, checked,
  problem: computed(() => link.value?.reviewProblem ? reviewProblems[link.value.reviewProblem] : ""), development: computed(() => link.value ? !!link.value.development : undefined), title });
const configured = ref("正在读取…");
async function readModel() {
  type Profile = { invalid: boolean; preference?: { model: string } };
  try {
    const get = (purpose: string) =>
      invoke<Profile>("model_settings_read", { purpose });
    const review = await get("ticket_review");
    const profile =
      review.invalid || review.preference ? review : await get("default");
    configured.value = profile.invalid
      ? "模型配置需要检查"
      : profile.preference?.model || "选择本机 AI";
  } catch {
    configured.value = "无法读取本机配置";
  }
}
function visibilityChanged() {
  clearTimeout(timer);
  if (!document.hidden) void sync();
}
onMounted(() => {
  document.addEventListener("visibilitychange", visibilityChanged);
  visibilityChanged();
  if (props.collapsed) watch(() => props.collapsed, readModel, { once: true });
  else void readModel();
});
onUnmounted(() => {
  document.removeEventListener("visibilitychange", visibilityChanged);
  live = false;
  clearTimeout(timer);
});
</script>
<template>
  <div v-show="!collapsed" class="wu-lead" :class="{ warn: !ready }">
    <DeviceArt :ok="ready" :paused="paused" />
    <div class="wu-grow">
      <h2>{{ displayMessage(title) }}</h2>
      <p v-if="receiverMessage(check)">
        {{ tr('{0} 无需重复配对。 ', displayMessage(receiverMessage(check))) }}</p>
      <p v-else-if="check === 'distribution'">{{ tr(' 此版本未通过任务接收所需的安装检查。请检查安装包和文件组件。 ') }}</p>
      <p v-else-if="!verified">{{ tr('尚未确认任务组件状态。') }}</p>
      <p v-else-if="paused">{{ tr('恢复后继续接收任务，也会恢复本机任务队列。') }}</p>
      <p v-else-if="managedDenied">{{ title }}</p>
      <p v-else-if="link === null && workspaceBrowser">{{ language()==="en-US" ? "Workspace access and task reception are checked separately." : "工作区访问与任务接收分别核对。" }}</p>
      <p v-else-if="link === null">{{ tr(' 首次连接会打开 Hub。核对短码并确认一次，即可接收所有现有和新建项目的审核任务，不会开放本机文件。 ') }}</p>
      <p v-else-if="pending && link && !connected">{{ tr(' 请在 ') }}{{ link.origin }}{{ tr(' 核对短码 ') }}<b>{{ link.code }}</b>{{ tr('，确认后自动连接所有项目。 ') }}</p>
      <p v-else-if="unavailable">{{ tr(' 请检查网络和 Hub 是否可用。连接信息已保留，恢复后会自动重试，无需重新配对。 ') }}</p>
      <p v-else-if="resuming">
        {{ link?.phase === "recovering" ? tr('Hub 已确认这台电脑。重启后可能需要约 30 秒，WuMode 会自动重试，无需重新配对。') : tr('正在向 Hub 核对设备状态，请稍候。') }}
      </p>
      <p v-else-if="link && !connected">
        {{ link.origin }}{{ tr(' · 首次连接请核对 ') }}<b>{{ link.code }}</b>{{ tr('。已确认过请检查网络和 Hub 设备状态。 ') }}</p>
      <p v-else-if="connected">
        {{ ready ? tr('Hub 工单审核使用 {0}', link?.model) : tr('请检查审核 AI 的服务或登录状态。') }}
      </p>
      <p v-if="ready && link?.reviewProblem" role="status">
        {{ displayMessage(reviewProblems[link.reviewProblem]) }}
      </p>
      <div class="wu-actions">
        <button v-if="!verified" class="primary" @click="emit('advanced')">{{ tr(' 检查组件 ') }}</button>
        <button
          v-else-if="paused"
          class="primary"
          :disabled="busy"
          @click="sync('pause')"
        >{{ tr(' 恢复新任务 ') }}</button>
        <button
          v-else-if="link === null && !workspaceBrowser"
          class="primary"
          :disabled="busy"
          @click="sync('discover')"
        >
          {{ busy ? tr('正在查找 Hub…') : manual ? tr('重新查找 Hub') : tr('连接这台电脑') }}
        </button>
        <button
          v-else-if="
            link && !link.managed && !connected && (pending || (!resuming && !unavailable))
          "
          class="primary"
          :disabled="busy"
          @click="sync('open')"
        >{{ tr(' 打开 Hub 核对 ') }}</button>
        <button
          v-else-if="connected && !ready"
          class="primary"
          @click="emit('ai')"
        >{{ tr(' 选择 AI ') }}</button>
        <button v-else-if="ready" class="primary" @click="emit('tasks')">{{ tr(' 查看任务 ') }}</button>
        <button
          v-if="verified && connected && !paused"
          class="outline"
          :disabled="busy"
          @click="sync('pause')"
        >{{ tr('暂停整台电脑接收新任务') }}</button>
        <button class="wu-link" @click="details = !details">
          {{ tr('{0}诊断详情 ', details ? tr('收起') : tr('查看')) }}</button>
      </div>
      <div v-if="!verified && !paused" class="wu-actions">
        <button v-if="link === null" class="outline" @click="manual = true">{{ tr('通过看板链接接入项目') }}</button>
        <button v-else-if="link && !link.managed && !connected" class="outline" :disabled="busy" @click="sync('open')">{{ tr('在 Hub 核对连接') }}</button>
      </div>
      <div v-if="manual && !link" class="wu-actions">
        <select
          v-if="choices.length > 1"
          v-model="address"
          :aria-label="tr('选择 Hub')"
        >
          <option value="">{{ tr('选择 Hub') }}</option>
          <option v-for="url in choices" :key="url" :value="url">
            {{ url.split("/app/")[0] }}
          </option>
        </select>
        <input
          v-else
          class="wu-grow"
          v-model="address"
          :placeholder="tr('未发现 Hub，可粘贴完整看板链接手动连接')"
          :aria-label="tr('Hub 项目看板链接')"
        />
        <button
          class="primary"
          :disabled="busy || !address.trim()"
          @click="sync('start')"
        >{{ tr(' 继续 ') }}</button>
      </div>
      <p role="alert" v-if="error">{{ displayMessage(error) }}</p>
      <p v-if="details">
        {{ link?.origin || (link === null ? tr('尚未连接 Hub') : tr('Hub 状态待核对')) }} ·
        {{ verified ? tr('任务组件已通过启动检查。') : tr('组件尚未通过检查。') }}<button class="wu-link" @click="emit('advanced')">{{ tr('组件与诊断') }}</button>
      </p>
    </div>
  </div>
  <section class="mobile-grant wu-panel" v-if="verified && link && (grants.length || (connected && !paused))">
    <div class="grant-heading">
      <strong>{{ tr("手机开发") }} · {{ tr("{0} 个项目", grants.length) }}</strong>
      <details v-if="connected && !paused" class="manual-repo" :open="collapsed === undefined && !grants.length">
        <summary>{{ tr("手动添加仓库") }}</summary>
        <label>{{ tr("执行任务的 AI") }} <select v-model="developmentAgent">
            <option value="codex">Codex</option>
            <option value="dsh">DeepSeek Harness</option>
            <option value="agy">Antigravity</option>
            <option value="grok">{{ tr('Grok（关闭沙箱）') }}</option>
            <option value="codebuddy">{{ tr('CodeBuddy（自动批准）') }}</option>
        </select></label>
        <button class="outline" :disabled="configuring || busy" @click="configureDevelopment()">{{tr("选择仓库并核对授权")}}</button>
      </details>
    </div>
    <p v-if="!grants.length">{{ tr("在上方选择 Hub 项目，Deck 会从常用目录匹配仓库。只审核工单无需设置。") }}</p>
    <details v-for="grant in grants" :key="grant.repository" class="grant-item">
      <summary>
        <span>{{ grant.repository.replace(/^https:\/\/github\.com\//, "").replace(/\.git$/, "") }}</span>
        <span>{{ agentLabel(grant.agent) }}</span>
        <span v-if="grant.delivery">{{ selectedMode(grant.mode) }}</span>
      </summary>
      <fieldset v-if="grant.delivery" :disabled="configuring || busy">
        <legend>{{ tr("AI 写完代码后") }}</legend>
        <button type="button" class="delivery-choice" v-for="[mode,label,detail] in modes" :key="mode"
          :aria-pressed="mode === grant.mode" :data-mode="mode" @click="setMergeMode(grant, mode)">
          <span>{{ tr(label) }}</span><small>{{ tr(detail) }}</small>
        </button>
      </fieldset>
      <button class="wu-link remove-grant" :disabled="configuring || busy" @click="configureDevelopment(grant)">{{ tr("关闭此项目的手机开发") }}</button>
    </details>
    <p v-if="configuring || grantNote" role="status">{{ configuring ? tr("正在核对…") : grantNote }}</p>
    <p v-if="developmentError" role="alert">{{ displayMessage(developmentError) }}</p>
  </section>
  <details class="connection-checks" :open="collapsed === undefined">
  <summary>{{ tr("连接检查") }} <time v-if="checked">{{tr('最近核对 {0}', displayMessage(checked))}}</time></summary>
  <div class="wu-panel">
    <div class="wu-row">
      <Monitor />
      <div class="wu-grow">
        <b>{{ tr('本机功能') }}</b>
        <p>{{ tr('文件盘点、资源监控和本机记录') }}</p>
      </div>
      <span class="wu-ok">{{ tr('可使用') }}</span>
    </div>
    <div class="wu-row">
      <Boxes />
      <div class="wu-grow">
        <b>{{ tr('任务连接组件') }}</b>
        <p>{{ verified ? tr('已通过兼容性检查') : displayMessage(receiverMessage(check) || '当前版本未通过核验，请检查安装包和文件组件。') }}</p>
      </div>
      <button v-if="!verified" class="wu-link" @click="emit('advanced')">{{tr('检查组件')}}</button>
      <span v-else class="wu-ok">{{tr('正常')}}</span>
    </div>
    <div class="wu-row">
      <ShieldCheck />
      <div class="wu-grow">
        <b>{{ workspaceBrowser ? tr('工单接收范围') : connected ? tr('Hub 已连接') : tr('Hub 连接') }}</b>
        <p>{{ connected ? workspaceBrowser ? tr('仅统计可接收任务的项目，不影响工作区项目访问。') : tr('包含之后新建的项目，不更改本机文件访问范围') : unavailable || link === undefined ? tr('请检查网络和 Hub 服务，原有连接已保留。') : resuming ? tr('正在恢复连接，无需重复配对。') : link ? tr('请在 Hub 确认这台电脑。') : tr('尚未开启工单审核。') }}</p>
      </div>
      <button v-if="!connected && (unavailable || resuming || link === undefined)" class="wu-link" :disabled="busy" @click="sync()">{{tr('重试连接')}}</button>
      <button v-else-if="!connected && link && !link.managed" class="wu-link" :disabled="busy" @click="sync('open')">{{tr('去 Hub 确认')}}</button>
      <button v-else-if="link === null && !workspaceBrowser" class="wu-link" :disabled="busy" @click="sync('discover')">{{tr('开启工单审核')}}</button>
      <span v-else class="wu-muted">{{ connected ? tr('{0} 个项目', link?.projects) : unavailable || link === undefined ? tr('待核对') : resuming ? tr('核对中') : tr('待连接') }}</span>
    </div>
    <div class="wu-row">
      <Cloud />
      <div class="wu-grow">
        <b>{{ tr('Hub 任务接收') }}</b>
        <p>{{ !verified ? tr('请先修复任务连接组件。') : paused ? tr('新任务已暂停。') : !connected ? tr('等待上方连接恢复。') : link?.reviewProblem ? displayMessage(reviewProblems[link.reviewProblem]) : !ready ? tr('请选择审核 AI 并检查登录状态。') : link?.origin }}</p>
      </div>
      <button v-if="verified && paused" class="wu-link" :disabled="busy" @click="sync('pause')">{{tr('恢复接收')}}</button>
      <button v-else-if="verified && connected && (!ready || link?.reviewProblem)" class="wu-link" @click="emit('ai')">{{tr('检查审核 AI')}}</button>
      <span v-else-if="ready" class="wu-ok">{{tr('可接收')}}</span>
    </div>
  </div>
  </details>
  <ProjectBrowser @tasks="emit('tasks')" v-if="!workspaceBrowser && link?.device && !paused" :key="link.device + link.origin" :device="link.device" :origin="link.origin" :check="check" />
  <h2 v-show="!collapsed" class="wu-title">{{ tr('运行偏好') }}</h2>
  <div class="wu-panel" v-show="!collapsed">
    <div class="wu-row">
      <Layers />
      <div class="wu-grow">
        <b>{{ tr('工单审核') }}</b>
        <p>{{ link?.model || configured }}</p>
      </div>
      <button class="wu-link" @click="emit('ai')">{{ tr('AI 与模型') }}</button>
    </div>
  </div>
  <details v-if="collapsed === undefined && link && (verified || manual || !connected)" class="wu-sheet">
    <summary>{{ tr('管理连接') }}</summary>
    <p>{{ tr('停止 Hub 派发请先在 Hub 断开这台电脑。忘记连接仅移除本机记录。') }}</p>
    <button v-if="!forget" class="outline" @click="forget = true">{{ tr(' 忘记本机连接') }}</button
    ><template v-else
      ><button :disabled="busy" @click="sync('forget')">{{ tr('确认忘记') }}</button
      ><button @click="forget = false">{{ tr('取消') }}</button></template
    >
  </details>
</template>

<style scoped>
.mobile-grant { padding: 18px 22px; margin-block: 16px; }
.grant-heading strong { font-size:17px; }
.grant-heading summary { color:var(--wu-accent); font-weight:600; font-size:14px; }
.grant-item .delivery-choice small { margin:0; }
.grant-heading { display:flex; flex-wrap:wrap; align-items:baseline; gap:12px; justify-content:space-between; }
.manual-repo summary, .remove-grant { color:var(--wu-accent); }
.mobile-grant summary, .connection-checks summary { cursor:pointer; padding-block: 8px; }
.manual-repo label { margin-right:12px; }
.grant-item { border-top: 1px solid var(--wu-line, #dedce6); margin-top:10px; padding-top:6px; }
.grant-item summary span { margin-right:16px; color:var(--wu-muted); overflow-wrap:anywhere; }
.grant-item summary span:first-child { font-weight:600; color:var(--wu-ink); }
.grant-item fieldset { display:grid; grid-template-columns:repeat(auto-fit,minmax(min(100%,190px),1fr)); gap:8px; min-width:0; border:0; margin:12px 0; padding:0; }
.grant-item legend { font-weight:600; margin-bottom:10px; }
.grant-item .delivery-choice { display:flex; flex-direction:column; align-items:flex-start; justify-content:flex-start; padding:12px; border:1px solid #dcd9e5; border-radius:10px; white-space:normal; text-align:left; height:auto; gap:6px; color:var(--wu-ink); background:transparent; }
.delivery-choice small { font-size:13px; font-weight:400; line-height:1.55; color:var(--wu-muted); }
.delivery-choice[aria-pressed=true] { border-color:var(--wu-accent); background:#7952d20e; color:var(--wu-accent); }
.delivery-choice[aria-pressed=true] span::before { content:"✓ "; }
.connection-checks { margin-block:16px; }
.connection-checks time { margin-left:12px; font-size:13px; color:var(--wu-muted); }
</style>
