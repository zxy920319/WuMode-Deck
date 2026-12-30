<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import { invoke } from "@tauri-apps/api/core";
import { nextTick, ref, onBeforeUnmount, watch } from "vue";
import {useOllamaNames,useUnloadMeasurement} from "./ollamaSession";
const measurement=useUnloadMeasurement();
const residentBytes=(v:View)=>v[1].reduce((n,r)=>n+r.size_vram,0);
const names=useOllamaNames();
const t = (zh: string, en: string) => language() === "en-US" ? en : zh;
defineProps<{ monitor?: boolean; size: (n: number | null) => string }>();
type View = [
  number,
  { name: string; digest: string; size: number; size_vram: number }[],
];
import { useFollowUps } from "./followUps";
const followUps=useFollowUps();
const outcomes = {
  busy: "本机正在推理或释放模型，暂时无法卸载。请稍后重试。",
  cancelled: "已取消",
  released: "已确认从驻留列表移除",
  changed: "模型已变化，未操作",
  unconfirmed: "结果未确认，请重新读取核对",
};
const queryButton = ref<HTMLButtonElement>();
defineExpose({
  focusQuery() {
    queryButton.value?.focus({preventScroll:true});
    queryButton.value?.scrollIntoView?.({block:"center"});
  }
});
async function returnToQuery() {
  await nextTick();
  if ((stale.value || document.activeElement === document.body) && !document.hidden)
    queryButton.value?.focus({ preventScroll: true });
}
const view = ref<View>(),
  busy = ref(false),
  info = ref("");
const stale = ref(false);
const checkedAt = ref<number>();
const failed = ref(false);
const target = ref("");
const back = ref<HTMLButtonElement>();
const table = ref<HTMLTableElement>();
function locate(name:string, event:MouseEvent) {
  const row = Array.from(table.value?.rows ?? []).find(r=>r.dataset.modelName===name);
  if (!row) return;
  back.value = event.currentTarget as HTMLButtonElement;
  target.value = name;
  row.focus({preventScroll:true});
  row.scrollIntoView?.({block:"nearest"});
}
function returnToCard() {
  target.value = "";
  back.value?.focus();
}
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
  checkedAt.value = undefined;
  failed.value = false;
  target.value = "";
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
      if (id !== turn) return;
      if (!next) {
        info.value = before ? tr("已取消刷新，保留上次结果。") : tr("已取消读取。");
        return;
      }
      if (!Array.isArray(next[1])) throw Error();
      stale.value = failed.value = false;
      checkedAt.value = Date.now();
      if(measurement.value && measurement.value.after===undefined) {
        measurement.value={...measurement.value,after:residentBytes(next),checked:checkedAt.value};
      }
      target.value = "";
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
      if(result==="released") measurement.value={before:residentBytes(before),started:checkedAt.value ?? Date.now()};
      if (next) {view.value = next;if(result==="released") share(next);}
      else stale.value = true;
      if(result!=="cancelled") followUps.resident=result;
      info.value = outcomes[result];
    }
  } catch {
    if (turn === id && index === undefined) failed.value = true;
    if (turn === id && before && index!==undefined) followUps.resident="unconfirmed";
    if (turn === id && before) stale.value = true;
    if (turn === id)
      info.value =
        index === undefined
          ? t("本机服务未响应或返回无效数据。请确认 Ollama 已运行后重试。","No valid response from Ollama. Check that the local service is running and retry.")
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
  <section :data-ux="monitor ? 'resident' : undefined">
    <h2>{{ tr('本机 Ollama') }}</h2>
    <p v-if="!monitor && !busy && !view && !info">{{ t("尚未读取当前状态。快照只列出已加载的模型及占用，不会启动 Ollama。","Current status not read. A snapshot lists loaded models and their memory without starting Ollama.") }}</p>
    <p>{{ tr('驻留仅代表占用内存，不代表正在推理。60 秒后转为只读。') }}</p>
    <p>{{ t("卸载只释放运行实例，保留磁盘权重。共享服务的其他任务可能需要重新加载模型。","Unloading keeps the weights on disk. Other users of the service may need to reload the model.") }}</p>
    <p v-if="measurement" data-unload-effect role="status">
      {{ t("驻留显存合计","Resident VRAM") }} · {{ new Date(measurement.started).toLocaleTimeString(language()) }} {{ size(measurement.before) }}
      <template v-if="measurement.after!==undefined && measurement.checked">
        → {{ new Date(measurement.checked).toLocaleTimeString(language()) }} {{ size(measurement.after) }}
        · {{ t("实测变化","Net change") }} {{ measurement.after<measurement.before ? "−" : "+" }}{{ size(Math.abs(measurement.after-measurement.before)) }}
        · {{ t("含其他模型变化","Includes changes to other models") }}
      </template>
      <template v-else> · {{ t("等待重新查询后比较","Refresh to compare") }}</template>
    </p>
    <dl class="signals">
      <div><dt>{{ tr('服务健康') }}</dt><dd>{{ failed ? t('查询失败，请检查服务并重试','Query failed. Check service and retry.') : stale && view ? tr('已过期') : view ? t('查询时可达','Reachable at last check') : tr('未连接模型服务') }}</dd></div>
      <div><dt>{{ tr('模型驻留') }}</dt><dd>{{ !view ? t('未采样','Not sampled') : stale ? tr('已过期') : view[1].length || tr('无驻留模型') }}</dd></div>
      <div><dt>{{ tr('推理活动') }}</dt><dd>{{ t('未知，未获取推理证据','Unknown. No inference evidence.') }}</dd></div>
      <div><dt>{{ t('上次成功刷新','Last successful refresh') }}</dt><dd>{{ checkedAt ? new Date(checkedAt).toLocaleTimeString(language()) : '—' }}</dd></div>
    </dl>
    <div class="model-actions">
      <button ref="queryButton" data-resident :class="view || monitor ? 'outline' : 'primary'" :disabled="busy" @click="run()">{{ view ? tr('重新查询') : monitor ? tr('查询驻留模型') : t("读取本机状态","Read local status") }}</button>
      <button v-if="view" :disabled="busy" class="outline" @click="clear(); names=undefined; measurement=undefined; returnToQuery()">{{ tr('清空模型列表') }}</button>
    </div>
    <p v-if="names && (!view || stale)" data-model-summary>{{ tr('上次查询 {0}',new Date(names.at_ms).toLocaleTimeString()) }} · {{ names.names.join('、') || tr('无驻留模型') }} · {{ tr('重新查询可查看内存和卸载选项。') }}</p>
    <p v-if="busy || info" :role="info === outcomes.busy ? 'alert' : 'status'">
      {{ busy ? tr('等待本机确认或核对…') : displayMessage(info) }}
    </p>
    <p v-if="view && stale && !busy && info !== '当前为历史数据，请重新读取后再操作。'">{{ tr('当前为历史数据，请重新读取后再操作。') }}</p>
    <p v-if="view && !view[1].length && !stale">{{ tr('当前没有驻留模型') }}</p>
    <div v-if="view?.[1].length && !stale" class="model-actions">
      <button v-for="row in view[1]" :key="row.name" class="wu-link" data-locate-model @click="locate(row.name, $event)">{{ t('定位','Locate') }} · {{ row.name }}</button>
    </div>
    <table ref="table" v-if="view?.[1].length">
      <thead>
        <tr>
          <th>{{ tr('本机模型') }}</th>
          <th>{{ tr('总占用') }}</th>
          <th>{{ tr('其中显存') }}</th>
          <th>{{ tr('仅释放运行实例') }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="(row, i) in view[1]" :key="row.name" :data-model-name="row.name" tabindex="-1">
          <td>{{ row.name }} <small>· {{ row.digest.slice(-12) }}</small>
            <button v-if="target===row.name" data-back-model class="wu-link" @click="returnToCard">{{ t('返回卡片','Back to card') }}</button>
          </td>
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
.signals {display:grid;grid-template-columns:repeat(auto-fit,minmax(125px,1fr));gap:10px}
.signals dt {font-size:13px;color:#625b76}
.signals dd {margin:4px 0;overflow-wrap:anywhere}
tr:focus {outline:2px solid #7356bd;outline-offset:-2px}
.model-actions button {max-width:100%;overflow-wrap:anywhere}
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
