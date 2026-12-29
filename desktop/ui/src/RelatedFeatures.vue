<script setup lang="ts">
import {computed} from "vue";
import {related,info,useFeatureAccess} from "./catalogue";
import {ChevronRight,ExternalLink} from "@lucide/vue";
import {locale} from "./i18n";
const props=defineProps<{page:string; projectRoot?:number[]}>();
const {allowed}=useFeatureAccess();
const primary:Record<string,string>={overview:"trees",tools:"model",tasks:"newTask",policies:"restore"};
const links=computed(()=>(related[props.page]||[]).filter(id=>id!==primary[props.page]&&allowed(id)).map(info));
function open(id:string) {
  if (!allowed(id)) return;
  const detail = id === "projects" && props.projectRoot
    ? {page:id, projectRoot:[...props.projectRoot]} : id;
  window.dispatchEvent(new CustomEvent("deck-go", {detail}));
}
</script>
<template>
<section class="related-list" v-if="links.length">
<h3 v-if="!['storage','settings'].includes(page)">{{locale==="en-US"?"Related features":"相关功能"}}</h3>
<button v-for="f in links" :key="f.id" @click="open(f.id)" type="button"><component :is="f.icon"/><span>{{f.title}}<small>{{f.hint}}</small></span><ExternalLink v-if="f.workspace&&!info(page)?.workspace" :aria-label="locale==='en-US'?'Open in workspace':'在工作区窗口打开'"/><ChevronRight v-else/></button>
</section>
</template>
<style scoped>
.related-list{padding:0;background:transparent;border:0;border-radius:0;margin-top:20px;display:grid;min-width:0;gap:4px}
.related-list h3{margin:0 0 6px;font-size:15px}
.related-list button{display:flex;gap:12px;align-items:center;text-align:left;background:white;color:var(--wu-ink);padding:12px 16px;border:1px solid var(--wu-divider);border-radius:9px;min-width:0;width:100%;height:auto;white-space:normal}
.related-list button:hover{background:var(--deck-selected)}
.related-list span{flex:1;min-width:0;overflow-wrap:anywhere}
.related-list small{display:block;color:var(--wu-muted);font-size:13px;font-weight:400}
.related-list svg{color:var(--wu-accent)}
</style>