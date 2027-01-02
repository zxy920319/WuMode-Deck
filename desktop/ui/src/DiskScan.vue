<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import ScanScope from "./ScanScope.vue";
import Feedback from "./Feedback.vue";
import { Search, HardDrive, Box, ScanLine, Plus, Lock } from "@lucide/vue";
const emit = defineEmits<{ rules: [] }>();

function locateTool(page: "external-index" | "library") {
  window.dispatchEvent(new CustomEvent("deck-go", { detail: page }));
}
import { watch, computed, ref, onMounted, onBeforeUnmount } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { useInventory } from "./inventory";
const props = defineProps<{
  inactive?: boolean;
  hash: boolean;
  reconcile: boolean;
  size: (n: number | null) => string;
}>();
type Disk = {
  mft?: boolean;
  removable?: boolean;
  letter: string;
  label?: string;
  token: string;
  total: number;
  free: number;
};
const store = useInventory(),
  disks = ref<Disk[]>([]),
  chosen = ref<string[]>([]),
  loading = ref(false),
  starting = ref(false),
  error = ref("");
function reconcileChoices(list: Choice[]) {
  choices.value = list;
  const keys = new Set(list.flatMap((r) => (r.label ? [r.id.join()] : [])));
  for (const k of ["files", "models", "flows"] as const)
    folders.value[k] = folders.value[k].filter((key) => keys.has(key));
}
const scanMessage = ref("");
const scanFailed = ref(false);
const mft = ref(false);
const key = "inventory.drives.v1";
const locked = computed(() => store.busy || store.state.busy || starting.value);
const fixed = computed(() => disks.value.filter(d => !d.removable).map(d => d.letter + d.token));
const allFixed = computed(() => fixed.value.length > 0 && fixed.value.every(key => chosen.value.includes(key)));
const selected = computed(() =>
  disks.value.filter((d) => chosen.value.includes(d.letter + d.token)),
);
let timer = 0,
  ended = false,
  initialized = false;
watch(chosen, (value) => { store.draftDrives = [...value]; }, { deep: true });
function initial() {
  if (store.draftDrives) return [...store.draftDrives];
  try {
    const x = JSON.parse(localStorage.getItem(key) ?? "null");
    if (Array.isArray(x) && x.every((s) => typeof s === "string"))
      return x as string[];
  } catch {}
  return disks.value
    .filter((d) => d.letter === "C")
    .map((d) => d.letter + d.token);
}
async function refresh() {
  if (props.inactive || loading.value || starting.value || document.hidden) return;
  loading.value = true;
  try {
    const rows = await invoke<Disk[]>("list_disks");
    if (ended) return;
    disks.value = rows;
    if (rows.length && !initialized) {
      chosen.value = initial().filter(key => !rows.some(d => d.removable && key === d.letter + d.token));
      initialized = true;
    }
    error.value = "";
  } catch {
    disks.value = [];
    error.value = "无法读取本机磁盘，请刷新或选择文件夹。";
  } finally {
    loading.value = false;
  }
}
function toggle() {
  const manual = selected.value.filter(d => d.removable).map(d => d.letter + d.token);
  chosen.value = allFixed.value ? manual : [...fixed.value, ...manual];
}
type Mode = "files" | "models" | "flows";
type Choice = { label: string | null; id: number[] };
const mode = ref<Mode>("files"),
  choices = ref<Choice[]>([]),
  editing = ref(false);
const folders = ref<Record<Mode, string[]>>({
  files: [],
  models: [],
  flows: [],
});
const presetKey = "inventory.plan.v1";
try {
  const config = JSON.parse(localStorage.getItem(presetKey) ?? "null");
  if (
    config &&
    ["files", "models", "flows"].every(
      (k) =>
        Array.isArray(config.folders?.[k]) &&
        config.folders[k].every((v: unknown) => typeof v === "string"),
    )
  ) {
    if (config.mode === "models" || config.mode === "flows") mode.value = config.mode;
    folders.value = config.folders;
  }
} catch {}
watch(
  [mode, folders],
  () => {
    try {
      localStorage.setItem(
        presetKey,
        JSON.stringify({
          mode: mode.value,
          folders: folders.value,
        }),
      );
    } catch {
      error.value = "未能保存扫描设置";
    }
  },
  { deep: true },
);
const folderError = ref("");
const readingFolders = ref(false);
const preset = computed(() => ({files:"磁盘与额外目录", models:"跨盘模型库", flows:"工作流 JSON 清单"})[mode.value]);
const target = ref<HTMLSelectElement>();
function focusScope() {
  target.value?.focus();
  target.value?.scrollIntoView?.({ block: "nearest" });
}
defineExpose({ reconcileChoices, mode, preset, focusScope });
async function directories(kind: "add" | "list") {
  if (readingFolders.value || locked.value) return;
  readingFolders.value = true;
  try {
    reconcileChoices(
      await invoke<Choice[]>("scan_choices", {
        action: { kind },
      }),
    );
    editing.value = true;
    folderError.value = "";
  } catch {
    folderError.value = kind === "add" ? "未能添加目录，请核对常用目录。" : "无法读取预设目录。";
  } finally {
    readingFolders.value = false;
  }
}
const extra = computed(() => folders.value[mode.value]);
const mftReset = ref(false);
const mftReason = computed(() => mode.value !== "files" || extra.value.length
  ? tr('MFT 仅限单盘，不能包含额外目录或使用专用预设。')
  : selected.value.length !== 1 ? tr('MFT 需要只选择一个磁盘。')
    : !selected.value[0]?.mft ? tr('当前磁盘不支持 MFT 盘点。') : "");
watch(mode, (value) => {
  if (value !== "files") {
    if (!editing.value || folderError.value) void directories("list");
    editing.value = true;
  }
});
watch(
  () => [mode.value, chosen.value.join(","), extra.value.length, mftReason.value],
  () => {
    if (mft.value) mftReset.value = true;
    mft.value = false;
    scanMessage.value = "";
  },
);
const startLabel = computed(() => {
  if (mode.value !== "files") return tr('扫描{0}', displayMessage(preset.value));
  if (extra.value.length || store.withDocker || !selected.value.length) return tr('扫描已选范围');
  return selected.value.length === 1 ? tr('扫描 {0} 盘', selected.value[0].letter) : tr('扫描已选的 {0} 个磁盘', selected.value.length);
});
const hasScope = computed(
  () =>
    extra.value.length > 0 ||
    (mode.value === "files" && selected.value.length > 0),
);
async function start() {
  if (locked.value || readingFolders.value || (folderError.value && extra.value.length) || !hasScope.value) return;
  const ids = extra.value.map((x) => x.split(",").map(Number));
  const selection = selected.value.map((d) => [d.letter, d.token]);
  starting.value = true;
  scanMessage.value = "";
  scanFailed.value = false;
  error.value = "";
  try {
    if (
      await invoke<boolean>("scan_disks", {
        ...(mode.value === "files"
          ? {
              quick: true,
              ...(mft.value &&
              selected.value[0]?.mft &&
              selection.length === 1 &&
              !ids.length
                ? { mft: true }
                : {}),
            }
          : {}),
        selection: mode.value === "files" ? selection : [],
        hash: false,
        reconcile: false,
        ...(ids.length ? { extra: ids } : {}),
        ...(mode.value !== "files" ? { collection: mode.value } : {}),
      })
    ) {
      try {
        if (mode.value === "files")
          localStorage.setItem(
            key,
            JSON.stringify(selection.map(([letter, token]) => letter + token).filter(key => fixed.value.includes(key))),
          );
      } catch {}
      store.dockerPending = mode.value === "files" && store.withDocker;
      if (store.archived) await store.reopen(null);
      await store.refresh();
    } else {
      scanMessage.value = "本次扫描未启动，选择已保留。";
    }
  } catch (e) {
    scanFailed.value = true;
    scanMessage.value = typeof e === "string" ? e : "磁盘扫描未能启动，请刷新重试。";
  } finally {
    mft.value = false;
    starting.value = false;
  }
}
onMounted(() => {
  void refresh();
  if (Object.values(folders.value).some((ids) => ids.length))
    void directories("list");
  if (!props.inactive) timer = window.setInterval(refresh, 30000);
  document.addEventListener("visibilitychange", refresh);
});
watch(()=>props.inactive,(inactive)=>{
  clearInterval(timer);
  if(!inactive) {
    void refresh();
    timer=window.setInterval(refresh,30000);
  }
});
onBeforeUnmount(() => {
  ended = true;
  clearInterval(timer);
  document.removeEventListener("visibilitychange", refresh);
});
</script>
<template>
  <section class="disk-scan" :aria-label="tr('按磁盘扫描')" :aria-busy="loading && !disks.length">
    <div class="disk-actions">
      <label class="scan-target">{{ tr('扫描目标') }}
        <select ref="target" v-model="mode" :disabled="locked || readingFolders">
          <option value="files">{{ tr('磁盘与额外目录') }}</option>
          <option value="models">{{ tr('跨盘模型库') }}</option>
          <option value="flows">{{ tr('工作流 JSON 清单') }}</option>
        </select>
      </label>
      <small>{{ tr('AI 工具目录按名称识别，不读对话或密钥。') }}</small>
      <button class="inv-link" @click="emit('rules')"><Search />{{ tr('AI 目录发现范围 ') }}</button>
    </div>
    <div class="disk-actions">
      <h2 style="margin-right: auto">{{ mode === "files" ? tr('选择磁盘') : displayMessage(preset) }}</h2>
      <button v-if="mode !== 'files'" class="outline" :disabled="locked" @click="mode = 'files'">{{ tr('返回磁盘扫描') }}</button>

      <button
        v-if="mode === 'files'"
        data-all
        :disabled="locked || !fixed.length"
        @click="toggle"
      >
        {{ language() === "en-US" ? (allFixed ? "Clear fixed drives" : "Select fixed drives") : (allFixed ? "取消全选固定盘" : "全选固定盘") }}
      </button>
    </div>
    <div v-if="mode === 'files' && loading && !disks.length && !error" class="disk-grid placeholders" aria-hidden="true">
      <div v-for="i in 3" :key="i"></div>
    </div>
    <div v-else-if="mode === 'files'" class="disk-grid">
      <label
        v-for="disk in disks"
        :key="disk.token + disk.letter"
        :class="{ chosen: selected.includes(disk) }"
      >
        <div class="inv-bar">
          <HardDrive aria-hidden="true" /><b>{{ tr('{0} 盘', disk.letter) }}</b><input
            type="checkbox"
            v-model="chosen"
            :disabled="locked"
            :value="disk.letter + disk.token"
          />
        </div>
        <strong v-if="disk.label" class="volume-label" :title="disk.label">{{disk.label}}</strong>
        <progress
          :value="disk.total - disk.free"
          :max="disk.total"
          :aria-label="tr('{0} 盘已用空间', disk.letter)"
        />
        <small>{{ language() === 'en-US' ? (disk.removable ? "Removable" : "Fixed") : (disk.removable ? "可移动盘" : "固定盘") }}</small>
        <small>{{ tr('可用 {0} / {1}', size(disk.free), size(disk.total)) }}</small>
      </label>
    </div>
    <label v-if="mode === 'files'" class="inv-docker">
      <input type="checkbox" v-model="store.withDocker" :disabled="locked" /><i
        class="inv-symbol"
        ><Box
      /></i>
      <div>
        <b>{{ tr('同时检查 Docker Desktop') }}</b
        ><small>{{ tr('通过本机引擎单独读取镜像、容器和缓存清单。') }}</small>
      </div>
      <span class="inv-buttons"><Lock />{{ tr('容器默认保护') }}</span></label
    >
    <p v-if="mode !== 'files'">{{ tr('仅扫描加入本预设的目录。磁盘选择已保留，返回磁盘扫描后生效。') }}</p>
    <div class="disk-actions">
      <h2 style="margin-right: auto">{{ mode === "files" ? tr('额外文件夹') : tr('为{0}添加目录', displayMessage(preset)) }}</h2>
      <button :disabled="locked || readingFolders" data-settings @click="directories('list')">{{ tr(' 加入扫描预设（{0}） ', extra.length) }}</button>
      <button :disabled="locked || readingFolders" @click="directories('add')" class="outline">
        <Plus />{{ tr('保存到常用目录 ') }}</button>
    </div>
    <Feedback v-if="folderError" tone="error" urgent :title="folderError">
      <button :disabled="locked || readingFolders" @click="directories('list')">{{ tr('重新读取目录') }}</button>
    </Feedback>
    <small v-if="!editing">{{ tr('保存只加入常用目录。勾选目录后加入本次组合，不会立即扫描。') }}</small>
    <div v-if="editing">
      <p v-if="mode === 'flows'">{{ tr('选择存放工作流 JSON 的目录，仅列出 JSON 文件。') }}</p>
      <p v-else-if="mode === 'models'">{{ tr('选择模型库所在的目录，可跨盘勾选。') }} {{ language()==='en-US' ? 'Only checked folders, no whole drives.' : '只扫描下方勾选的目录，不扫描整盘。' }}</p>
      <p>{{ tr('添加会保存到常用目录。勾选后加入扫描预设，取消勾选后仍保留在常用目录。') }}</p>
      <label v-for="c in choices" :key="c.id.join()"
        ><input
          type="checkbox"
          :disabled="locked || !c.label"
          data-extra-choice
          v-model="folders[mode]"
          :value="c.id.join()"
        />{{ displayMessage(c.label) || tr('不可用') }}</label
      >
      <button :disabled="locked" @click="folders[mode] = []">{{ tr(' 清空本预设目录 ') }}</button>
      <button @click="editing = false">{{ tr('收起') }}</button>
      <p class="disk-actions">
        <button type="button" class="wu-link" @click="locateTool('external-index')">{{ tr('核对外部会话索引') }} →</button>
        <button type="button" class="wu-link" @click="locateTool('library')">{{ tr('公开模型目录（更新前另行确认）') }} →</button>
      </p>
      <p>{{ tr('工作流仅列出 JSON 文件。依赖核对需在模型明细中单独发起。') }}</p>
    </div>
    <details class="inv-options">
      <summary>{{ tr('扫描预设与高级选项 · {0}', displayMessage(preset)) }}</summary>
      <div class="disk-actions">
        <button :disabled="loading || starting" @click="refresh">{{ tr('刷新') }}</button>
      </div>
      <p v-if="mftReason">{{ mftReason }}</p>
      <label v-else>
        <input type="checkbox" data-mft v-model="mft" @change="mftReset = false" :disabled="locked" />{{ tr('MFT 盘点（按需请求管理员权限） ') }}<span
          >{{ tr('优先用 USN 变更日志更新本地索引。重建时会在内存处理整卷文件名和大小，包含私密目录。仅保存授权范围内的结果和编号。') }}</span
        >
      </label>
    </details>
    <p v-if="mftReset" role="status" data-mft-reset>
      {{ tr('扫描范围已改变，已取消 MFT。') }} {{ mftReason || tr('如需使用，请重新勾选。') }}
    </p>
    <div
      class="inv-foot scan-command"
      :class="{ inactive: store.state.paused || !store.state.ready }"
    >
      <div class="scope-summary">
        <b v-if="hasScope">
          {{ mode === "files" ? selected.map((d) => tr('{0} 盘', d.letter)).join("、") : "" }}
          {{
            extra
              .map(
                (id) =>
                  choices.find((c) => c.id.join() === id)?.label ||
                  tr('待核对的常用目录'),
              )
              .join("、")
          }}
          {{ mode === "files" && store.withDocker ? " + Docker" : "" }}</b
        ><b v-else>{{ mode === "files" ? tr('请选择磁盘或文件夹') : tr('请为当前预设选择目录') }}</b
        ><ScanScope v-if="mode === 'files'" :mft="mft" />
        <small v-else>{{ displayMessage(preset) }}</small>
      </div>
      <button
        data-start-disks
        :aria-busy="starting"
        class="primary"
        :disabled="
          locked || readingFolders || (!!folderError && !!extra.length) || !hasScope || store.state.paused || !store.state.ready
        "
        @click="start"
      >
        <ScanLine />{{ starting ? tr('等待确认…') : store.state.busy ? tr('扫描中…') : startLabel }}
      </button>
    </div>
    <Feedback v-if="scanMessage && !store.state.busy" :title="scanMessage" reveal
      :tone="scanFailed ? 'error' : 'info'" :urgent="scanFailed">
      <button v-if="scanFailed" :disabled="loading || starting" @click="scanMessage = ''; refresh()">{{ tr('刷新磁盘') }}</button>
    </Feedback>
    <Feedback v-if="error && mode === 'files'" tone="error" urgent :title="displayMessage(error)">
      <button :disabled="loading || starting" @click="refresh">{{ tr('刷新磁盘') }}</button>
    </Feedback>

    <p v-else-if="mode === 'files' && !disks.length" role="status">
      {{ loading ? tr('正在读取磁盘…') : tr('未找到可用的本地固定盘，可选择文件夹扫描。') }}
    </p>
    <p v-else-if="mode === 'files' && chosen.length > selected.length">{{ tr(' 上次选择的部分磁盘不在线或已更换，请核对后重选。 ') }}</p>
    <p v-else-if="store.state.busy">{{ tr('扫描中，可随时取消。') }}</p>
  </section>
</template>
<style scoped>
.volume-label {display:block; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; font-size:14px}
.disk-scan {
  overflow: visible;
  border: none;
  background: none;
  padding: 0;
  margin: 0;
}
.scan-target { font-weight: 600; margin-right: auto; }
.scan-target select { font: inherit; margin: 6px; max-width: 100%; }
.disk-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}
.primary {
  margin-left: auto;
}
.disk-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(170px, 100%), 1fr));
  gap: 10px;
  margin-top: 8px;
}
.disk-grid label {
  display: grid;
  gap: 10px;
  border: 1px solid #dcd9e5;
  background: white;
  border-radius: 12px;
  padding: 14px;
  cursor: pointer;
  margin: 0;
  color: #332c42;
}
.disk-grid label:not(:has(:disabled)):hover { border-color: #926bdb; }
.disk-grid label:has(:disabled) { cursor: default; }
progress {
  width: 100%;
  height: 8px;
  accent-color: #6540b2;
}
input {
  accent-color: #6540b2;
}
small,
p {
  font-size: 13px;
  color: #625b70;
}

.disk-actions { margin-top: 12px; }
.disk-grid .chosen {
  background: #faf8ff;
  border-color: #8053ed;
  outline: 1px solid #8053ed;
  outline-offset: -2px;
}
.disk-grid svg {
  color: #7552cb;
}
.inv-docker {
  border-radius: 14px;
  border: 1px solid #e6e2ee;
  background: white;
  padding: 12px 16px;
  margin: 14px 0;
  gap: 12px;
}
.inv-docker span {
  margin-left: auto;
  color: #6142b8;
}
.inv-docker small {
  margin-top: 4px;
}
.inv-bar {
  display: flex;
  justify-content: space-between;
}
progress {
  height: 9px;
  appearance: none;
}
progress::-webkit-progress-bar {
  background: #eeeaf4;
  border-radius: 6px;
  overflow: hidden;
}
progress::-webkit-progress-value {
  background: #7954ce;
}
.inv-bar b { margin-right: auto; }
.inv-docker > div { flex: 1 1 230px; }
.inv-docker .inv-buttons { gap: 5px; font-size: 13px; }
.disk-grid small { padding: 0; margin: 0; font-variant-numeric: tabular-nums; }
.placeholders > div { height: 102px; border-radius: 12px; background: #ece9f3; }
.scan-command {
  flex-wrap: nowrap;
  gap: 12px;
  margin: 14px 0;
  bottom: 0;
  padding: 12px 18px;
  box-shadow: 0 -3px 16px #25144014;
}
.scan-command.inactive { position: static; }
.scope-summary { max-height: 18vh; overflow-y: auto; }
.disk-scan :is(input,summary,button):not([data-start-disks]) { scroll-margin-block-end: 120px; }
@media (max-height: 640px) {
  .disk-grid label { padding: 11px 12px; gap: 7px; }
  .disk-actions { margin-top: 8px; }
  .inv-docker + .disk-actions { margin-top: 18px; }
  .inv-docker { padding: 10px 12px; margin: 10px 0; }
  .scan-command { padding: 10px 14px; border-radius: 12px 12px 0 0; }
}
</style>
