<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { ref, onBeforeUnmount } from "vue";
import {shortcut,problem,register} from "./quickKey";
const [prefix,letter]=(shortcut.value||"Alt+W").split(/\+(?=[A-Z]$)/);
const modifier=ref(prefix),key=ref(letter);
import { tr } from "./messages";
import { restoreFocus } from "./focus";
import { maxArchive, unpack } from "../../../waza/src/archive.ts";

const enabled = ref(localStorage.getItem("waza.disabled") !== "yes");
const muted = ref(localStorage.getItem("waza.muted") !== "no");
const origin = ref("deck"),
  pick = ref(false),
  busy = ref(false);
const file = ref<File>(),
  input = ref<HTMLInputElement>();
const note = ref("");
const playButton = ref<HTMLButtonElement>();
const stopButton = ref<HTMLButtonElement>();
function restoreBuiltIn() {
  file.value = undefined;
  note.value = "";
  void restoreFocus(() => playButton.value);
}
let generation = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
function stop() {
  const returnToPlay = document.activeElement === stopButton.value;
  generation++;
  clearTimeout(timer);
  if (busy.value) {
    note.value = "已停止播放。";
    void invoke("waza_stop").catch(() => {});
  }
  busy.value = false;
  if (returnToPlay) void restoreFocus(() => playButton.value);
}
onBeforeUnmount(stop);
function save() {
  stop();
  try {
    localStorage.setItem("waza.disabled", enabled.value ? "no" : "yes");
    localStorage.setItem("waza.muted", muted.value ? "yes" : "no");
  } catch {
    note.value = "未能保存偏好，原设置未更改。";
  }
}
function selectFile() {
  file.value = input.value?.files?.[0];
  note.value = "";
  if (input.value) input.value.value = "";
}
async function preview(click: MouseEvent) {
  if (!enabled.value || busy.value) return;
  const turn = ++generation;
  const rect = (click.currentTarget as HTMLElement).getBoundingClientRect();
  const anchor = [
    (rect.left + rect.width / 2) / innerWidth,
    (rect.top + rect.height / 2) / innerHeight,
  ];
  busy.value = true;
  void restoreFocus(() => stopButton.value);
  note.value = "";
  const current = () => turn === generation;
  try {
    if (file.value) {
      const chosen = file.value;
      if (
        !chosen.name.toLowerCase().endsWith(".waza") ||
        chosen.size > maxArchive
      )
        throw Error();
      const bytes = new Uint8Array(await chosen.arrayBuffer());
      unpack(bytes);
      if (!current()) return;
      await invoke("waza_stage", bytes);
    }
    if (!current()) return;
    if (pick.value) {
      note.value = "请在 3 秒内切换到目标窗口，并保持它在前台。";
      timer = setTimeout(() => void launch(turn, anchor), 3000);
    } else await launch(turn, anchor);
  } catch {
    if (current()) {
      busy.value = false;
      note.value = "无法读取招式包，请检查格式与大小。";
      void restoreFocus(() => playButton.value);
    }
  }
}
async function launch(turn: number, anchor: number[]) {
  if (turn !== generation) return;
  const target = pick.value ? crypto.randomUUID() : null;
  try {
    if (target) await invoke("waza_bind", { token: target });
    if (turn !== generation) return;
    note.value = "正在播放招式…";
    const bound = await invoke<boolean>("waza_fire", {
      event: {
        id: crypto.randomUUID(),
        origin: origin.value,
        issued: Date.now(),
        anchor,
        target,
        muted: muted.value,
        custom: !!file.value,
      },
    });
    if (turn === generation)
      note.value =
        target && !bound ? "未找到目标，已在本窗口播放。" : "演示结束。";
  } catch {
    if (turn === generation) {
      void invoke("waza_stop").catch(() => {});
      note.value = "未能播放，请检查目标窗口或招式包。";
    }
  } finally {
    if (turn === generation) {
      busy.value = false;
      void restoreFocus(() => playButton.value);
    }
  }
}
</script>
<template>
  <h2 class="wu-title" data-ux="waza" tabindex="-1">{{ tr("Waza 桌面特效") }}</h2>
  <div class="wu-panel waza-settings">
    <div class="wu-row quick-key">
      <strong>{{tr("全局快捷面板")}}</strong>
      <select v-model="modifier" :aria-label="tr('修饰键')"><option>Alt</option><option>Ctrl+Alt</option><option>Ctrl+Shift</option></select>
      <select v-model="key" :aria-label="tr('字母键')"><option v-for="letter in 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'" :key="letter">{{letter}}</option></select>
      <button @click="register(modifier+'+'+key)">{{shortcut?tr("更改快捷键"):tr("启用快捷键")}}</button>
      <button v-if="shortcut" @click="register('')">{{tr("停用快捷键")}}</button>
    </div>
    <p>{{shortcut||tr("快捷键已停用")}} · {{tr("也可从托盘打开 Waza。仅复制正文，由你粘贴和发送。")}}</p>
    <p v-if="problem" role="status">{{tr(problem)}}</p>
    <div class="wu-row">
      <label
        ><input v-model="enabled" type="checkbox" @change="save" />
        {{ tr("启用特效") }}</label
      >
      <label
        ><input v-model="muted" type="checkbox" @change="save" />
        {{ tr("静音") }}</label
      >
      <button ref="stopButton" v-if="busy" @click="stop">{{ tr("停止播放") }}</button>
    </div>
    <template v-if="enabled">
      <div class="wu-row">
        <label class="preview-origin"
          >{{ tr("模拟来源") }}
          <select v-model="origin" aria-describedby="preview-scope" :disabled="busy">
            <option value="hub">Hub</option>
            <option value="deck">Deck</option>
            <option value="harness">Harness</option>
          </select>
        </label>
        <label
          ><input type="checkbox" v-model="pick" :disabled="busy" />
          {{ tr("3 秒后以当前前台窗口为目标") }}</label
        >
      </div>
      <div class="wu-row">
        <input
          hidden
          ref="input"
          type="file"
          accept=".waza"
          @change="selectFile"
        />
        <button class="outline" :disabled="busy" @click="input?.click()">
          {{ tr("选择 .waza 包") }}
        </button>
        <span class="pack-name">{{ file?.name ?? tr("内置 · 苍龙出海") }}</span>
        <button
          v-if="file"
          class="outline"
          :disabled="busy"
          @click="restoreBuiltIn"
        >
          {{ tr("恢复内置") }}
        </button>
        <button ref="playButton" class="primary" :disabled="busy" @click="preview">
          {{ tr("试播招式") }}
        </button>
      </div>
      <p id="preview-scope">
        {{
          tr("只模拟来源，未连接真实会话。只获取选定窗口的位置，不发送任务。")
        }}
      </p>
    </template>
    <p v-if="note" role="status">{{ tr(note) }}</p>
  </div>
</template>
<style scoped>
.quick-key select { flex:none;width:auto;min-width:76px }
.waza-settings .wu-row {
  flex-wrap: wrap;
  gap: 12px;
}
.waza-settings label {
  display: flex;
  align-items: center;
  gap: 6px;
}
.waza-settings .preview-origin {
  flex: 0 0 auto;
  flex-wrap: wrap;
  max-width: 100%;
}
.waza-settings .preview-origin select {
  flex: none;
  width: auto;
  min-width: 9rem;
  font: inherit;
  padding-inline-end: 2rem;
  max-width: 100%;
}
.waza-settings :is(select,button):focus-visible {
  outline: 2px solid var(--wu-accent);
  outline-offset: 3px;
}
.waza-settings .pack-name {
  flex: 1 1 110px;
  min-width: 0;
  overflow-wrap: anywhere;
}
.waza-settings .primary { margin-left: auto; }
.waza-settings [role="status"] {
  padding: 8px 12px;
  border-left: 3px solid var(--wu-accent);
  background: #f6f3fc;
}
.waza-settings p {
  margin: 4px 14px 12px;
}
</style>
