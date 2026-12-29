<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { ExternalLink, ChevronRight } from "@lucide/vue";
import { groupNames as groups, useFeatureAccess } from "./catalogue";
defineEmits<{ go: [id: string] }>();
import { locale } from "./i18n";
const {visible,allowed}=useFeatureAccess();
const group=ref(0);
const directory = ref<HTMLElement>();
defineExpose({reset:()=>group.value=0});
const listed = computed(() =>
  visible.value.filter((f) => f.g > 0 && (!group.value || f.g === group.value)),
);
// Move focus before Vue removes a row whose grant has just expired.
watch(listed, (rows) => {
  const active = document.activeElement;
  if (!(active instanceof HTMLButtonElement) || !directory.value?.contains(active)) return;
  if (active.dataset.id && !rows.some(row => row.id === active.dataset.id)) {
    directory.value.querySelector<HTMLButtonElement>('.filters [aria-pressed="true"]')?.focus();
  }
});
</script>
<template>
  <div ref="directory" class="directory">
    <div class="filters" role="group" :aria-label="locale==='en-US'?'Filter by purpose':'按用途筛选'">
      <button
        v-for="(n, i) of groups"
        :key="n"
        :aria-pressed="group === i"
        @click="group = i"
      >
        {{ i ? n : locale==="en-US"?"All":"全部" }}
      </button>
    </div>
    <p v-if="!listed.length" role="status">
      {{ locale === "en-US" ? "No features are available in this group with current access." : "当前权限下，这一组暂无可用功能。" }}
      <button v-if="group" class="text" @click="group = 0; directory?.querySelector('button')?.focus()">
        {{ locale === "en-US" ? "Show all" : "查看全部" }}
      </button>
    </p>
    <section v-for="g of [...new Set(listed.map((f) => f.g))]" :key="g">
      <h2>{{ groups[g] }}</h2>
      <div class="catalog-list paper">
        <button
          v-for="f in listed.filter((f) => f.g === g)"
          :key="f.id" :data-id="f.id"
          @click="allowed(f.id) && $emit('go', f.id)"
        >
          <component :is="f.icon" /><span class="name"
            ><strong>{{ f.title }}</strong
            ><small>{{ f.hint }}</small></span
          >
          <ExternalLink
            v-if="f.workspace"
            :aria-label="locale==='en-US'?'Open in workspace':'在工作区窗口打开'"
          /><ChevronRight v-else />
        </button>
      </div>
    </section>
  </div>
</template>
