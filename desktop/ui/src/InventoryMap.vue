<script setup lang="ts">
import { computed, ref, watch, nextTick } from "vue";
import { ChevronLeft, ChevronDown, ChevronUp, File } from "@lucide/vue";
import { invoke } from "@tauri-apps/api/core";
import { tr } from "./messages";
import type { Scan } from "./inventory";
const props = defineProps<{
  scan: Scan;
  size: (n: number | null) => string;
  filter: string;
  eligible: boolean;
}>();
const emit = defineEmits<{ dupes: []; filter: [value: string] }>();
type Block = { key: string; count: number; bytes: number };
type Page = {
  id: number;
  groups: Block[];
  rows: { path: string; bytes: number }[];
};
const names: Record<string, string> = {
  models: "模型",
  projects: "项目",
  cache: "缓存",
  other: "其他",
  gguf: "GGUF",
  safetensors: "Safetensors",
  onnx: "ONNX",
  source: "源文件",
  assets: "资源",
  tests: "测试",
  docs: "文档",
};
const options: Record<string, string> = {
  all: "全部文件",
  models: "模型文件",
  projects: "项目文件",
};
const expanded = ref(false),
  selected = ref(""),
  map = ref<Page>(),
  error = ref(false),
  pending = ref(false),
  offset = ref(0);
const container = ref<HTMLDivElement>(),
  backButton = ref<HTMLButtonElement>(),
  toggle = ref<HTMLButtonElement>();
let request = 0,
  saved = 0;
const full = computed(() => props.scan.ranges?.join(" · ") ?? "");
const name = computed(() =>
  props.scan.ranges?.length === 1
    ? full.value.split(/[\\/]/).filter(Boolean).at(-1) || full.value
    : full.value,
);
const blocks = computed(
  () =>
    map.value?.groups.filter((g) => Number.isFinite(g.bytes) && g.bytes > 0) ??
    [],
);
const total = computed(() => blocks.value.reduce((sum, g) => sum + g.bytes, 0));
const detail = computed(() =>
  blocks.value.find((g) => g.key === selected.value),
);
const pct = (x: number) =>
  x < 0.01 ? "<1%" : x > 0.99 && x < 1 ? ">99%" : Math.round(x * 100) + "%";
const geometry = computed(() => {
  const [a = 0, b = 0, c = 0, d = 0] = blocks.value.map((g) => g.bytes);
  const fraction = (x: number, y: number) =>
    y > 0 ? (100 * x) / y + "%" : "50%";
  return {
    "--a": fraction(a, total.value),
    "--b": fraction(b, b + c + d),
    "--c": fraction(c, c + d),
  };
});
const scroller = () => container.value?.closest<HTMLElement>(".storage-scroll");
async function read(start = 0) {
  const serial = ++request;
  error.value = false;
  pending.value = true;
  try {
    const result = await invoke<Page>("inventory_map", {
      id: props.scan.id,
      filter: props.filter,
      group: selected.value || null,
      offset: start,
    });
    if (serial !== request) return;
    if (
      result.id !== props.scan.id ||
      !Array.isArray(result.groups) ||
      !Array.isArray(result.rows)
    )
      throw Error();
    map.value = result;
    offset.value = start;
  } catch {
    if (serial === request) error.value = true;
  } finally {
    if (serial === request) pending.value = false;
  }
}
watch(
  () => [props.scan.id, props.filter],
  () => {
    selected.value = "";
    map.value = undefined;
    void read();
  },
  { immediate: true },
);
function pick(filter: string) {
  expanded.value = false;
  emit("filter", filter);
  toggle.value?.focus({ preventScroll: true });
}
async function inspect(key: string) {
  saved = scroller()?.scrollTop || 0;
  expanded.value = false;
  selected.value = key;
  void read();
  await nextTick();
  const root = scroller();
  if (root) root.scrollTop = 0;
  backButton.value?.focus({ preventScroll: true });
}
function back() {
  if (!selected.value) return false;
  const key = selected.value;
  selected.value = "";
  request++;
  error.value = false;
  pending.value = false;
  nextTick(() => {
    container.value
      ?.querySelector<HTMLElement>('[data-block="' + key + '"]')
      ?.focus({ preventScroll: true });
    const root = scroller();
    if (root) root.scrollTop = saved;
  });
  return true;
}
defineExpose({ back });
</script>
<template>
  <div class="storage-map" ref="container">
    <div class="map-title">
      <strong
        :title="full"
        tabindex="0"
        :aria-label="tr('空间地图') + ' · ' + full"
        >{{ tr("空间地图") }} · {{ name }}</strong
      >
      <button
        v-if="!selected"
        ref="toggle"
        class="link"
        data-filter
        :aria-expanded="expanded"
        @click="expanded = !expanded"
      >
        {{ tr("筛选") }}<ChevronUp v-if="expanded" /><ChevronDown v-else />
      </button>
    </div>
    <div v-if="expanded" class="map-filters">
      <button
        v-for="(label, id) of options"
        :key="id"
        :aria-pressed="filter === id"
        @click="pick(id)"
      >
        {{ tr(label) }}
      </button>
    </div>
    <template v-if="selected">
      <button ref="backButton" class="link" data-back-map @click="back">
        <ChevronLeft />{{ tr("返回地图") }}
      </button>
      <h3>{{ tr(names[selected]) }}</h3>
      <p>{{ tr("按占用从大到小排列。") }}</p>
      <template v-if="!pending && !error">
        <div v-for="r of map?.rows" :key="r.path" class="map-line">
          <File /><bdi>{{ r.path }}</bdi
          ><span>{{ size(r.bytes) }}</span>
        </div>
        <div class="map-filters" v-if="detail && detail.count > 50">
          <button :disabled="!offset" @click="read(offset - 50)">
            {{ tr("上一页") }}
          </button>
          {{ offset / 50 + 1 }} / {{ Math.ceil(detail.count / 50) }}
          <button
            :disabled="offset + 50 >= detail.count"
            @click="read(offset + 50)"
          >
            {{ tr("下一页") }}
          </button>
        </div>
      </template>
    </template>
    <template v-else>
      <p>
        {{ tr(options[filter]) }} · {{ tr("按占用比例显示，点击查看明细") }}
      </p>
      <div
        v-if="blocks.length"
        class="storage-tiles"
        :style="geometry"
        :data-count="blocks.length"
      >
        <button
          v-for="b in blocks"
          :key="b.key"
          :data-block="b.key"
          :title="tr(names[b.key]) + ' · ' + size(b.bytes)"
          @click="inspect(b.key)"
        >
          {{ tr(names[b.key]) }}<b>{{ pct(b.bytes / total) }}</b>
        </button>
      </div>
      <p v-else-if="!pending && !error">
        {{ tr("这个范围没有可显示的文件占用。") }}
      </p>
      <button
        v-if="eligible && !error && !pending"
        class="link"
        data-storage-link="dupes"
        @click="emit('dupes')"
      >
        {{ tr("在这个范围查重") }}
      </button>
    </template>
    <p v-if="pending" role="status">{{ tr("正在读取索引…") }}</p>
    <div v-else-if="error" role="alert">
      {{ tr("索引已失效或无法读取，请重新选择或扫描。")
      }}<button class="link" @click="read()">{{ tr("重试") }}</button>
    </div>
  </div>
</template>
<style scoped>
.storage-map {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 8px;
}
.map-title,
.map-line,
.map-filters {
  display: flex;
  align-items: center;
  gap: 8px;
}
.map-title {
  justify-content: space-between;
}
.map-title strong {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  font-size: 15px;
}
.map-line {
  padding: 10px 0;
  border-bottom: 1px solid #e8e4ef;
}
.map-line span {
  margin-left: auto;
  white-space: nowrap;
}
.map-line bdi {
  overflow-wrap: anywhere;
}
.map-filters {
  flex-wrap: wrap;
}
.map-filters [aria-pressed="true"] {
  color: #5430ac;
  background: #ebe5fe;
}
.storage-tiles {
  display: grid;
  gap: 3px;
  height: clamp(185px, 38vh, 300px);
  border-radius: 9px;
  overflow: hidden;
  grid-template-columns: clamp(30%, var(--a), calc(100% - 154px)) minmax(
      0,
      1fr
    );
  grid-template-rows: clamp(58px, var(--b), calc(100% - 64px)) 1fr;
}
.storage-tiles button {
  display: flex;
  flex-direction: column;
  justify-content: center;
  align-items: center;
  font-size: 13px;
  background: #d7c8f6;
  gap: 2px;
  min-width: 0;
  min-height: 0;
  border: 0;
  border-radius: 0;
  color: #282038;
  padding: 2px;
  overflow-wrap: anywhere;
}
.storage-tiles button:first-child {
  color: white;
  background: #6142b8;
  grid-row: 1/3;
  font-size: 16px;
}
.storage-tiles button:nth-child(2) {
  background: #b4dfd4;
}
.storage-tiles[data-count="1"] button {
  grid-column: 1/3;
}
.storage-tiles[data-count="2"] button:nth-child(2) {
  grid-row: 1/3;
}
.storage-tiles[data-count="2"],
.storage-tiles[data-count="3"] {
  grid-template-columns: clamp(34%, var(--a), calc(100% - 98px)) minmax(0, 1fr);
}
.storage-tiles[data-count="4"] button:nth-child(n + 3) {
  grid-column: 2;
  grid-row: 2;
}
.storage-tiles[data-count="4"] button:nth-child(3) {
  width: calc(clamp(74px, var(--c), 100% - 73px) - 2px);
}
.storage-tiles button:nth-child(4) {
  margin-left: calc(clamp(74px, var(--c), 100% - 73px) + 1px);
  background: #f6dfa7;
}
.storage-tiles button:focus-visible,
.storage-tiles button:hover {
  outline: 2px solid currentColor;
  outline-offset: -4px;
}
</style>
