<script setup lang="ts">
import {computed,ref,watch} from "vue";
import {locale} from "./i18n";
import RepeatReview from "./RepeatReview.vue";
import type {Snapshot} from "./workspaceJournal";

const props = defineProps<{
  items: Snapshot["items"];
  project: string;
  selected?: string;
  repeats?:boolean;
}>();
const emit = defineEmits<{meter:[meter:string,ref:string,ids:string[]]}>();
const t = (zh:string,en:string) => locale.value==="en-US" ? en : zh;
const unknown = computed(()=>t("未知","Unknown"));
const measured = computed(()=>props.items.filter(row=>row.usage));
const selected = ref("");
const current = computed(()=>measured.value.find(row=>row.ref===selected.value) ?? measured.value[0]);
const usage = computed(()=>current.value?.usage);
const evidence = computed(()=>usage.value?.evidence?.repeats);
const kinds:Record<string,string[]>={read:["重复读取","Repeated read"],build:["重复构建","Repeated build"],test:["重复测试","Repeated test"],full:["重复全量测试","Repeated full test"]};
const stamp=(time:number)=> time>0 ? new Date(time*1000).toLocaleString(locale.value,{dateStyle:"short",timeStyle:"short"}) : unknown.value;
watch([()=>props.selected,()=>props.project],()=>selected.value=props.selected??"",{immediate:true});
</script>
<template>
  <div class="scope-summary" :data-ux="repeats?'repeat':'usage'">
    <div class="scope-head">
      <h2>{{ repeats?t("核对范围","Review scope"):t("会话用量","Session usage") }}</h2>
      <select v-if="measured.length>1" :aria-label="t('选择计量会话','Metered session')" :value="current?.ref" @change="selected=($event.target as HTMLSelectElement).value">
        <option v-for="row in measured" :value="row.ref" :key="row.ref">{{ row.agent }} · {{ row.key || row.title || stamp(row.time) }} · {{ stamp(row.usage.start) }}</option>
      </select>
    </div>
    <p>{{ project || t("全部项目","All projects") }} · {{ t("已计量","Metered") }} {{ measured.length }} / {{ items.length }}</p>
    <template v-if="current">
      <p>{{ current.agent || unknown }} · {{ current.key || current.title || current.project }} · {{ stamp(usage.start) }} – {{ stamp(usage.end) }}</p>
    </template>
    <template v-if="repeats">
      <template v-if="evidence?.sequences?.length && usage.meter">
        <p>{{ t("可能重复的步骤","Possibly repeated steps") }} · {{ [...new Set(evidence.sequences.map((s:{kind:string})=>kinds[s.kind]?.[locale==='en-US'?1:0] || unknown))].join(" / ") }}</p>
        <RepeatReview evidence restricted :key="current?.ref" :review="evidence" @focus="ids=>emit('meter',usage.meter,current!.ref,ids)"/>
      </template>
      <p v-else>{{ t("当前会话缺少可比较的操作序列，无法判断是否重复。","No comparable actions are available for this session.") }}</p>
    </template>
    <template v-else>
      <p v-if="!current">{{ t("当前范围没有已核对的用量记录。","No verified usage in this scope.") }}</p>
      <dl>
        <div><dt>{{ t("输入 Token","Input tokens") }}</dt><dd>{{ usage?.input?.toLocaleString(locale) ?? unknown }}</dd></div>
        <div><dt>{{ t("输出 Token","Output tokens") }}</dt><dd>{{ usage?.output?.toLocaleString(locale) ?? unknown }}</dd></div>
        <div><dt>{{ t("估算费用","Estimated cost") }}</dt><dd>{{ t("未知 · 缺少会话单价与币种","Unknown · No session rate or currency") }}</dd></div>
      </dl>
      <p v-if="usage?.partial">{{ t("仅显示已核对的部分用量。","Only verified usage is included.") }}</p>
    </template>
  </div>
</template>
<style scoped>
.scope-summary {margin:16px 0; padding:16px 18px; border-radius:10px; background:var(--deck-canvas); font-size:13px; overflow-wrap:anywhere;}
.scope-head,dl {display:flex; align-items:center; flex-wrap:wrap; gap:10px 24px;}
.scope-head {justify-content:space-between}
h2 {margin:0; font-size:15px;}
select {max-width:100%; min-width:0;}
p,dt {color:var(--wu-muted); margin:6px 0 0;}
dd {margin:4px 0 0; font-size:15px; font-weight:600;}
dl {margin:10px 0 0; font-variant-numeric:tabular-nums;}
</style>
