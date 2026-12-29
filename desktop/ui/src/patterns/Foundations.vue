<script setup lang="ts">
import { ref, onUnmounted } from "vue";
import {
  DeckButton as Btn,
  DeckNotice,
  DeckDialog,
  DeckChoice,
} from "../design";
import { Plus } from "@lucide/vue";
import type { Page } from "./gallery";
defineProps<{ page: Page }>();
const details = ref(false);
const colors = [
  ["主操作", "wu-accent"],
  ["导航背景", "deck-rail"],
  ["正文", "wu-ink"],
  ["辅助文字", "wu-muted"],
  ["完成", "deck-success"],
  ["提醒", "deck-warning"],
  ["危险", "deck-danger"],
  ["当前选择", "deck-selected"],
];
const css = (key: string) =>
  getComputedStyle(document.documentElement)
    .getPropertyValue("--" + key)
    .trim();
const filter = ref(0),
  dialog = ref(false),
  busy = ref(false),
  result = ref("");
let timer: number;
function save() {
  busy.value = true;
  timer = window.setTimeout(() => {
    busy.value = false;
    result.value = "已保存示例。";
  }, 900);
}
onUnmounted(() => clearTimeout(timer));
</script>
<template>
  <div v-if="page === 'tokens'" class="paper pad stack">
    <h2>语义颜色</h2>
    <div class="swatches">
      <div v-for="[label, key] of colors" :key="key">
        <i :style="{ background: css(key) }"></i>
        <div>
          <strong>{{ label }}</strong
          ><code>{{ css(key) }}</code>
        </div>
      </div>
    </div>
    <hr />
    <h2>文字层级</h2>
    <div class="rows">
      <div class="line">
        <strong class="display">工作台</strong><small>页面标题 · 26 px</small>
      </div>
      <div class="line">
        <h2>最近项目</h2>
        <small>区块标题 · 18 px</small>
      </div>
      <div class="line">
        <p>继续上次任务</p>
        <small>正文与导航 · 14 px</small>
      </div>
      <div class="line">
        <small>上次核对 · 14:32</small><small>辅助文字 · 13 px</small>
      </div>
    </div>
    <hr />
    <h2>间距与圆角</h2>
    <div class="flow">
      <span
        v-for="k of ['xs', 'sm', 'md', 'lg', 'xl']"
        :key="k"
        class="space-sample"
        ><i :style="{ width: css('deck-space-' + k) }"></i
        >{{ css("deck-space-" + k) }}</span
      >
    </div>
    <p>导航 8 px　按钮 9 px　工作面 12 px</p>
  </div>
  <div v-else class="paper pad stack">
    <h2>操作层级</h2>
    <div class="flow">
      <Btn kind="primary" @click="save" :busy="busy">{{
        busy ? "正在保存" : "保存示例"
      }}</Btn
      ><Btn @click="dialog = true">打开对话框</Btn
      ><Btn kind="quiet" @click="result = '已添加示例。'"><Plus />添加</Btn
      ><Btn disabled>暂不可用</Btn>
    </div>
    <DeckNotice v-if="result" tone="success">{{ result }}</DeckNotice>
    <hr />
    <h2>范围选择</h2>
    <div>
      <DeckChoice
        label="时间范围"
        :options="['今天', '近 7 天', '近 30 天']"
        v-model="filter"
      />
    </div>
    <p role="status">已完成 {{ [3, 36, 128][filter] }} 个任务</p>
    <hr />
    <h2>就地反馈</h2>
    <DeckNotice>已保存地址，还未测试连接。</DeckNotice>
    <DeckNotice tone="success">文件已恢复到原目录。</DeckNotice>
    <DeckNotice tone="warning">Hub 已离线，正在显示本机记录。</DeckNotice>
    <DeckNotice tone="error"
      >目录被占用，未能移除。请关闭占用它的程序后重试。</DeckNotice
    >
    <DeckDialog v-if="dialog" title="示例对话框" @dismiss="dialog = false">
      <p>按 Esc 或点击关闭，焦点将返回打开按钮。</p>
      <Btn @click="details = true">查看详细说明</Btn>
      <DeckDialog v-if="details" title="详细说明" @dismiss="details = false">
        <p>按 Esc 回到示例对话框。再次按 Esc 回到交互组件。</p>
        <template #actions><Btn data-initial @click="details = false">返回</Btn></template>
      </DeckDialog>
      <template #actions
        ><Btn data-initial @click="dialog = false">关闭</Btn></template
      >
    </DeckDialog>
  </div>
</template>
