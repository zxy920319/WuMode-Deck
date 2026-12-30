<script lang="ts">
import {windowSession} from "./scanSession";
const useScopes=windowSession(()=>reactive(new Map<string,{generation:number,days:number|null}>()));
</script>
<script setup lang="ts">
import {reactive,computed,watch} from "vue";
import {language} from "./messages";
import type {Report} from "./dockerSession";
const props=defineProps<{report:Report;days:number|null;source:string;page:string;stale?:boolean}>();
const t=(a:string,b:string)=>language()==="en-US"?b:a;
const scopes=useScopes();
watch(()=>[props.report[0],props.days,props.page,props.stale],()=>{
  if(!props.stale)scopes.set(props.page,{generation:props.report[0],days:props.days});
},{immediate:true});
const links=computed(()=>[["files",t("文件盘点","Inventory")],["docker",t("Docker 资源","Docker resources")],["cleanup",t("清理与恢复","Cleanup")],["plan",t("清理清单","Cleanup plan")]]);
const count=(kind:string)=>props.report[1].rows.filter(r=>r.kind===kind).length;
const cache=computed(()=>props.report[1].totals.find(r=>r[0]==="Build Cache")?.[2]);
const go=(detail:string)=>window.dispatchEvent(new CustomEvent("deck-go",{detail}));
</script>
<template>
  <details data-docker-scope>
    <summary>{{t("对照筛选范围","Compare filters")}} · #{{report[0]}} · {{source}}</summary>
    <p v-if="stale">{{t("已过期，仅供对照。","Expired snapshot. For reference only.")}}</p>
    <p>{{t("清单行数","Inventory rows")}} · {{t("镜像","Images")}} {{count("image")}} · {{t("卷","Volumes")}} {{count("volume")}} · {{t("容器","Containers")}} {{count("container")}}</p>
    <p>{{t("镜像和卷须核对引用，已停止的容器也可能引用它们。运行中的容器不可移除。三类都不按日期筛选。","Check image and volume references, including stopped containers. Running containers cannot be removed. Dates do not filter these three lists.")}}</p>
    <p>{{t("构建缓存总量","Total build cache")}} · {{cache||"—"}} · {{t("只有缓存按闲置天数筛选。总量不是预计释放量。镜像层和缓存可能重叠，不与文件盘点或其他快照相加。","Only cache uses idle days. Totals do not predict reclaimed space. Layers and cache may overlap. Do not add them to disk scans or other snapshots.")}}</p>
    <div v-for="[key,label] of links" :key="key">
      <button v-if="key!==page && key!=='plan'" type="button" class="wu-link" @click="go(key)">{{label}}</button>
      <span v-else>{{label}}</span> ·
      <span v-if="scopes.get(key)?.generation===report[0]">{{scopes.get(key)?.days ? t("超过","Over")+" "+scopes.get(key)?.days+" "+t("天未用","idle days") : t("不含构建缓存","Build cache excluded")}}</span>
      <span v-else>{{t("无同快照筛选记录","No filters for this snapshot")}}</span>
    </div>
  </details>
</template>
<style scoped>
details{padding:10px 0;overflow-wrap:anywhere}
summary{font-weight:600;cursor:pointer}
details div{padding:4px 0}
</style>
