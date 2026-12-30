<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { ref, onMounted, onUnmounted, nextTick } from "vue";
import { tr } from "./messages";

const props = defineProps<{ epoch: number }>();
defineEmits<{ back: []; cancel: [] }>();
const state = ref(0),
  code = ref(""),
  origin = ref(""),
  failed = ref(false);
const input = ref<HTMLInputElement>(),
  back = ref<HTMLButtonElement>();
let timer: number | undefined,
  turn = 0;
async function update(action: "status" | "start" | "stop") {
  const id = ++turn;
  clearTimeout(timer);
  failed.value = false;
  try {
    const [status, secret, host] = await invoke<[number, string, string]>(
      "waza_pair",
      { action, epoch: props.epoch },
    );
    if (id !== turn) return;
    state.value = status;
    if (status !== 1) code.value = "";
    if (secret) {
      code.value = secret;
      origin.value = host;
      await nextTick();
      input.value?.select();
    }
    if (status && id === turn)
      timer = window.setTimeout(() => update("status"), 1000);
  } catch {
    if (id === turn) {
      code.value = "";
      failed.value = true;
    }
  }
}
onMounted(() => {
  back.value?.focus();
  void update("status");
});
onUnmounted(() => {
  turn++;
  clearTimeout(timer);
  code.value = "";
});
</script>
<template>
  <section @keydown.esc.prevent="$emit('cancel')">
    <header>
      <strong>{{ tr("Hub 配对") }}</strong>
      <button ref="back" @click="$emit('back')">{{ tr("返回") }}</button>
    </header>
    <p>{{ tr("配对后 10 分钟内，网页复制会向本机登记招式编号和版本。") }}</p>
    <p v-if="failed" role="alert">
      {{ tr("请检查工作区授权和本机端口后重试") }}
    </p>
    <strong v-else-if="state" role="status">{{
      state === 2 ? tr("已配对") : tr("等待 Hub 确认")
    }}</strong>
    <template v-if="code">
      <small
        >{{ origin }}<br />{{
          tr("仅在此电脑的 Hub 招式页输入。不要分享配对码。")
        }}</small
      >
      <input
        ref="input"
        type="text"
        spellcheck="false"
        :aria-label="tr('一次性配对码')"
        readonly
        autocomplete="off"
        :value="code"
        @click="input?.select()"
      />
      <small>{{ tr("60 秒内按 Ctrl+C 复制，按 Esc 返回。") }}</small>
    </template>
    <footer>
      <button v-if="state" @click="update('stop')">{{ tr("停止配对") }}</button>
      <button v-else @click="update('start')">
        {{ tr("生成一次性配对码") }}
      </button>
    </footer>
  </section>
</template>
<style scoped>
section {
  display: flex;
  flex-direction: column;
  gap: 12px;
  box-sizing: border-box;
  background: var(--deck-paper);
  color: var(--wu-ink);
  padding: 22px;
  overflow: auto;
  height: 100dvh;
  font: 15px/1.5 var(--deck-font);
}
header {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
footer {
  margin-top: auto;
}
p {
  margin: 0;
}
small {
  color: var(--wu-muted);
  overflow-wrap: anywhere;
}
button,
input {
  background: var(--deck-canvas);
  padding: 8px 12px;
  border-radius: var(--wu-control);
  border: 1px solid var(--wu-divider);
  color: inherit;
  font: inherit;
}
button {
  cursor: pointer;
  color: var(--wu-accent);
}
button:hover {
  background: var(--deck-selected);
}
:focus-visible {
  outline: 2px solid var(--deck-focus);
}
</style>
