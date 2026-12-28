<script setup lang="ts">
import { tr, displayMessage } from "./messages";
import { invoke } from "@tauri-apps/api/core";
import { nextTick, ref, onBeforeUnmount, watch } from "vue";
import {useOllamaNames} from "./ollamaSession";
const names=useOllamaNames();
defineProps<{ size: (n: number | null) => string }>();
type View = [
  number,
  { name: string; digest: string; size: number; size_vram: number }[],
];
const outcomes = {
  busy: "本机正在推理或释放模型，暂时无法卸载。请稍后重试。",
  cancelled: "已取消",
  released: "已确认从驻留列表移除",
  changed: "模型已变化，未操作",
  unconfirmed: "结果未确认，请重新读取核对",
};
const queryButton = ref<HTMLButtonElement>();
async function returnToQuery() {
  await nextTick();
  if ((stale.value || document.activeElement === document.body) && !document.hidden)
    queryButton.value?.focus({ preventScroll: true });
}
const view = ref<View>(),
  busy = ref(false),
  info = ref("");
const stale = ref(false);
function share(current:View){
  names.value={at_ms:Date.now(),names:current[1].map(m=>m.name)};
}
watch(names,(next)=>{
  if(view.value && next && (view.value[1].length!==next.names.length ||
    view.value[1].some(m=>!next.names.includes(m.name)))) stale.value=true;
});
let turn = 0,
  timer = 0;
function clear() {
  turn++;
  clearTimeout(timer);
  if (view.value || busy.value)
    void Promise.resolve(invoke("close_models")).catch(() => {});
  view.value = undefined;
  info.value = "";
}
async function run(index?: number) {
  if (busy.value || (index !== undefined && stale.value)) return;
  const id = ++turn;
  busy.value = true;
  info.value = "";
  const before = view.value;
  try {
    if (index === undefined) {
      clearTimeout(timer);
      if (before) stale.value = true;
      const next = await invoke<View | null>("read_models");
      if (!next || id !== turn) return;
      stale.value = false;
      view.value = next;
      share(next);
      timer = window.setTimeout(() => {
        if (view.value) {
          stale.value = true;
          info.value = "当前为历史数据，请重新读取后再操作。";
        }
      }, 60000);
    } else if (before) {
      const [result, next] = await invoke<[keyof typeof outcomes, View | null]>("unload_model", {
        generation: before[0],
        index,
      });
      if (turn !== id) return;
      if (next) {view.value = next;if(result==="released") share(next);}
      else stale.value = true;
      info.value = outcomes[result];
    }
  } catch {
    if (turn === id && before) stale.value = true;
    if (turn === id)
      info.value =
        index === undefined
          ? "本机服务未响应或返回无效数据，其他功能仍可用。"
          : outcomes.unconfirmed;
  } finally {
    busy.value = false;
    if (turn === id && (index === undefined || stale.value || !view.value?.[1].length)) void returnToQuery();
  }
}
function hide() {
  if (document.hidden && view.value) stale.value=true;
}
document.addEventListener("visibilitychange", hide);
onBeforeUnmount(() => {
  clear();
  document.removeEventListener("visibilitychange", hide);
});
</script>
<template>
  <section>
    <h2>{{ tr('本机 Ollama') }}</h2>
    <p>{{ tr('驻留仅代表占用内存，不代表正在推理。60 秒后转为只读。') }}</p>
    <div class="model-actions">
      <button ref="queryButton" data-resident class="outline" :disabled="busy" @click="run()">{{ view ? tr('重新查询') : tr('查询驻留模型') }}</button>
      <button v-if="view" :disabled="busy" class="outline" @click="clear(); names=undefined; returnToQuery()">{{ tr('清空模型列表') }}</button>
    </div>
    <p v-if="names && (!view || stale)" data-model-summary>{{ tr('上次查询 {0}',new Date(names.at_ms).toLocaleTimeString()) }} · {{ names.names.join('、') || tr('无驻留模型') }} · {{ tr('重新查询可查看内存和卸载选项。') }}</p>
    <p v-if="busy || info" :role="info === outcomes.busy ? 'alert' : 'status'">
      {{ busy ? tr('等待本机确认或核对…') : displayMessage(info) }}
    </p>
    <p v-if="view && stale && !busy && info !== '当前为历史数据，请重新读取后再操作。'">{{ tr('当前为历史数据，请重新读取后再操作。') }}</p>
    <p v-if="view && !view[1].length && !stale">{{ tr('当前没有驻留模型') }}</p>
    <table v-if="view?.[1].length">
      <thead>
        <tr>
          <th>{{ tr('本机模型') }}</th>
          <th>{{ tr('总占用') }}</th>
          <th>{{ tr('其中显存') }}</th>
          <th>{{ tr('仅释放运行实例') }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="(row, i) in view[1]" :key="row.name">
          <td>{{ row.name }} <small>· {{ row.digest.slice(-12) }}</small></td>
          <td :data-field="tr('总占用')">{{ size(row.size) }}</td>
          <td :data-field="tr('其中显存')">{{ size(row.size_vram) }}</td>
          <td>
            <button
              data-unload
              :aria-label="tr('从内存卸载') + ' · ' + row.name"
              :disabled="busy || stale"
              class="outline"
              @click="run(i)"
            >{{ tr(' 从内存卸载 ') }}</button>
          </td>
        </tr>
      </tbody>
    </table>
  </section>
</template>
<style scoped>
section {
  margin-block: 1rem;
  container: resident / inline-size;
}
.model-actions {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
  margin: 12px 0;
}
th, td {
  text-align: left;
  white-space: normal;
}
td:first-child { overflow-wrap: anywhere; }
td small { padding: 0; margin: 0; color: #625a73; white-space: nowrap; }
td[data-field], td button { white-space: nowrap; }
@container resident (max-width: 700px) {
  thead {
    position: absolute;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
    overflow: hidden;
  }
  table, tbody { display: block; }
  tr {
    display: grid;
    grid-template-columns: 1fr 1fr auto;
    align-items: center;
    gap: 12px;
    border-top: 1px solid #e7e2f1;
    padding: 14px 0;
  }
  tr td { padding: 0; border: 0; }
  td:first-child { grid-column: 1 / -1; padding-left: 0; }
  td:last-child { padding-right: 0; }
  td[data-field]::before {
    display: block;
    content: attr(data-field);
    margin-bottom: 4px;
    color: #625a73;
    font-size: 13px;
  }
}
@container resident (max-width: 390px) {
  tr { grid-template-columns: 1fr 1fr; }
  td:last-child { grid-column: 1 / -1; }
}
</style>
