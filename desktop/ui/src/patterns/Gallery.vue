<script setup lang="ts">
import { ref, computed, watch, nextTick, onMounted, onUnmounted } from "vue";
import {
  PanelLeft,
  ChevronRight,
  BookOpen,
  RotateCcw,
  Monitor,
  Menu,
  X,
} from "@lucide/vue";
import { DeckButton as Btn, DeckDialog, DeckChoice } from "../design";
import { pages, resetProjects, type Page } from "./gallery";
import Quick from "./Quick.vue";
import Home from "./Home.vue";
import Browse from "./Browse.vue";
import Forms from "./Forms.vue";
import Feedback from "./Feedback.vue";
import Foundations from "./Foundations.vue";
import logo from "../logo.svg";
const read = () =>
  pages.find((p) => p[0] === location.hash.slice(1))?.[0] ?? "home";
const page = ref<Page>(read()),
  active = computed(() => pages.find((p) => p[0] === page.value)!);
const panel = ref<HTMLElement>(),
  rail = ref<HTMLElement>(),
  menu = ref<HTMLButtonElement>();
const compact = ref(false),
  navOpen = ref(false),
  guide = ref(false),
  reset = ref(false),
  version = ref(0);
const mode = ref(1),
  selected = ref(0),
  accepted = ref(false);
const task = ref<InstanceType<typeof Feedback>>();
const form = ref<InstanceType<typeof Forms>>();
function closeMenu() {
  navOpen.value = false;
  menu.value?.focus();
}
function navigate(key: Page) {
  navOpen.value = false;
  if (page.value !== key) location.hash = key;
  else focusPage();
}
function focusPage() {
  nextTick(() => {
    panel.value?.scrollTo(0, 0);
    panel.value?.querySelector("h1")?.focus({ preventScroll: true });
  });
}
function sync() {
  page.value = read();
  guide.value = false;
  reset.value = false;
  navOpen.value = false;
  focusPage();
}
function restart() {
  reset.value = false;
  resetProjects();
  version.value++;
  mode.value = 1;
  selected.value = 0;
  accepted.value = false;
  focusPage();
}
function toggle() {
  if (matchMedia("(max-width:760px)").matches) {
    navOpen.value = !navOpen.value;
    nextTick(() =>
      rail.value?.querySelector<HTMLElement>("[aria-current]")?.focus(),
    );
  } else compact.value = !compact.value;
}
function run() {
  task.value?.resume();
  navigate("progress");
}
function setup() {
  form.value?.begin();
  navigate("setup");
}
function resize() {
  if (innerWidth > 760) navOpen.value = false;
}
watch(
  page,
  () => {
    document.title = active.value[1] + " · Deck 交互范例";
  },
  { immediate: true },
);
onMounted(() => {
  window.addEventListener("hashchange", sync);
  window.addEventListener("resize", resize);
});
onUnmounted(() => {
  window.removeEventListener("hashchange", sync);
  window.removeEventListener("resize", resize);
});
</script>
<template>
  <div
    class="gallery dk-surface"
    :class="{ compact, navOpen }"
    @keydown.esc="navOpen && closeMenu()"
  >
    <div v-if="navOpen" class="scrim" @click="closeMenu"></div>
    <nav ref="rail" aria-label="范例导航">
      <div class="brand">
        <img :src="logo" alt="" /><span>WuMode <b>Deck</b></span
        ><button v-if="navOpen" aria-label="关闭导航" @click="closeMenu">
          <X />
        </button>
      </div>
      <template v-for="(p, i) in pages" :key="p[0]">
        <h2 v-if="i === 0 || i === 8">
          {{ i === 0 ? "页面范例" : "设计系统" }}
        </h2>
        <a
          :href="'#' + p[0]"
          :title="p[1]"
          :aria-label="p[1]"
          :aria-current="page === p[0] ? 'page' : undefined"
          @click.prevent="navigate(p[0])"
          ><component :is="p[2]" /><span>{{ p[1] }}</span></a
        >
      </template>
      <div class="foot">
        <Monitor /><span>本地预览<small>仅使用示例数据</small></span>
      </div>
    </nav>
    <div class="stage" :inert="navOpen">
      <header class="bar">
        <button ref="menu" class="icon" aria-label="切换导航" @click="toggle">
          <Menu class="narrow-only" /><PanelLeft class="wide-only" />
        </button>
        <span class="crumb">{{
          pages.indexOf(active) < 8 ? "页面范例" : "设计系统"
        }}</span><ChevronRight class="crumb" /><strong>{{ active[1] }}</strong>
        <div class="push"></div>
        <button
          class="icon"
          title="重置全部示例"
          aria-label="重置全部示例"
          @click="reset = true"
        >
          <RotateCcw />
        </button>
        <button class="guide" @click="guide = true">
          <BookOpen />范例说明
        </button>
      </header>
      <main ref="panel">
        <div class="sheet" :key="version">
          <div class="page-title">
            <h1 tabindex="-1">{{ active[1] }}</h1>
            <DeckChoice
              v-if="page === 'home'"
              v-model="mode"
              label="工作台场景"
              :options="['首次使用', '本机工作', '已连接 Hub']"
            />
          </div>
          <Quick v-if="page === 'quick'" />
          <Home
            v-if="page === 'home'"
            :mode="mode"
            v-model:selected="selected"
            v-model:accepted="accepted"
            @go="navigate"
            @resume="run"
            @setup="setup"
          />
          <Browse
            v-show="page === 'list' || page === 'files'"
            :page="page"
            v-model:selected="selected"
            @resume="run"
            @setup="setup"
          />
          <Forms
            ref="form"
            v-show="page === 'setup' || page === 'settings'"
            :page="page"
            @home="
              mode = 1;
              navigate('home');
            "
          />
          <Feedback
            ref="task"
            v-show="['progress', 'confirm', 'states'].includes(page)"
            :page="page"
            @setup="setup"
          />
          <Foundations
            v-if="page === 'tokens' || page === 'controls'"
            :page="page"
          />
        </div>
      </main>
    </div>
    <DeckDialog
      v-if="guide"
      drawer
      :title="active[1] + ' · 范例说明'"
      @dismiss="guide = false"
    >
      <div class="stack">
        <h3>交互原则</h3>
        <p>{{ active[3] }}</p>
        <h3>检查要点</h3>
        <p>{{ active[4] }}</p>
        <h3>对应范例</h3>
        <code
          >src/patterns/{{
            [
              "Home",
              "Browse",
              "Browse",
              "Forms",
              "Forms",
              "Feedback",
              "Feedback",
              "Feedback",
              "Foundations",
              "Foundations",
              "Quick",
            ][pages.indexOf(active)]
          }}.vue</code
        >
        <hr />
        <h3>预览范围</h3>
        <p>
          所有项目和任务都是示例。授权、删除和连接测试只在这个页面模拟。刷新或重置可恢复初始数据。
        </p>
        <p class="muted">
          按 Tab 切换控件，Esc 关闭弹窗。可用浏览器的后退键返回上一页。
        </p>
      </div>
    </DeckDialog>
    <DeckDialog v-if="reset" title="重置全部示例？" @dismiss="reset = false">
      将清空本页的示例草稿和任务进度，恢复所有范例的初始状态。
      <template #actions
        ><Btn data-initial @click="reset = false">取消</Btn
        ><Btn kind="primary" @click="restart">重置示例</Btn></template
      >
    </DeckDialog>
  </div>
</template>
