<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { tr, displayMessage } from "./messages";
import AnalysisSource from "./AnalysisSource.vue";
import { useAnalysisSources, type SourceChoice } from "./analysisSources";

const props = defineProps<{ generation: number; target: {pid: number; birth: string}; name: string }>();
const emit = defineEmits<{ close: [] }>();
const dialog = ref<HTMLDialogElement>();
const sources = useAnalysisSources("process-analysis.model");
const { choices, selected } = sources;
const loading = ref(true);
const pending = ref(false);
const online = ref(true);
const fields = { decision: "常见用途", evidence: "判断依据", limits: "潜在风险与停止影响", next: "如何核对" };
type Result = {
  answer: Record<keyof typeof fields, string>;
  sources: {title: string; url: string; summary: string}[];
  search: string;
  labels?: Record<string, string>;
};
const result = ref<Result>();
const error = ref("");
let live = true;
async function ask() {
  if (!live || pending.value || !selected.value) return;
  pending.value = true;
  error.value = "";
  result.value = undefined;
  try {
    const data = await invoke<Result>("explain_process", {
      generation: props.generation, target: props.target, choice: selected.value, online: online.value,
    });
    if (live) result.value = data;
  } catch (e) {
    const errors: Record<string, string> = {
      denied: "已取消", changed: "进程列表或分析配置已变化，请刷新后重试。",
      busy: "已有模型请求进行中。", timeout: "模型响应超时，请稍后重试。",
    };
    error.value = errors[String(e)] ?? "分析未完成，请检查模型设置或稍后重试。";
  } finally { pending.value = false; }
}
onMounted(async () => {
  dialog.value?.showModal?.();
  try { sources.load(await invoke<SourceChoice[]>("analysis_sources")); }
  catch { sources.load([]); }
  loading.value = false;
});
onBeforeUnmount(() => {
  live = false;
  if (pending.value) void invoke("close_explanation").catch(() => {});
  dialog.value?.close?.();
});
</script>
<template>
  <dialog ref="dialog" aria-labelledby="process-question" @cancel.prevent="emit('close')">
    <header>
      <h2 id="process-question">{{ name }} · {{ tr('这是什么') }}</h2>
      <button class="outline" @click="emit('close')">{{ tr('关闭') }}</button>
    </header>
    <p v-if="loading">{{ tr('正在读取本地分析…') }}</p>
    <template v-else-if="choices.length">
      <label><input type="checkbox" v-model="online" :disabled="pending" />
        {{ tr('仅用程序名联网查微软文档，无匹配时查 File.net') }}</label>
      <AnalysisSource :sources="sources" :busy="pending">
        <button data-analyze-process class="primary" :disabled="pending || !selected" @click="ask">
          {{ pending ? tr('等待确认或回复…') : result ? tr('重新分析') : tr('分析进程') }}
        </button>
      </AnalysisSource>
    </template>
    <p v-else>{{ tr('请先在设置中配置分析模型。') }}</p>
    <p v-if="error" role="status">{{ displayMessage(error) }}</p>
    <p>{{ tr('同名程序可能来自不同发布者。此解释不能验证本机文件的真伪，也不会停止进程。') }}</p>
    <template v-if="result">
      <div v-if="result.labels && Object.keys(result.labels).length" class="labels">
        <b>{{ tr('本机文件信息 · 未验证签名') }}</b>
        <div v-if="result.labels.ProductName">{{ tr('产品名称') }} · {{ result.labels.ProductName }}</div>
        <div v-if="result.labels.CompanyName">{{ tr('公司名称') }} · {{ result.labels.CompanyName }}</div>
        <div v-if="result.labels.FileDescription">{{ tr('文件说明') }} · {{ result.labels.FileDescription }}</div>
      </div>
      <strong>{{ displayMessage(result.search) }}</strong>
      <dl>
        <template v-for="(label, key) in fields" :key="key">
          <dt>{{ displayMessage(label) }}</dt><dd>{{ result.answer[key] }}</dd>
        </template>
      </dl>
      <ol v-if="result.sources.length">
        <li v-for="source in result.sources" :key="source.url">
          <b>{{ source.title }}</b><p>{{ source.summary }}</p><small>{{ source.url }}</small>
        </li>
      </ol>
    </template>
  </dialog>
</template>
<style scoped>
dialog { max-width:min(660px,88vw); max-height:80vh; padding:24px; color:#281e3b;
  border:1px solid #e4dff0; border-radius:18px; overflow-wrap:anywhere; line-height:1.55; }
dialog::backdrop { background:#21123855; }
header { display:flex; align-items:center; justify-content:space-between; gap:16px; margin-bottom:15px; }
h2 { font-size:19px; margin:0; }
header button { flex:none; }
label { display:flex; gap:8px; align-items:center; margin-bottom:10px; }
.labels { background:#f6f3ff; border-radius:10px; padding:12px; margin-bottom:14px; font-size:14px; }
dt { color:#6038ae; font-weight:600; }
dd { margin:3px 0 15px; }
p,li { font-size:14px; color:#635975; }
small { user-select:text; }
</style>
