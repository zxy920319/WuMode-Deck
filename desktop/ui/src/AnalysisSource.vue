<script setup lang="ts">
import { computed, ref } from "vue";
import { tr } from "./messages";
import type { useAnalysisSources } from "./analysisSources";

const props = defineProps<{
  sources: ReturnType<typeof useAnalysisSources>;
  busy: boolean;
}>();
const { selected, choices, preferred, saved, saveFailed, remember } =
  props.sources;
const current = computed(() =>
  choices.value.find((c) => c.id === selected.value),
);
const model = ref<HTMLSelectElement>();
function setPreference(id: string) {
  remember(id);
  // Move focus before the action that changed the preference disappears.
  if (!saveFailed.value) model.value?.focus();
}
function sourceLabel(label: string) {
  // Only translate the app-owned prefix and protocol, never the model name.
  const parts = label.split(" · ");
  if (parts.length > 1) parts[0] = tr(parts[0]);
  if (parts.length >= 4 && parts.at(-2) === "OpenAI 兼容")
    parts[parts.length - 2] = tr("OpenAI 兼容");
  return parts.join(" · ");
}
</script>
<template>
  <div class="analysis-source">
    <select
      ref="model"
      :aria-label="tr('分析模型')"
      :title="current ? sourceLabel(current.label) + ' · ' + tr(current.destination) : undefined"
      v-model="selected"
      :disabled="busy"
    >
      <option disabled value="">{{ tr("请选择本次 AI") }}</option>
      <option v-for="c in choices" :key="c.id" :value="c.id">
        {{ sourceLabel(c.label) }} · {{ tr(c.destination) }}
      </option>
    </select>
    <small v-if="current" role="status"
      ><span class="source-name">{{ sourceLabel(current.label) }} · </span>{{ tr("数据去向 · {0}", tr(current.destination)) }} ·
      {{
        selected !== preferred
          ? tr("仅本次")
          : saved
            ? tr("此功能默认")
            : tr("跟随 AI 设置")
      }}
    </small>
    <small role="status" v-if="saved && !preferred">{{
      tr("原偏好不可用，请重新选择。")
    }}</small>
    <slot />
    <button
      v-if="selected && selected !== preferred"
      type="button"
      class="outline"
      :disabled="busy"
      @click="setPreference(selected)"
    >
      {{ tr("设为此功能默认") }}
    </button>
    <button
      v-if="saved"
      type="button"
      class="outline"
      :disabled="busy"
      @click="setPreference('')"
    >
      {{ tr("恢复跟随 AI 设置") }}
    </button>
    <small v-if="saveFailed" role="alert">{{
      tr("未能保存偏好，原设置未更改。")
    }}</small>
  </div>
</template>
<style scoped>
.analysis-source {
  container-type: inline-size;
  width: 100%;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  max-width: 100%;
  min-width: 0;
}
select {
  min-width: 0;
  max-width: min(100%, 28rem);
  text-overflow: ellipsis;
}
small {
  display: block;
  padding: 0;
  margin: 0;
  color: #524962;
  line-height: 1.5;
  overflow-wrap: anywhere;
}
small[role="alert"] { color: #862d26; }
.source-name {
  display: none;
}
@container (max-width: 28rem) {
  .source-name {
    display: inline;
  }
}
</style>
