<script setup lang="ts">
import {computed,ref,watch} from "vue";
import {locale} from "./i18n";
import RepeatReview from "./RepeatReview.vue";
import { usagePeriod } from "./usagePeriod";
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
const days=ref(1), agent=ref("");
const tools=computed(()=>[...new Set(props.items.map(r=>r.agent).filter(Boolean))].sort());
const period=computed(()=>usagePeriod(props.items,days.value,agent.value));
const toolGroups=computed(()=>{
  const {current,prior}=period.value;
  return [...new Set([...current,...prior].map(row=>row.agent))].map(name=>{
    const rows=current.filter(row=>row.agent===name);
    const previous=prior.filter(row=>row.agent===name);
    const sum=(records:typeof rows)=>records.reduce((n,r)=>n+r.usage.input+r.usage.output,0);
    const delta=rows.length && previous.length && ![...rows,...previous].some(r=>r.usage.partial) ? sum(rows)-sum(previous) : null;
    return {name,rows,delta,total:sum(rows),base:sum(previous),hasBase:!!previous.length};
  }).sort((a,b)=>(b.delta??-Infinity)-(a.delta??-Infinity));
});
watch(()=>props.project,()=>{agent.value="";});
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
      <section data-usage-period>
        <div class="scope-head">
          <select v-model="days" :aria-label="t('统计周期','Period')">
            <option :value="1">{{ t("今天","Today") }}</option>
            <option :value="7">{{ t("近七天","Last seven days") }}</option>
          </select>
          <select v-model="agent" :aria-label="t('用量工具','Usage tool')">
            <option value="">{{ t("所有工具","All tools") }}</option>
            <option v-for="name in tools" :key="name" :value="name">{{ name }}</option>
          </select>
        </div>
        <p>{{ t("周期内计量会话","Metered in period") }} {{ period.current.length }} · {{ t("范围外、跨期或缺测","Outside, spanning or missing") }} {{ period.excluded }}</p>
        <p v-if="period.current.length">
          <strong>{{ period.total.toLocaleString(locale) }} Token</strong>
          · {{ t("输入","Input") }} {{ period.input.toLocaleString(locale) }}
          {{ t("已含缓存","including cached") }} {{ period.cached?.toLocaleString(locale) ?? unknown }}
          · {{ t("输出","Output") }} {{ (period.total-period.input).toLocaleString(locale) }}
        </p>
        <p>{{ t("对比上期同一时刻","Prior period to the same time") }} ·
          {{ period.delta===null ? t("暂无可比记录","No comparable records") : (period.delta>0?"+":"")+period.delta.toLocaleString(locale)+" Token" }}
          <span v-if="period.percent!==null"> ({{ period.percent }}%)</span>
        </p>
        <div v-if="toolGroups.length" data-tools-period>
          <p>{{days===1?t("今天与昨天同期","Today vs yesterday to this time"):t("近七天与上个七天同期","Last seven days vs previous seven days")}}</p>
          <p>{{t("相似步骤可能是正常复测。没有单条命令计量，不能把增量或费用归到某一步。","Similar actions may be necessary retests. No command-level metering links the increase or cost to a step.")}}</p>
          <details v-for="group in toolGroups" :key="days+'-'+group.name" data-tool-usage>
            <summary>{{group.name || unknown}} · {{group.hasBase ? group.base.toLocaleString(locale) : unknown}} → {{group.rows.length ? group.total.toLocaleString(locale) : unknown}} Token · {{group.delta===null? t("不可比","Not comparable"):(group.delta>0?"+":"")+group.delta.toLocaleString(locale)}}</summary>
            <article v-for="row in group.rows" :key="row.ref">
              <strong>{{ row.key || row.title || stamp(row.time) }} · {{stamp(row.usage.start)}} · {{(row.usage.input+row.usage.output).toLocaleString(locale)}} Token</strong>
              <button v-if="row.usage.meter" type="button" class="ws-link" data-period-meter @click="emit('meter',row.usage.meter,row.ref,[])">{{t("定位会话计量","View session meter")}}</button>
              <RepeatReview v-if="row.usage.meter && row.usage.evidence?.repeats?.sequences?.length"
                evidence restricted :review="row.usage.evidence.repeats" @focus="ids=>emit('meter',row.usage.meter,row.ref,ids)"/>
              <p v-else>{{t("缺少可核对的步骤序列。","No verifiable sequence of steps.")}}</p>
            </article>
          </details>
        </div>
        <p v-if="period.partial">{{ t("覆盖不完整，仅列已记录部分。","Partial coverage. Recorded usage only.") }}</p>
        <p>{{ t("费用未知，缺少适用时段的单价和币种。","Cost unknown. No valid rate and currency for this period.") }}</p>
      </section>
      <p v-if="current">{{ t("单次会话记录 · 独立于周期统计","Single session · separate from period totals") }} · {{current.agent}} · {{stamp(usage.start)}}</p>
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
[data-tool-usage]{border-top:1px solid var(--wu-divider);padding:10px 0}
[data-tool-usage] summary{font-weight:600;cursor:pointer}
[data-tool-usage] article{margin:8px 0;padding-inline-start:12px}
[data-period-meter]{margin-inline:8px}
.scope-summary {margin:16px 0; padding:16px 18px; border-radius:10px; background:var(--deck-canvas); font-size:13px; overflow-wrap:anywhere;}
.scope-head,dl {display:flex; align-items:center; flex-wrap:wrap; gap:10px 24px;}
.scope-head {justify-content:space-between}
[data-usage-period] {margin-block:12px;padding-block:12px;border-block:1px solid var(--wu-divider)}
h2 {margin:0; font-size:15px;}
select {max-width:100%; min-width:0;}
p,dt {color:var(--wu-muted); margin:6px 0 0;}
dd {margin:4px 0 0; font-size:15px; font-weight:600;}
dl {margin:10px 0 0; font-variant-numeric:tabular-nums;}
</style>
