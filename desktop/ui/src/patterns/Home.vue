<script setup lang="ts">
import { ref } from "vue";
import {
  FolderGit2,
  ArrowRight,
  ChevronRight,
  FolderPlus,
  GitBranch,
  Play,
  FolderOpen,
  Clock3,
  ShieldCheck,
  Check,
  ChartNoAxesColumn,
  FolderSearch,
} from "@lucide/vue";
import { DeckButton as Btn, DeckDialog, DeckEmpty } from "../design";
import { projects, path, type Page } from "./gallery";
const props = defineProps<{ mode: number }>();
const emit = defineEmits<{ go: [p: Page]; resume: []; setup: [] }>();
const selected = defineModel<number>("selected", { required: true }),
  accepted = defineModel<boolean>("accepted", { required: true });
const review = ref(false);
const days = [3, 6, 4, 8, 5, 7, 3];
function open(i: number) {
  selected.value = i;
  emit("go", "list");
}
function resume() {
  selected.value = 0;
  emit("resume");
}
</script>
<template>
  <template v-if="props.mode === 0">
    <DeckEmpty
      class="paper"
      title="从常用目录开始"
      detail="先选磁盘，查看空间分布，再把常用目录留在本机。"
    >
      <template #icon><FolderPlus /></template>
      <Btn kind="primary" @click="emit('go', 'files')"><FolderSearch />磁盘扫描</Btn>
      <Btn kind="quiet" @click="emit('setup')"><FolderPlus />登记本机项目</Btn>
    </DeckEmpty>
  </template>
  <template v-else>
    <div class="flow">
      <Btn kind="quiet" @click="emit('go','files')"><FolderSearch />磁盘扫描</Btn>
      <Btn kind="quiet" @click="emit('go','files')"><FolderOpen />常用目录</Btn>
    </div>
    <div class="paper overview">
      <section class="focus-block">
        <div class="eyebrow">
          <template v-if="mode === 2"
            ><ShieldCheck />{{
              accepted ? "已处理" : "需要你处理 · 1"
            }}</template
          ><template v-else
            ><Clock3 />{{
              projects[0].status === "已暂停"
                ? "继续上次工作"
                : "最近任务 · " + projects[0].status
            }}</template
          >
        </div>
        <h2>
          {{
            mode === 2
              ? accepted
                ? "已批准本次检查"
                : "允许读取项目变更？"
              : projects[0].task
          }}
        </h2>
        <div class="flow muted">
          <span>{{ projects[0].name }}</span
          ><span class="branch"><GitBranch />{{ projects[0].branch }}</span>
        </div>
        <div class="flow">
          <Btn
            v-if="mode === 2 && !accepted"
            kind="primary"
            @click="review = true"
            >查看请求<ArrowRight
          /></Btn>
          <Btn v-else kind="primary" @click="resume"
            ><Play />{{
              projects[0].status === "已暂停" ? "继续任务" : "查看任务"
            }}</Btn
          >
          <Btn kind="quiet" @click="open(0)">项目详情<ChevronRight /></Btn>
        </div>
      </section>
      <section class="activity" aria-label="近七天完成的任务">
        <div class="between">
          <h3>近 7 天活动</h3>
          <ChartNoAxesColumn />
        </div>
        <p>
          <strong>{{ days.reduce((a, b) => a + b) }}</strong> 个任务已完成
        </p>
        <div class="plot">
          <div
            v-for="(n, i) of days"
            :key="i"
            :title="'周' + '一二三四五六日'[i] + '完成 ' + n + ' 项任务'"
          >
            <span :style="{ height: n * 6 + 'px' }"></span
            ><small>{{ "一二三四五六日"[i] }}</small
            ><span class="sr">{{ n }} 项</span>
          </div>
        </div>
      </section>
    </div>
    <div class="between section-head">
      <h2>最近项目</h2>
      <Btn kind="quiet" @click="emit('setup')"><FolderPlus />登记项目</Btn>
    </div>
    <div class="paper rows">
      <button
        v-for="(p, i) of projects"
        :key="p.dir"
        class="project"
        @click="open(i)"
      >
        <span class="project-symbol" :class="p.color"
          ><FolderGit2 v-if="i < 2" /><FolderOpen v-else
        /></span>
        <span class="project-name"
          ><strong>{{ p.name }}</strong
          ><small>{{ path(p.dir) }}</small></span
        >
        <span class="project-status"
          ><i
            :class="{
              done: p.status === '已完成',
              wait: p.status === '已暂停',
            }"
          ></i
          >{{ p.status }}</span
        >
        <span class="when">{{ p.time }}</span><ChevronRight />
      </button>
    </div>
    <DeckDialog
      v-if="review"
      title="允许读取项目变更？"
      @dismiss="review = false"
    >
      <div class="stack">
        <p>Hub 请求本机检查 Atlas 客户端的变更清单。</p>
        <p>仅本次可读取文件名和变更类型。不会读取文件正文，也不会写入项目。</p>
        <p class="muted">此请求为示例，不会授予实际权限。</p>
      </div>
      <template #actions
        ><Btn data-initial @click="review = false">取消</Btn
        ><Btn
          kind="primary"
          @click="
            accepted = true;
            review = false;
          "
          ><Check />允许一次</Btn
        ></template
      >
    </DeckDialog>
  </template>
</template>
