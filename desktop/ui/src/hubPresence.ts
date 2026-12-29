import { invoke } from "@tauri-apps/api/core";
import { computed, onMounted, onUnmounted, provide, ref } from "vue";

// Presentation only. The native operation still checks the exact target and
// current grant. No device ID, project or credential crosses this channel.
type Notice = "restricted" | "disconnected" | "verified";
const channel = "wumode.deck.pairing";
export function notifyHub(reason: Notice) {
  window.dispatchEvent(new CustomEvent(channel, { detail: reason }));
  try {
    localStorage.setItem(channel, JSON.stringify([reason, Date.now()]));
  } catch { /* The other window also checks native state on focus. */ }
}

export function provideHub() {
  const paired = ref<boolean>();
  const restricted = ref(false);
  const configured = computed(() => paired.value === true && !restricted.value);
  provide("hubConfigured", configured);
  let current = 0;
  let timer = 0;
  async function refresh() {
    const id = ++current;
    clearTimeout(timer);
    if (document.hidden) return;
    try {
      const result = await invoke<boolean>("deck_pairing");
      if (id !== current) return;
      if (typeof result === "boolean") paired.value = result;
    } catch { /* Don't infer disconnection from a failed probe. */ }
    if (id === current) timer = window.setTimeout(refresh, 15000);
  }
  function notice(reason: Notice) {
    if (reason === "restricted") restricted.value = true;
    if (reason === "disconnected") paired.value = false;
    if (reason === "verified") restricted.value = false;
    void refresh();
  }
  const receive = (e: Event) => notice((e as CustomEvent<Notice>).detail);
  function storage(e: StorageEvent) {
    if (e.key !== channel || !e.newValue) return;
    try { notice(JSON.parse(e.newValue)[0]); } catch { void refresh(); }
  }
  onMounted(() => {
    window.addEventListener(channel, receive);
    window.addEventListener("storage", storage);
    window.addEventListener("focus", refresh);
    document.addEventListener("visibilitychange", refresh);
    void refresh();
  });
  onUnmounted(() => {
    current++;
    clearTimeout(timer);
    window.removeEventListener(channel, receive);
    window.removeEventListener("storage", storage);
    window.removeEventListener("focus", refresh);
    document.removeEventListener("visibilitychange", refresh);
  });
  return { configured, paired, restricted, refresh };
}
