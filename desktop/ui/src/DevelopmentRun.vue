<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import { inject, ref, type Ref } from "vue";
const hubConfigured = inject<Ref<boolean>>("hubConfigured", ref(true));
function openBudget(request: string) {
  window.dispatchEvent(new CustomEvent("deck-go", { detail: {page: "budget", request} }));
}
import { type Run, stage, running, runTool, toolNames } from "./development";
defineProps<{ run: Run }>();
function original(request:string) {
  window.dispatchEvent(new CustomEvent("deck-go",{detail:{page:"sessions",request}}));
}
</script>
<template>
  <div class="wu-row dispatch" tabindex="-1" :data-run-request="run.request">
    <div class="wu-grow">
      <b
        >{{ run.title || tr('Hub 开发任务') }} ·
        {{ run.key || run.branch || tr('请求 {0}', run.request.slice(0, 8)) }}</b
      >
      <p class="stage">
        {{ toolNames[runTool(run)] ?? run.agent }} ·
        {{ displayMessage(stage(run)) }}
      </p>
      <p
        v-if="
          run.summary &&
          !running(run) &&
          !(run.phase === 'done' && run.dispatchPhase === 'failed')
        "
      >
        {{ run.phase === "done" ? run.summary.replace(
                /^(Codex|DeepSeek Harness|Antigravity|Grok|CodeBuddy) · 待审核 · /,
                tr("执行结果 · "),
              ) : displayMessage(run.summary) }}
      </p>
      <p v-if="run.phase === 'review' && !run.blocked">{{ tr(' 在 Hub 原票核对 PR、合并和验收。关票后点击「刷新」。 ') }}</p>
      <p v-if="run.receiptRecovered">{{ tr('已自行补齐回执，无需续跑。') }}</p>
      <p v-if="['pending','unknown'].includes(run.phase)">{{ tr('结果待核对，请勿重复启动。') }}</p>
      <p v-if="run.lastAnswer">{{ tr('最近回答 {0}',new Date(run.lastAnswer*1000).toLocaleString(language())) }}</p>
      <button class="wu-link" @click="original(run.request)">{{ tr('核对原执行与会话') }}</button>
      <button v-if="hubConfigured && run.request" class="wu-link" type="button" data-open-budget @click="openBudget(run.request)">
        {{ language() === "en-US" ? "Check budget before continuing" : "继续前核对预算" }}
      </button>
      <details>
        <summary>{{ tr('查看执行详情{0}', run.changes ? tr('与变更文件') : "") }}</summary>
        <p v-if="run.sequence!=null">{{ tr('回执序号 {0}',run.sequence) }}</p>
        <p v-if="run.started">
          {{ new Date(run.started * 1000).toLocaleString(language()) }}
        </p>
        <p v-if="run.phase === 'done' && run.dispatchPhase === 'failed'">{{ tr(' 原派发记录 · {0}', displayMessage(run.summary)) }}
        </p>
        <p v-if="run.branch">{{ tr('分支 {0}', run.branch) }}</p>
        <p v-if="run.checkout">{{ tr('工作树 {0}', run.checkout) }}</p>
        <pre v-if="run.changes">{{ run.changes }}</pre>
        <p>{{ tr(' 请求 ') }}{{ run.request }}<br />{{ tr('工单 ') }}{{ run.ticket }}<br />{{ tr('执行 ') }}{{ run.execution || tr('尚未登记') }} · {{ run.turn }}{{ tr(' 轮 ') }}</p>
      </details>
    </div>
  </div>
</template>
<style scoped>
.dispatch {
  overflow-wrap: anywhere;
  align-items: flex-start;
}
.dispatch p {
  margin: 6px 0;
  line-height: 1.55;
}
.stage,
summary {
  color: #594392;
  font-weight: 600;
}
details {
  font-size: 13px;
  margin-top: 8px;
}
summary {
  cursor: pointer;
}
pre {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
</style>
