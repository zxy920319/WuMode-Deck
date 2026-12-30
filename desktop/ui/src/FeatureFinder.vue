<script setup lang="ts">
import {
  ref,
  computed,
  nextTick,
  onMounted,
  onBeforeUnmount,
  watch,
} from "vue";
import {
  Search,
  CornerDownLeft,
  ArrowUpRight,
  ArrowDown,
  ArrowUp,
  X,
  ChevronRight,
  PanelsTopLeft,
  ExternalLink,
} from "@lucide/vue";
import { lookup, pinned, info, groupNames as groups, useFeatureAccess } from "./catalogue";
import { locale } from "./i18n";
const en=computed(()=>locale.value==="en-US");
const {visible,allowed}=useFeatureAccess();
const props=defineProps<{recent:string[]}>();
const emit = defineEmits<{ pick: [id: string]; close: [] }>();
const focus = ref(true),
  q = ref(""),
  idx = ref(0),
  dlg = ref<HTMLDialogElement>(),
  field = ref<HTMLInputElement>();
const results = computed(() =>
  q.value.trim()
    ? lookup(q.value,visible.value)
    : [...new Set([...props.recent, ...pinned, "all"])]
        .filter(allowed)
        .map(info),
);
const active = computed(() => results.value[idx.value]);
// A periodic native grant recheck can return the same visible rows.
// Keep the highlighted option stable until the query or visible IDs change.
watch([q,()=>results.value.map(row=>row.id).join("|")], () => {
  idx.value = 0;
  nextTick(() => {
    dlg.value?.querySelector(".results")?.scrollTo(0, 0);
  });
});
onMounted(() => {
  dlg.value?.showModal();
  field.value?.focus();
});
onBeforeUnmount(() => dlg.value?.close());
function keys(e: KeyboardEvent) {
  if(e.isComposing){
    if(e.key==="Escape")e.preventDefault();
    return;
  }
  if(e.key==="Tab" && dlg.value){
    const tabs=Array.from(dlg.value.querySelectorAll<HTMLElement>("input,button:not(:disabled)"));
    const at=tabs.indexOf(document.activeElement as HTMLElement);
    e.preventDefault();
    tabs[(at+tabs.length+(e.shiftKey?-1:1))%tabs.length]?.focus();
    return;
  }
  if(e.key==="Escape"){e.preventDefault();e.stopPropagation();emit("close");return;}
  if (e.key === "ArrowUp" || e.key === "ArrowDown") {
    e.preventDefault();
    field.value?.focus();
    if (results.value.length)
      idx.value =
        (idx.value + results.value.length + (e.key === "ArrowUp" ? -1 : 1)) %
        results.value.length;
    nextTick(() =>
      dlg.value
        ?.querySelector("[aria-selected=true]")
        ?.scrollIntoView({ block: "nearest" }),
    );
  }
  if (e.key === "Enter" && e.target === field.value ) {
    e.preventDefault();
    if (!e.repeat && active.value) emit("pick", active.value.id);
  }
}
</script>
<template>
  <dialog
    ref="dlg"
    class="finder feature-search"
    :aria-label="en?'Find a feature':'搜索功能'"
    @cancel.prevent="emit('close')"
    @keydown="keys"
  >
    <div class="find-input">
      <Search />
      <input
        ref="field"
        @focus="focus = true"
        @blur="focus = false"
        v-model="q"
        autocomplete="off"
        :placeholder="en?'Find a feature or ask a question':'输入功能名或问题，例如「显存不足」'"
        :aria-label="en?'Find a feature':'搜索功能'"
        role="combobox"
        aria-controls="found"
        aria-expanded="true"
        aria-autocomplete="list"
        :aria-activedescendant="
          focus && active ? 'result-' + active.id : undefined
        "
      />
      <button :aria-label="en?'Close search':'关闭搜索'"  @click="emit('close')">Esc</button>
    </div>
    <div class="result-caption">
      {{
        q.trim()
          ? (en?"Matches · ":"匹配功能 · ") + results.length
          : props.recent.length
            ? (en?"Recent and common features":"最近访问与常用功能")
            : (en?"Common features":"常用功能")
      }}
    </div>
    <div class="results" role="listbox" id="found" :aria-label="en?'Results':'功能结果'" >
      <div
        role="option"
        v-for="(r, i) of results"
        :id="'result-' + r.id"
        :key="r.id"
        :aria-selected="focus && idx === i"
        :data-id="r.id" :data-result="r.id"
        @mousedown.prevent
        @click="allowed(r.id) && emit('pick', r.id)"
      >
        <span class="symbol"><component :is="r.icon" /></span
        ><span class="name"
          ><strong>{{ r.title }}</strong
          ><small>{{ r.hint }}</small></span
        ><span class="location"
          >{{ groups[r.g]
          }}<ExternalLink
            v-if="r.workspace"
            :aria-label="en?'Open in workspace':'在工作区窗口打开'"  /></span
        ><CornerDownLeft v-if="focus && idx === i" /><ChevronRight v-else />
      </div>
    </div>
    <div v-if="!results.length" class="miss">
      <h3>{{ en?"No matching features":"没有匹配的功能" }}</h3>
      <p>{{ en?"Try different words or browse all features.":"可以换个说法，或按用途查看全部功能。" }}</p>
      <div class="flow">
        <button
          v-for="word of en ? ['Duplicates','VRAM','Auto delete'] : ['重复文件', '显存不足', '自动删除']"
          :key="word"
          class="text"
          @click="
            q = word;
            field?.focus();
          "
        >
          {{ word }}
        </button>
        <button class="text" data-clear-search @click="q = ''; field?.focus()">
          <X />{{ en ? "Clear search" : "清空搜索" }}
        </button>
      </div>
    </div>
    <div class="finder-foot">
      <button class="text" @click="emit('pick', 'all')">
        {{en?"All features":"全部功能"}}<ArrowUpRight /></button
      ><span><ArrowUp /><ArrowDown />{{en?"Select":"选择"}}　<CornerDownLeft />{{en?"Open":"打开"}}</span>
    </div>
  </dialog>
</template>
