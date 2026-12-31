<script setup lang="ts">
import { tr, displayMessage } from "./messages";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { Report } from "./useWorkspaceAccess";
import { FolderKanban } from "@lucide/vue";
import {
  problems,
  sameRoute,
  selection,
  type HubSelection,
  type Catalog,
} from "./hubProjects";
const props = withDefaults(
  defineProps<{
    enabled: boolean;
    autoload?: boolean;
    statusOnly?: boolean;
    currentAccess?: "ready" | "pending" | "unverified";
  }>(),
  { autoload: true },
);
const emit = defineEmits<{ selected: [HubSelection | null, Report?]; refresh: [] }>();
const view = ref<Catalog>({
  revision: 0,
  projects: [],
  selected: null,
  folder: null,
});
const busy = ref(false),
  message = ref(""),
  failed = ref(false),
  retry = ref(false);
let reconnect: number | undefined;
let backoff = 2000;
const dialog = ref<HTMLDialogElement>(),
  binding = ref(false),
  index = ref(-1);
const rows = computed(() => view.value.projects);
const projectCount = computed(() => new Set(rows.value.map(p => JSON.stringify([p.origin,p.workspace_id,p.project_id]))).size);
const current = computed(() =>
  rows.value.findIndex((p) => sameRoute(p, view.value.selected)),
);
const pending = computed(
  () =>
    (!props.currentAccess || props.currentAccess === "pending") &&
    current.value >= 0 &&
    rows.value[current.value].access_pending &&
    rows.value[current.value].business_access,
);
const folder = computed(() => view.value.folder);
const chosen = computed(() =>
  !rows.value[index.value]?.business_access || (props.currentAccess === "unverified" && index.value === current.value)
    ? undefined
    : rows.value[index.value],
);
const bound = computed(() => folder.value?.binding);
const same = computed(
  () =>
    !!bound.value &&
    bound.value.origin === chosen.value?.origin &&
    bound.value.project_id === chosen.value?.project_id,
);
const details = computed(() => {
  if (!props.enabled) return "暂不能核对项目，目录绑定保留。";
  if (failed.value) return message.value;
  if (props.currentAccess === "unverified" && view.value.selected)
    return "当前项目访问待核实，目录绑定保留。";
  if (current.value >= 0 && props.currentAccess === "pending" && !pending.value)
    return "项目待同步，请刷新列表后核对。";
  if (
    current.value >= 0 &&
    props.currentAccess === "ready" &&
    rows.value[current.value].access_pending
  )
    return "同步状态已变化，请刷新列表。";
  if (message.value) return message.value;
  if (busy.value) return "正在核对项目…";
  if (view.value.selected && current.value < 0)
    return "原项目暂不可用，请刷新列表或选择其他项目。";
  if (pending.value) return "已授权 · 项目待同步";
  if (current.value >= 0 && !rows.value[current.value].business_access)
    return "未确认工作区授权。";
  if (!view.value.selected) return "按需选择当前项目。";
  return "当前项目 · " + projectCount.value + " 个可用项目";
});
let generation = 0;
async function request(
  kind: "list" | "select" | "folder" | "sync" | "bind",
  unlink = false,
  switching = false,
) {
  if (busy.value || !props.enabled) return false;
  clearTimeout(reconnect);
  const seq = ++generation;
  const args =
    kind === "list" || kind === "folder"
      ? { kind }
      : {
          kind,
          revision: view.value.revision,
          index: kind === "sync" && !switching ? current.value : index.value,
          ...(switching ? { select: true } : {}),
          ...(kind === "bind" ? { unlink } : {}),
        };
  busy.value = true;
  message.value = "";
  failed.value = false;
  try {
    const { access, ...result } = await invoke<Catalog & { access?: Report }>("hub_projects", { request: args });
    if (seq !== generation) return false;
    backoff = 2000;
    view.value = result;
    if (kind === "list" || kind === "sync") index.value = current.value;
    if (kind === "sync")
      message.value = "同步完成，已使用此项目。原目录绑定未变。";
    if (kind === "bind")
      message.value = unlink
        ? "已解除本机目录绑定，Hub 授权保留。"
        : "已确认本机目录绑定。";
    if (
      kind === "select" &&
      !rows.value[current.value]?.access_pending &&
      rows.value[current.value]?.business_access
    )
      message.value = "已切换工作目标，目录绑定未变。";
    retry.value =
      kind !== "sync" && kind !== "select" && retry.value && pending.value;
    emit("selected", selection(result), access);
    return true;
  } catch (error) {
    if (seq !== generation || error === "cancelled") return false;
    const code = typeof error === "string" ? error : "unavailable";
    failed.value = true;
    message.value = problems[code] || problems.unavailable;
    if (kind === "sync") {
      retry.value = !switching;
      message.value = tr("同步未完成核对，请先刷新项目列表。{0}", displayMessage(message.value));
    }
    if (kind === "list" || kind === "sync" || kind === "select")
      emit("refresh");
    if (kind === "list") {
      view.value.projects = [];
      if (props.autoload && ["offline", "unavailable", "busy"].includes(code)) {
        reconnect = window.setTimeout(() => {
          if (seq === generation && !document.hidden && props.enabled) void refresh();
        }, backoff);
        backoff = Math.min(30000, backoff * 2);
      }
    }
    if (
      kind === "bind" &&
      ["unconfirmed", "changed", "directory"].includes(code)
    ) {
      view.value.folder = null;
      emit("selected", selection(view.value));
    }
    return false;
  } finally {
    if (seq === generation) busy.value = false;
  }
}
async function refresh() {
  return request("list");
}
let opener: HTMLElement | null = null;
function restorePickerFocus() {
  if (opener?.isConnected) opener.focus({preventScroll:true});
  opener = null;
}
function show(manage: boolean) {
  if (!props.enabled || busy.value) return;
  opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  index.value = current.value;
  if (!failed.value) message.value = "";
  binding.value = manage;
  dialog.value?.showModal();
  const body = dialog.value?.querySelector(".picker-body");
  if (body) body.scrollTop = 0;
  if (!rows.value.length) void refresh();
}
function open() {
  show(true);
}
async function apply(unlink = false) {
  const project = chosen.value;
  if (!project || (binding.value && !folder.value)) return;
  const sync = !binding.value && project.business_access && project.access_pending;
  if (sync && (document.hidden || !dialog.value?.open)) return;
  if (!(await request(binding.value ? "bind" : sync ? "sync" : "select", unlink, sync))) return;
  dialog.value?.close();
}
function returned() {
  if (!document.hidden && props.autoload && props.enabled && !dialog.value?.open && !busy.value)
    void refresh();
}
function visibilityChanged() {
  if (document.hidden || dialog.value?.open) emit("refresh");
  else returned();
}
watch(
  () => props.enabled,
  (enabled) => {
    generation++;
    clearTimeout(reconnect);
    backoff = 2000;
    busy.value = false;
    if (!enabled) {
      dialog.value?.close();
      view.value.projects = [];
    } else if (props.autoload) void refresh();
  },
);
onMounted(() => {
  document.addEventListener("visibilitychange", visibilityChanged);
  window.addEventListener("focus", returned);
  window.addEventListener("online", returned);
  returned();
});
onBeforeUnmount(() => {
  clearTimeout(reconnect);
  generation++;
  document.removeEventListener("visibilitychange", visibilityChanged);
  window.removeEventListener("focus", returned);
  window.removeEventListener("online", returned);
});
async function refreshPaired(origin: string, device: string) {
  if (!(await refresh())) return;
  const matches = rows.value.filter(p => p.origin === origin && p.device_id === device);
  if (matches.length === 1 && sameRoute(matches[0], view.value.selected) &&
      !matches[0].access_pending && matches[0].business_access && props.currentAccess === "ready")
    return "ready";
  if (matches.length) return "choose";
}
// Only offer a unique authorized row for the device used by ProjectBrowser.
const briefChoices = computed(() => {
  const result = new Map<string, { revision: number; index: number }>();
  const seen = new Set<string>();
  const device = rows.value.find(p => p.business_access)?.device_id;
  const origin = view.value.selected?.origin || rows.value[0]?.origin;
  rows.value.forEach((p, index) => {
    if (!p.business_access || p.device_id !== device || p.origin !== origin) return;
    if (seen.has(p.project_id)) result.delete(p.project_id);
    else if (!p.access_pending && p.name) result.set(p.project_id, { revision: view.value.revision, index });
    seen.add(p.project_id);
  });
  return result;
});
defineExpose({
  briefChoices,
  open,
  refresh,
  refreshPaired,
  choose: () => show(false),
  hasProjects: computed(() => rows.value.length > 0),
  projectCount,
  businessDevice: computed(() => rows.value.find(p=>p.business_access)?.device_id),
  names: computed(() => Object.fromEntries(rows.value.filter(p=>p.business_access && p.name).map(p=>[p.project_id,p.name!]))),
  origin: computed(() => view.value.selected?.origin || rows.value[0]?.origin),
  empty: computed(() => failed.value && message.value === problems.empty),
  accessLost: computed(() => failed.value && [problems.inactive,problems.restricted].includes(message.value)),
  failure: computed(() => failed.value ? message.value : ""),
  pending,
  syncCurrent: () => request("sync"),
  needsPair: computed(() => failed.value && message.value === problems.unconfigured),
  busy,
  failed,
});
</script>
<template>
  <div v-if="!statusOnly" class="wu-row project-picker">
    <FolderKanban aria-hidden="true" />
    <div class="wu-grow">
      <b>{{ view.selected?.name || tr('Hub 项目') }}</b>
      <p :class="{ 'wu-warn': failed }" role="status">{{ displayMessage(details) }}</p>
    </div>
    <div class="project-actions">
      <button
        v-if="pending"
        class="primary"
        :disabled="busy || !enabled"
        @click="request('sync')"
      >
        {{ retry ? tr('重试同步') : tr('同步项目') }}
      </button>
      <button
        :class="pending ? 'outline' : 'primary'"
        :disabled="busy || !enabled"
        @click="show(false)"
      >{{ tr(' 选择项目 ') }}</button>
    </div>
    <dialog
      ref="dialog"
      class="wu-dialog"
      aria-labelledby="hub-pick-title"
      @close="restorePickerFocus"
      @keydown.esc.stop
      @cancel="busy && $event.preventDefault()"
    >
      <div class="picker-body">
        <h2 id="hub-pick-title">
          {{ binding ? tr('管理本机目录绑定') : tr('选择项目') }}
        </h2>
        <p>
          {{ binding ? tr('选择要在此目录中使用的 Hub 项目。只更新本机绑定，Hub 仓库配置保持不变。') : tr('选择当前工作目标。切换项目不会改变本机目录或工作区授权。') }}
        </p>
        <div v-if="binding" class="folder">
          <b>{{ folder?.path || tr('尚未选择目录') }}</b>
          <p v-if="folder">
            {{ bound ? tr('已绑定 · {0}', (rows.find(
                    (p) =>
                      p.origin === bound?.origin &&
                      p.project_id === bound?.project_id,
                  )?.name || bound.project_id)) : tr('此目录尚未绑定') }}
          </p>
          <button class="outline" :disabled="busy" @click="request('folder')">
            {{ folder ? tr('更换目录') : tr('选择本机目录') }}
          </button>
        </div>
        <fieldset v-if="rows.length" :disabled="busy">
          <legend>{{ tr('可用项目') }}</legend>
          <label v-for="(row, i) in rows" :key="row.device_id + row.project_id">
            <input
              v-model="index"
              type="radio"
              :disabled="!row.business_access || (currentAccess === 'unverified' && i === current)"
              name="project"
              :value="i"
              @keydown.enter.prevent.stop="!binding && apply()"
            />
            <span
              ><b>{{ row.name || row.project_id }}</b
              >{{ i === current ? tr(' · 当前') : "" }}{{ !row.business_access ? tr(' · 未授权') : row.access_pending ? tr(' · 待同步') : "" }}
              <small
                >{{ tr('{0} · 项目 {1} · 设备 {2}', row.origin, row.project_id.slice(0, 8), row.device_id.slice(-6)) }}</small
              ></span
            >
          </label>
        </fieldset>
      </div>
      <p
        role="status"
        v-if="busy || message || !rows.length"
        :class="{ 'wu-warn': failed }"
      >
        {{ busy ? tr('正在核对…') : displayMessage(details) }}
      </p>
      <div class="wu-actions">
        <button class="wu-link" :disabled="busy" @click="refresh">{{ tr(' 刷新列表 ') }}</button>
        <button
          v-if="!binding"
          class="wu-link"
          :disabled="busy"
          @click="binding = true"
        >{{ tr(' 管理绑定 ') }}</button>
        <button
          class="outline"
          autofocus
          :disabled="busy"
          @click="dialog?.close()"
        >{{ tr(' 取消 ') }}</button>
        <button
          v-if="binding && same"
          class="outline"
          :disabled="busy"
          @click="apply(true)"
        >{{ tr(' 解除绑定 ') }}</button>
        <button
          v-else
          class="primary"
          :disabled="busy || !chosen || (binding && !folder)"
          @click="apply(false)"
        >
          {{ binding ? (bound ? tr('确认改绑') : tr('绑定此目录')) :
             chosen?.business_access && chosen.access_pending ? tr('同步并使用此项目') : tr('使用此项目') }}
        </button>
      </div>
    </dialog>
  </div>
</template>
<style scoped>
.project-picker {
  flex-wrap: wrap;
}
.project-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.project-picker :is(b, p, small) {
  overflow-wrap: anywhere;
}
.project-picker dialog[open] {
  display: flex;
  flex-direction: column;
  overflow: hidden;
  padding: 0;
}
.picker-body {
  min-height: 0;
  overflow: auto;
  padding: 20px 24px 12px;
  scroll-padding: 12px;
}
dialog h2 {
  margin: 0 0 8px;
  font-size: 21px;
}
dialog p {
  margin: 6px 0 14px;
}
fieldset {
  border: 0;
  min-width: 0;
  margin: 16px 0 0;
  padding: 0;
}
legend {
  font-size: 14px;
  color: var(--wu-muted);
}
.project-picker dialog fieldset label {
  display: grid;
  grid-template-columns: 18px minmax(0, 1fr);
  width: 100%;
  margin: 0;
  text-align: left;
  gap: 12px;
  align-items: center;
  cursor: pointer;
  padding: 12px 4px;
}
label + label {
  border-top: 1px solid var(--wu-divider);
}
label:has(:checked) {
  color: var(--wu-accent);
}
.project-picker dialog fieldset label span,
.project-picker dialog fieldset label small {
  min-width: 0;
  max-width: none;
  width: 100%;
  overflow-wrap: anywhere;
  white-space: normal;
}
.project-picker dialog fieldset label small {
  display: block;
  color: var(--wu-muted);
  padding: 0;
}
.project-picker input[type="radio"] {
  width: 17px;
  height: 17px;
  flex: none;
  accent-color: var(--wu-accent);
}
.folder {
  background: #f7f6fa;
  padding: 14px;
  border-radius: 10px;
}
.folder button {
  margin-top: 8px;
}
dialog > p[role="status"] {
  flex: none;
  margin: 0;
  padding: 8px 24px;
}
dialog .wu-actions {
  flex: none;
  justify-content: flex-end;
  margin: 0;
  padding: 12px 24px;
  border-top: 1px solid var(--wu-divider);
}
</style>
