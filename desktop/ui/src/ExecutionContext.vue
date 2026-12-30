<script setup lang="ts">
import ProjectBrief from "./ProjectBrief.vue";
import { invoke } from "@tauri-apps/api/core";
import { inject, type Ref, ref, watch, onBeforeUnmount } from "vue";
import { tr, language } from "./messages";
import { animate, pointer, type Receipt } from "./handoff";
import type { Review } from "./delegationReview";
import { restoreFocus } from "./focus";

const hubConfigured = inject<Ref<boolean>>("hubConfigured",ref(true));
const props = defineProps<{
  cursor: number[];
  phase: string;
  pending: number;
  labels: Record<string, string>;
  expected?: { request: string; epoch?: number; review?: Review };
}>();
interface Context {
  payload: {
    local: {
      state: string;
      phase: string;
      last_at: number;
      pending: number[];
      epoch: number;
      execution: string;
      request?: string;
      manual_pointer?: boolean;
      review?: Review;
      pointer?: { project_id: string; ticket_id: string };
      adapters?: { tool: string; reviewed_version?: string; result: string }[];
      handoff?: Receipt;
      result_recorded: boolean;
      checkout?: string;
      delivery?: { phase: string; merged?: string };
    };
    remote: {
      status: string;
      state?: string;
      revision?: number;
      conflicts?: number;
      missing?: number;
      omitted?: number;
    };
    checked_at: number;
  };
}
const view = ref<Context["payload"]>();
const checkHub = ref<HTMLButtonElement>();
const reread = ref<HTMLButtonElement>();
const copyButton = ref<HTMLButtonElement>();
const busy = ref(false),
  failed = ref(false),
  open = ref(false);
const local: Record<string, string> = {
  superseded: "同一工作目录已有更新的执行，请核对新记录。",
  uncertain: "执行已停止或结果待核，请勿重发。",
  historical: "仅为历史记录，原执行许可已失效或状态过期。",
  pending: "先核对未送达回执，不要重复执行。",
  observed: "本机记录已核对。",
};
const hub: Record<string, string> = {
  unknown: "未读取 Hub，远端时效未知。",
  complete: "已取得受限预览。",
  partial: "预览不完整，请核对缺失项。",
  changed: "远端版本与本机记录不同，请重新核对。",
  recheck: "读取期间本机记录已变化，旧预览已丢弃。",
  offline: "Hub 暂不可用，远端时效未知。",
  restricted: "当前设备无对应的项目读取权限。",
  unsupported: "当前 CLI 不支持交接预览。",
  client: "请核对本机 CLI 版本。",
  budget: "必需内容超出限额，已停止生成预览。",
};
const states: Record<string, string> = {
  in_progress: "进行中",
  blocked: "已阻塞",
  backlog: "待规划",
  todo: "待办",
  done: "已完成",
  cancelled: "已取消",
};
let generation = 0;
const note = ref(""),
  copying = ref(false);
const toolNames: Record<string, string> = {
  codex: "Codex",
  dsh: "DSH",
  agy: "Antigravity CLI",
  claude: "Claude Code",
  gemini: "Gemini CLI",
  opencode: "OpenCode",
};
const receipts: Record<string, string> = {
  requested: "已请求接续，等待确认。",
  target: "已确认原目标，接收待核。",
  received: "原目标已保存票据指针。",
  unknown: "接收结果未知，请勿重发。",
};
async function copy() {
  const row = view.value?.local,
    seq = generation;
  if (!row || copying.value || !pointer(row.pointer)) return;
  copying.value = true;
  note.value = "";
  try {
    const next = await invoke<Context>("task_context", {
      cursor: props.cursor,
      remote: false,
    });
    if (seq !== generation) return;
    const now = next.payload.local;
    if (
      now.execution !== row.execution ||
      now.epoch !== row.epoch ||
      now.state !== row.state ||
      pointer(now.pointer) !== pointer(row.pointer) ||
      now.request !== row.request ||
      now.review?.category !== row.review?.category ||
      now.handoff?.status !== row.handoff?.status ||
      !(now.manual_pointer ?? ["observed", "pending"].includes(now.state))
    )
      throw Error();
    await navigator.clipboard.writeText(pointer(now.pointer));
    if (seq !== generation) return;
    note.value = "已复制票据指针，尚未确认接收。";
    animate(
      {
        event_id: crypto.randomUUID(),
        type: "handoff",
        target_ref: now.execution,
        status: "copied",
        expires_at: Date.now() + 6000,
      },
      now.execution,
    );
  } catch {
    if (seq === generation) note.value = "未能确认复制，请重新核对。";
  } finally {
    if (seq === generation) {
      copying.value = false;
      void restoreFocus(() => copyButton.value);
    }
  }
}
function reset() {
  note.value = "";
  copying.value = false;
  generation++;
  view.value = undefined;
  busy.value = false;
  failed.value = false;
}
async function load(remote = false, fromButton = false) {
  if (busy.value) return;
  reset();
  busy.value = true;
  const seq = generation;
  try {
    const reply = await invoke<Context>("task_context", {
      cursor: props.cursor,
      remote,
    });
    if (seq === generation) {
      const actual = reply.payload.local;
      if (
        props.expected &&
        (props.expected.request !== actual.request ||
          props.expected.epoch !== actual.epoch ||
          props.expected.review?.category !== actual.review?.category ||
          props.expected.review?.receipt !== actual.review?.receipt ||
          props.expected.review?.last_at !== actual.review?.last_at ||
          props.phase !== actual.phase ||
          props.pending !== actual.pending.length)
      )
        throw Error();
      view.value = reply.payload;
      const row = reply.payload.local;
      if (row.handoff) animate(row.handoff, row.execution);
    }
  } catch {
    if (seq === generation) failed.value = true;
  } finally {
    if (seq === generation) {
      busy.value = false;
      if (fromButton)
        void restoreFocus(() => remote && checkHub.value ? checkHub.value : reread.value);
    }
  }
}
function toggle() {
  open.value = !open.value;
  if (open.value) void load();
  else reset();
}
watch(
  () => [props.cursor.join("-"), props.phase, props.pending].join("/"),
  () => {
    reset();
    if (open.value) void load();
  },
);
watch(hubConfigured, reset);
onBeforeUnmount(reset);
</script>
<template>
  <div class="execution-context">
    <button class="wu-link" :aria-expanded="open" @click="toggle">
      {{ tr("核对本机执行记录") }}
    </button>
    <div v-if="open" role="status">
      <p v-if="busy">{{ tr("正在核对执行记录…") }}</p>
      <p v-else-if="failed">{{ tr("无法验证记录，请刷新任务列表。") }}</p>
      <template v-else-if="view">
        <p>
          {{
            tr(
              "本机 · 第 {0} 代 · {1} · {2}",
              view.local.epoch,
              tr(labels[view.local.phase] || "状态待核实"),
              new Date(view.local.last_at * 1000).toLocaleString(language()),
            )
          }}
        </p>
        <p>{{ tr(local[view.local.state]) }}</p>
        <p v-if="view.local.pending.length">
          {{ tr("待补报序号 {0}", view.local.pending.join(", ")) }}
        </p>
        <p v-if="view.local.result_recorded">
          {{ tr("已记录结果，验收需单独核对。") }}
        </p>
        <p v-if="view.local.handoff">
          {{
            tr(
              receipts[view.local.handoff.status] || "接收结果未知，请勿重发。",
            )
          }}
        </p>
        <details
          v-if="
            pointer(view.local.pointer) &&
            (view.local.manual_pointer ??
              ['observed', 'pending'].includes(view.local.state))
          "
        >
          <summary>{{ tr("手动交接") }}</summary>
          <p>{{ tr("已生成预览。接收方需按自己的权限重新读取原票。") }}</p>
          <code>{{ pointer(view.local.pointer) }}</code>
          <p>
            <button ref="copyButton" class="wu-link" :disabled="copying" @click="copy">
              {{ tr("复制票据指针") }}
            </button>
          </p>
          <p v-if="note">{{ tr(note) }}</p>
          <ul>
            <li v-for="a in view.local.adapters" :key="a.tool">
              {{ toolNames[a.tool] }} {{ a.reviewed_version }} ·
              {{
                tr(
                  a.result === "connected_only"
                    ? "仅已绑定且版本通过核验的原生连接支持接续。"
                    : "仅手动交接",
                )
              }}
            </li>
          </ul>
        </details>
        <ProjectBrief v-if="hubConfigured && view.local.pointer && !['offline', 'unknown', 'revoked'].includes(view.remote.status)" :project="view.local.pointer.project_id" :ticket="view.local.pointer.ticket_id" :route="view.local.execution" />
        <p v-if="view.local.delivery">
          {{
            tr(
              view.local.delivery.phase === "removed"
                ? "工作树已清理，原路径已失效。请从原票恢复。"
                : "清理结果待核，请勿使用原路径。",
            )
          }}
          <span v-if="view.local.delivery.merged">{{
            tr("合入提交 {0}", view.local.delivery.merged)
          }}</span>
        </p>
        <p v-if="hubConfigured">
          <template v-if="!['offline', 'unknown'].includes(view.remote.status)">Hub · </template>
          {{ tr(hub[view.remote.status] || "无法验证预览，远端时效未知。") }}
        </p>
        <p v-if="hubConfigured && view.remote.state">
          {{
            tr(
              "版本 {0} · {1} · 缺失 {2} · 冲突 {3} · 省略 {4}",
              view.remote.revision,
              tr(states[view.remote.state]),
              view.remote.missing,
              view.remote.conflicts,
              view.remote.omitted,
            )
          }}
        </p>
        <button
          v-if="hubConfigured && ['pending', 'observed'].includes(view.local.state)"
          class="wu-link"
          ref="checkHub"
          @click="load(true, true)"
        >
          {{ tr("只读核对 Hub 进展") }}
        </button>
      </template>
      <button v-if="!busy" ref="reread" class="wu-link" @click="load(false, true)">
        {{ tr("重读本机记录") }}
      </button>
    </div>
  </div>
</template>
<style scoped>
.execution-context {
  overflow-wrap: anywhere;
}
.execution-context > [role="status"] {
  margin-top: 6px;
  padding: 8px 12px;
  border-left: 3px solid var(--wu-divider);
  font-size: 14px;
}
.execution-context > [role="status"] > button {
  display: inline-flex;
  margin-right: 4px;
  white-space: normal;
  text-align: left;
}
.execution-context p {
  margin-block: 5px;
}
</style>
