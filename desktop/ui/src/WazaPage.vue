<script setup lang="ts">
import { ref, computed, watch, onMounted, onBeforeUnmount } from "vue";
import { invoke } from "@tauri-apps/api/core";
import {
  ArrowLeft,
  RefreshCw,
  ExternalLink,
  Download,
  Play,
} from "@lucide/vue";
import { tr } from "./messages";
import WazaPicker, { type Row } from "./WazaPicker.vue";
import { DeckButton } from "./design";
import WazaSettings from "./WazaSettings.vue";
import { unpack } from "../../../waza/src/archive";
import { decodeFrames, decodeAudio, release } from "../../../waza/src/media";
defineEmits<{ back: [] }>();
type Library = { space: string; rows: Row[]; cached: string[]; bytes: number };
type State = {
  connected: boolean;
  enabled: boolean;
  observed: boolean;
  assets: number;
  paused: boolean;
  muted: boolean;
};
const tab = ref(0),
  labels = ["我的招式", "特效与偏好", "自动播放"];
const model = ref<Library>(),
  query = ref(""),
  busy = ref(false),
  retry = ref(false),
  note = ref(""),
  message = ref("");
const pins = ref<string[]>([]),
  recent = ref<string[]>([]),
  working = ref("");
const status = ref<State>(),
  changing = ref(false),
  why = ref("");
let monitor: number | undefined;
let request = 0,
  ended = false,
  timer: number | undefined,
  cacheEpoch = 0;
function key(s: string) {
  return "waza." + model.value?.space + "." + s;
}
function ids(k: string): string[] {
  try {
    const a = JSON.parse(localStorage.getItem(key(k)) || "[]");
    return Array.isArray(a) ? a.filter((x) => typeof x === "string") : [];
  } catch {
    return [];
  }
}
function save(k: string, v: string[]) {
  try {
    localStorage.setItem(key(k), JSON.stringify(v));
  } catch {
    message.value = tr("无法保存偏好");
  }
}
function syncIds() {
  pins.value = ids("pins");
  recent.value = ids("recent");
}
function pin(row: Row) {
  const a = ids("pins");
  pins.value = a.includes(row.id)
    ? a.filter((x) => x !== row.id)
    : [row.id, ...a];
  save("pins", pins.value);
}
const rows = computed(() => {
  const rank = (r: Row) =>
    pins.value.includes(r.id)
      ? 0
      : recent.value.includes(r.id)
        ? 1 + recent.value.indexOf(r.id)
        : 100;
  return (model.value?.rows || [])
    .slice()
    .sort((a, b) => rank(a) - rank(b) || a.title.localeCompare(b.title));
});
async function load(refresh = true) {
  const token = ++request;
  if (refresh) busy.value = true;
  retry.value = false;
  note.value = "";
  try {
    const result = await invoke<Library>("waza_list", {
      query: query.value,
      refresh,
    });
    if (ended || request !== token) return;
    if (!result?.space) throw Error();
    model.value = result;
    syncIds();
  } catch {
    if (request !== token) return;
    model.value = undefined;
    note.value = tr("请在 Deck 检查 Hub 连接与工作区授权");
    retry.value = true;
  } finally {
    if (request === token) busy.value = false;
  }
}
watch(query, () => void load(busy.value || !model.value));
async function copy(row: Row) {
  if (!model.value || busy.value) return;
  try {
    await invoke("waza_copy", {
      space: model.value.space,
      id: row.id,
      version: row.version,
    });
    recent.value = [
      row.id,
      ...ids("recent").filter((id) => id !== row.id),
    ].slice(0, 20);
    save("recent", recent.value);
    message.value = tr("已复制完整正文");
  } catch (e) {
    message.value = tr(
      e === "clipboard" ? "剪贴板写入失败，请重试" : "清单已失效，请刷新",
    );
    if (e !== "clipboard") void load();
  }
}
async function media(row: Row) {
  if (!model.value || working.value) return;
  const download = !model.value.cached.includes(row.id);
  const epoch = cacheEpoch;
  working.value = row.id;
  message.value = tr(download ? "正在校验特效…" : "正在播放招式…");
  try {
    const raw = await invoke<ArrayBuffer>("waza_media", {
      id: row.id,
      space: model.value.space,
      download,
    });
    const bytes = new Uint8Array(raw);
    const asset = unpack(bytes);
    if (download) {
      const frames = await decodeFrames(asset.media);
      try {
        await decodeAudio(asset.media.sound);
      } finally {
        release(frames);
      }
      if (epoch !== cacheEpoch || ended) return;
      await invoke("waza_cache_session", bytes, {
        headers: { "x-waza-item": row.id },
      });
      message.value = tr("已缓存，可试播");
      await load(false);
    } else {
      const prefs = await invoke<{ muted: boolean; enabled: boolean }>(
        "waza_preferences",
      );
      if (ended || epoch !== cacheEpoch) return;
      if (!prefs.enabled) {
        message.value = tr("请先启用特效");
        return;
      }
      await invoke("waza_stage", bytes);
      await invoke("waza_fire", {
        event: {
          id: crypto.randomUUID(),
          origin: "deck",
          issued: Date.now(),
          anchor: null,
          target: null,
          custom: true,
          muted: prefs.muted,
        },
      });
      message.value = tr("演示结束。");
    }
  } catch {
    message.value = tr("特效不可用，请重试。仍可复制正文。");
    await load(false);
  } finally {
    working.value = "";
  }
}
async function clear() {
  cacheEpoch++;
  try {
    await invoke("waza_clear");
    message.value = tr("已清理特效缓存");
    await load(false);
  } catch {
    message.value = tr("请重试");
  }
}
async function hub() {
  try {
    await invoke("waza_hub");
  } catch {
    message.value = tr("请在 Deck 检查 Hub 连接与工作区授权");
  }
}
async function state() {
  try {
    status.value = await invoke<State>("waza_status");
  } catch {
    status.value = undefined;
  }
}
async function toggle() {
  changing.value = true;
  why.value = "";
  try {
    await invoke(status.value?.enabled ? "waza_disconnect" : "waza_connect");
    await state();
  } catch (e) {
    why.value = tr(
      e === "runtime"
        ? "未找到受支持的 Codex 桌面版本"
        : e === "disabled"
          ? "请先在特效与偏好中启用 Codex 特效"
          : e === "hooks" || e === "changed"
            ? "无法更新用户 Hook，请检查配置文件后重试"
            : "请更新 Hub 和 Client 后重试",
    );
  } finally {
    changing.value = false;
  }
}
watch(tab, () => {
  if (tab.value === 2) void state();
});
async function refresh() {
  await Promise.all([load(), state()]);
}
onMounted(() => {
  monitor = window.setInterval(() => {
    if (tab.value === 2 && !document.hidden) void state();
  }, 3000);
  void refresh();
  window.addEventListener("storage", syncIds);
  window.addEventListener("focus", state);
  timer = window.setInterval(() => {
    if (!document.hidden && !busy.value) void load();
  }, 45000);
});
onBeforeUnmount(() => {
  ended = true;
  request++;
  clearInterval(timer);
  clearInterval(monitor);
  window.removeEventListener("storage", syncIds);
  window.removeEventListener("focus", state);
  if (working.value) void invoke("waza_stop").catch(() => {});
});
</script>
<template>
  <main class="waza-page library-page" data-ux="waza" tabindex="-1">
    <header>
      <button :aria-label="tr('返回')" @click="$emit('back')">
        <ArrowLeft :size="18" />
      </button>
      <h1>Waza</h1>
      <button @click="refresh" :disabled="busy">
        <RefreshCw :size="15" />{{ tr("刷新") }}
      </button>
      <button @click="hub" :disabled="!model">
        Hub <ExternalLink :size="15" />
      </button>
    </header>
    <nav aria-label="Waza">
      <button
        v-for="(label, i) in labels"
        :key="label"
        :aria-pressed="tab === i"
        @click="tab = i"
      >
        {{ tr(label) }}
      </button>
    </nav>
    <p v-if="message" role="status">{{ message }}</p>
    <section v-if="tab === 0">
      <WazaPicker
        v-model="query"
        :rows="rows"
        :pins="pins"
        :recent="recent"
        :busy="busy"
        :retry="retry"
        :note="note"
        @retry="refresh"
        @cancel="query ? (query = '') : $emit('back')"
        @select="copy"
        @pin="pin"
      >
        <template #actions="{ row }"
          ><button
            v-if="row.effect"
            class="media"
            :disabled="!!working"
            @click="media(row)"
            :aria-label="
              tr(model?.cached.includes(row.id) ? '试播招式' : '缓存特效') +
              ' ' +
              row.title
            "
          >
            <Play v-if="model?.cached.includes(row.id)" :size="15" /><Download
              v-else
              :size="15"
            />{{ tr(model?.cached.includes(row.id) ? "试播" : "缓存") }}
          </button></template
        >
      </WazaPicker>
      <div class="summary">
        <span
          >{{ tr("本机特效") }} · {{ model?.cached.length || 0 }} ·
          {{ ((model?.bytes || 0) / 1048576).toFixed(2) }} MiB / 96 MiB</span
        ><button :disabled="!model?.bytes || !!working" @click="clear">
          {{ tr("清理缓存") }}
        </button>
      </div>
      <p>{{ tr("点击招式复制正文。特效按需缓存，退出后清除。") }}</p>
    </section>
    <section v-else-if="tab === 1"><WazaSettings managed /></section>
    <section v-else class="connection">
      <h2>Codex · {{ tr("桌面") }}</h2>
      <p>
        {{
          tr(
            "在 Codex 桌面发送招式时播放特效。换对话、切项目或重启后自动恢复。",
          )
        }}
      </p>
      <p role="status">
        {{
          tr(
            !status
              ? "请重试"
              : status.paused
                ? "已暂停"
                : !status.enabled
                  ? "仅复制"
                  : !status.connected
                    ? "正在恢复接收器"
                    : !status.assets
                      ? "暂无可播放的本机特效"
                      : !status.observed
                        ? "接收器已就绪，等待首次发送"
                        : "已收到提交",
          )
        }}
        · {{ tr(status?.muted ? "静音" : "音效按本机设置播放") }}
      </p>
      <p v-if="!status?.enabled">
        {{
          tr(
            "启用后会在本机 Codex 用户配置中加入异步 Hook，适用于所有项目。提交正文只在本机匹配。",
          )
        }}
      </p>
      <p v-if="status?.enabled && !status.observed">
        {{
          tr(
            "首次使用时在 Codex 的 /hooks 中信任 Waza 命令。已信任可直接发送。",
          )
        }}
      </p>
      <p v-if="why" role="alert">{{ why }}</p>
      <DeckButton
        :kind="status?.enabled ? 'secondary' : 'primary'"
        :disabled="!status || (!status.enabled && status.paused)"
        :busy="changing"
        @click="toggle"
      >
        {{
          tr(
            changing
              ? "处理中"
              : status?.enabled
                ? "关闭自动播放"
                : "启用自动播放",
          )
        }}
      </DeckButton>
      <h2>{{ tr("其他来源") }}</h2>
      <p>Codex CLI · Cursor · DeepSeek Harness · Antigravity · CodeBuddy</p>
      <p>{{ tr("未验证提交与窗口归属，仅支持复制。") }}</p>
    </section>
  </main>
</template>
<style scoped>
.waza-page {
  box-sizing: border-box;
  min-width: 0;
  width: 100%;
  max-width: 980px;
  margin: 0 auto;
  padding: clamp(12px, 3vw, 32px);
  color: var(--wu-ink);
  font-family: var(--deck-font);
  overflow: auto;
}
header,
nav,
.summary,
button {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
h1 {
  font-size: 25px;
  margin: 0 auto 0 2px;
}
h2 {
  font-size: 17px;
}
nav {
  margin: 18px 0 16px;
  border-bottom: 1px solid var(--wu-divider);
  gap: 14px;
}
nav button {
  background: none;
  border: none;
  padding: 9px 0;
  border-radius: 0;
  color: var(--wu-muted);
  border-bottom: 2px solid transparent;
}
nav button[aria-pressed="true"] {
  color: var(--wu-accent);
  border-color: currentColor;
  font-weight: 600;
}
.waza-picker {
  max-width: none;
  height: clamp(275px, calc(100dvh - 316px), 530px);
  border-radius: var(--wu-control);
}
.summary {
  justify-content: space-between;
  margin-top: 12px;
}
p,
.summary {
  color: var(--wu-muted);
  font-size: 13px;
  line-height: 1.55;
}
p[role="status"] {
  color: var(--wu-accent);
}
.media {
  font-size: 13px;
  white-space: nowrap;
  gap: 4px;
  padding: 6px;
}
.connection {
  max-width: 700px;
}
.connection label {
  display: grid;
  gap: 5px;
  margin: 14px 0;
}
input,
pre {
  box-sizing: border-box;
  width: 100%;
  min-width: 0;
}
pre {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  background: var(--deck-paper);
  font-size: 13px;
  padding: 12px;
  border: 1px solid var(--wu-divider);
}
.waza-page > section:not(.connection) {
  background: none;
  border: 0;
  padding: 0;
  box-shadow: none;
  margin: 0;
}
.waza-page .waza-picker {
  padding: 0;
  box-sizing: border-box;
  box-shadow: none;
}
.waza-page :deep(.waza-picker strong) {
  font-size: 15px;
  line-height: 1.45;
}
.waza-page :deep(.waza-picker header) {
  padding: 6px 12px;
  min-height: 0;
  margin: 0;
}
.waza-page :deep(.waza-picker footer) {
  padding: 6px 12px;
  min-height: 0;
  margin: 0;
}
.waza-page :deep(.waza-picker header input) {
  height: 34px;
  min-height: 0;
  border: none;
  box-shadow: none;
  outline: none;
}
.waza-page :deep(.waza-picker .pick) {
  padding: 8px 10px;
}
@media (max-height: 570px) {
  .waza-page {
    padding: 10px 18px;
  }
  nav {
    margin: 6px 0;
  }
  .waza-page :deep(.waza-picker footer) {
    display: none;
  }
  .waza-page .waza-picker {
    height: clamp(204px, calc(100dvh - 240px), 340px);
  }
  .summary {
    margin-top: 5px;
  }
  p {
    margin: 6px 0;
  }
}
</style>
