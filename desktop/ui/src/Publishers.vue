<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import { ref, computed, onBeforeUnmount } from "vue";
import { invoke } from "@tauri-apps/api/core";
type Feed = {
  publisher: string;
  at: number | null;
  entries: { id: string; pipeline_tag: string; createdAt: string }[];
  unavailable: boolean;
};
const confirmRefresh = ref(false);
const t = (zh: string, en: string) => language() === "en-US" ? en : zh;
const feeds = ref<Feed[]>([]),
  busy = ref(false),
  info = ref(""),
  query = ref("");
const matches = computed(() =>
  feeds.value
    .flatMap((f) => f.entries)
    .filter((m) =>
      m.id.toLowerCase().includes(query.value.trim().toLowerCase()),
    ),
);
let turn = 0;
async function load(online: boolean) {
  if (busy.value) return;
  const id = ++turn;
  busy.value = true;
  info.value = "";
  try {
    const result = await invoke<Feed[] | null>("model_publishers", { online });
    if (turn !== id) return;
    if (result === null) {
      info.value = "已取消更新。";
      return;
    }
    feeds.value = result;
    if (result.some((f) => f.unavailable))
      info.value = "部分来源不可用，保留上次有效记录。";
    else if (!result.some((f) => f.entries.length))
      info.value = "本机暂无公开目录。";
  } catch {
    if (turn === id) info.value = "未能确认目录状态，已有结果仍可查看。";
  } finally {
    busy.value = false;
  }
}
onBeforeUnmount(() => ++turn);
</script>
<template>
  <p>{{ tr(' 从 Hugging Face 读取公开目录，每家最多 80 条。缓存保留 24 小时。 ') }}</p>
  <button data-cache class="outline" :disabled="busy" @click="load(false)">{{ tr(' 读取本机缓存 ') }}</button>
  <button
    data-refresh-publishers
    class="outline"
    :disabled="busy || confirmRefresh"
    @click="confirmRefresh = true"
  >{{ tr(' 更新公开目录 ') }}</button>
  <div v-if="confirmRefresh" role="group" data-publisher-confirm>
    <p>{{ t('允许访问 Hugging Face 更新公开发布者目录？不会上传本机文件、工作流或搜索词。', 'Contact Hugging Face to update the public catalog? Local files, workflows and searches stay here.') }}</p>
    <button class="primary" @click="confirmRefresh = false; load(true)">{{ t('确认联网更新', 'Update online') }}</button>
    <button class="outline" @click="confirmRefresh = false">{{ tr('取消') }}</button>
  </div>
  <p v-if="busy || info" role="status">{{ busy ? tr('正在核对…') : displayMessage(info) }}</p>
  <p v-for="feed in feeds" :key="feed.publisher">
    {{ tr('{0} · {1} 条 · {2} {3}', feed.publisher, feed.entries.length, feed.at ? new Date(feed.at * 1000).toLocaleString(language()) : tr('无缓存'), feed.unavailable ? tr('上次更新未成功') : "") }}
  </p>
  <template v-if="feeds.length">
    <input
      type="search"
      :aria-label="tr('搜索公开模型')"
      :placeholder="tr('按发布者或模型名称筛选')"
      v-model="query"
    />
    <span> {{ tr('{0} 条', matches.length) }}</span>
    <ul>
      <li v-for="entry in matches" :key="entry.id">
        {{ entry.id }} · {{ entry.pipeline_tag || tr('未分类') }} ·
        {{ entry.createdAt || tr('日期未知') }}
      </li>
    </ul>
  </template>
</template>
<style scoped>
ul {
  overflow: auto;
  max-height: 300px;
}
input {
  width: 240px;
  max-width: 100%;
  padding: 8px;
}
button {
  margin: 4px;
}
</style>
