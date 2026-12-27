import { computed, ref } from "vue";
export type SourceChoice = {
  id: string;
  label: string;
  destination: string;
  preferred: boolean;
};

export function useAnalysisSources(key: string) {
  const choices = ref<SourceChoice[]>([]);
  const selected = ref("");
  const saved = ref("");
  const saveFailed = ref(false);
  const preferred = computed(() => {
    if (saved.value)
      return choices.value.find((c) => c.id === saved.value)?.id ?? "";
    return choices.value.find((c) => c.preferred)?.id ?? "";
  });
  function reset() {
    selected.value = preferred.value;
  }
  function load(list: SourceChoice[]) {
    choices.value = Array.isArray(list)
      ? list.filter((c) =>
          typeof c?.id === "string" && c.id.length > 0 &&
          typeof c.label === "string" && c.label.length > 0 &&
          typeof c.destination === "string" && c.destination.length > 0 &&
          typeof c.preferred === "boolean",
        )
      : [];
    try {
      saved.value = localStorage.getItem(key) ?? "";
    } catch {
      saved.value = "";
    }
    reset();
  }
  function remember(id: string) {
    if (id && !choices.value.some((c) => c.id === id)) return;
    try {
      if (id) localStorage.setItem(key, id);
      else localStorage.removeItem(key);
      saved.value = id;
      saveFailed.value = false;
      reset();
    } catch {
      saveFailed.value = true;
    }
  }
  return {
    choices,
    selected,
    saved,
    preferred,
    saveFailed,
    remember,
    load,
    reset,
  };
}
