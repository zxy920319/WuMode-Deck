<script setup lang="ts">
import ScopeReview from "./ScopeReview.vue";
import { invoke } from "@tauri-apps/api/core";
import { ref, watch, onBeforeUnmount } from "vue";
import { tr } from "./messages";
export type BoundRun = { request?: string; execution?: string; turn?: number };
export type Rules = {
  snapshot: string;
  conflict: boolean;
  effective: Record<
    string,
    { source: string; value: string; revision: string | number }
  >;
  levels: {
    level: string;
    revision: number;
    choices: Record<string, string>;
  }[];
  rules: {
    full: boolean;
    allowsLocal: boolean;
    clauses: { source: string; revision: number; text: string; id?: string }[];
  };
};
const props = defineProps<{ run: BoundRun }>();
const emit = defineEmits<{ update: [rules?: Rules] }>();
const data = ref<Rules>(),
  level = ref(""),
  choices = ref<Record<string, string>>({}),
  failed = ref(false),
  busy = ref(false);
const labels: Record<string, string> = {
  project: "项目默认",
  ticket: "单票偏好",
  session: "本次会话",
  required: "强制要求",
  test: "验证范围",
  retry: "重复失败介入",
  scope: "范围扩展",
  parallel: "并行研究",
  full: "完整回归",
  local: "局部验证",
  two: "两次同错",
  three: "三次同错",
  manual: "手动核对",
  ask: "先询问",
  strict: "限原范围",
  independent: "独立验证",
  review: "集中复核",
  goal: "工单目标",
  out_of_scope: "排除项",
  acceptance: "验收",
  instruction: "项目要求",
  spec: "规范",
};
const options = {
  test: ["full", "local"],
  retry: ["two", "three", "manual"],
  scope: ["ask", "strict"],
  parallel: ["independent", "review"],
};
let generation = 0,
  timer: ReturnType<typeof setTimeout>;
function clear() {
  generation++;
  clearTimeout(timer);
  busy.value = false;
  data.value = undefined;
  level.value = "";
  choices.value = {};
  failed.value = false;
  emit("update", undefined);
}
function visibility() {
  if (document.hidden) clear();
}
document.addEventListener("visibilitychange", visibility);
window.addEventListener("offline", clear);
watch(() => props.run, clear);
onBeforeUnmount(() => {
  clear();
  document.removeEventListener("visibilitychange", visibility);
  window.removeEventListener("offline", clear);
});
function edit() {
  const l = data.value?.levels.find((l) => l.level === level.value);
  choices.value = {
    test: "",
    retry: "",
    scope: "",
    parallel: "",
    ...l?.choices,
  };
}
async function load(save = false) {
  const l = data.value?.levels.find((l) => l.level === level.value);
  if (busy.value || (save && !l)) return;
  const request = {
    request: props.run.request,
    execution: props.run.execution,
    turn: props.run.turn,
    action: save ? "set_expectations" : "expectations",
    ...(save
      ? {
          level: level.value,
          choices: Object.fromEntries(
            Object.entries(choices.value).filter(([, v]) => v),
          ),
          confirm: true,
          snapshot: data.value?.snapshot,
          revision: l?.revision,
        }
      : {}),
  };
  clear();
  busy.value = true;
  const id = generation;
  try {
    const result = await invoke<Rules>("token_meter", { request });
    if (generation !== id) return;
    data.value = result;
    emit("update", result);
    timer = setTimeout(clear, 60000);
  } catch {
    if (generation === id) failed.value = true;
  } finally {
    if (generation === id) busy.value = false;
  }
}
</script>
<template>
  <details
    class="rules"
    @toggle="($event.target as HTMLDetailsElement).open || clear()"
  >
    <summary>{{ tr("本次执行要求与偏好") }}</summary>
    <p>
      {{ tr("仅供本机核对，不会发给 Agent。原工单、验收和安全要求始终有效。") }}
    </p>
    <button type="button" :disabled="busy" @click="load()">
      {{ tr("核对当前授权和要求") }}
    </button>
    <p v-if="failed" role="alert">
      {{ tr("请核对当前工单、执行和授权后重新读取。") }}
    </p>
    <template v-if="data">
      <p v-if="data.conflict">
        {{ tr("强制全测与局部偏好冲突，保留完整回归。") }}
      </p>
      <p v-for="(v, k) in data.effective" :key="k">
        {{ tr(labels[k]) }} · {{ tr(labels[v.value]) }} ·
        {{ tr(labels[v.source]) }} · {{ String(v.revision).slice(0, 8) }}
      </p>
      <ScopeReview
        :run="run"
        @denied="
          clear();
          failed = true;
        "
      />
      <details>
        <summary>
          {{ tr("查看要求原文") }} · {{ data.snapshot.slice(0, 8) }}
        </summary>
        <p v-for="(r, i) in data.rules.clauses" :key="i">
          <b
            >{{
              tr(
                r.source === "scope"
                  ? "工单范围"
                  : labels[r.source] || r.source,
              )
            }}
            {{ r.id?.slice(0, 8) }} · {{ r.revision }}</b
          ><br />{{ r.text }}
        </p>
      </details>
      <select :aria-label="tr('保存范围')" v-model="level" @change="edit">
        <option value="">{{ tr("选择保存范围") }}</option>
        <option v-for="l in data.levels" :key="l.level" :value="l.level">
          {{ tr(labels[l.level]) }} · {{ l.revision }}
        </option>
      </select>
      <template v-if="level">
        <label v-for="(values, k) in options" :key="k"
          >{{ tr(labels[k]) }}
          <select v-model="choices[k]">
            <option value="">{{ tr("继承或清除") }}</option>
            <option v-for="v in values" :key="v" :value="v">
              {{ tr(labels[v]) }}
            </option>
          </select></label
        >
        <button type="button" :disabled="busy" @click="load(true)">
          {{ tr("确认保存本机偏好") }}
        </button>
      </template></template
    >
  </details>
</template>
<style scoped>
.rules {
  margin-block: 10px;
  overflow-wrap: anywhere;
}
summary {
  cursor: pointer;
  font-weight: 600;
}
label {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  justify-content: space-between;
  margin-block: 6px;
}
select,
button {
  max-width: 100%;
  white-space: normal;
  margin-block: 4px;
}
p {
  white-space: pre-wrap;
}
</style>
