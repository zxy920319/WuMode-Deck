<script setup lang="ts">
import { tr, displayMessage } from "./messages";
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import { Channel, invoke } from "@tauri-apps/api/core";
import {
  ExternalLink,
  Plug,
  RefreshCw,
  Settings2,
  Terminal,
  X,
} from "@lucide/vue";
import DeviceArt from "./DeviceArt.vue";
import { receiverMessage } from "./receiver";
import AssistantLink from "./AssistantLink.vue";
import HubProjectPicker from "./HubProjectPicker.vue";
import HubRelocation from "./HubRelocation.vue";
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
  timeout: "等待授权超时。请先核对 Hub 的设备列表。",
  cancelled: "已停止等待。请关闭浏览器中的授权页。",
  busy: "已有连接请求，请稍后再试。",
};
async function stopPairing() {
  if (!pairing.value || stopping.value || paired.value) return;
  stopping.value = true;
  stopFailed.value = false;
  try {
    await invoke("cancel_pairing");
  } catch {
    if (pairing.value && !paired.value) stopFailed.value = true;
    stopping.value = false;
  }
}
onBeforeUnmount(() => void stopPairing());
async function pair() {
  if (pairing.value) return;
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
    fingerprint.value = "";
    const result = await picker.value?.refreshPaired(
      address.value,
      paired.value,
    );
    loaded.value = !!result;
    if (result === "ready" && authorized.value && !action.value) {
      guide.value?.close();
    } else if (loaded.value) {
      notice.value = "连接成功。请选择要使用的项目。";
    } else {
      notice.value =
        "设备已授权，暂未读取到新设备的项目。请刷新列表，无需重新配对。";
    }
  } catch (error) {
    notice.value =
      pairErrors[String(error)] ||
      "连接未完成。请检查 Hub 地址和网络，重试前先核对设备列表。";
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
const opening = ref(false);
const openFailed = ref(false);
const enabled = computed(
  () => !!props.check && !props.paused && !props.offline,
);
const {
  selection,
  connection,
  checking,
  checked,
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
const catalogReady = computed(() => !!(enabled.value && picker.value?.hasProjects && !picker.value.failed));
const chooseProject = computed(() => !selection.value && catalogReady.value);
const retryConnection = computed(() => !selection.value && !catalogReady.value && !picker.value?.needsPair);
const state = computed(() => {
  if (connection.value === "offline") return "已离线";
  if (props.paused) return "已暂停";
  if (!props.check || checking.value || picker.value?.busy) return "核对中";
  if (chooseProject.value) return "已连接";
  if (!selection.value && picker.value?.failed) return "连接待核实";
  if (access.value === "revoked" || access.value === "expired")
    return "登记已失效";
  if (connection.value === "online") return "已连接";
  if (connection.value === "client_unavailable") return "Client 不可用";
  if (connection.value === "credential_inactive") return "凭据失效";
  return selection.value ? "连接待核实" : "未选择项目";
});
const receiver = computed(() => {
  if (props.paused) return "已暂停接收新任务";
  if (props.offline) return "任务接收状态待核实";
  if (receiverMessage(props.check)) return receiverMessage(props.check);
  if (assistant.value?.ready) return "可接收工单审核";
  return assistant.value?.title || "正在核对任务接收状态";
});
async function manage() {
  if (chooseProject.value) return picker.value?.choose();
  if (retryConnection.value) return picker.value?.refresh();
  const origin = selection.value?.origin;
  openFailed.value = false;
  if (!origin || access.value === "revoked") {
    connectHub();
    return;
  }
  opening.value = true;
  try {
    await invoke("open_workspace_access", { origin });
  } catch {
    if (selection.value?.origin === origin) openFailed.value = true;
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
  <div class="wu-lead workspace-lead">
    <DeviceArt :ok="authorized || chooseProject" :paused="checking || paused" />
    <div class="wu-grow">
      <div class="identity">
        <h2>{{ tr('{0}上的 Codex', computer || tr('这台电脑')) }}</h2>
        <span class="access-state" :data-access="chooseProject ? 'workspace' : access" role="status">{{ chooseProject ? tr('Hub 已连接') : !selection ? displayMessage(state) : displayMessage(title) }}</span>
      </div>
      <p
        v-if="selection"
        class="workspace-name"
        :title="selection.target.workspace_id"
      >
        {{ selection.name }} · {{ selection.origin }}
      </p>
      <p>
        {{ !props.check ? tr('正在读取本机连接状态。') : chooseProject ? tr('已找到 {0} 个项目，无需重复配对。', picker?.projectCount || 0) : picker?.needsPair ? tr('首次使用，请连接 Hub。') : !selection && picker?.busy ? tr('正在核对项目…') : !selection && picker?.failed ? tr('暂时无法核对授权。请查看下方的连接与同步信息，已有连接无需重复配对。') : displayMessage(note) }}
      </p>
    </div>
    <button
      :class="authorized ? 'outline' : 'primary'"
      :disabled="opening || (!selection && (!enabled || picker?.busy))"
      @click="manage"
    >
      <ExternalLink v-if="!chooseProject && !retryConnection" aria-hidden="true" />{{ chooseProject ? tr(' 选择项目 ') : retryConnection ? tr('刷新列表 ') : selection && access !== 'revoked' ? tr('去 Hub 管理') : tr('连接 Hub') }}
    </button>
  </div>
  <p v-if="openFailed" class="wu-warn" role="alert">{{ tr(' 无法打开浏览器。请核对连接后，在对应 Hub 的「访问管理 → 设备授权」中查看。 ') }}</p>
  <h2 class="wu-title">{{ tr('连接与同步') }}</h2>
  <div class="wu-panel workspace-rows">
    <div class="wu-row">
      <Plug aria-hidden="true" />
      <div class="wu-grow">
        <b>WuMode Hub · {{ displayMessage(state) }}</b>
        <p>
          {{ checked ? tr('上次核对 {0}', displayMessage(checked)) : tr('暂无核对记录') }}
        </p>
        <p v-if="action" class="wu-warn">{{ displayMessage(action) }}</p>
      </div>
      <button v-if="(selection && access !== 'revoked') || chooseProject || retryConnection" class="wu-link" :disabled="!enabled" @click="connectHub">{{ tr('连接其他 Hub') }}</button>
      <button
        v-if="connection === 'client_unavailable'"
        class="wu-link"
        @click="emit('advanced')"
      >{{ tr(' 检查组件 ') }}</button>
      <button
        v-else-if="!retryConnection"
        class="wu-link"
        :disabled="!enabled || picker?.busy"
        @click="picker?.refresh()"
      >
        <RefreshCw aria-hidden="true" />{{ tr('刷新列表 ') }}</button>
    </div>
    <HubRelocation
      :disabled="!!paused || pairing"
      @pair="connectHub"
      @advanced="emit('advanced')"
      @refresh="emit('refresh'); sync()"
    />
    <HubProjectPicker
      v-if="props.check"
      ref="picker"
      :class="{ 'project-inline': chooseProject }"
      :autoload="!pairing"
      :enabled="enabled"
      :current-access="
        authorized
          ? pending
            ? 'pending'
            : 'ready'
          : access === 'legacy'
            ? 'legacy'
            : 'unverified'
      "
      @selected="select"
      @refresh="check"
    />
  </div>
  <h2 class="wu-title">{{ tr('在这台电脑上处理 Hub 任务') }}</h2>
  <div class="wu-panel workspace-rows">
    <div class="wu-row">
      <Terminal aria-hidden="true" />
      <div class="wu-grow">
        <b>{{ tr('工单审核与开发') }}</b>
        <p>{{ displayMessage(receiver) }}<template v-if="assistant?.development !== undefined">
            ·
            {{ assistant.development ? tr('已允许手机开发派发') : tr('未开启手机开发派发') }}</template
          >
        </p>
      </div>
      <button v-if="props.check && props.check !== 'verified' && !paused" class="primary" @click="emit('advanced')">{{tr('检查组件')}}</button>
      <button v-else-if="assistant?.connected && !assistant.ready && !paused" class="primary" @click="emit('ai')">{{tr('配置 AI')}}</button>
      <button v-else-if="assistant?.ready" class="wu-link" @click="emit('tasks')">{{tr('查看任务')}}</button>
      <button
        ref="toggle"
        class="wu-link"
        aria-controls="local-execution"
        :aria-expanded="expanded"
        @click="toggleLocal"
      >
        <Settings2 aria-hidden="true" />{{ expanded ? tr('收起设置') : tr('本机设置') }}
      </button>
    </div>
  </div>
  <div
    id="local-execution"
    v-show="expanded"
    tabindex="-1"
    ref="local"
    @keydown.esc="closeLocal"
  >
    <h2 class="wu-title">{{ tr('本机设置') }}</h2>
    <p>{{ tr(' 工作区授权不会自动派发任务。目录访问、会话读取、工具执行、模型外发及外部服务计费仍须分别核验。 ') }}</p>
    <AssistantLink
      v-if="props.check"
      ref="assistant"
      :collapsed="!expanded"
      :check="props.check"
      :paused="paused"
      @tasks="emit('tasks')"
      @advanced="emit('advanced')"
      @ai="emit('ai')"
      @refresh="emit('refresh')"
    />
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
          :disabled="pairing || !!paired"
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
        <button v-else-if="!pairing" type="submit" class="primary" :disabled="!address.trim()">
          {{ paired ? tr("刷新列表") : tr("连接 Hub") }}
        </button>
      </div>
    </form>
  </dialog>
</template>
<style scoped>
.project-inline.wu-row {
  display: contents;
}
.project-inline :deep(> :not(dialog)) {
  display: none;
}
.workspace-lead {
  margin-bottom: 0;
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
