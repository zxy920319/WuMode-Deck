<script setup lang="ts">
import HubRelocation from "./HubRelocation.vue";
import ProjectBrief from "./ProjectBrief.vue";
import { tr, displayMessage, language } from "./messages";
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import { Channel, invoke } from "@tauri-apps/api/core";
import {
  ExternalLink,

  RefreshCw,
  Settings2,
  Terminal,
  X,
} from "@lucide/vue";
import DeviceArt from "./DeviceArt.vue";
import { receiverMessage } from "./receiver";
import ProjectBrowser from "./ProjectBrowser.vue";
import AssistantLink from "./AssistantLink.vue";
import HubProjectPicker from "./HubProjectPicker.vue";

import { useWorkspaceAccess } from "./useWorkspaceAccess";

const props = defineProps<{
  computer?: string;
  check?: string;
  paused?: boolean;
  offline?: boolean;
}>();
const emit = defineEmits<{ tasks: []; advanced: []; ai: []; refresh: [] }>();
const assistant = ref<InstanceType<typeof AssistantLink>>();
const picker = ref<InstanceType<typeof HubProjectPicker>>();
const guide = ref<HTMLDialogElement>();
const address = ref("");
const fingerprint = ref("");
const pairing = ref(false);
const stopping = ref(false);
const stopFailed = ref(false);
const paired = ref("");
const loaded = ref(false);
const notice = ref("");
const pairErrors: Record<string, string> = {
  origin: "请输入完整的 HTTPS Hub 地址，例如 https://hub.example.com:9443。",
  browser: "无法打开浏览器。请检查默认浏览器后重试。",
  client: "请更新本机 WuMode CLI 至与 Deck 匹配的版本。",
  closed: "本次申请已结束，请在 Hub 核对设备状态。",
  empty_workspace: "工作区没有活跃项目，请先创建或恢复一个项目。",
  other_hub: "已有其他 Hub 的申请。请先完成或停止上一次连接。",
  storage: "无法保存连接进度，请检查本机存储。",
  cancelled: "已停止等待。请关闭浏览器中的授权页。",
  busy: "已有连接请求，请稍后再试。",
};
async function stopPairing() {
  if (!pairing.value || stopping.value || paired.value) return;
  stopping.value = true;
  stopFailed.value = false;
  try {
    await invoke("cancel_pairing", { discard: true });
  } catch {
    if (pairing.value && !paired.value) stopFailed.value = true;
    stopping.value = false;
  }
}
onBeforeUnmount(() => {
  if(pairing.value && !paired.value && !stopping.value) void invoke("cancel_pairing",{discard:false}).catch(()=>{});
});
async function discardPrevious(){
  try{
    await invoke("cancel_pairing",{discard:true});
    notice.value=pairErrors.cancelled;
  }catch{notice.value=pairErrors.storage;}
}
async function pair() {
  if (pairing.value || props.offline) return;
  notice.value = "";
  fingerprint.value = "";
  pairing.value = true;
  stopFailed.value = false;
  try {
    if (!paired.value) {
      const raw = address.value.trim();
      let url: URL;
      try {
        url = new URL(raw);
      } catch {
        throw "origin";
      }
      if (
        !/^https:\/\//i.test(raw) ||
        url.username ||
        url.password ||
        /[\\?#]/.test(raw) ||
        !["/", "/owner", "/owner/"].includes(url.pathname)
      )
        throw "origin";
      address.value = url.origin;
      const progress = new Channel<string>();
      progress.onmessage = (value) => {
        fingerprint.value = value;
        nextTick(() => {
          if (guide.value?.open && !guide.value.querySelector(":enabled:focus"))
            guide.value.querySelector<HTMLElement>(".fingerprint")?.focus();
        });
      };
      paired.value = await invoke<string>("pair_hub", {
        origin: url.origin,
        progress,
      });
    }
    disconnected.value = false;
    notifyHub("verified");
    fingerprint.value = "";
    const result = await picker.value?.refreshPaired(
      address.value,
      paired.value,
    );
    loaded.value = !!result;
    if (result && (authorized.value || chooseProject.value) && !action.value && !pending.value) {
      guide.value?.close();
    } else if (loaded.value) {
      notice.value = "设备已授权，请在 Hub 核对项目访问权限。";
    } else {
      notice.value =
        "设备已授权，暂未读取到新设备的项目。请刷新列表，无需重新配对。";
    }
  } catch (error) {
    notice.value =
      pairErrors[String(error)] ||
      "连接暂未完成，重试会继续同一申请。";
  } finally {
    pairing.value = false;
    stopping.value = false;
    stopFailed.value = false;
    fingerprint.value = "";
    await nextTick();
    const modal = guide.value;
    if (modal?.open && !modal.querySelector(":enabled:focus")) {
      modal.querySelector<HTMLElement>(paired.value ? ".primary:enabled" : "input")?.focus();
    }
  }
}
function connectHub() {
  if (props.offline) return;
  notice.value = "";
  paired.value = "";
  loaded.value = false;
  address.value =
    access.value === "revoked" ? selection.value?.origin || "" : "";
  guide.value?.showModal();
}
const local = ref<HTMLElement>();
const toggle = ref<HTMLButtonElement>();
const expanded = ref(false);
const projectAgent = ref("codex");
const opening = ref(false);
const openFailed = ref(false);
const enabled = computed(
  () => !!props.check && !props.paused && !props.offline,
);
const {
  selection,
  checking,
  checked,
  connection,
  authorized,
  title,
  note,
  action,
  pending,
  access,
  check,
  select,
} = useWorkspaceAccess(
  enabled,
  computed(() => !!props.offline),
);
import { notifyHub } from "./hubPresence";
watch([access, connection], ([mode, link]) => {
  if (mode === "revoked" || mode === "expired" || link === "credential_inactive" || link === "mismatch")
    notifyHub("restricted");
  else if (mode === "workspace") notifyHub("verified");
});
const catalogReady = computed(() => !!(enabled.value && picker.value?.hasProjects && !picker.value.failed));
const chooseProject = computed(() => !selection.value && catalogReady.value);
const disconnected = ref(false);
const confirming = ref(false);
const disconnecting = ref(false);
const failure = ref("");
const origin = computed(() => selection.value?.origin || picker.value?.origin || assistant.value?.origin);
const needsPair = computed(() => disconnected.value || (picker.value?.needsPair && assistant.value?.missing));
const linked = computed(() => !needsPair.value && !!(origin.value || assistant.value?.connected || picker.value?.empty || picker.value?.accessLost));
async function disconnect() {
  if (disconnecting.value) return;
  disconnecting.value = true;
  failure.value = "";
  try {
    await invoke("disconnect_deck_hub", {device: assistant.value?.device ?? null});
    disconnected.value = true;
    notifyHub("disconnected");
    confirming.value = expanded.value = false;
    select(null);
    emit("refresh");
    await picker.value?.refresh();
  } catch {
    failure.value = "未能断开，请重新检查连接后再试。";
    sync();
  } finally { disconnecting.value = false; }
}
const state = computed(() => {
  if (access.value === "expired") return text("授权已到期，请在 Hub 核对授权", "Access expired. Check access in Hub.");
  if (connection.value === "credential_inactive") return text("当前凭据不可用，请在 Hub 核对设备状态", "Credential inactive. Check the device in Hub.");
  if (needsPair.value) return "未连接 Hub";
  if (props.offline) return "网络已断开";
  if (props.paused) return "已暂停";
  if (picker.value?.accessLost) return "工作区授权待核对";
  if (receiverOnline.value) return text("Hub 已连接 · 任务接收在线", "Hub connected · Receiver online");
  if (chooseProject.value) return text("工作区可访问 · 任务接收离线", "Workspace accessible · Receiver offline");
  if (!props.check || picker.value?.busy) return "正在检查连接";
  return picker.value?.empty ? "工作区暂无项目" : "暂时无法连接 Hub";
});
const viewedProject = ref("");
const receiverOnline = computed(() => {
  const ids = assistant.value?.onlineProjects;
  const project = viewedProject.value || selection.value?.target.project_id;
  return !!assistant.value?.connected && !props.paused && !props.offline &&
    (!project || !ids || ids.includes(project));
});
const receiver = computed(() => {
  if (props.paused) return "已暂停接收新任务";
  if (props.offline) return "网络已断开，联网后自动重试。";
  if (receiverMessage(props.check)) return receiverMessage(props.check);
  if (assistant.value?.problem) return assistant.value.problem;
  if (assistant.value?.missing) return text("任务接收离线", "Receiver offline");
  if (assistant.value?.connected && !receiverOnline.value) return text("此项目的任务接收离线", "Receiver offline for this project");
  if (assistant.value?.unavailable) return "无法访问 Hub，请检查网络后重试。";
  if (assistant.value?.ready) return "可接收工单审核";
  return assistant.value?.title || "正在核对任务接收状态";
});
const text = (zh: string, en: string) => language() === "en-US" ? en : zh;
const connectionRows = computed(() => {
  const unknown = text("待核对", "Unverified");
  return [
    ["Hub", needsPair.value ? text("未配对", "Not paired") : linked.value ? text("有配对记录", "Pairing recorded") : unknown],
    [text("网络", "Network"), props.offline || connection.value === "offline" ? text("已离线", "Offline")
      : connection.value === "online" || assistant.value?.connected || catalogReady.value ? text("Hub 可达", "Hub reachable") : unknown],
    [text("项目权限", "Project access"), displayMessage(title.value) + (checked.value ? " · " + checked.value : "")],
    [text("Deck 接收", "Deck requests"), displayMessage(receiver.value) + (assistant.value?.checked ? " · " + assistant.value.checked : "")],
    ["Client", props.check === "verified" ? text("组件版本已核验", "Component verified") :
      displayMessage(receiverMessage(props.check)) || unknown],
    [text("设备绑定", "Device binding"), assistant.value?.device || (assistant.value?.missing ? text("未绑定", "Not bound") : unknown)],
    ["Skills", text("在工具中核对目录。加载和调用须查看对应工具记录。", "Check folders in Tools. Verify loading and use in the tool’s own records.")],
  ];
});
async function manage() {
  const address = origin.value;
  openFailed.value = false;
  if (!address) return;
  opening.value = true;
  try {
    await invoke("open_workspace_access", { origin: address });
  } catch {
    if (origin.value === address) openFailed.value = true;
  } finally {
    opening.value = false;
  }
}
watch(
  () => selection.value?.origin,
  () => {
    openFailed.value = false;
  },
);
function sync() {
  void assistant.value?.sync();
  if (enabled.value) void picker.value?.refresh();
}
async function toggleLocal() {
  expanded.value = !expanded.value;
  await nextTick();
  if (expanded.value) {
    local.value?.focus({ preventScroll: true });
    local.value?.scrollIntoView({ block: "nearest" });
  } else toggle.value?.focus();
}
function closeLocal(event: KeyboardEvent) {
  if (document.querySelector("dialog[open]") || event.defaultPrevented) return;
  event.preventDefault();
  event.stopPropagation();
  void toggleLocal();
}
defineExpose({ sync });
</script>
<template>
  <h2 class="wu-title">{{ tr('设备连接') }}</h2>
  <p v-if="needsPair || offline" role="status">{{ language()==="en-US"
    ? "Projects, folder scans and local tasks work independently. Reconnect before reviewing remote requests."
    : "本机项目、文件夹扫描和本机任务可以独立使用。连接 Hub 后才能核对远端请求。" }}</p>
  <div class="wu-lead workspace-lead">
    <DeviceArt :ok="receiverOnline" :paused="checking || paused" />
    <div class="wu-grow">
      <div class="identity">
        <h2>{{ computer || tr('这台电脑') }}</h2>
        <span class="access-state" :data-access="receiverOnline ? 'workspace' : 'offline'" role="status">{{ !needsPair && selection && !picker?.accessLost ? displayMessage(title) : displayMessage(state) }}</span>
      </div>
      <p v-if="selection && !needsPair && !picker?.accessLost" role="status">{{ receiverOnline ? text("任务接收在线","Receiver online") : text("任务接收离线","Receiver offline") }}</p>
      <p v-if="checked" class="wu-muted">{{ language() === "en-US" ? "Last checked" : "最近核对" }} · {{ checked }}</p>
      <p v-if="linked">{{ origin }}<template v-if="picker?.hasProjects"> · {{ tr('已找到 {0} 个项目', picker.businessDevice ? Object.keys(picker.names).length : picker.projectCount) }}</template></p>
      <p v-if="picker?.businessDevice && picker.projectCount > Object.keys(picker.names).length" class="wu-muted">
        {{ tr('另有 {0} 条本机记录暂时无法从 Hub 核实，已从可选项目中隐藏。', picker.projectCount - Object.keys(picker.names).length) }}
      </p>
      <p v-if="!needsPair && selection && !authorized">{{ access === 'revoked' ? tr('授权已撤销。请先断开连接，再重新连接 Hub。') : displayMessage(note) }}</p>
      <p v-if="!needsPair && action" class="wu-warn">{{ displayMessage(action) }}</p>
      <p v-if="!needsPair && picker?.failure && !picker.needsPair" role="alert">{{ displayMessage(picker.failure) }}</p>
      <p v-if="openFailed || failure" role="alert">{{ tr(failure || '无法打开浏览器，请在 Hub 的访问管理中核对设备授权。') }}</p>
    </div>
    <button v-if="needsPair" class="primary" :disabled="!enabled || pairing || disconnecting" @click="connectHub">{{ tr('连接 Hub') }}</button>
    <button v-else-if="origin && (selection || picker?.origin)" class="outline" :disabled="opening" @click="manage"><ExternalLink />{{ tr('去 Hub 管理') }}</button>
    <button v-if="!needsPair" class="wu-link" :disabled="checking || picker?.busy || disconnecting" @click="sync(); emit('refresh')"><RefreshCw />{{ tr('重新检查') }}</button>
    <button v-if="linked && !confirming" class="wu-link disconnect" @click="confirming = true">{{ tr('断开连接') }}</button>
  </div>
  <HubRelocation v-if="!disconnected" :disabled="pairing || disconnecting || confirming || !!paused"
    @advanced="emit('advanced')" @refresh="sync(); emit('refresh')" />
  <details class="wu-panel" data-connection-facts>
    <summary>{{ text("核对连接、接收与工具", "Connection, requests and tools") }}</summary>
    <p>{{ text("本机盘点可独立使用。接收远端任务需要核对设备和项目权限。", "Local scans work independently. Remote work requires device and project access.") }}</p>
    <dl class="connection-facts">
      <div v-for="[name, value] in connectionRows" :key="name"><dt>{{ name }}</dt><dd>{{ value }}</dd></div>
    </dl>
    <button class="wu-link" data-check-receiver :disabled="offline || paused || !assistant || props.check !== 'verified'" @click="assistant?.sync()">{{ text("核对接收状态", "Check request status") }}</button>
    <button class="wu-link" :disabled="!enabled || checking || !selection" @click="check()">{{ text("核对项目权限", "Check project access") }}</button>
  </details>
  <div v-if="confirming && linked" class="wu-panel wu-row" role="group">
    <div class="wu-grow"><b>{{tr('断开这台电脑与 Hub 的连接？')}}</b>
      <p>{{tr('Deck 将停止读取项目和接收新任务。保留本地文件、目录绑定和独立 CLI 授权。')}}</p>
    </div>
    <button class="outline" :disabled="disconnecting" @click="confirming = false">{{tr('取消')}}</button>
    <button class="primary" :disabled="disconnecting" @click="disconnect">{{tr(disconnecting ? '正在断开…' : '确认断开')}}</button>
  </div>
  <div v-if="!needsPair && (pending || picker?.pending)" class="wu-row project-actions">
    <span class="wu-grow">{{tr('项目待同步')}}</span>
    <button v-if="picker?.pending" class="wu-link" :disabled="!enabled || picker.busy" @click="picker.syncCurrent()">{{tr('同步项目')}}</button>
    <button v-else class="wu-link" :disabled="!enabled || picker?.busy" @click="picker?.refresh()">{{ text("刷新项目列表", "Refresh project list") }}</button>
  </div>
  <div>
    <HubProjectPicker
      v-if="props.check"
      ref="picker"
      status-only
      :autoload="!pairing"
      :enabled="enabled"
      :current-access="
        authorized
          ? pending
            ? 'pending'
            : 'ready'
          : 'unverified'
      "
      @selected="select"
      @refresh="check"
    />
    <ProjectBrief v-if="!picker?.businessDevice && selection && enabled && authorized && !pending && !checking && !picker?.busy && !picker?.failed" :project="selection.target.project_id" :route="selection.origin + selection.target.workspace_id + selection.target.device_id" />
  </div>
  <ProjectBrowser v-if="!needsPair && picker?.businessDevice && picker.origin && enabled && (!selection || authorized && !pending)"
    :key="picker.businessDevice + picker.origin" :origin="picker.origin" :device="picker.businessDevice"
    :names="picker.names" :check="props.check" :workspace="true" @selected="viewedProject=$event" @tasks="emit('tasks')" @refresh="picker?.refresh()">
    <template #brief="{ project }">
      <ProjectBrief
        v-if="!checking && !picker.busy && !picker.failed && picker.briefChoices.get(project)"
        :key="project" :project="project" :route="picker.origin + picker.businessDevice"
        :browse="picker.briefChoices.get(project)"
      />
    </template>
    <template #development="{ project }">
      <strong v-if="assistant?.grants?.some(g => g.project === project)" class="wu-ok">{{tr('已开启手机开发')}}</strong>
      <div v-else-if="assistant?.connected && !paused && props.check === 'verified'" class="project-enable">
        <label>{{ tr("允许此项目使用") }}
          <select v-model="projectAgent">
            <option value="codex">Codex</option>
            <option value="dsh">DeepSeek Harness</option>
            <option value="agy">Antigravity</option>
            <option value="grok">{{ tr('Grok（关闭沙箱）') }}</option>
            <option value="codebuddy">{{ tr('CodeBuddy（自动批准）') }}</option>
          </select>
        </label>
        <button class="primary" :disabled="assistant.configuring" @click="assistant.configureDevelopment(undefined, project, projectAgent)">{{ tr("开启手机开发") }}</button>
      </div>
    </template>
  </ProjectBrowser>
  <div v-show="!needsPair" class="task-settings">
  <h2 class="wu-title" data-ux="hub" tabindex="-1">{{ language()==="en-US" ? "Hub connection and dispatch" : "Hub 连接配置与调度" }}</h2>
  <div class="wu-panel workspace-rows">
    <div class="wu-row">
      <Terminal aria-hidden="true" />
      <div class="wu-grow">
        <b>{{ tr('工单审核与开发') }}</b>
        <p>{{ displayMessage(receiver) }}<template v-if="assistant?.connected"> · {{tr('接收范围 {0} 个项目', assistant.projects || 0)}}</template><template v-if="assistant?.development !== undefined">
            ·
            {{ assistant.development ? tr('已允许手机开发派发') : tr('未开启手机开发派发') }}</template
          >
        </p>
      </div>
      <button v-if="props.check && props.check !== 'verified' && !paused" class="primary" @click="emit('advanced')">{{tr('检查组件')}}</button>
      <button v-else-if="assistant?.connected && (!assistant.ready || assistant.problem) && !paused" class="primary" @click="emit('ai')">{{tr('配置 AI')}}</button>
      <button v-else-if="paused" class="primary" @click="assistant?.sync('pause')">{{tr('恢复接收')}}</button>
      <span v-else-if="assistant?.missing && picker?.businessDevice" role="status">{{ text("正在核对工作区接收权限","Checking workspace access") }}</span>
      <button v-else-if="assistant?.missing" class="primary" @click="!expanded && toggleLocal(); assistant?.sync('discover')">{{tr('开启工单审核')}}</button>
      <span v-else-if="assistant?.unavailable || assistant?.resuming || !assistant?.device && !assistant?.connected" role="status">{{ assistant?.resuming ? tr("正在检查连接") : "" }}</span>
      <button v-else-if="!assistant?.connected && !assistant?.managedDenied" class="primary" @click="!expanded && toggleLocal(); assistant?.sync('open')">{{tr('去 Hub 确认')}}</button>
      <button v-else-if="assistant?.ready" class="wu-link" @click="emit('tasks')">{{tr('查看任务')}}</button>
      <button
        ref="toggle"
        class="wu-link"
        aria-controls="local-execution"
        :aria-expanded="expanded"
        @click="toggleLocal"
      >
        <Settings2 aria-hidden="true" />{{ expanded ? tr('收起设置') : tr('接收设置') }}
      </button>
    </div>
  </div>
  <div
    id="local-execution"
    tabindex="-1"
    ref="local"
    @keydown.esc="expanded && closeLocal($event)"
  >
    <AssistantLink
      v-if="props.check && !disconnected"
      ref="assistant"
      :collapsed="!expanded"
      :workspace-browser="!!picker?.businessDevice || !!picker?.failed && !picker.needsPair"
      :check="props.check"
      :paused="paused"
      @tasks="emit('tasks')"
      @advanced="emit('advanced')"
      @ai="emit('ai')"
      @refresh="emit('refresh')"
    />
  </div>
  </div>
  <dialog
    ref="guide"
    class="wu-dialog connect-guide"
    aria-labelledby="connect-heading"
    @cancel="pairing && $event.preventDefault()"
  >
    <header>
      <h2 id="connect-heading">{{ tr("连接 Hub") }}</h2>
      <button :disabled="pairing" :aria-label="tr('关闭')" @click="guide?.close()"><X /></button>
    </header>
    <form @submit.prevent="pair">
      <label
        >{{ tr("Hub 地址") }}
        <input
          v-model="address"
          type="url"
          required
          autofocus
          :disabled="offline || pairing || !!paired"
          placeholder="https://hub.example.com:9443"
        />
      </label>
      <p v-if="fingerprint" role="status" class="fingerprint" tabindex="-1">
        {{ tr("请在浏览器中核对 Codex 指纹，一致后再授权。") }}
        <strong>{{ fingerprint }}</strong>
      </p>
      <p v-else role="status">
        {{
          pairing
            ? paired
              ? tr("正在读取项目列表…")
              : tr("正在连接 Hub…")
            : notice
              ? tr(notice)
              : tr("将在浏览器中核对设备。已有项目和目录绑定会保留。")
        }}
      </p>
      <p v-if="stopFailed && pairing && !paired" role="alert">
        {{ tr("未能确认已停止等待。请重试并核对浏览器中的授权状态。") }}
      </p>
      <div class="wu-actions">
        <button
          v-if="notice === pairErrors.other_hub && !pairing" type="button" class="outline" @click="discardPrevious">{{ tr("停止上一次连接") }}</button>
        <button
          v-if="pairing && !paired"
          type="button"
          class="outline"
          :disabled="stopping"
          @click="stopPairing"
        >
          {{ tr("停止等待") }}
        </button>
        <button v-if="paired && !pairing" type="button" class="outline" @click="guide?.close()">
          {{ tr("关闭") }}
        </button>
        <button
          v-if="loaded"
          type="button"
          class="primary"
          @click="
            guide?.close();
            picker?.choose();
          "
        >
          {{ tr("选择项目") }}
        </button>
          <button v-else-if="!pairing" type="submit" class="primary" :disabled="offline || !address.trim()">
          {{ paired ? tr("刷新列表") : tr("连接 Hub") }}
        </button>
      </div>
    </form>
  </dialog>
</template>
<style scoped>
.connection-facts > div {display:grid; grid-template-columns: minmax(7em, 25%) 1fr; gap:12px; margin-block:8px}
.connection-facts dd {margin:0; overflow-wrap:anywhere}
.connection-facts dt {color:var(--wu-muted)}
.project-enable, .project-enable label { display:flex; align-items:center; flex-wrap:wrap; gap:10px; margin:0; }
.project-enable select, .project-enable button { width:auto; margin:0; min-height:38px; }
.task-settings, .workspace-lead + .wu-panel { margin-top: 20px; }
.project-browser, #local-execution :deep(.project-browser) { margin-top: 18px; }
.disconnect { color: #a43731; }
.workspace-lead {
  margin-bottom: 0;
  flex-wrap: wrap;
}
.identity {
  display: flex;
  align-items: center;
  gap: 6px 12px;
  flex-wrap: wrap;
}
.identity h2,
.workspace-name,
.workspace-lead p {
  overflow-wrap: anywhere;
  font-size: 14px;
  line-height: 1.6;
}
.access-state {
  font-size: 14px;
  font-weight: 600;
  line-height: 1.6;
  padding: 2px 10px;
  border-radius: 20px;
  background: #fff0d6;
  color: #894811;
}
.access-state[data-access="workspace"] {
  background: #e2f1e9;
  color: #22634e;
}
.access-state[data-access="revoked"],
.access-state[data-access="expired"] {
  background: #f9e6e5;
  color: #922e29;
}
.workspace-rows :deep(.wu-row > svg) {
  color: #695a86;
  background: transparent;
  padding: 0;
  width: 21px;
  height: 21px;
}
.workspace-rows :deep(.wu-row) {
  gap: 14px;
}
#local-execution > p,
.connect-guide p {
  font-size: 14px;
  color: var(--wu-muted);
  line-height: 1.65;
}
#local-execution > p {
  margin: 0 0 15px;
}
#local-execution {
  scroll-margin: 20px;
}
.connect-guide header {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.connect-guide input {
  display:block;
  box-sizing:border-box;
  width:100%;
  margin-top:8px;
  padding:10px;
  font:inherit;
  color:inherit;
  background:transparent;
  border:1px solid var(--wu-muted);
  border-radius:8px;
}
.connect-guide strong {
  display:block;
  margin-top: 8px;
  padding: 8px 12px;
  border-radius: 8px;
  background: #f5f1fc;
  color: var(--wu-ink);
  font: 600 21px/1.5 Consolas, monospace;
  letter-spacing: 0.1em;
  overflow-wrap: anywhere;
  user-select: text;
}
.connect-guide .fingerprint:focus-visible {
  outline: 2px solid var(--wu-accent);
  outline-offset: 4px;
  border-radius: 6px;
}
.connect-guide .wu-actions {
  justify-content: flex-end;
}
@media (max-width: 980px) {
  .workspace-lead .wu-grow {
    min-width: min(210px, 100%);
  }
  .identity h2 {
    font-size: 19px;
  }
}
@media (max-height: 900px) {
  .workspace-rows :deep(.wu-row) {
    padding-block: 13px;
  }
  .wu-title {
    margin: 17px 0 10px;
  }
  .workspace-lead {
    padding-block: 17px;
  }
}
@media (max-width: 760px) {
  .workspace-lead {
    display: grid;
    grid-template-columns: 54px minmax(0, 1fr);
    gap: 10px 14px;
  }
  .workspace-lead .wu-grow {
    min-width: 0;
  }
  .workspace-lead > button {
    grid-column: 2;
    justify-self: start;
  }
  .workspace-lead > :first-child {
    width: 54px;
  }
}
</style>
