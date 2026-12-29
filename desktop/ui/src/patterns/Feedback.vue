<script setup lang="ts">
import { ref, onUnmounted, computed, watch, nextTick } from "vue";
import {
  DeckButton as Btn,
  DeckNotice,
  DeckDialog,
  DeckChoice,
  DeckEmpty,
} from "../design";
import {
  Trash2,
  FolderPlus,
  FolderOpen,
  Pause,
  Play,
  Square,
  RefreshCw,
} from "@lucide/vue";
import { projects, steps, type Page } from "./gallery";
const props = defineProps<{ page: Page }>();
defineEmits<{ setup: [] }>();
const pct = ref(40),
  state = ref<"已暂停" | "执行中" | "已完成" | "已停止">("已暂停");
let timer: number;
function change(to: typeof state.value) {
  clearInterval(timer);
  state.value = to;
  projects[0].status = to;
}
function start() {
  if (state.value === "执行中") return;
  if (pct.value >= 100 || state.value === "已停止") pct.value = 0;
  change("执行中");
  timer = window.setInterval(() => {
    pct.value = Math.min(100, pct.value + 2);
    if (pct.value >= 100) change("已完成");
  }, 400);
}
defineExpose({
  resume: () => {
    if (state.value === "已暂停") start();
  },
});
onUnmounted(() => clearInterval(timer));
const outcome = ref(0),
  confirm = ref(false),
  report = ref(""),
  remaining = ref([true, true]);
const targets = ["atlas-preview", "docs-draft"];
const result = ref<HTMLElement>();
watch(
  () => props.page,
  () => {
    confirm.value = false;
  },
);
function remove() {
  const success = outcome.value === 0 ? 2 : outcome.value === 1 ? 1 : 0;
  remaining.value = targets.map((_, i) => i >= success);
  report.value =
    "成功 " +
    success +
    " 项，失败 " +
    (2 - success) +
    " 项，未执行 0 项。" +
    (success === 2
      ? "分支已保留。"
      : (success === 1 ? "docs-draft 被占用。" : "两个目录都被占用。") +
        "请关闭占用目录的程序后重试。");
  confirm.value = false;
  nextTick(() => result.value?.focus());
}
function reset() {
  remaining.value = [true, true];
  report.value = "";
}
function cancel() {
  confirm.value = false;
  report.value = "已取消，2 项均未执行。";
}
const scene = ref(0),
  retrying = ref(false),
  ok = ref(false);
const scenarios = [
  "空列表",
  "加载中",
  "部分失败",
  "离线",
  "无权限",
  "读取失败",
];
const info = computed(
  () =>
    [
      "",
      "",
      "1 个来源读取失败，以下只显示本机记录。",
      "Hub 已离线。显示上次核对的记录，本机操作仍可用。",
      "当前账号没有查看远端项目记录的权限。请联系工作区管理员。",
      "无法读取工作记录，项目数量未知。",
    ][scene.value],
);
let retryTimer: number;
function retry() {
  retrying.value = true;
  retryTimer = window.setTimeout(() => {
    retrying.value = false;
    ok.value = true;
  }, 700);
}
function sceneChange() {
  clearTimeout(retryTimer);
  retrying.value = false;
  ok.value = false;
}
onUnmounted(() => clearTimeout(retryTimer));
</script>
<template>
  <section class="paper pad stack" v-if="page === 'progress'">
    <div class="between">
      <h2>{{ projects[0].task }}</h2>
      <span role="status">{{ state }}</span>
    </div>
    <p class="muted">Atlas 客户端 · 本机只读检查</p>
    <div class="between">
      <strong>{{ pct }}%</strong><span>已检查 {{ pct * 2 }} / 200 个文件</span>
    </div>
    <progress max="100" :value="pct" aria-label="文件检查进度"></progress>
    <div class="rows">
      <div class="line" v-for="(s, i) in steps" :key="s">
        <strong>{{ s }}</strong
        ><span>{{
          pct >= [25, 80, 100][i]
            ? "已完成"
            : pct >= [0, 25, 80][i]
              ? state
              : "未执行"
        }}</span>
      </div>
    </div>
    <DeckNotice v-if="state === '已停止'" tone="warning"
      >已停止，还剩 {{ 200 - pct * 2 }} 个文件未检查。未写入项目。</DeckNotice
    >
    <DeckNotice v-if="state === '已完成'" tone="success"
      >200 个文件已检查，变更清单已生成。未写入项目。</DeckNotice
    >
    <div class="flow">
      <Btn v-if="state === '执行中'" @click="change('已暂停')"
        ><Pause />暂停</Btn
      >
      <Btn v-else kind="primary" @click="start"
        ><Play />{{ state === "已暂停" ? "继续任务" : "重新开始" }}</Btn
      >
      <Btn
        v-if="state === '执行中' || state === '已暂停'"
        kind="danger"
        @click="change('已停止')"
        ><Square />停止检查</Btn
      >
    </div>
  </section>
  <section v-else-if="page === 'confirm'" class="paper pad stack">
    <div class="between">
      <h2>移除工作树</h2>
      <DeckChoice
        label="模拟结果"
        :options="['全部成功', '部分成功', '全部失败']"
        v-model="outcome"
        @update:model-value="reset"
      />
    </div>
    <p class="muted">示例仅在当前页面演示删除结果，不会接触实际文件。</p>
    <div class="rows">
      <div class="line" v-for="(t, i) in targets" :key="t">
        <strong>{{ t }}</strong
        ><span>{{ remaining[i] ? "待移除" : "已移除" }}</span>
      </div>
    </div>
    <div v-if="report" ref="result" tabindex="-1">
      <DeckNotice
        :tone="
          report.includes('占用')
            ? 'error'
            : report.includes('取消')
              ? 'info'
              : 'success'
        "
        >{{ report }}</DeckNotice
      >
    </div>
    <div class="between">
      <Btn @click="reset">恢复示例</Btn
      ><Btn
        v-if="!report || report.includes('取消')"
        kind="danger"
        @click="confirm = true"
        ><Trash2 />永久删除 2 项…</Btn
      >
    </div>
    <DeckDialog v-if="confirm" title="永久删除这两个工作树？" @dismiss="cancel">
      <div class="stack">
        <strong>{{ targets.join("、") }}</strong>
        <p>两个目录及其中未提交的改动将永久丢失。主仓库和分支会保留。</p>
        <DeckNotice tone="warning">此操作无法撤销。本次仅模拟结果。</DeckNotice>
      </div>
      <template #actions
        ><Btn data-initial @click="cancel">取消</Btn
        ><Btn kind="destructive" @click="remove">永久删除 2 项</Btn></template
      >
    </DeckDialog>
  </section>
  <section v-else-if="page === 'states'" class="stack">
    <div>
      <DeckChoice
        v-model="scene"
        :options="scenarios"
        label="记录状态"
        @update:model-value="sceneChange"
      />
    </div>
    <div class="paper pad stack">
      <h2>工作记录</h2>
      <DeckEmpty
        v-if="scene === 0"
        title="还没有工作记录"
        detail="登记第一个项目后，就可以开始本机任务。"
        ><template #icon><FolderOpen /></template
        ><Btn kind="primary" @click="$emit('setup')"
          ><FolderPlus />登记本机项目</Btn
        ></DeckEmpty
      >
      <template v-else-if="scene === 1 || retrying"
        ><p role="status">正在读取工作记录…</p>
        <progress aria-label="正在读取工作记录"></progress
      ></template>
      <template v-else>
        <DeckNotice v-if="ok" tone="success">已重新读取工作记录。</DeckNotice>
        <DeckNotice v-else :tone="scene === 5 ? 'error' : 'warning'">{{
          info
        }}</DeckNotice>
        <div v-if="ok || scene === 2 || scene === 3" class="line">
          <strong>{{ projects[0].task }}</strong
          ><span>本机 · 14:32</span>
        </div>
        <div class="flow" v-if="!ok">
          <Btn v-if="scene !== 4" @click="retry"><RefreshCw />重新读取</Btn
          ><Btn v-if="scene === 4 || scene === 3" @click="$emit('setup')"
            >登记本机项目</Btn
          >
        </div>
      </template>
    </div>
  </section>
</template>
