<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import { inject, ref, type Ref } from "vue";
import {useFeatureAccess} from "./catalogue";
const {allowed}=useFeatureAccess();
const t=(a:string,b:string)=>language()==="en-US"?b:a;
const hubConfigured = inject<Ref<boolean>>("hubConfigured", ref(true));
function openBudget(request: string) {
  window.dispatchEvent(new CustomEvent("deck-go", { detail: {page: "budget", request} }));
}
import { type Run, stage, running, runTool, toolNames } from "./development";
defineProps<{ run: Run }>();
const nextStep: Record<string, string> = {
  internal_pr: "按保护规则通过内部 PR 串行集成",
  queue: "等待上一个成果完成集成",
  integrate: "负责人核对任务分支后集成",
  waiting: "等待其余成果或整改",
  validate: "负责人验证 E2E 和原目标，每仓汇总一份 PR",
  parent: "负责人合验后交给外层里程碑",
  goal: "负责人按原目标复验，失败退回原票",
};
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
          run.summary && !run.milestoneStatus &&
          !running(run) &&
          !(run.phase === 'done' && run.dispatchPhase === 'failed')
        "
      >
        {{ run.phase === "done" ? run.summary.replace(
                /^(Codex|DeepSeek Harness|Antigravity|Grok|CodeBuddy) · 待审核 · /,
                tr("执行结果 · "),
              ) : displayMessage(run.summary) }}
      </p>
      <p v-if="run.milestoneCount && run.phase !== 'done' && run.milestoneStep">
        {{ tr('里程碑已交接 {0}', run.milestoneCount) }} · {{ tr(nextStep[run.milestoneStep] ?? '等待核对') }}
      </p>
      <section v-if="hubConfigured && allowed('budget') && run.request && run.execution && run.budget" data-run-limits>
        <b>{{t("继续委托前 · 已生效上限","Before continuing · saved limits")}}</b>
        <p v-if="!run.budget.length">{{t("本次核对未发现适用的执行上限。","No applicable execution limit was found.")}}</p>
        <p v-for="r of run.budget" :key="r.level">
          {{r.level==="project"?t("项目","Project"):r.level==="ticket"?t("工单","Ticket"):t("本次委托","Delegation")}}
          <span v-if="r.limit"> · {{r.limit.toLocaleString(language())}} Token</span>
          <span v-if="r.cents"> · USD {{(r.cents/100).toFixed(2)}}</span>
          <span v-if="r.limit || r.cents"> · {{r.stop?t("达限或缺测暂停下一轮","Pause next turn at limit or missing usage"):t("只提醒","Notify only")}}</span>
          <span v-if="r.remote"> · Hub {{r.remote.toLocaleString(language())}} Token · {{t("达限或缺测暂停下一轮","Pause next turn at limit or missing usage")}}</span>
          <strong v-if="r.missing || r.status==='incomplete'"> · {{t("计量不完整","Incomplete metering")}}</strong>
          <strong v-if="r.status==='reached'"> · {{t("已达上限","Limit reached")}}</strong>
          <strong v-else-if="r.status==='near'"> · {{t("接近上限","Near limit")}}</strong>
          <strong v-if="r.paused"> · {{t("下一轮暂停","Next turn paused")}}</strong>
        </p>
        <p>{{t("依据已登记的委托回执。单轮可能超限，草稿不生效。本机合计和账号额度不用于替代委托计量。","Based on delegation receipts. A single turn may exceed a limit. Drafts are inactive. Machine totals and account quota are separate.")}}</p>
      </section>
      <p v-if="run.phase === 'review' && !run.blocked && !run.milestoneStatus">{{ tr(' 在 Hub 原票核对 PR、合并和验收。关票后点击「刷新」。 ') }}</p>
      <p v-if="run.receiptRecovered">{{ tr('已自行补齐回执，无需续跑。') }}</p>
      <p v-if="['pending','unknown'].includes(run.phase)">{{ tr('结果待核对，请勿重复启动。') }}</p>
      <p v-if="run.lastAnswer">{{ tr('最近回答 {0}',new Date(run.lastAnswer*1000).toLocaleString(language())) }}</p>
      <button class="wu-link" @click="original(run.request)">{{ tr('核对原执行与会话') }}</button>
      <button v-if="hubConfigured && allowed('budget') && run.request && run.execution && run.budget" class="wu-link" type="button" data-open-budget @click="openBudget(run.request)">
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
