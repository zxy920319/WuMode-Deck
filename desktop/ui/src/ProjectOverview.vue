<script setup lang="ts">
import { computed, inject, ref, type Ref } from "vue";
import { tr, language } from "./messages";
import type { Snapshots, Source } from "./workspaceJournal";
import ProjectRecap from "./ProjectRecap.vue";
const props = defineProps<{ project:string; data:Snapshots }>();
const emit = defineEmits<{
  jump:[source:Source,ref?:string];
  manage:[path:string];
  open:[url:string];
  board:[project:string,ticket:string];
}>();
const hub = inject<Ref<boolean>>("hubConfigured",ref(true));
const local = computed(()=>props.data.trees?.registrations?.filter(r=>r.key===props.project) ?? []);
const trees = computed(()=>(props.data.trees?.items ?? []).filter(t=>t.project===props.project ||
  local.value.some(item=>item.tree===t.id && !!item.tree)));
const sessions = computed(()=>(props.data.sessions?.items ?? []).filter(s=>s.project===props.project));
const projectId = computed(()=>{
  const ids = new Set(sessions.value.map(s=>s.projectId).filter(Boolean));
  return ids.size===1 ? [...ids][0] : "";
});
const latest = computed(()=>Object.values(props.data).flatMap(s=>s?.events ?? [])
  .filter(e=>e.project===props.project).sort((a,b)=>b.time-a.time)[0]);
const canCheckPR = computed(()=>trees.value.some(t=>t.github===props.project) ||
  props.data.pulls?.items.some(p=>p.repo===props.project));
function startTask(id:number[]) {
  window.dispatchEvent(new CustomEvent("deck-go", {detail:{page:"new-task",projectRoot:[...id]}}));
}
</script>
<template>
  <section class="project-overview">
    <strong>{{ local[0]?.name || project }}</strong>
    <button @click="emit('jump','sessions')">{{ tr('会话') }} · {{ data.sessions ? sessions.length : '—' }}</button>
    <button v-if="trees.length" @click="emit('jump','trees',trees[0].id)">{{ tr('工作树') }} · {{ trees.length }}</button>
    <button v-if="canCheckPR" @click="emit('jump','pulls')">{{ tr('查看 PR') }}</button>
    <button v-for="tree in trees.filter(t=>t.main && !t.error)" :key="tree.id"
      :title="tree.path" @click="emit('manage',tree.path)">{{ tr('资源与缓存') }}{{ trees.filter(t=>t.main).length>1 ? ' · '+tree.path : '' }}</button>
    <button v-if="local.length===1" @click="startTask(local[0].root)">{{ tr('新建本机任务') }}</button>
    <details>
      <summary>{{ tr('变化与交付') }}</summary>
      <p v-for="reg in local" :key="reg.root.join()">{{ reg.name }} · {{ reg.path }}
        <button v-if="local.length>1" @click="startTask(reg.root)">{{ tr('新建本机任务') }}</button>
      </p>
      <p v-if="latest">{{ new Date(latest.time*1000).toLocaleString(language()) }} · {{ latest.title }}</p>
      <p v-else>{{ tr('没有已关联的最近变化。') }}</p>
      <p v-for="tree in trees" :key="tree.id">{{ tree.branch || tree.path }} ·
        {{ tree.changed==null ? tr('本地修改未知') : tr('本地修改 {0}，未跟踪 {1}',tree.changed,tree.untracked) }}
        <template v-if="tree.contained && tree.target">{{ tr(' · 已纳入 {0}',tree.target) }}</template>
      </p>
      <ProjectRecap v-if="hub && projectId" :project-id="projectId" :trees="trees as any"
        @open="emit('open',$event)" @board="(p,t)=>emit('board',p,t)" />
      <p v-else>{{ tr('没有唯一的项目交付关联。合并记录不能证明实际运行版本。') }}</p>
      <small>{{ tr('仅列出可关联的项目记录。全盘与账号用量不计入项目。') }}</small>
    </details>
  </section>
</template>
<style scoped>
.project-overview { display:flex; gap:8px; align-items:center; flex-wrap:wrap; margin:8px 0; font-size:13px; overflow-wrap:anywhere; }
.project-overview details[open] { flex-basis:100% }
.project-overview summary { cursor:pointer; color:var(--wu-muted); }
.project-overview p { margin:6px 0; }
</style>
