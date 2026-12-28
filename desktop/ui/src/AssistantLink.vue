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
type Link = {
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
  connected = computed(() => !!link.value?.projects);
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
            ? "这台电脑还未连接 Hub"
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
async function setMergeMode(event: Event) {
  const select = event.target as HTMLSelectElement;
  const current = link.value;
  if (!current?.development || configuring.value) return;
  const mode = select.value;
  select.value = current.mergeMode ?? "manual";
  if (mode === select.value) return;
  configuring.value = true;
  developmentError.value = "";
  try {
    await invoke("project_merge_policy", {
      device: current.device, repository: current.development, revision: current.mergeRevision, mode,
    });
    await sync();
  } catch {
    developmentError.value = "合并策略变更未确认，请核对当前项目和权限。";
  } finally {
    configuring.value = false;
  }
}
const developmentError = ref("");
const developmentHints = new Map<string, string>([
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
async function configureDevelopment() {
  if (!link.value || configuring.value) return;
  configuring.value = true;
  developmentError.value = "";
  try {
    await invoke("mobile_development", {
      device: link.value.device,
      enable: !link.value.development,
      agent: developmentAgent.value,
    });
    await sync();
  } catch (error) {
    developmentError.value =
      (typeof error === "string" && developmentHints.get(error)) ||
      "未能更改开发授权。请重新检查设备连接后再试。";
  } finally {
    configuring.value = false;
  }
}
defineExpose({ sync, ready, connected,
  device: computed(() => link.value?.device),
  origin: computed(() => link.value?.origin),
  projects: computed(() => link.value?.projects),
  missing: computed(() => link.value === null),
  resuming, unavailable,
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
  <div class="wu-lead" :class="{ warn: !ready }">
    <DeviceArt :ok="ready" :paused="paused" />
    <div class="wu-grow">
      <h2>{{ tr('这台电脑 · {0}', displayMessage(title)) }}</h2>
      <p v-if="receiverMessage(check)">
        {{ tr('{0} 无需重复配对。 ', displayMessage(receiverMessage(check))) }}</p>
      <p v-else-if="check === 'distribution'">{{ tr(' 此版本未通过任务接收所需的安装检查。请检查安装包和文件组件。 ') }}</p>
      <p v-else-if="!verified">{{ tr('尚未确认任务组件状态。') }}</p>
      <p v-else-if="paused">{{ tr('恢复后继续接收任务，也会恢复本机任务队列。') }}</p>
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
          v-else-if="link === null"
          class="primary"
          :disabled="busy"
          @click="sync('discover')"
        >
          {{ busy ? tr('正在查找 Hub…') : manual ? tr('重新查找 Hub') : tr('连接这台电脑') }}
        </button>
        <button
          v-else-if="
            link && !connected && (pending || (!resuming && !unavailable))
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
        >{{ tr(' 暂停新任务 ') }}</button>
        <button class="wu-link" @click="details = !details">
          {{ tr('{0}诊断详情 ', details ? tr('收起') : tr('查看')) }}</button>
      </div>
      <div class="mobile-grant" v-if="verified && link && (link.development || (connected && !paused))">
        <p v-if="link.development">{{ tr('已允许 Hub 派发 · {0} · {1}', link.developmentAgent ?? "codex", link.development) }}</p>
        <template v-else>
          <b>{{tr('从手机发起开发任务')}}</b>
          <p>{{tr('选定这台电脑上的 Git 仓库并确认后，手机就能让下方 AI 在该仓库中修改代码。只查看项目或审核工单时，无需设置。')}}</p>
        </template>
        <label v-if="!link.development">{{ tr('执行任务的 AI ') }}<select v-model="developmentAgent">
            <option value="codex">Codex</option>
            <option value="dsh">DeepSeek Harness</option>
            <option value="agy">Antigravity</option>
            <option value="grok">{{ tr('Grok（关闭沙箱）') }}</option>
            <option value="codebuddy">{{ tr('CodeBuddy（自动批准）') }}</option>
          </select>
        </label>
        <button class="outline" :disabled="configuring || busy" @click="configureDevelopment">
          {{ configuring ? tr('正在核对…') : link.development ? tr('关闭手机开发授权') : tr('选择仓库并核对授权') }}
        </button>
        <div v-if="link.development && link.mergeMode">
          <label>{{ tr('此项目的 PR 策略') }}
            <select :value="link.mergeMode" :disabled="configuring || busy" @change="setMergeMode">
              <option value="manual">{{ tr('人工审核与合并（默认）') }}</option>
              <option value="draft">{{ tr('仅创建草稿 PR') }}</option>
              <option value="conditional">{{ tr('有条件自动合并') }}</option>
            </select>
          </label>
          <p v-if="link.mergeMode === 'conditional'">{{ tr('仅适用于新接收且派发时允许自动合并的任务。目标分支须受保护，最新提交须通过检查和审核。切换策略可撤销未发出的自动合并。') }}</p>
          <p v-else-if="link.mergeMode === 'draft'">{{ tr('新任务创建草稿后停止，不自动合并或关票。') }}</p>
          <p v-else>{{ tr('请在 GitHub 审核并合并草稿，电脑将核对结果后关票。') }}</p>
        </div>
        <p v-if="developmentError" role="alert">{{ displayMessage(developmentError) }}</p>
      </div>
      <div v-if="!verified && !paused" class="wu-actions">
        <button v-if="link === null" class="outline" @click="manual = true">{{ tr('通过看板链接接入项目') }}</button>
        <button v-else-if="link && !connected" class="outline" :disabled="busy" @click="sync('open')">{{ tr('在 Hub 核对连接') }}</button>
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
  <h2 class="wu-title">{{ tr(' 连接检查') }}<time v-if="checked">{{ tr('最近核对 {0}', displayMessage(checked)) }}</time>
  </h2>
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
      <button v-else-if="!connected && link" class="wu-link" :disabled="busy" @click="sync('open')">{{tr('去 Hub 确认')}}</button>
      <button v-else-if="link === null" class="wu-link" :disabled="busy" @click="sync('discover')">{{tr('开启工单审核')}}</button>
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
  <ProjectBrowser @tasks="emit('tasks')" v-if="!workspaceBrowser && link?.device && !paused" :key="link.device + link.origin" :device="link.device" :origin="link.origin" :check="check" />
  <h2 class="wu-title">{{ tr('运行偏好') }}</h2>
  <div class="wu-panel">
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
.mobile-grant { margin-top: 20px; padding-top: 16px; border-top: 1px solid var(--wu-line, #dedce6); }
.mobile-grant > b { display: block; margin-bottom: 6px; }
</style>
