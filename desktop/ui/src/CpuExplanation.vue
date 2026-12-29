<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import { ref, onUnmounted, onMounted, watch } from "vue";
import AnalysisSource from "./AnalysisSource.vue";
import { useAnalysisSources, type SourceChoice } from "./analysisSources";
import { invoke } from "@tauri-apps/api/core";
const emit = defineEmits<{settings:[]}>();
const props = defineProps<{ generation: number }>();
const fields = {
  decision: "判断",
  evidence: "依据",
  limits: "局限",
  next: "建议",
};
type Answer = Record<keyof typeof fields, string>;
const errors: Record<string, string> = {
  settings: "请在 AI 设置中选择可用来源，然后刷新。",
  route:
    "请核对协议与路径。密钥只可用于 HTTPS，匿名 HTTP 仅支持 127.0.0.1 或 localhost。",
  samples: "请等到至少有 3 条有效 CPU 读数。",
  changed: "授权、配置或期限已变化，本次结果已丢弃。",
  login: "账号验证失败，请在所选命令行工具中重新登录。",
  offline: "无法连接模型服务，请检查网络后重试。",
  timeout: "模型响应超时，请稍后重试。",
  length: "输入超出命令行限制，请缩小分析范围。",
  credential: "请在 Windows 凭据管理器核对本用途和版本的普通凭据。",
  denied: "已取消，未发送数据。",
  busy: "已有模型请求进行中。",
  truncated: "模型回复被截断，请提高输出上限或更换模型。",
  fields: "模型回复缺少有效字段，或单项超过 500 字。",
  invalid: "返回内容不符合解释格式。",
  provider: "未取得结果，请核对服务、凭据和超时设置。",
};
const request = ref<number>();
const message = ref("");
const answer = ref<Answer>();
const sources = useAnalysisSources("cpu-analysis.model");
const { selected, choices } = sources;
const loading = ref(false);
async function loadSources() {
  if (loading.value || request.value !== undefined) return;
  loading.value = true;
  message.value = "";
  try {
    sources.load(await invoke<SourceChoice[]>("analysis_sources"));
    if (!choices.value.length) message.value = errors.settings;
  } catch {
    sources.load([]);
    message.value = errors.settings;
  } finally { loading.value = false; }
}
onMounted(loadSources);
let timer: ReturnType<typeof setTimeout> | undefined;
function cancel(generation = props.generation) {
  clearTimeout(timer);
  const id = request.value;
  request.value = undefined;
  sources.reset();
  answer.value = undefined;
  if (id !== undefined)
    void invoke("cancel_cpu", {
      generation,
      request: id,
    }).catch(() => {});
  message.value = "";
}
onUnmounted(cancel);
watch(() => props.generation, (_, old) => cancel(old), {flush:"sync"});
async function explain() {
  if (request.value !== undefined || !selected.value || loading.value) return;
  const choice = selected.value;
  clearTimeout(timer);
  answer.value = undefined;
  const id = crypto.getRandomValues(new Uint32Array(1))[0];
  request.value = id;
  message.value = "等待本机确认或模型回复";
  try {
    const result = await invoke<Answer>("explain_cpu", {
      generation: props.generation,
      request: id,
      choice,
    });
    if (request.value !== id) return;
    answer.value = result;
    message.value = "";
    timer = setTimeout(cancel, 600000);
  } catch (e) {
    if (request.value === id)
      message.value = errors[String(e)] ?? errors.provider;
  } finally {
    if (request.value === id) {
      request.value = undefined;
      sources.reset();
    }
  }
}
</script>
<template>
  <section tabindex="-1" data-cpu-explanation>
    <h3>{{ language() === 'en-US' ? 'Explain recent CPU samples' : '解释最近采样' }}</h3>
    <AnalysisSource v-if="choices.length" :sources="sources" :busy="request !== undefined || loading">
      <button class="outline" v-if="request === undefined" :disabled="!selected || loading" @click="explain">{{ tr(' 解释本机 CPU 趋势 ') }}</button>
      <button v-if="answer || request !== undefined" @click="cancel()">
        {{ answer ? tr('清除解释') : tr('取消等待') }}
      </button>
    </AnalysisSource>
    <button v-if="!loading && !selected" data-setup-cpu class="outline" @click="emit('settings')">{{ tr('配置分析模型') }}</button>
    <button class="outline" :disabled="loading || request !== undefined" @click="loadSources">{{ tr('刷新 AI 来源') }}</button>
    <p class="meta">{{ tr(' 仅本次汇总最近最多 30 条 CPU 读数，发送前在本机确认。取消等待无法撤回已发送的数据。 ') }}</p>
    <p role="status" v-if="message">{{ displayMessage(message) }}</p>
    <dl v-if="answer">
      <template v-for="(label, key) in fields" :key="key"
        ><dt>{{ displayMessage(label) }}</dt>
        <dd>{{ answer[key] }}</dd></template
      >
    </dl>
  </section>
</template>
