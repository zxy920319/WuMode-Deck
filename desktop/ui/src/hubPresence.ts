import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { computed, onMounted, onUnmounted, provide, ref, watch } from "vue";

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
  const repository = ref("");
  const network = ref(navigator.onLine);
  const verifiedPairing = ref(false);
  // deck_pairing reads the local registration only. It cannot prove delivery.
  const checkedAt = ref<number>();
  const failed = ref(false);
  const pairing = computed(() => ({
    checkedAt: checkedAt.value,
    status: restricted.value ? "restricted" : failed.value ? "unknown"
      : paired.value === undefined ? "loading" : !paired.value ? "unpaired"
      : !network.value ? "offline" : verifiedPairing.value ? "paired" : "loading",
  } as const));
  const scopes = ref<string[]>([]);
  const normalize=(s:string)=>s.replace(/^https:\/\/github.com\//i,"").replace(/\.git$/i,"").toLowerCase();
  const connected=computed(()=>configured.value && network.value && verifiedPairing.value);
  const grants=computed(()=>({
    hub: connected.value,
    configuration: connected.value,
    budget: connected.value && scopes.value.some(key=>!repository.value||normalize(repository.value)===normalize(key)),
    // The local LoginEntry integration does not grant remote shell access.
    terminal:false
  }));
  provide("deckGrants",grants);
  provide("deckRepository",repository);
  function connectivity(){network.value=navigator.onLine;verifiedPairing.value=false;scopes.value=[];void refresh()}
  watch(configured,v=>{if(!v)scopes.value=[]});
  let current = 0;
  let timer = 0;
  async function refresh() {
    const id = ++current;
    clearTimeout(timer);
    if (document.hidden) return;
    try {
      const result = await invoke<boolean>("deck_pairing");
      if (id !== current) return;
      if (typeof result !== "boolean") throw Error();
      checkedAt.value = Date.now();
      failed.value = false;
      verifiedPairing.value=result===true;
      if (typeof result === "boolean") paired.value = result;
      if (connected.value) {
        // The optional budget scope cannot invalidate the independent pairing check.
        const keys=await invoke<string[]>("deck_budget_scopes").catch(()=>[]);
        if(id===current)scopes.value=Array.isArray(keys)?keys.filter(key=>typeof key==="string" && key.trim().length>0):[];
      } else scopes.value=[];

    } catch { if(id===current){failed.value=true;scopes.value=[];verifiedPairing.value=false} }
    if (id === current) timer = window.setTimeout(refresh, 15000);
  }
  function notice(reason: Notice) {
    // Drop the previous identity before starting the next asynchronous read.
    checkedAt.value = undefined;
    failed.value = false;
    verifiedPairing.value = false;
    scopes.value = [];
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
  let restored: Promise<() => void> | undefined;
  onMounted(() => {
    if ("__TAURI_INTERNALS__" in window) {
      restored = listen("hub-connection-restored", () => notice("verified")).catch(() => () => {});
    }
    window.addEventListener("offline",connectivity);window.addEventListener("online",connectivity);
    window.addEventListener(channel, receive);
    window.addEventListener("storage", storage);
    window.addEventListener("focus", refresh);
    document.addEventListener("visibilitychange", refresh);
    void refresh();
  });
  onUnmounted(() => {
    void restored?.then(stop => stop());
    current++;
    clearTimeout(timer);
    window.removeEventListener("offline",connectivity);window.removeEventListener("online",connectivity);
    window.removeEventListener(channel, receive);
    window.removeEventListener("storage", storage);
    window.removeEventListener("focus", refresh);
    document.removeEventListener("visibilitychange", refresh);
  });
  return { grants, configured, paired, pairing, restricted, refresh };
}
