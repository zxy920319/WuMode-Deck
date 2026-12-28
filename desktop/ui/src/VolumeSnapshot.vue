<script lang="ts">
import { tr, language } from "./messages";
import { ref } from "vue";
import { windowSession } from "./scanSession";
import { invoke } from "@tauri-apps/api/core";
type Volume = { drive: string } & (
  { total: string; free: string } | { total: null; free: null }
);
const useCapacity = windowSession(() => ({
  rows: ref<Volume[]>([]),
  busy: ref(false),
  failed: ref(false),
  readAt: ref(0),
}));
</script>
<script setup lang="ts">
const { rows, busy, failed, readAt } = useCapacity();
function size(bytes: bigint) {
  return (
    (Number((bytes * 100n) / 1073741824n) / 100).toLocaleString(language(), {
      minimumFractionDigits: 2,
    }) + " GiB"
  );
}
async function inspect() {
  if (busy.value) return;
  failed.value = false;
  busy.value = true;
  try {
    const result = await invoke<Volume[] | null>("selected_capacity");
    if (!result) return;
    if (
      result.length === 0 ||
      result.length > 16 ||
      new Set(result.map((v) => v.drive)).size !== result.length ||
      result.some(
        (v) =>
          !/^[A-Z]$/.test(v.drive) ||
          (v.total === null
            ? v.free !== null
            : typeof v.free !== "string" ||
              typeof v.total !== "string" ||
              !/^\d+$/.test(v.total) ||
              !/^\d+$/.test(v.free) ||
              BigInt(v.total) <= 0n ||
              BigInt(v.total) < BigInt(v.free)),
      )
    )
      throw Error();
    rows.value = result;
    readAt.value = Date.now();
  } catch {
    failed.value = true;
  } finally {
    busy.value = false;
  }
}
</script>
<template>
  <button class="outline" @click="inspect" :disabled="busy">
    {{
      busy
        ? tr("正在核对…")
        : rows.length
          ? tr("重新读取磁盘容量")
          : tr("选择目录核对磁盘容量")
    }}
  </button>
  <p role="status" v-if="failed">
    {{ tr(" 容量不可用。请检查所选目录是否在线。 ") }}
  </p>
  <div v-if="rows.length">
    <p>
      {{
        tr(
          "上次读取 {0} · 当前用户配额快照 · 未扫描目录",
          new Date(readAt).toLocaleString(language()),
        )
      }}
    </p>
    <div v-for="vol in rows" :key="vol.drive">
      <strong>{{ tr("{0} 盘", vol.drive) }}</strong> ·
      <span v-if="vol.total === null">{{ tr("容量不可用") }}</span><template
        v-else
        >{{ tr("已用 ") }}{{ size(BigInt(vol.total) - BigInt(vol.free))
        }}{{ tr(" · 可用 ") }}{{ size(BigInt(vol.free)) }}{{ tr(" · 共 ")
        }}{{ size(BigInt(vol.total)) }}
        <progress
          :value="Number(BigInt(vol.total) - BigInt(vol.free))"
          :max="Number(vol.total)"
          :aria-label="tr('{0} 盘已用', vol.drive)"
      /></template>
    </div>
  </div>
</template>
<style scoped>
button {
  margin: 12px 0;
}
progress {
  width: 100%;
  accent-color: #6243ab;
}
</style>
