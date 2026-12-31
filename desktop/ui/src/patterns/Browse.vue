<script setup lang="ts">
import BatchCleanup from "../BatchCleanup.vue";
import type {Request,BatchPage} from "../batch";
let picked=false;
async function preview(q:Request):Promise<BatchPage>{
 if(!q.session)picked=false;
 if(q.toggle)picked=!picked;
 const bytes=50*1024**3;
 return {session:1,path:path("atlas-desktop"),at:0,parent:0,offset:0,total:1,count:Number(picked),bytes:picked?bytes:0,rows:[{id:1,name:"build-sandbox",bytes,kind:"目录",reason:"",partial:false,selected:picked,some:false,folder:false}]};
}
import { computed, ref, nextTick, watch } from "vue";
import {
  ArrowLeft,
  Folder,
  FileCode,
  Search,
  FolderPlus,
  ChevronRight,
  GitBranch,
} from "@lucide/vue";
import { DeckButton as Btn, DeckEmpty } from "../design";
import { projects, path, type Page } from "./gallery";
const props = defineProps<{ page: Page }>();
const emit = defineEmits<{ resume: []; setup: [] }>();
const selected = defineModel<number>("selected", { required: true });
const chosen = computed(() => projects[selected.value]);
const q = ref(""),
  detail = ref(false),
  heading = ref<HTMLElement>(),
  list = ref<HTMLElement>();
const filtered = computed(() =>
  projects
    .map((p, i) => ({ ...p, i }))
    .filter((p) =>
      (p.name + p.dir).toLowerCase().includes(q.value.trim().toLowerCase()),
    ),
);
watch(
  () => props.page,
  (page, from) => {
    if (page === "list") {
      q.value = "";
      detail.value = from === "home";
    }
  },
);
watch(filtered, (items) => {
  if (items.length && !items.some((p) => p.i === selected.value))
    selected.value = items[0].i;
});
function select(i: number) {
  selected.value = i;
  detail.value = true;
  nextTick(() => {
    if (matchMedia("(max-width:970px)").matches) heading.value?.focus();
  });
}
function back() {
  detail.value = false;
  nextTick(() =>
    list.value
      ?.querySelector<HTMLButtonElement>("[aria-pressed=true]")
      ?.focus(),
  );
}
const files = [
  {
    name: "models",
    items: [
      ["embedding-v3.gguf", 1840],
      ["reranker.gguf", 736],
    ] as const,
  },
  {
    name: "assets",
    items: [
      ["preview.webp", 35],
      ["cover.png", 12],
    ] as const,
  },
  {
    name: "logs",
    items: [
      ["index.log", 4],
      ["tasks.log", 2],
    ] as const,
  },
];
const dir = ref(-1),
  file = ref(""),
  folderHeading = ref<HTMLElement>();
const rows = computed(() =>
  dir.value === -1
    ? files.map((f) => ({
        name: f.name,
        size: f.items.reduce((s, i) => s + i[1], 0),
      }))
    : files[dir.value].items.map((i) => ({ name: i[0], size: i[1] })),
);
const total = computed(() => rows.value.reduce((sum, r) => sum + r.size, 0));
function enter(i: number) {
  dir.value = i;
  file.value = "";
  nextTick(() => folderHeading.value?.focus());
}
</script>
<template>
  <div
    v-if="page === 'list'"
    class="paper split"
    :class="{ viewing: detail && filtered.length > 0 }"
  >
    <section ref="list" class="picker">
      <label class="search"
        ><Search /><input
          v-model="q"
          aria-label="搜索项目"
          placeholder="搜索项目"
          type="search"
      /></label>
      <button
        v-for="p of filtered"
        :key="p.dir"
        :aria-pressed="selected === p.i"
        @click="select(p.i)"
      >
        <strong>{{ p.name }}</strong
        ><small>{{ p.task }}</small>
      </button>
      <DeckEmpty
        v-if="!filtered.length"
        title="没有匹配的项目"
        detail="试试项目名称或文件夹名。"
        ><Btn
          @click="
            q = '';
            detail = false;
          "
          >清空搜索</Btn
        ></DeckEmpty
      >
    </section>
    <section v-if="filtered.length" class="pad stack details">
      <Btn class="back" kind="quiet" @click="back"><ArrowLeft />项目列表</Btn>
      <h2 ref="heading" tabindex="-1">{{ chosen.name }}</h2>
      <code>{{ path(chosen.dir) }}</code>
      <hr />
      <h3>最近任务</h3>
      <p>{{ chosen.task }} · {{ chosen.status }}</p>
      <div class="flow muted"><GitBranch />{{ chosen.branch }}</div>
      <div class="flow">
        <Btn v-if="selected === 0" kind="primary" @click="emit('resume')">{{
          chosen.status === "已暂停" ? "继续任务" : "查看任务"
        }}</Btn
        ><Btn @click="emit('setup')"><FolderPlus />登记其他项目</Btn>
      </div>
    </section>
  </div>
  <div v-else-if="page === 'files'" class="paper pad stack">
    <BatchCleanup :id="1" :preview="preview" :size="n=>((n||0)/1024**3)+' GiB'" />
    <div ref="folderHeading" class="flow" tabindex="-1">
      <Btn v-if="dir !== -1" @click="enter(-1)"><ArrowLeft />返回上级</Btn>
      <h2>Atlas 客户端</h2>
      <template v-if="dir !== -1"
        ><ChevronRight /><strong>{{ files[dir].name }}</strong></template
      >
    </div>
    <p class="muted">
      当前目录共 {{ rows.length }} 项，合计
      {{ total.toLocaleString("zh-CN") }} MB
    </p>
    <div class="rows">
      <button
        v-for="(r, i) in rows"
        :key="r.name"
        class="resource"
        @click="dir === -1 ? enter(i) : (file = r.name)"
      >
        <Folder v-if="dir === -1" /><FileCode v-else /><strong>{{
          r.name
        }}</strong>
        <span class="meter"
          ><i :style="{ width: (r.size / total) * 100 + '%' }"></i></span
        ><span>{{ r.size }} MB</span><ChevronRight />
      </button>
    </div>
    <DeckEmpty
      v-if="file"
      title="文件位置"
      :detail="path('atlas-desktop') + '\\' + files[dir].name + '\\' + file"
      ><Btn @click="file = ''">收起详情</Btn></DeckEmpty
    >
  </div>
</template>
