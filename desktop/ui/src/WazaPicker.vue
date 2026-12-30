<script setup lang="ts">
import { ref, watch, nextTick } from "vue";
import { Pin, Search, Sparkles, X } from "@lucide/vue";
import { tr } from "./messages";
export type Row = {
  id: string;
  version: number;
  title: string;
  snippet: string;
  effect: boolean;
};
const props = defineProps<{
  rows: Row[];
  pins: string[];
  recent: string[];
  busy: boolean;
  note: string;
  retry: boolean;
}>();
const emit = defineEmits<{
  select: [Row];
  cancel: [];
  pin: [Row];
  retry: [];
}>();
const query = defineModel<string>({ required: true });
const current = ref(0),
  search = ref<HTMLInputElement>(),
  list = ref<HTMLElement>();
function focus() {
  search.value?.focus();
}
defineExpose({ focus });
watch(
  () => props.rows,
  () => {
    current.value = 0;
    if (list.value) list.value.scrollTop = 0;
  },
);
function key(e: KeyboardEvent) {
  if (e.isComposing || e.keyCode === 229) return;
  if (e.key === "Escape") {
    e.preventDefault();
    emit("cancel");
    return;
  }
  if (e.target !== search.value || !props.rows.length || props.busy) return;
  if (e.key === "Enter") {
    e.preventDefault();
    if (!e.repeat) emit("select", props.rows[current.value]);
    return;
  }
  if (!["ArrowUp", "ArrowDown"].includes(e.key)) return;
  e.preventDefault();
  current.value =
    (current.value + props.rows.length + (e.key === "ArrowUp" ? -1 : 1)) %
    props.rows.length;
  nextTick(() =>
    list.value?.children[current.value]?.scrollIntoView({ block: "nearest" }),
  );
}
</script>
<template>
  <section class="waza-picker" @keydown="key" aria-label="Waza">
    <header>
      <Search :size="19" /><input
        ref="search"
        v-model="query"
        type="text"
        role="combobox"
        aria-controls="waza-results"
        :aria-expanded="!!rows.length"
        :aria-activedescendant="rows.length ? 'waza-' + current : undefined"
        :placeholder="tr('搜索招式或正文')"
        :aria-label="tr('搜索招式或正文')"
        autocomplete="off"
        spellcheck="false"
        maxlength="180"
      />
      <button :aria-label="tr('取消')" @click="emit('cancel')">
        <X :size="18" />
      </button>
    </header>
    <div v-if="busy || note || !rows.length" class="result" role="status">
      {{
        note ||
        (busy
          ? tr("正在核对工作区…")
          : query
            ? tr("没有匹配的招式")
            : tr("请先在 Hub 保存招式"))
      }}
      <button v-if="retry" @click="emit('retry')">{{ tr("重试") }}</button>
    </div>
    <div
      ref="list"
      id="waza-results"
      class="results"
      role="listbox"
      aria-label="Waza"
    >
      <div
        v-for="(row, i) in rows"
        :key="row.id"
        class="entry"
        :class="{ active: current === i }"
      >
        <button
          class="pick"
          :id="'waza-' + i"
          role="option"
          :aria-selected="current === i"
          :disabled="busy"
          @click="emit('select', row)"
        >
          <span
            ><strong>{{ row.title }}</strong
            ><small>{{ row.snippet }}</small></span
          >
          <small v-if="pins.includes(row.id)">{{ tr("置顶") }}</small><small
            v-else-if="recent.includes(row.id)"
            >{{ tr("最近") }}</small
          >
          <Sparkles v-if="row.effect" :size="17" :aria-label="tr('带特效')" />
        </button>
        <slot name="actions" :row="row" />
        <button
          class="pin"
          :aria-label="
            (pins.includes(row.id) ? tr('取消置顶') : tr('置顶')) +
            ' ' +
            row.title
          "
          :aria-pressed="pins.includes(row.id)"
          @click="
            emit('pin', row);
            focus();
          "
        >
          <Pin
            :size="16"
            :fill="pins.includes(row.id) ? 'currentColor' : 'none'"
          />
        </button>
      </div>
    </div>
    <footer>
      <strong>Waza</strong><slot name="footer" /><span
        >↑ ↓ {{ tr("选择") }}</span
      ><span>Enter {{ tr("复制正文") }}</span
      ><span>Esc {{ tr("返回") }}</span>
    </footer>
  </section>
</template>
<style scoped>
.waza-picker {
  display: flex;
  flex-direction: column;
  height: min(420px, 100dvh);
  width: 100%;
  max-width: 570px;
  background: var(--deck-paper);
  font: 15px var(--deck-font);
  color: var(--wu-ink);
  border: 1px solid var(--wu-divider);
  box-sizing: border-box;
}
header,
footer,
.entry,
.pick,
.result {
  display: flex;
  align-items: center;
}
header {
  padding: 8px 12px 8px 18px;
  gap: 12px;
  border-bottom: 1px solid var(--wu-divider);
  color: var(--wu-accent);
}
input {
  min-width: 0;
  flex: 1;
  background: none;
  color: inherit;
  font: inherit;
  font-size: 17px;
  border: none;
  outline: none;
}
header:focus-within {
  box-shadow: inset 0 -2px var(--deck-focus);
}
button {
  display: grid;
  place-items: center;
  min-height: 40px;
  min-width: 40px;
  color: inherit;
  background: none;
  border: none;
  cursor: pointer;
  font: inherit;
  border-radius: var(--wu-control);
}
button:hover,
.entry:hover {
  background: var(--deck-canvas);
}
button:focus-visible {
  outline: 2px solid var(--deck-focus);
  outline-offset: -2px;
}
.results {
  min-height: 0;
  overflow: auto;
  flex: 1;
  padding: 8px;
}
.entry {
  border-radius: var(--wu-control);
}
.entry.active {
  color: var(--wu-accent);
  background: var(--deck-selected);
}
.pick {
  text-align: left;
  gap: 10px;
  flex: 1;
  min-width: 0;
  padding: 10px 12px;
}
.pick:hover {
  background: none;
}
.pick span {
  min-width: 0;
  flex: 1;
}
.pick strong,
small {
  display: block;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
small {
  font-size: 13px;
  color: var(--wu-muted);
}
.pick span small {
  margin-top: 4px;
}
.pin {
  color: var(--wu-muted);
}
.pin[aria-pressed="true"],
footer strong,
.result button {
  color: var(--wu-accent);
}
footer {
  border-top: 1px solid var(--wu-divider);
  padding: 10px 16px;
  font-size: 13px;
  gap: 14px;
  color: var(--wu-muted);
  flex-wrap: wrap;
}
footer strong {
  margin-right: auto;
}
.result {
  justify-content: center;
  gap: 8px;
  padding: 12px;
  color: var(--wu-muted);
  flex-wrap: wrap;
}
</style>
