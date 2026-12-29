<script setup lang="ts">
import { computed, ref } from "vue";
import { ExternalLink, ArrowRight, ChevronRight } from "@lucide/vue";
import { groupNames as groups, useFeatureAccess } from "./catalogue";
defineEmits<{ go: [id: string] }>();
import { locale } from "./i18n";
const {visible,allowed}=useFeatureAccess();
const group=ref(0);
defineExpose({reset:()=>group.value=0});
const listed = computed(() =>
  visible.value.filter((f) => f.g > 0 && (!group.value || f.g === group.value)),
);
</script>
<template>
  <div class="directory">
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
