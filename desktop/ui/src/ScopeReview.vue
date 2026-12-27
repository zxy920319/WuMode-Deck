<script setup lang="ts">
import { ref, onBeforeUnmount, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { tr, language } from "./messages";
import ReviewHandoff, { type Handoff } from "./ReviewHandoff.vue";
import type { BoundRun } from "./RunExpectations.vue";
const emit = defineEmits<{ denied: [] }>();
const props = defineProps<{ run: BoundRun }>();
type Result = {
  ticket: string;
  project: string;
  scope: string;
  clause?: string;
  goal?: string;
  items: (Handoff & {
    changes: number;
    turn: number;
    tokens?: number;
    at: number;
  })[];
};
const result = ref<Result>(),
  busy = ref(false),
  failed = ref(false);
let generation = 0,
  timer: ReturnType<typeof setTimeout>;
function clear() {
  generation++;
  clearTimeout(timer);
  result.value = undefined;
  busy.value = false;
  failed.value = false;
}
const hide = () => {
  if (document.hidden) clear();
};
document.addEventListener("visibilitychange", hide);
window.addEventListener("offline", clear);
watch(() => props.run, clear);
onBeforeUnmount(() => {
  clear();
  document.removeEventListener("visibilitychange", hide);
  window.removeEventListener("offline", clear);
});
async function check(board = false) {
  if (busy.value) return;
  clear();
  busy.value = true;
  const id = generation;
  const { request, execution, turn } = props.run;
  try {
    const view = await invoke<Result>("token_meter", {
      request: { action: "scope_review", request, execution, turn },
    });
    if (id !== generation || document.hidden) return;
    if (board) {
      const { scope, project, ticket } = view;
      await invoke("workspace_board", { scope, project, ticket });
      return;
    }
    result.value = view;
    timer = setTimeout(clear, 60000);
  } catch {
    if (generation === id) {
      failed.value = true;
      emit("denied");
    }
  } finally {
    if (generation === id) busy.value = false;
  }
}
</script>
<template>
  <section class="scope-review">
    <button type="button" :disabled="busy" @click="check()">
      {{ tr("核对原票与当前改动") }}
    </button>
    <span v-if="busy" role="status">{{ tr("正在回源核对…") }}</span>
    <p v-if="failed" role="alert">
      {{ tr("请核对当前工单、执行和授权后重新读取。") }}
    </p>
    <template v-if="result">
      <p v-if="result.goal">{{ tr("工单目标") }} · {{ result.goal }}</p>
      <p v-if="result.clause">{{ tr("排除项") }} · {{ result.clause }}</p>
      <p v-if="!result.items.length">
        {{
          tr(
            "没有可确认的冲突线索。缺少明确条款、独立工作树或对应修改回执时保留未知。",
          )
        }}
      </p>
      <article v-for="r in result.items" :key="r.token">
        <b>{{ tr("可能冲突 · 模型声明替换") }}</b>
        <p>
          {{
            tr(
              "第 {0} 轮 · {1} · {2} 处成功修改与当前工作树一致",
              r.turn,
              new Date(r.at).toLocaleString(language()),
              r.changes,
            )
          }}
        </p>
        <p>
          {{
            tr(
              "相关响应 {0} Token，无法拆分其中用于重构的部分。",
              r.tokens?.toLocaleString(language()) ?? tr("未知"),
            )
          }}
        </p>
        <ReviewHandoff
          :entry="r"
          :run="run"
          @refresh="clear()"
          @denied="emit('denied')"
        />
      </article>
      <button type="button" @click="check(true)">{{ tr("查看原票") }}</button>
      <p>{{ tr("本次认可不修改验收。调整范围请在原票申请授权。") }}</p>
    </template>
  </section>
</template>
<style scoped>
.scope-review {
  margin: 8px 0;
  overflow-wrap: anywhere;
  line-height: 1.55;
}
p {
  margin: 4px 0;
}
article {
  border-inline-start: 3px solid currentColor;
  padding-inline-start: 10px;
  margin: 12px 0;
}
button {
  white-space: normal;
  max-width: 100%;
}
</style>
