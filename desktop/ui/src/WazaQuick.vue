<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import WazaPair from "./WazaPair.vue";
import WazaPicker, { type Row } from "./WazaPicker.vue";
import { tr } from "./messages";
const picker = ref<InstanceType<typeof WazaPicker>>();
const query = ref(""),
  hits = ref<Row[]>([]),
  pins = ref<string[]>([]),
  recent = ref<string[]>([]);
const busy = ref(false),
  retry = ref(false),
  note = ref("");
const pairing = ref<number | null>(null);
let epoch: number | null = null,
  space = "",
  request = 0,
  finishing = false;
let timer: number | undefined;
const rows = computed(() => {
  const rank = (r: Row) =>
    pins.value.includes(r.id)
      ? 0
      : recent.value.includes(r.id)
        ? 1 + recent.value.indexOf(r.id)
        : 100;
  return hits.value
    .slice()
    .sort((a, b) => rank(a) - rank(b) || a.title.localeCompare(b.title));
});
function readIds(key: string): string[] {
  try {
    const a = JSON.parse(localStorage.getItem(space + key) ?? "[]");
    return Array.isArray(a) ? a.filter((x) => typeof x === "string") : [];
  } catch {
    return [];
  }
}
function save(key: string, ids: string[]) {
  try {
    localStorage.setItem(space + key, JSON.stringify(ids));
  } catch {
    note.value = tr("无法保存偏好");
  }
}
function pin(row: Row) {
  pins.value = pins.value.includes(row.id)
    ? pins.value.filter((i) => i !== row.id)
    : [row.id, ...pins.value];
  save(".pins", pins.value);
}
function clear() {
  pairing.value = null;
  clearTimeout(timer);
  request++;
  epoch = null;
  space = "";
  hits.value = [];
  pins.value = [];
  recent.value = [];
  query.value = "";
  note.value = "";
  busy.value = false;
  retry.value = false;
}
function failed(error: unknown) {
  hits.value = [];
  busy.value = false;
  retry.value = true;
  note.value =
    error === "unsupported"
      ? tr("请更新 Hub 和 Client 后重试")
      : tr("请在 Deck 检查 Hub 连接与工作区授权");
}
async function search() {
  hits.value = [];
  const turn = ++request;
  if (!space || epoch === null || busy.value) return;
  try {
    const list = await invoke<Row[]>("quick_search", {
      epoch,
      query: query.value,
    });
    if (turn === request) hits.value = list;
  } catch (e) {
    if (turn === request) failed(e);
  }
}
watch(query, search, { flush: "sync" });
async function load() {
  const id = epoch;
  if (id === null) return;
  clearTimeout(timer);
  request++;
  busy.value = true;
  note.value = "";
  retry.value = false;
  hits.value = [];
  space = "";
  picker.value?.focus();
  try {
    const ws = await invoke<string>("quick_load", { epoch: id });
    if (epoch !== id) return;
    space = "waza." + ws;
    pins.value = readIds(".pins");
    recent.value = readIds(".recent");
    busy.value = false;
    timer = window.setTimeout(load, 45000);
    await search();
  } catch (e) {
    if (epoch === id) failed(e);
  }
}
async function activate() {
  const id = await invoke<number | null>("quick_active");
  if (id === null) return;
  picker.value?.focus();
  if (id === epoch) return;
  clear();
  epoch = id;
  await nextTick();
  picker.value?.focus();
  void load();
}
async function finish(row?: Row, restore = true) {
  if (epoch === null || finishing || (row && busy.value)) return;
  finishing = true;
  const id = epoch;
  try {
    const ok = await invoke<boolean>("quick_finish", {
      epoch: id,
      choice: row ? [row.id, row.version] : null,
      restore,
    });
    if (id !== epoch) return;
    if (row)
      save(
        ".recent",
        [row.id, ...recent.value.filter((v) => v !== row.id)].slice(0, 20),
      );
    clear();
    if (!ok)
      note.value = row ? tr("已复制，请切回输入框粘贴") : tr("请切回原窗口");
  } catch (e) {
    if (epoch !== id) return;
    if (e === "clipboard") {
      note.value = tr("剪贴板写入失败，请重试");
      picker.value?.focus();
    } else if (e === "changed") {
      failed(e);
    } else clear();
  } finally {
    finishing = false;
  }
}
onMounted(() => {
  window.addEventListener("activate", activate);
  window.addEventListener("clear", clear);
  window.addEventListener("blur", () => void finish(undefined, false));
  void activate();
});
</script>
<template>
  <WazaPair
    v-if="pairing !== null"
    :epoch="pairing"
    @cancel="finish()"
    @back="
      pairing = null;
      nextTick(() => picker?.focus());
    "
  />
  <WazaPicker
    v-else
    ref="picker"
    v-model="query"
    :rows="rows"
    :pins="pins"
    :recent="recent"
    :busy="busy"
    :note="note"
    :retry="retry"
    @select="finish"
    @pin="pin"
    @cancel="finish()"
    @retry="load"
  >
    <template #footer
      ><button :disabled="busy || retry" @click="pairing = epoch">
        {{ tr("Hub 配对") }}
      </button></template
    >
  </WazaPicker>
</template>
