<script setup lang="ts">
import {computed} from "vue";
import {FolderSearch, FolderPlus, SquareTerminal, Activity, Boxes, ChevronRight} from "@lucide/vue";
import { locale } from "./i18n";
const props = defineProps<{ first: boolean }>();
const emit = defineEmits<{ open:[page:string] }>();
const en = computed(() => locale.value === "en-US");
const actions = computed(() => [
  {page:"new-task", label:en.value?"New local task":"新建本机任务", icon:SquareTerminal},
  {page:"projects", label:en.value?"Add a project":"登记本机项目", icon:FolderPlus},
  {page:"files", label:en.value?"Scan a folder":"扫描文件夹", icon:FolderSearch},
  {page:"monitor", label:en.value?"System monitor":"查看资源", icon:Activity},
  {page:"tools", label:en.value?"AI tools":"管理 AI 工具", icon:Boxes}
]);
</script>
<template>
  <div class="home-actions" :class="{first:props.first}">
    <button v-for="a of actions" :key="a.page" :data-quick="a.page" @click="emit('open',a.page)">
      <component :is="a.icon"/>{{ a.label }}<ChevronRight v-if="first" class="arrow"/>
    </button>
  </div>
</template>
<style scoped>
.home-actions{display:flex;flex-wrap:wrap;gap:6px;margin:18px 0}
.home-actions button{background:white;border:1px solid var(--wu-divider);padding:8px 11px;font-size:13px}
.home-actions button :deep(svg){color:var(--wu-accent);width:16px}
.home-actions.first{display:grid;grid-template-columns:repeat(auto-fit,minmax(158px,1fr));gap:10px}
.home-actions.first button{padding:16px 12px;min-height:64px;text-align:left}
.home-actions .arrow{margin-left:auto;opacity:.55}
.home-actions button:hover{border-color:var(--wu-accent)}
</style>
