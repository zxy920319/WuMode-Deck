<script setup lang="ts">
import { computed, ref, watch, nextTick } from "vue";
import CancelScan from "./CancelScan.vue";
import ScanStatus from "./ScanStatus.vue";
import {
  ArrowLeft,
  ChevronRight,
  Check,
  Folder,
  FolderOpen,
  FolderSearch,
  History,
  X,
  ExternalLink,
  Monitor,
  Search,
} from "@lucide/vue";
import { invoke } from "@tauri-apps/api/core";
import { info, related } from "./catalogue";
import { language, tr } from "./messages";
import ScanScope from "./ScanScope.vue";
import { useInventory, type Scan } from "./inventory";
import BatchCleanup from "./BatchCleanup.vue";
import InventoryMap from "./InventoryMap.vue";
import DuplicateCheck from "./DuplicateCheck.vue";
import DeletionReview from "./DeletionReview.vue";
const props = defineProps<{
  page: string;
  returnPage?: string;
  folder?: string;
  size: (n: number | null) => string;
}>();
const emit = defineEmits<{ navigate: [id: string]; back: []; drives: []; inventory: [id: number] }>();
type Disk = { letter: string; free: number; total: number };
type Choice = { label: string; id?: number[]; receipt?: number };
type Selected = {
  id: number;
  label: string;
  remembered?: boolean;
  started?: number;
  ranges?: string[];
};
const store = useInventory(),
  dialog = ref<HTMLDialogElement>(),
  body = ref<HTMLElement>(),
  map = ref<InstanceType<typeof InventoryMap>>();
const visible = computed(() =>
  ["storage", "scan", "dupes", "scanHistory", "policies", "restore"].includes(
    props.page,
  ),
);
const disks = ref<Disk[]>(),
  choices = ref<Choice[]>([]),
  picked = ref<Choice>(),
  remember = ref(false),
  pending = ref(false),
  message = ref("");
const checking = ref(false);
const progress = ref<Selected>(),
  scanned = ref<Selected>(),
  archived = ref<Selected>(),
  scope = ref<Selected>();
const filter = ref("all"),
  historyFilter = ref("all");
const date = (s: Scan) => new Date(s.started * 1000).toLocaleString(language());
const basename = (p: string) => p.split(/[\\/]/).filter(Boolean).at(-1) || p;
const usable = (s: Scan) =>
  s.available === true &&
  s.id > 0 &&
  !!s.ranges?.length &&
  ["complete", "partial"].includes(s.status);
function complete(s: Scan) {
  return (
    usable(s) &&
    s.status === "complete" &&
    s.errors === 0 &&
    s.offline === 0 &&
    !!s.ranges?.every((p) => !!p)
  );
}
const unverified = computed(() => store.stale || store.historyUnavailable);
const indexes = computed(() => unverified.value ? [] : store.history.filter(complete));
const identity = (s: Scan): Selected => ({
  id: s.id,
  label: s.ranges!.join(" · "),
  started: s.started,
  ranges: [...s.ranges!],
});
const matches = (s: Scan, r: Selected) =>
  s.id === r.id &&
  (r.started === undefined || s.started === r.started) &&
  (r.ranges
    ? s.ranges?.length === r.ranges.length &&
      r.ranges.every((path, i) => path === s.ranges?.[i])
    : s.ranges?.length === 1 && s.ranges[0] === r.label);
const selected = computed(() =>
  props.page === "scanHistory" ? archived.value : scanned.value,
);
const result = computed(() =>
  store.history.find(
    (s) => selected.value && usable(s) && matches(s, selected.value),
  ),
);
const current = computed(() =>
  indexes.value.find((s) => scope.value && matches(s, scope.value)),
);
const locked = computed(
  () =>
    pending.value ||
    !!progress.value ||
    store.stale ||
    store.busy ||
    store.state.paused ||
    !store.state.ready,
);
const hasMap = computed(
  () =>
    (props.page === "scan" && scanned.value) ||
    (props.page === "scanHistory" && archived.value),
);
const links = computed(() =>
  props.page === "storage"
    ? related.storage
    : props.page === "policies"
      ? [
          ...related.policies.filter((id) => id !== "restore"),
          "cleanup",
          "report",
        ]
      : [],
);
function search() {
  window.dispatchEvent(new CustomEvent("deck-search"));
}
const origins = new Map<string, { key: string; top: number }>();
let version = 0,
  fromDupes = false;
let historyOrigin: { key: string; top: number } | undefined;
async function restorePosition(page: string, initial = false) {
  await nextTick();
  if (!body.value || page !== props.page) return;
  const pos = origins.get(page);
  if (!pos && !initial && ["policies", "restore"].includes(page)) return;
  const button = Array.from(
    body.value.querySelectorAll<HTMLElement>("[data-storage-link]"),
  ).find((el) => pos && el.dataset.storageLink === pos.key);
  const first = body.value.querySelector<HTMLElement>(
    "[data-choice]:not(:disabled),[data-pick]:not(:disabled)",
  );
  (button ?? (initial ? first : undefined) ?? body.value).focus({
    preventScroll: true,
  });
  body.value.scrollTop = pos?.top || 0;
  if (button && !(initial && ["policies", "restore"].includes(page)))
    origins.delete(page);
}
function visit(id: string) {
  const key = (document.activeElement as HTMLElement)?.dataset.storageLink;
  if (key) origins.set(props.page, { key, top: body.value?.scrollTop || 0 });
  if (id === "scan") {
    fromDupes = props.page === "dupes";
    if (!progress.value) resetSelection();
  }
  if (id === "dupes" && result.value && hasMap.value) {
    scope.value = identity(result.value);
    if (props.page === "scan" && fromDupes) {
      emit("back");
      return;
    }
  }
  emit("navigate", id);
}
function setScope(e: Event) {
  const s = indexes.value.find(
    (s) => s.id === Number((e.target as HTMLSelectElement).value),
  );
  if (s) scope.value = identity(s);
}
function historyMap(row: Scan) {
  historyOrigin = { key: String(row.id), top: body.value?.scrollTop || 0 };
  archived.value = identity(row);
  historyFilter.value = "all";
  nextTick(() => {
    if (body.value) {
      body.value.scrollTop = 0;
      body.value.focus();
    }
  });
}
function back() {
  if (map.value?.back()) return;
  if (props.page === "scanHistory" && archived.value) {
    if (historyOrigin) origins.set("scanHistory", historyOrigin);
    archived.value = undefined;
    void restorePosition("scanHistory");
    return;
  }
  emit("back");
}
async function readChoices() {
  const serial = version;
  choices.value = [];
  try {
    const rows = await invoke<Choice[]>("scan_choices", {
      action: { kind: "list" },
    });
    if (serial === version) choices.value = rows.filter((v) => v.label && v.id);
  } catch {
    if (serial === version)
      message.value = tr("无法核对常用目录，请重新选择。");
  }
}
function resetSelection() {
  scanned.value = undefined;
  remember.value = false;
  picked.value = undefined;
  message.value = "";
  filter.value = "all";
}
async function change() {
  resetSelection();
  await readChoices();
  await restorePosition("scan", true);
}
async function pick() {
  if (pending.value) return;
  const serial = version;
  pending.value = true;
  message.value = "";
  try {
    const row = await invoke<Choice | null>("pick_inventory_folder");
    if (serial === version && row) picked.value = row;
  } catch {
    if (serial === version) message.value = tr("目录不可用或受保护，请重新选择。");
  } finally {
    pending.value = false;
    await nextTick();
    if (serial !== version || props.page !== "scan") return;
    body.value
      ?.querySelector<HTMLElement>("[data-picked],[data-pick]")
      ?.focus();
  }
}
async function start() {
  const choice = picked.value;
  if (locked.value || !choice) return;
  pending.value = true;
  message.value = "";
  try {
    const entry = await invoke<Selected | null>("start_inventory_folder", {
      choice: choice.id ?? null,
      receipt: choice.receipt ?? null,
      remember: remember.value,
    });
    if (!entry) return;
    if (entry.label !== choice.label || entry.id <= 0) throw Error();
    progress.value = entry;
    picked.value = undefined;
    await store.refresh();
  } catch (e) {
    message.value =
      e === "busy"
        ? tr("正在处理其他任务，请稍后重试。")
        : tr("未能开始扫描。请检查权限和目录，再重新选择。");
    picked.value = undefined;
  } finally {
    pending.value = false;
  }
}
watch(
  () => [
    store.history,
    store.state.failure,
    unverified.value,
    store.state.busy,
    progress.value,
  ],
  () => {
    const run = progress.value;
    if (!run || unverified.value) return;
    const row = store.history.find((s) => s.id === run.id);
    if (row?.status === "running") return;
    if (!row && !store.state.failure) return;
    progress.value = undefined;
    if (!row || !matches(row, run) || !complete(row)) {
      message.value =
        row?.status === "cancelled"
          ? tr("已取消扫描。")
          : tr("未生成完整索引。请核对权限、离线文件和范围后重新扫描。");
      if (props.page === "scan") void readChoices();
      return;
    }
    scanned.value = { ...identity(row), remembered: run.remembered };
    scope.value = scanned.value;
    if (props.page === "scan") {
      if (fromDupes) void restorePosition("scan");
      else emit("inventory", row.id);
    }
  },
);
watch(
  () => props.page,
  async (page, prev) => {
    const serial = ++version;
    if (prev === "scan" && !scanned.value && !progress.value) resetSelection();
    await nextTick();
    if (serial !== version || !dialog.value) return;
    if (!visible.value) {
      dialog.value.close?.();
      if (page === "home" || page === "all") {
        origins.clear();
        archived.value = undefined;
        if (!progress.value) resetSelection();
      }
      return;
    }
    if (!dialog.value.open) dialog.value.showModal();
    if (
      page === "scan" &&
      prev !== "dupes" &&
      !progress.value &&
      !scanned.value
    )
      fromDupes = false;
    if (page === "dupes" && !scope.value && indexes.value[0])
      scope.value = identity(indexes.value[0]);
    if (page === "storage") {
      disks.value = undefined;
      try {
        const rows = await invoke<Disk[]>("list_disks");
        if (serial === version)
          disks.value = rows.filter(
            (d) =>
              d.letter &&
              Number.isFinite(d.total) &&
              d.total > 0 &&
              Number.isFinite(d.free) &&
              d.free >= 0 &&
              d.free <= d.total,
          );
      } catch {
        if (serial === version) disks.value = [];
      }
    }
    if (page === "scan" && !scanned.value && !progress.value)
      await readChoices();
    if (serial === version) await restorePosition(page, true);
  },
  { immediate: true, flush: "post" },
);
watch(indexes, (rows) => {
  if (props.page === "dupes" && !scope.value && rows[0])
    scope.value = identity(rows[0]);
});
</script>
<template>
  <dialog
    ref="dialog"
    class="storage-center"
    data-storage-center
    :class="{ narrow: page === 'scan' || hasMap, mapped: hasMap }"
    :data-page="page"
    aria-labelledby="storage-heading"
    @cancel.prevent="back"
    @keydown.esc.prevent.stop="back"
  >
    <template v-if="visible">
      <header :class="{ feature: page !== 'scan' && !hasMap }">
        <h1 v-if="page === 'scan' || hasMap" id="storage-heading">
          {{ info(page).title }}
        </h1>
        <template v-else>
          <button class="link" data-storage-back @click="back">
            <ArrowLeft />{{
              returnPage && info(returnPage)
                ? tr("返回{0}", info(returnPage).title)
                : tr("返回")
            }}
          </button>
          <small><Monitor />{{ tr("主窗口") }}</small>
          <button
            class="close"
            data-storage-search
            :aria-label="tr('搜索功能')"
            @click="search"
          >
            <Search />
          </button>
        </template>
        <button class="close" :aria-label="tr('关闭')" @click="back">
          <X />
        </button>
      </header>
      <div ref="body" class="storage-scroll" tabindex="-1">
        <div v-if="page !== 'scan' && !hasMap" class="title">
          <h1 id="storage-heading">{{ info(page).title }}</h1>
          <small v-if="page !== 'storage'">{{ info("storage").title }}</small>
        </div>
        <template v-if="page === 'storage'">
          <p v-if="store.state.capacity_notice" role="status">{{ store.state.capacity_notice }}</p>
          <div v-for="disk of disks" :key="disk.letter" class="drive">
            <div class="title">
              <span>{{ tr("本机磁盘 · {0} 盘", disk.letter) }}</span
              ><strong>{{
                tr("可用 {0} / {1}", size(disk.free), size(disk.total))
              }}</strong>
            </div>
            <progress
              :value="disk.total - disk.free"
              :max="disk.total"
              :aria-label="tr('{0} 盘已用空间', disk.letter)"
            ></progress>
          </div>
          <p v-if="!disks?.length" role="status">
            {{ disks ? tr("磁盘容量未知") : tr("正在读取磁盘…") }}
          </p>
        </template>
        <div
          v-else-if="unverified && (hasMap || page === 'scanHistory' || page === 'dupes')"
          role="alert"
        >
          <p>{{ tr("扫描状态未核对，请重试。") }}</p>
          <button class="link" data-retry-history @click="store.refresh()">
            {{ tr("重试") }}
          </button>
        </div>
        <template v-else-if="hasMap">
          <template v-if="result">
            <button class="link" data-full-results @click="emit('inventory',result.id)">
              {{language()==="en-US" ? "Full map and categories" : "查看完整空间地图与分类"}}
            </button>
            <BatchCleanup v-if="result.id > 0 && result.ranges?.length === 1" :key="'batch'+result.id" :id="result.id" :size="size" />
            <InventoryMap
              :key="result.id"
              ref="map"
              :scan="result"
              :filter="page === 'scan' ? filter : historyFilter"
              @filter="
                page === 'scan' ? (filter = $event) : (historyFilter = $event)
              "
              :eligible="complete(result)"
              :size="size"
              @dupes="visit('dupes')"
            />
            <p v-if="!complete(result)" role="status">
              {{ tr("该索引不完整，请重新扫描后查重。") }}
            </p>
            <div class="scan-summary">
              <div>
                {{
                  tr(
                    "{0} 个文件 · {1}",
                    result.files.toLocaleString(language()),
                    size(result.bytes),
                  )
                }}
                ·
                {{
                  page === "scan"
                    ? scanned?.remembered
                      ? tr("常用目录")
                      : tr("只扫一次")
                    : date(result)
                }}
              </div>
              <details v-if="selected?.label">
                <summary>{{ tr("查看完整路径") }}</summary>
                <bdi>{{ selected.label }}</bdi>
              </details>
            </div>
          </template>
          <p v-else role="alert">
            {{ tr("索引已失效或无法读取，请重新选择或扫描。") }}
          </p>
          <button
            v-if="page === 'scan'"
            class="link"
            data-change
            @click="change"
          >
            {{ tr("换一个目录") }}
          </button>
        </template>
        <template v-else-if="page === 'scan'">
          <template v-if="progress">
            <h3 role="status">{{ tr("正在扫描…") }}</h3>
            <bdi>{{ progress.label }}</bdi>
            <p v-if="store.stale || store.error" role="alert">
              {{ tr("扫描状态未核对，请重试。")
              }}<button @click="store.refresh()">{{ tr("重试") }}</button>
            </p>
            <template v-if="store.state.progress?.id === progress.id">
              <p>{{ store.state.progress.files }} {{ language()==="en-US" ? "files" : "个文件" }} · <ScanStatus /></p>
              <CancelScan />
            </template>
          </template>
          <template v-else>
            <p>
              {{
                tr(
                  "只扫一次不会保存目录。设为常用目录后，下次可直接选择。扫描不会登记项目。",
                )
              }}
            </p>
            <button class="link" data-drive-picker @click="emit('drives')">{{language()==="en-US"?"Select drives":"选择磁盘扫描"}}</button>
            <div class="modes">
              <label
                ><input
                  v-model="remember"
                  type="radio"
                  :value="false"
                  :disabled="pending"
                />{{ tr("只扫一次") }}</label
              >
              <label
                ><input
                  v-model="remember"
                  type="radio"
                  :value="true"
                  :disabled="pending"
                />{{ tr("保存为常用目录") }}</label
              >
            </div>
            <div v-if="choices.length || picked?.receipt">
              <button
                v-for="c in picked?.receipt ? [picked, ...choices] : choices"
                class="entry"
                data-choice
                :key="c.receipt ?? c.id?.join()"
                :disabled="pending"
                :data-picked="picked === c || undefined"
                :aria-pressed="picked === c"
                @click="
                  picked = c;
                  message = '';
                "
              >
                <Folder /><span
                  >{{ basename(c.label) }}<small>{{ c.label }}</small></span
                ><Check v-if="picked === c" />
              </button>
            </div>
            <ScanScope />
            <button class="link" data-pick :disabled="pending" @click="pick">
              <FolderOpen />{{ tr("选择目录") }}
            </button>
            <p v-if="message" role="alert">{{ message }}</p>
            <p v-if="locked && !pending" role="status">
              {{
                store.stale
                  ? tr("扫描状态未核对，请重试。")
                  : store.state.paused
                    ? tr("已暂停")
                    : store.busy
                      ? tr("正在处理其他任务，请稍后重试。")
                      : tr("文件组件不可用，请检查安装。")
              }}
            </p>
          </template>
        </template>
        <template v-else-if="page === 'scanHistory'">
          <p v-if="!store.history.length">{{ tr("还没有完成的扫描。") }}</p>
          <div v-else>
            <button
              class="entry"
              v-for="s of store.history"
              :key="s.id"
              :data-storage-link="s.id"
              :disabled="!usable(s)"
              @click="historyMap(s)"
            >
              <History /><span
                >{{ s.ranges?.join(" · ") || tr("范围未知")
                }}<small
                  >{{ date(s) }} ·
                  {{
                    !usable(s)
                      ? tr("索引不可用")
                      : s.status === "partial"
                        ? tr("部分结果")
                        : size(s.bytes)
                  }}</small
                ></span
              ><ChevronRight />
            </button>
          </div>
          <button class="link" data-storage-link="scan" @click="visit('scan')">
            <FolderOpen />{{ tr("选择目录") }}
          </button>
        </template>
        <template v-else-if="page === 'dupes'">
          <template v-if="indexes.length">
            <label
              >{{ tr("查重范围") }}
              <select
                :value="current?.id ?? ''"
                @change="setScope"
                :disabled="checking"
              >
                <option disabled value="">{{ tr("选择目录") }}</option>
                <option v-for="s in indexes" :value="s.id" :key="s.id">
                  {{ s.ranges?.join(" · ") }} · {{ date(s) }}
                </option>
              </select>
            </label>
            <template v-if="current">
              <h3>{{ tr("范围 · {0}", current.ranges?.join(" · ")) }}</h3>
              <p>{{ tr("只比较这次扫描的文件。查重不会删除文件。") }}</p>
              <DuplicateCheck
                :key="current.id"
                fixed
                :id="current.id"
                folder=""
                :partial="false"
                :models="false"
                :size="size"
                @checking="checking = $event"
              />
            </template>
          </template>
          <div v-else class="lead">
            <FolderSearch />
            <div>
              <h3>{{ tr("需要一份文件索引") }}</h3>
              <p>
                {{ tr("先选目录，再手动开始扫描。完成后可以在同一范围查重。") }}
              </p>
            </div>
          </div>
          <p role="alert" v-if="scope && !current">
            {{ tr("索引已失效或无法读取，请重新选择或扫描。") }}
          </p>
          <button
            :class="indexes.length ? 'link' : 'primary'"
            data-storage-link="scan"
            :disabled="checking"
            @click="visit('scan')"
          >
            {{ tr("选择目录") }}<ChevronRight />
          </button>
        </template>
        <DeletionReview
          v-else-if="page === 'policies' || page === 'restore'"
          :key="page"
          :folder="folder"
          :policies="page === 'policies'"
          :size="size"
          @navigate="visit"
          @ready="restorePosition(page)"
        />
        <div v-if="links.length">
          <h3 v-if="page !== 'storage'">{{ tr("相关功能") }}</h3>
          <button
            v-for="id in links"
            :key="id"
            class="entry"
            :data-storage-link="id"
            @click="visit(id)"
          >
            <component :is="info(id).icon" /><span
              >{{ info(id).title }}<small>{{ info(id).hint }}</small></span
            ><ExternalLink v-if="info(id).workspace" /><ChevronRight v-else />
          </button>
        </div>
      </div>
      <footer v-if="page === 'scan' || hasMap">
        <button class="outline" data-storage-back @click="back">
          {{ tr("返回上一级") }}
        </button>
        <button
          v-if="page === 'scan' && !progress && !hasMap"
          class="primary"
          data-start-folder
          :disabled="!picked || locked"
          @click="start"
        >
          {{ tr("开始扫描") }}
        </button>
      </footer>
    </template>
  </dialog>
</template>
<style scoped>
.storage-center {
  box-sizing: border-box;
  position: fixed;
  inset: 0 0 0 auto;
  margin: 0;
  width: min(560px, 100vw);
  height: 100vh;
  max-width: none;
  max-height: none;
  padding: 0;
  border: 0;
  border-radius: 0;
  background: #fff;
  color: #2d273b;
  font-size: 14px;
  line-height: 1.55;
  box-shadow: -8px 0 35px #24163818;
}
.storage-center.narrow {
  width: min(460px, 100vw);
}
.storage-center[open] {
  display: flex;
  flex-direction: column;
}
.storage-center::backdrop {
  background: rgba(30, 20, 50, 0.44);
}
.storage-center header,
.storage-center footer,
.title,
.modes,
.modes label,
.entry,
.lead {
  display: flex;
  align-items: center;
  gap: 12px;
}
.storage-center header,
.storage-center footer,
.title {
  justify-content: space-between;
}
.storage-center header,
.storage-center footer {
  flex: none;
  padding: 10px 16px;
}
.storage-center header {
  margin: 0;
  border-bottom: 1px solid #e8e4ef;
}
.storage-center.mapped header {
  border-bottom: 0;
}
.storage-center header.feature {
  height: 47px;
  box-sizing: border-box;
  padding: 5px 12px 5px 16px;
  gap: 8px;
  background: #faf9fd;
}
.storage-center header.feature small {
  margin: auto;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  white-space: nowrap;
  font-size: 12px;
}
.storage-center header.feature .link {
  color: #625a73;
  font-size: 13px;
  font-weight: 400;
  max-width: 45%;
  overflow: hidden;
  white-space: nowrap;
}
.storage-center header.feature .close {
  color: #625a73;
}
.storage-center header.feature + .storage-scroll {
  padding-top: 16px;
  gap: 17px;
}
.storage-center header.feature + .storage-scroll > .title {
  margin-bottom: 2px;
}
.storage-center .drive strong {
  font-size: 14px;
}
.storage-center :deep(.entry span) {
  color: #302742;
}
.storage-center footer {
  min-height: 60px;
  box-sizing: border-box;
}
.storage-center footer button {
  min-height: 42px;
}
.storage-center footer:has(:only-child) {
  justify-content: flex-end;
}
.storage-center.mapped .storage-scroll {
  padding-top: 0;
}
.storage-center.mapped footer {
  justify-content: flex-end;
}
.storage-center.mapped [data-change] {
  color: #2d273b;
  border: 1px solid #ded9e9;
  justify-self: stretch;
  min-height: 42px;
}
.storage-center .scan-summary summary {
  cursor: pointer;
  color: #5d38b1;
}
.storage-center.mapped :deep([data-storage-link="dupes"]) {
  justify-self: stretch;
  background: #eee8fa;
  justify-content: flex-start;
  padding: 6px 9px;
}
.storage-center.mapped :deep(.map-title strong) {
  font-size: 14px;
}
.storage-center footer {
  border-top: 1px solid #e8e4ef;
}
.storage-center h1,
.storage-center :deep(h3),
.storage-center :deep(p) {
  margin: 0;
  line-height: 1.5;
}
.storage-center h1 {
  font-size: 22px;
}
.storage-center header h1 {
  font-size: 18px;
}
.storage-center :deep(h3) {
  font-size: 15px;
}
.storage-center :deep(p),
.storage-center :deep(small),
.scan-summary {
  font-size: 13px;
  color: #686277;
}
.storage-center :deep(svg) {
  flex: none;
  width: 17px;
  height: 17px;
}
.storage-center :deep(button) {
  cursor: pointer;
  min-height: 36px;
  border-radius: 7px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  max-width: 100%;
  font-size: 14px;
  font-weight: 500;
  line-height: 1.35;
}
.storage-center :deep(button:disabled) {
  opacity: 0.5;
  cursor: default;
}
.storage-center :deep(button:focus-visible),
.storage-center :deep(select:focus-visible) {
  outline: 2px solid #603dc0;
  outline-offset: 1px;
}
.storage-center :deep(.link),
.storage-center .close {
  color: #5d38b1;
  padding: 5px 4px;
  justify-self: start;
  flex: none;
  background: none;
  border: 0;
}
.storage-center .close {
  width: 36px;
  color: #6036bd;
}
.storage-center :deep(.primary),
.storage-center .outline {
  padding: 7px 14px;
  justify-self: start;
}
.storage-center :deep(.primary) {
  background: #6036bd;
  color: #fff;
}
.storage-center :deep(.outline) {
  background: white;
  border: 1px solid #d5cfdf;
  color: #3b3449;
}
.storage-center :deep(.entry),
.lead {
  background: none;
  width: 100%;
  gap: 12px;
  border: 0;
  padding: 12px 4px;
  text-align: left;
  border-bottom: 1px solid #ece8f2;
  justify-content: flex-start;
  border-radius: 0;
}
.storage-center :deep(.entry:hover),
.storage-center :deep(.entry[aria-pressed="true"]),
.storage-center :deep(.link:hover),
.storage-center .close:hover {
  background: #f5f2fd;
}
.storage-center :deep(.entry svg),
.lead svg {
  color: #6541b2;
}
.storage-center :deep(.entry span) {
  min-width: 0;
  flex: 1;
}
.storage-center :deep(.entry small) {
  display: block;
  font-weight: 400;
  margin-top: 3px;
}
.storage-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  overscroll-behavior: contain;
  display: grid;
  align-content: start;
  grid-template-columns: minmax(0, 1fr);
  gap: 16px;
  padding: 20px;
  overflow-wrap: anywhere;
  outline: none;
}
.narrow .storage-scroll {
  padding: 12px 16px;
  gap: 12px;
}
.storage-scroll :deep([role="alert"]) {
  background: #fff5da;
  color: #80500e;
  padding: 9px 12px;
  border-radius: 8px;
}
.storage-scroll select {
  display: block;
  width: 100%;
  margin-top: 5px;
  padding: 6px;
}
.storage-scroll > label,
.storage-scroll :deep(.config label) {
  min-width: 0;
  max-width: 100%;
}
.storage-scroll > label select {
  box-sizing: border-box;
  min-width: 0;
  max-width: 100%;
}
.storage-scroll .lead {
  align-items: flex-start;
  border: 0;
  background: #f5f3fa;
  padding: 16px;
  box-sizing: border-box;
  border-radius: 10px;
}
.storage-scroll .lead p {
  margin-top: 6px;
}
.scan-summary,
.drive {
  display: grid;
  gap: 6px;
}
.drive progress {
  height: 8px;
  width: 100%;
  border: 0;
  accent-color: #6542b8;
}
.drive progress::-webkit-progress-bar {
  background: #eeeaf6;
  border-radius: 5px;
}
.drive progress::-webkit-progress-value {
  background: #6542b8;
  border-radius: 5px;
}
.modes {
  flex-wrap: wrap;
}
.modes label {
  gap: 6px;
}
.modes input {
  margin: 0;
  accent-color: #6340bf;
}
</style>
