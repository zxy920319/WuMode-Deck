<script setup lang="ts">
import { ref, onBeforeUnmount } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { tr } from "./messages";
export type Handoff = {
  token: string;
  source: string;
  preview?: string;
  expiry: number;
  targets: { id: string; ref?: string; request?: string; ticket?: string }[];
};
const props = defineProps<{
  entry: Handoff;
  run?: { request?: string; execution?: string; turn?: number };
}>();
const emit = defineEmits<{
  refresh: [];
  expected: [token: string];
  denied: [];
}>();
const pending = ref(false),
  message = ref(""),
  hidden = ref(false);
let mounted = true;
function reread() {
  if (mounted && !document.hidden) emit("refresh");
}
onBeforeUnmount(() => {
  mounted = false;
  window.removeEventListener("focus",reread);
});
async function decide(mode: "expected" | "copy" | "board") {
  const e = props.entry;
  if (pending.value || e.targets.length !== 1 || hidden.value) return;
  pending.value = true;
  message.value = "正在回源核对…";
  try {
    const run = props.run;
    const raw = run
      ? JSON.stringify(
          await invoke("token_meter", {
            request: {
              action: "scope_feedback",
              request: run.request,
              execution: run.execution,
              turn: run.turn,
              confirm: true,
              token: e.token,
              expiry: e.expiry,
              target: e.targets[0].id,
              mode,
            },
          }),
        )
      : await invoke<string>("decision_open", {
          mode,
          source: e.source,
          token: e.token,
          target: e.targets[0].id,
        });
    if (
      !mounted ||
      document.hidden ||
      e.token !== props.entry.token ||
      e.expiry <= Date.now() / 1000
    )
      throw Error();
    if (mode === "board") {
      if (raw !== "board") throw Error();
      message.value = "已打开原票。仅在 Hub 确认后才会发出请求。";
      window.addEventListener("focus",reread,{once:true});
      return;
    }
    const reply = JSON.parse(raw);
    if (reply.sent !== false || reply.preview !== e.preview) throw Error();
    if (mode === "copy") {
      try {
        await navigator.clipboard.writeText(tr(reply.preview));
        message.value = "已复制，未发送。";
      } catch {
        message.value = "无法写入剪贴板。请选中上方文字手动复制。未发送。";
      }
    } else if (reply.expected === true) {
      hidden.value = true;
      emit("expected", e.token);
      emit("refresh");
    } else throw Error();
  } catch {
    message.value = "操作未确认，请核对原执行和权限后再试。";
    if (mounted && props.run) emit("denied");
    emit("refresh");
  } finally {
    pending.value = false;
  }
}
</script>
<template>
  <div
    class="handoff"
    v-if="entry.preview && entry.targets.length === 1 && !hidden"
  >
    <p>{{ tr(entry.preview) }}</p>
    <button type="button" :disabled="pending" @click="decide('copy')">
      {{ tr("核对并复制") }}
    </button>
    <button type="button" :disabled="pending" @click="decide('expected')">
      {{ tr(run ? "本次认可" : "本次符合预期") }}
    </button>
    <template v-if="entry.targets[0].ticket">
      <button type="button" :disabled="pending" @click="decide('board')">
        {{ tr("到 Hub 核对暂停") }}
      </button>
      <p>
        {{
          tr(
            "本轮结束后暂停后续续跑。请在原票核对执行和回执，结果未知时先刷新。",
          )
        }}
      </p>
    </template>
    <p v-if="message" role="status">{{ tr(message) }}</p>
  </div>
</template>
<style scoped>
.handoff {
  margin: 8px 0;
  overflow-wrap: anywhere;
  line-height: 1.55;
}
p {
  margin: 4px 0;
  user-select: text;
}
button {
  margin: 3px 6px 3px 0;
  max-width: 100%;
  white-space: normal;
}
</style>
