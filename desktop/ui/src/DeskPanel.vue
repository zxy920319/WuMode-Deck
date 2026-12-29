<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import {useDevelopment} from "./development";
const development=useDevelopment();
import { useTaskCounts } from "./taskCounts";
import { useTaskClock } from "./taskSnapshot";
import BindingStatus from "./BindingStatus.vue";
import DecisionPanel from "./DecisionPanel.vue";

import WorkspaceQueue from "./WorkspaceQueue.vue";
import { inject,ref, computed,watch,type Ref } from "vue";
import { useInventory } from "./inventory";
const inventory = useInventory();
const dialog = ref<HTMLDialogElement>();
const titles = {
  inbox: "需处理",

  help: "键盘快捷键",
};
type Page = keyof typeof titles;
const page = ref<Page>("inbox");
const emit = defineEmits<{ tasks: [request?: string, view?: 0 | 1] }>();
const showing = ref(false);
const now = useTaskClock(500, showing);
const { hubConfigured, current, label: sourceLabel, last } = useTaskCounts(now);
import {entries,unreadable} from "./discoveryRequests";
const grants=inject<Ref<{hub:boolean}>|undefined>("deckGrants",undefined);
const online=computed(()=>hubConfigured.value&&(grants?.value.hub??true));
const queueStatus=computed(()=>{
  const en=language()==="en-US";
  if(!hubConfigured.value)return en?"Hub not connected":"未连接 Hub";
  if(!online.value)return en?"Hub offline. Local tasks are still available.":"Hub 已离线，本机任务仍可使用。";
  if(inventory.stale||unreadable(inventory.state))return en?"Remote requests unavailable":"远端请求暂不可读";
  const count=entries(inventory.state).length;
  return count?(en?"Pending requests · ":"待处理请求 · ")+count:(en?"No pending requests":"当前没有待处理请求");
});
watch(online,enabled=>{
  if(!enabled)development.clear();
  else if(showing.value&&page.value==="inbox"){void inventory.refresh(true);void development.refresh(true)}
},{immediate:true});
const summary = computed(() => {
  const byRequest = current.value;
  if (!byRequest) return null;
  const phases = byRequest.map(([, p]) => p);
  return {
    entries: [...byRequest].filter(([, p]) =>
      ["review", "change_review", "unknown", "stopped_pending"].includes(p),
    ),
    pending: phases.filter((p) => p === "review" || p === "change_review")
      .length,
    running: phases.filter((p) => p === "running").length,
    starting: phases.filter((p) => p === "starting").length,
    stopping: phases.filter((p) => p === "stopping").length,
    applying: phases.filter((p) => p === "applying").length,
    checking: phases.filter(
      (p) => p === "checking" || p === "waiting" || p === "reconciling",
    ).length,
    unknown: phases.filter((p) => p === "unknown" || p === "stopped_pending")
      .length,
  };
});
let origin: HTMLElement | null = null;
let topBeforePanel = 0;
function open(next: Page) {
  if (!dialog.value || dialog.value.open) return;
  topBeforePanel = window.scrollY;
  origin =
    document.activeElement instanceof HTMLElement
      ? document.activeElement
      : null;
  page.value = next;
  if(next==="inbox" && online.value) void development.refresh(false, true);
  showing.value = true;
  dialog.value.showModal();
}
function restore() {
  showing.value = false;
  if (origin?.isConnected) {
    origin.focus({preventScroll:true});
    if (topBeforePanel !== window.scrollY) window.scrollTo(0, topBeforePanel);
  }
  origin = null;
}
function tasks(request?: string, view?: 0 | 1) {
  origin = null;
  dialog.value?.close();
  emit("tasks", request, view);
}
function home() {
  origin=null;
  dialog.value?.close();
  window.dispatchEvent(new CustomEvent("deck-go",{detail:"home"}));
}
defineExpose({ open });
</script>
<template>
  <dialog ref="dialog" aria-labelledby="desk-title" @close="restore">
    <header>
      <h2 id="desk-title">{{ page==="inbox" ? (language()==="en-US" ? "Needs your attention" : "需要你处理") : displayMessage(titles[page]) }}</h2>
      <button class="outline" autofocus @click="dialog?.close()">{{ tr('关闭') }}</button>
    </header>
    <DecisionPanel v-if="showing && page === 'inbox'" @close="dialog?.close()" />
    <template v-if="page === 'help'">
      <dl>
        <dt>F1</dt>
        <dd>{{ tr('打开快捷键帮助') }}</dd>
        <dt>Alt + Home</dt>
        <dd>{{ tr('查看需处理') }}</dd>
        <dt>Ctrl + Shift + E</dt>
        <dd>{{ tr('打开设置') }}</dd>
        <dt>Ctrl + F</dt>
        <dd>{{ tr('筛选当前文件或受托任务') }}</dd>
        <dt>Enter</dt>
        <dd>{{ tr('打开聚焦项或展开清理建议') }}</dd>
        <dt>↑ / ↓</dt>
        <dd>{{ tr('切换目录或文件') }}</dd>
        <dt>Backspace</dt>
        <dd>{{ tr('在目录列表中返回上一级') }}</dd>
        <dt>Esc</dt>
        <dd>{{ tr('关闭弹窗、收起建议或清空当前搜索') }}</dd>
      </dl>
    </template>
    <template v-else>
      <button class="wu-link" @click="home">{{ language()==="en-US" ? "Back to Home" : "返回工作台" }}</button>
      <p data-queue-status role="status">{{queueStatus}}</p>
      <WorkspaceQueue v-if="showing" />
      <div class="task-counts">
        <button v-for="i in [0,1] as const" :key="i" class="wu-link" @click="tasks(undefined,i)">
          {{ i ? tr('进行中') : tr('需处理') }} · {{ sourceLabel(i === 0) }}
        </button>
        <span v-if="last">{{ last }}</span>
        <button v-if="online && development.error" class="wu-link" :disabled="development.busy" @click="development.refresh(true)">{{ tr('仅重试 Hub 任务') }}</button>
      </div>
      <p v-if="inventory.state.failure || !summary" role="status">{{ tr(' 当前状态待核对 · {0}', inventory.state.failure ? tr('读取失败，请重试') : inventory.lastSnapshotAt ? tr('记录已过期或不一致') : tr('正在读取本机记录')) }}
      </p>
      <template v-else>
        <p>{{ tr(' 本机任务 · 需确认 ') }}{{ displayMessage(summary.pending) }}{{ tr(' · 运行中 ') }}{{ summary.running }}{{ tr(' · 待核对 ') }}{{ summary.unknown }}
          <span v-if="summary.starting">{{ tr(' · 启动中 {0}', summary.starting) }}</span>
          <span v-if="summary.stopping">{{ tr(' · 停止中 {0}', summary.stopping) }}</span>
          <span v-if="summary.applying">{{ tr(' · 写入中 {0}', summary.applying) }}</span>
          <span v-if="summary.checking">{{ tr(' · 等待或核对中 {0}', summary.checking) }}</span
          >
        </p>
        <p>{{ tr(' 文件盘点 · {0} · {1}', inventory.state.busy ? tr('处理中') : tr('空闲'), inventory.state.paused ? tr('已暂停') : tr('未暂停')) }}
        </p>
      </template>
      <p v-if="summary&&!summary.entries.length&&!inventory.state.failure" data-local-empty>{{language()==='en-US'?'No local items need attention':'当前没有需要处理的本机任务'}}</p>
      <template v-if="summary && !inventory.state.failure">
        <button
          class="outline"
          v-for="[id, phase] in summary.entries"
          :key="id"
          @click="tasks(id)"
        >
          {{ phase === "review" ? tr('查看运行任务') : phase === "change_review" ? tr('检查修改') : tr('核对结果') }}
          · {{ id }}
        </button>
      </template>
      <button
        v-if="!summary || inventory.state.failure || (online&&inventory.state.schedule_error)"
        class="outline"
        @click="inventory.refresh(true)"
      >{{ tr(' 重新读取本机记录 ') }}</button>
      <BindingStatus
        v-if="page === 'inbox' && summary && !inventory.state.failure"
      />
      <p>{{ tr(' 以上是本机记录。工作区按最近一次盘点统计，未同步的远端待办不计入。 ') }}</p>

      <button class="outline" @click="tasks()">{{ tr('打开任务中心') }}</button>
    </template>
  </dialog>
</template>
<style scoped>
.task-counts { display: grid; justify-items: start; gap: 6px; margin-block: 10px; font-size: 13px; }
dialog {
  width: min(490px, 90vw);
  border: 0;
  border-radius: 16px;
  padding: 0 24px 22px;
  scroll-padding-top: 78px;
  color: inherit;
}
dialog > .decisions {
  padding: 12px 14px;
}
dialog::backdrop {
  background: #21183466;
}
h2 {
  font-size: 20px;
  margin: 0;
}
dl {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 10px 18px;
  align-items: center;
  margin-bottom: 0;
}
header {
  background: white;
  border-bottom: 1px solid var(--wu-divider);
  padding: 14px 0;
  margin-bottom: 14px;
  position: sticky;
  top: 0;
  z-index: 1;
}
dialog > p { font-size: 14px; line-height: 1.65; color: var(--wu-muted); }
dialog > button { display: inline-flex; margin: 6px 10px 0 0; vertical-align: middle; }
dt {
  font-size: 14px;
  border: 1px solid #dfd7f0;
  border-radius: 6px;
  padding: 3px 9px;
  background: #f7f4fd;
  width: fit-content;
  font-weight: 600;
  color: #543794;
}
dd {
  margin: 0;
}
</style>
