<script setup lang="ts">
import { ref, onBeforeUnmount } from "vue";
import { invoke, Channel } from "@tauri-apps/api/core";
import { DeckButton as Btn } from "./design";
import { tr } from "./messages";
import type { BatchPage, Request } from "./batch";
const props = defineProps<{
  id: number;
  size: (n: number | null) => string;
  preview?: (q: Request) => Promise<BatchPage>;
}>();
const page = ref<BatchPage>(),
  busy = ref(false),
  error = ref(false);
const progress = ref<[number, number]>();
const receipt = ref<{
  estimated: number;
  freeDelta: number | null;
  success: number;
  skipped: number;
  failed: number;
  rows: {
    path: string;
    reason: string | null;
    skipped: boolean;
    bytes: number;
  }[];
}>();
function delta(n: number | null) {
  if (n === null) return tr("无法测量");
  return (n < 0 ? "−" : n > 0 ? "+" : "") + props.size(Math.abs(n));
}
async function remove() {
  if (!page.value || busy.value) return;
  busy.value = true;
  error.value = false;
  try {
    const channel = props.preview ? undefined : new Channel<[number, number]>();
    if (channel) channel.onmessage = (v) => (progress.value = v);
    const value = props.preview
      ? {
          estimated: page.value.bytes,
          freeDelta: null,
          success: 1,
          skipped: 0,
          failed: 0,
          rows: [
            {
              path: "build-sandbox",
              reason: null,
              skipped: false,
              bytes: page.value.bytes,
            },
          ],
        }
      : await invoke<NonNullable<typeof receipt.value> | null>("delete_batch", {
          session: page.value.session,
          progress: channel,
        });
    if (value) {
      receipt.value = value;
      page.value = undefined;
    }
  } catch {
    error.value = true;
  } finally {
    busy.value = false;
    progress.value = undefined;
  }
}
let closed = false;
function release(p?: BatchPage) {
  if (p && !props.preview)
    void invoke("batch_inventory", {
      id: props.id,
      session: p.session,
      at: 0,
      offset: 0,
      cancel: true,
    }).catch(() => {});
}
function cancel() {
  release(page.value);
  page.value = undefined;
  error.value = false;
}
onBeforeUnmount(() => {
  closed = true;
  cancel();
});
async function browse(at = 0, offset = 0, toggle?: number) {
  if (busy.value) return;
  busy.value = true;
  error.value = false;
  receipt.value = undefined;
  const q = {
    id: props.id,
    session: page.value?.session,
    at,
    offset,
    toggle,
    cancel: false,
  };
  try {
    const next = await (props.preview
      ? props.preview(q)
      : invoke<BatchPage>("batch_inventory", q));
    if (closed) release(next);
    else page.value = next;
  } catch {
    error.value = true;
    cancelAfterError();
  } finally {
    busy.value = false;
    progress.value = undefined;
  }
}
function cancelAfterError() {
  release(page.value);
  page.value = undefined;
}
</script>
<template>
  <section
    class="batch dk-surface"
    :aria-label="tr('批量清理')"
    @keydown.esc.stop="!busy && cancel()"
  >
    <Btn v-if="!page" :busy="busy" @click="browse()">{{
      busy ? tr("正在核对本机占用…") : tr("按占用选择清理项")
    }}</Btn>
    <p v-if="error" role="alert">
      {{ tr("无法读取清单，请重试或重新盘点目录。") }}
    </p>
    <p v-if="progress" role="status">
      {{ tr("已处理 {0} / {1} 项", ...progress) }}
    </p>
    <template v-if="receipt">
      <strong role="status">{{
        tr(
          "成功 {0} · 失败 {1} · 未执行 {2}",
          receipt.success,
          receipt.failed,
          receipt.skipped,
        )
      }}</strong>
      <strong>{{
        tr(
          "预计 {0} · 卷可用空间变化 {1}",
          size(receipt.estimated),
          delta(receipt.freeDelta),
        )
      }}</strong>
      <p>
        {{
          tr(
            "永久删除不经过回收站。共享文件、同时写入或部分删除会影响实测值。盘点快照未更新。",
          )
        }}
      </p>
      <div class="items">
        <p v-for="r in receipt.rows" :key="r.path">
          <bdi>{{ r.path }}</bdi> · {{ size(r.bytes) }} ·
          {{
            r.reason
              ? (r.skipped ? tr("未执行") : tr("失败或未全部删除")) +
                " · " +
                tr(r.reason)
              : tr("已删除")
          }}
        </p>
      </div></template
    >
    <template v-if="page">
      <header>
        <Btn v-if="page.at" :disabled="busy" @click="browse(page.parent)">{{
          tr("上一级")
        }}</Btn><bdi>{{ page.path }}</bdi>
      </header>
      <p>
        {{
          tr("按磁盘占用排序。未计量部分不计入合计，手动选择不会加入自动清理。")
        }}
      </p>
      <div class="items">
        <div v-for="r in page.rows" :key="r.id" class="entry">
          <input
            type="checkbox"
            :aria-label="r.name"
            :checked="r.selected"
            :indeterminate="r.some"
            :disabled="busy || r.kind === '保留'"
            @change="browse(page.at, page.offset, r.id)"
          />
          <button
            v-if="r.folder"
            class="link"
            :disabled="busy"
            @click="browse(r.id)"
          >
            {{ r.name }} ›</button
          ><bdi v-else>{{ r.name }}</bdi>
          <span>{{ tr(r.reason || r.kind) }}</span><strong
            >{{ r.partial ? "≥ " : "" }}{{ size(r.bytes) }}</strong
          >
        </div>
        <p v-if="!page.rows.length">{{ tr("目录为空") }}</p>
      </div>
      <header v-if="page.total > 80">
        <Btn
          :disabled="busy || !page.offset"
          @click="browse(page.at, page.offset - 80)"
          >{{ tr("上一页") }}</Btn>{{ page.offset + 1 }}–{{
          page.offset + page.rows.length
        }}
        / {{ page.total
        }}<Btn
          :disabled="busy || page.offset + page.rows.length >= page.total"
          @click="browse(page.at, page.offset + 80)"
          >{{ tr("下一页") }}</Btn
        >
      </header>
      <footer>
        <strong role="status">{{
          tr("已选 {0} 项 · 预计 {1}", page.count, size(page.bytes))
        }}</strong>
        <Btn
          kind="destructive"
          :busy="busy"
          :disabled="!page.count || busy"
          @click="remove"
          >{{ tr("永久删除所选项") }}</Btn
        >
        <Btn :disabled="busy" @click="cancel">{{ tr("取消") }}</Btn>
      </footer>
    </template>
  </section>
</template>
<style scoped>
.batch.dk-surface {
  padding: 12px;
  background: var(--deck-paper);
  border: 1px solid var(--wu-divider);
  border-radius: var(--deck-panel-radius);
  display: grid;
  gap: 8px;
  min-width: 0;
  margin-block: 10px;
}
header,
footer {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
footer strong,
header bdi {
  flex: 1;
  min-width: 100px;
}
.items {
  overflow: auto;
  max-height: 36vh;
}
.entry {
  display: grid;
  align-items: center;
  grid-template-columns: 24px minmax(0, 1fr) minmax(60px, 23%) auto;
  gap: 8px;
  min-height: 44px;
  border-bottom: 1px solid var(--wu-divider);
}
.entry input {
  width: 18px;
  height: 18px;
  margin: 2px;
  accent-color: var(--wu-accent);
}
.entry button {
  border: 0;
  background: none;
  color: var(--wu-accent);
  overflow-wrap: anywhere;
  text-align: left;
  padding: 6px 0;
}
.entry strong {
  font-variant-numeric: tabular-nums;
}
.entry span,
.batch p {
  color: var(--wu-muted);
  font-size: 13px;
}
.batch :focus-visible {
  outline: 2px solid var(--deck-focus);
  outline-offset: -2px;
}
</style>
