<script setup lang="ts">
import FunctionSearch from "./FunctionSearch.vue";
import { tr, displayMessage, language } from "./messages";
import DiscoveryHome from "./DiscoveryHome.vue";
import type { FollowUp } from "./followUps";
import {watchReminders} from "./reminders";
import DiscoveryPanels from "./DiscoveryPanels.vue";
import FeatureDirectory from "./FeatureDirectory.vue";
import logo from "./logo.svg";
import { Menu, PanelLeft, Monitor, ArrowLeft, MoreHorizontal } from "@lucide/vue";
import { info, accessible } from "./catalogue";
import { featureId } from "./deckNavigation";
import { initialPage } from "./startPage";
import { FolderGit2, GitBranch, House, MessagesSquare } from "@lucide/vue";
import { ui } from "./i18n";
import Feedback from "./Feedback.vue";
import ProjectStar from "./ProjectStar.vue";
import { receptionReady } from "./receiver";
import AskIcon from "./AskIcon.vue";
import ScanHistory from "./ScanHistory.vue";
import ServiceStatus from "./ServiceStatus.vue";
import ScanChanges from "./ScanChanges.vue";
import PatrolGrowth from "./PatrolGrowth.vue";
import FolderButton from "./FolderButton.vue";

import { Brush, Package, FileText, ScanLine, PanelsTopLeft } from "@lucide/vue";
import "./inventory-view.css";
import StorageCenter from "./StorageCenter.vue";
import CancelScan from "./CancelScan.vue";
import ScanStatus from "./ScanStatus.vue";
import { coverage } from "./scanReview";
import "./inventory-results.css";
import { Info, ListFilter, X } from "@lucide/vue";

import { invoke } from "@tauri-apps/api/core";
import Report from "./Report.vue";
import ExplainScan from "./ExplainScan.vue";
import ModelReview from "./ModelReview.vue";
import Processes from "./Processes.vue";
import LocalEdits from "./LocalEdits.vue";
import Projects from "./Projects.vue";
import ScanCatalog from "./ScanCatalog.vue";
import ScanChoices from "./ScanChoices.vue";
import DiskScan from "./DiskScan.vue";
import {useDevelopment} from "./development";
const development=useDevelopment();
import DeskPanel from "./DeskPanel.vue";
import { computed, nextTick, ref, onMounted, onUnmounted, watch } from "vue";
import {
  ExternalLink, Settings, Inbox, Keyboard, Power,
  Activity,
  Cpu,
  CopyCheck,
  ListChecks,
  HardDrive,
  History,
  FolderOpen,
  Search,
  ShieldCheck,
  Files,
  ChevronLeft,
  ChevronRight,
  Square,
  FolderSearch,
  Clock3,
} from "@lucide/vue";
import { useInventory } from "./inventory";
import LocalMonitor from "./LocalMonitor.vue";
import {scanTime} from "./scanTime";
import ScanTreemap from "./ScanTreemap.vue";
import DuplicateCheck from "./DuplicateCheck.vue";
import SpaceDetails from "./SpaceDetails.vue";
import type { SpaceSelection } from "./space";
import AccessSettings from "./AccessSettings.vue";
const settings = ref(false);
import { provideHub } from "./hubPresence";
const { grants, configured: hubConfigured, restricted, paired, pairing, refresh: refreshPairing } = provideHub();
const connected = ref<boolean>();
const canReceive = ref(false);
const receiverVerified = ref(false);
const monitorLink = ref("checking");
const projectScope = ref("正在检查…");
const pendingDevice = ref<"pendingCheck" | "recovering" | "checking" | "awaiting" | "">("");
let connectionTimer = 0, deviceRead = 0;
async function checkDevice() {
  const current = ++deviceRead;
  clearTimeout(connectionTimer);
  if (document.hidden) return;
  try {
    const link = await invoke<{
      projects: number;
      receiverCheck?: string;
      model?: string;
      phase?: string;
      monitor?: boolean;
      monitorCheck?: string;
    } | null>("assistant_connection", {
      start: null,
      forget: null,
      open: false,
    });
    if (current !== deviceRead) return;
    connected.value = !!link?.projects && !restricted.value;
    receiverVerified.value = link?.receiverCheck === "verified";
    canReceive.value = receptionReady(link?.receiverCheck, link?.model);
    if (connected.value && !offline.value) void development.refresh();
    monitorLink.value = !link
      ? "unbound"
      : link.projects
        ? link.monitor
          ? link.monitorCheck === "ready"
            ? "enabled"
            : link.monitorCheck === "denied" || link.monitorCheck === "offline"
              ? link.monitorCheck
              : "probing"
          : "unsupported"
        : (link.phase ?? "checking");
    projectScope.value = link?.projects
      ? "可接收 " + link.projects + " 个项目的审核任务。"
      : !link
        ? "尚未开启工单审核。"
        : link.phase === "unavailable"
          ? "暂时无法核对项目范围。"
          : link.phase === "recovering" || link.phase === "checking"
            ? "正在核对 Hub 连接。"
            : "等待 Hub 确认连接。";
    pendingDevice.value = !link
      ? ""
      : link.phase === "unavailable"
        ? "pendingCheck"
        : link.phase === "recovering"
          ? "recovering"
          : link.phase === "checking"
            ? "checking"
            : "awaiting";
  } catch {
    if (current !== deviceRead) return;
    connected.value = undefined;
    monitorLink.value = "unavailable";
    projectScope.value = "暂时无法读取项目范围。";
  }
  connectionTimer = window.setTimeout(checkDevice, 8000);
}
watch(hubConfigured, enabled => {
  if (!enabled) {
    connected.value = false;
    development.clear();
  }
});
import type { Metric } from "./monitor";
const metric = ref<Metric | "gpu" | "receive" | "send" | "read" | "write">(
  "cpu",
);
const historyLimit = ref(30);
import SavedAnswer from "./SavedAnswer.vue";
import Proposal from "./Proposal.vue";
import TaskHistory from "./TaskHistory.vue";

const saved = ref<InstanceType<typeof SavedAnswer>>();
import FileReview from "./FileReview.vue";
import Cleanup from "./Cleanup.vue";
import WazaPage from "./WazaPage.vue";
type Section =
  | "waza"
  | "all" | "storage" | "scan" | "dupes" | "scanHistory" | "policies" | "restore"
  | "home"
  | "library"
  | "files"
  | "history"
  | "monitor"
  | "cleanup"
  | "protection"
  | "tasks"
  | "edits"
  | "report"
  | "processes";
const section = ref<Section>(initialPage());
import ModelLibrary from "./ModelLibrary.vue";
import DeviceSummary from "./DeviceSummary.vue";
const deviceDrawer=ref(false);
async function inspectDevice(page: "hub" | "device") {
  deviceDrawer.value=false;
  await nextTick();
  await go({page, id:"details"});
}
import { useNavigation, reveal, type Destination } from "./deckNavigation";
import { Boxes, ChartPie, BookOpen } from "@lucide/vue";
const en = computed(()=>language()==="en-US");
const localKeys = ["files","savedFolders","projects","history"] as const;
const railKeys = [...localKeys,"storage","monitor","tools","overview","tasks","usage"];
const grouped = ref(false);
try { grouped.value = localStorage.getItem("wumode.deck.grouped") === "1" } catch { /* optional preference */ }
function revealShortcut(event: FocusEvent) {
  const button = event.target;
  if (button instanceof HTMLElement) button.scrollIntoView?.({block:"nearest", inline:"nearest",behavior:"instant"});
}
function switchRail(){
  grouped.value = !grouped.value;
  mini.value = false;
  more.value = false;
  try { localStorage.setItem("wumode.deck.grouped", grouped.value?"1":"0") } catch { /* use this session */ }
  nextTick(()=> (onBase.value?opener:altOpener).value?.focus());
}
const folderCleanup = ref<boolean>();
async function fromFolder(id:string) {
  pane.value="projects";
  await nextTick();
  projectPanel.value?.showIndex(id);
}
async function fromProject(id:string) {
  pane.value="scope";
  await nextTick();
  savedPanel.value?.revealFolder(id);
}
async function openProjectIndex(){
  await go({page:"files"});
  if (store.archived) await store.reopen(null);
  pane.value="projects";
  await nextTick();
  if (section.value!=="files" || pane.value!=="projects") return;
  savedPanel.value?.show();
  projectPanel.value?.showIndex();
}
function localPage() {
  if (settings.value) return;
  if (historyView.value) return "history";
  if (section.value !== "files") return;
  if (pane.value === "projects") return "projects";
  return activePane.value === "scope" ? "savedFolders" : "files";
}
function railInfo(id:string) {
  if (id==="projects") return {title:en.value?"Project list":"项目列表",icon:FolderGit2,workspace:false};
  if (id==="history") return {title:ui.value.history,icon:History,workspace:false};
  return info(id);
}
function visitRail(id:string) {
  if (id==="projects") return openProjectIndex();
  goFeature(id);
}
async function chooseModelFolders() {
  if (section.value!=="files" && !await go({page:"files"})) return;
  if (section.value!=="files" || store.busy) return;
  pane.value="disk";
  await nextTick();
  if (diskPanel.value && activePane.value==="disk") {
    diskPanel.value.mode="models";
    diskPanel.value.focusScope();
  }
}
async function openHomeFolders(target?: "drives" | "import") {
  if (!await go({page: "files"}) || section.value !== "files") return;
  if (store.archived) await store.reopen(null);
  if (target) {
    pane.value = "disk";
    await nextTick();
    if (section.value !== "files" || activePane.value !== "disk") return;
    if (target === "drives" && diskPanel.value) {
      diskPanel.value.mode = "files";
      windowToTop();
      return diskPanel.value.focusScope();
    }
    const button = document.querySelector<HTMLButtonElement>("[data-import-list]");
    if (button) return button.focus();
  }
  await scopePanel();
  if (section.value === "files" && activePane.value === "scope")
    document.querySelector<HTMLButtonElement>("[data-folder-scope]")?.focus();
}
const newWindow = computed(() => en.value ? "Opens in the workspace window" : "在独立工作区窗口打开");
const taskCount = computed(() => (store.state.batch?.length || 0) + development.active.length + development.pending.length);
function current(page: Section | "projects" | "tools" | "device" | "settings") {
  if (settings.value) {
    const tab = access.value?.tab ?? settingsTab.value;
    return page === (tab === 1 ? "tools" : tab === 2 ? "device" : "settings") ? "page" : undefined;
  }
  const projects = section.value === "files" && pane.value === "projects";
  return page === (projects ? "projects" : section.value) ? "page" : undefined;
}
const discoveryPanels=ref<InstanceType<typeof DiscoveryPanels>>();
const modelLibrary=ref<InstanceType<typeof ModelLibrary>>();
const processesPanel=ref<InstanceType<typeof Processes>>();
const finder=ref<InstanceType<typeof FunctionSearch>>();
const directoryPanel=ref<InstanceType<typeof FeatureDirectory>>();
const navOpen=ref(false),mini=ref(false),more=ref(false);
const navigation=ref<HTMLElement>(),content=ref<HTMLElement>(),opener=ref<HTMLButtonElement>();
const overlays=["storage","scan","dupes","scanHistory","policies","restore"];
const homeVisited=ref(section.value==="home"); watch(section,value=>{if(value==="home")homeVisited.value=true});
const base=ref<"home"|"all">("home");
const onBase=computed(()=>!settings.value && (["home","all",...overlays].includes(section.value)));
const currentPage=ref<string>(section.value);
watch(currentPage, () => {
  navigation.value?.querySelector<HTMLElement>(".rail-pages [aria-current=page]")?.scrollIntoView?.({block:"nearest", behavior:"instant"});
}, {flush:"post"});
const localNotice=ref<"terminal" | "permission" | false>(false);
function dismissRouteAlert() {
 workspaceError.value=false;
 localNotice.value=false;
}
function inspectUnavailableRoute() {
 dismissRouteAlert();
 const device = document.querySelector<HTMLElement>(".desk nav .device");
 if (device?.getClientRects().length) device.focus({preventScroll:true});
 else document.querySelector<HTMLElement>(".find-start")?.focus({preventScroll:true});
 void go("device");
}
const online=computed(()=>grants.value.hub&&!offline.value);
const pairingLabel = computed(() => ({
  loading: en.value ? "Checking pairing" : "核对配对中",
  restricted: en.value ? "Restricted" : "访问受限",
  unknown: en.value ? "Pairing unknown" : "配对待核实",
  offline: en.value ? "Network offline" : "网络离线",
  paired: connected.value === undefined ? (en.value ? "Checking receiver" : "核对接收状态")
    : connected.value && !store.state.paused ? (en.value ? "Receiver online" : "任务接收在线")
    : (en.value ? "Receiver offline" : "任务接收离线"),
  unpaired: en.value ? "Local mode" : "独立运行",
})[pairing.value.status]);
function maintenanceFolder(){
  return trail.at(-1)?.origin?.closest<HTMLElement>("[data-maintenance]")?.dataset.maintenance;
}
const trail:{dest:Destination;scroll:number;origin:HTMLElement|null}[]=[];
let currentDestination:Destination={page:section.value as Destination["page"]};
const go=useNavigation(false, navigate, ()=>workspaceError.value=true, d=>{
 const feature=info(featureId(d.page));
 if(d.page!=="terminal" && (!feature || accessible(feature,grants.value)))return true;
 workspaceError.value=false;
 localNotice.value=d.page==="terminal"?"terminal":"permission";
 return false;
});
const altOpener=ref<HTMLButtonElement>();
function hideNav(){
 if(!navOpen.value)return;
 navOpen.value=false;
 nextTick(()=>(onBase.value?opener:altOpener).value?.focus());
}
// Secondary views live next to the workbench, outside discovery-main.
// Disable their controls only for the lifetime of the narrow drawer.
watch(navOpen, (open, _, cleanup) => {
  const shell = navigation.value?.closest(".discovery-skin");
  if (!open || !shell?.parentElement) return;
  const siblings = Array.from(shell.parentElement.children).filter(
    (node): node is HTMLElement => node !== shell && node instanceof HTMLElement && !node.inert,
  );
  for (const node of siblings) node.inert = true;
  cleanup(() => { for (const node of siblings) node.inert = false; });
}, {flush:"post"});
function toggleMenu(){
 more.value=false;
 if(innerWidth>760){mini.value=!mini.value;return}
 navOpen.value=true;
 nextTick(()=>{
  const nav=navigation.value;
  (nav?.querySelector<HTMLElement>("[aria-current=page]") ?? nav?.querySelector("button"))?.focus();
 });
}
function sizeRail(){
 if(innerWidth>760 && navOpen.value){
   const onClose = document.activeElement?.matches(".desk > nav .brand button");
   navOpen.value=false;
   if(onClose) nextTick(()=>navigation.value?.querySelector<HTMLElement>("[aria-current=page]")?.focus());
 }
}
onMounted(()=>window.addEventListener("resize",sizeRail));
onUnmounted(()=>window.removeEventListener("resize",sizeRail));
async function followNotice(item:FollowUp) {
 if (item.page!=="tasks") return goFeature(item.page);
 if (!item.proposal) return go({page:"tasks",request:item.request});
 await go({page:"tasks"});
 if (section.value==="tasks") await showTasks(item.request,0);
}
function goFeature(id:string,projectRoot?:number[]){
 workspaceError.value=false;
 more.value=false;
 hideNav();
 if(id==="treeRestore") return void go({page:"cleanup",id:"treeRestore"});
 if(id==="requestHistory"){discoveryPanels.value?.open("requestHistory");return}
 void go({page:id,projectRoot});
}
function completed(){goFeature("home");nextTick(()=>content.value?.querySelector<HTMLElement>(".priority")?.focus())}
async function goBack(){
 const last=trail.pop();
 await navigate(last?.dest??{page:base.value},true);
 await nextTick();
 if(onBase.value&&content.value)content.value.scrollTop=last?.scroll??0;
 else window.scrollTo(0,last?.scroll??0);
 if(last?.origin?.isConnected && last.origin.getClientRects().length)last.origin.focus({preventScroll:true});
 else if(!document.querySelector("dialog[open]"))skipToContent();
}
watch(grants,()=>{
 const f=info(currentPage.value);
 if(f&&!accessible(f,grants.value)){void navigate({page:"home"});localNotice.value="permission"}
});
let navigationVersion=0;
function activeRail(){
 if(localPage())return localPage();
 if(onBase.value)return base.value;
 if(settings.value && !["check","model","tools","quota"].includes(currentPage.value))return "settings";
 return (["home","overview","tasks","tools","usage","monitor","storage","settings"])[info(currentPage.value)?.g??6];
}
async function navigate(d:Destination,back=false) {
 workspaceError.value=false;
 const page=d.page,id=featureId(page),f=info(id);
 const version=++navigationVersion;
 hideNav();
 more.value=false;
 localNotice.value=false;
 if(page==="terminal" || (f&&!accessible(f,grants.value))){
   localNotice.value=page==="terminal"?"terminal":"permission";
   return false;
 }
 if(page==="device" && d.id!=="details"){
   deviceDrawer.value=true;
   return;
 }
 deviceDrawer.value=false;
 if(page==="savedFolders")return openHomeFolders();
 if(page==="inbox")return panel.value?.open("inbox");
 if(page==="projects"||page==="register"||page==="layout"||page==="new-task"){
   discoveryPanels.value?.open(page==="new-task"?"newTask":page,d.projectRoot);
   return;
 }
 if(!back){
   if(page==="home"||page==="all")trail.length=0;
   else if(page!==currentDestination.page || d.project!==currentDestination.project){
     trail.push({dest:currentDestination,scroll:onBase.value?content.value?.scrollTop||0:window.scrollY,origin:document.activeElement as HTMLElement});
   }
 }
 currentDestination=d;
 currentPage.value=id;
 if(page==="home"||page==="all"){
   base.value=page;settings.value=false;section.value=page;
   if(!back){
    directoryPanel.value?.reset();
    await nextTick();
    if(content.value)content.value.scrollTop=0;
    content.value?.querySelector("h1")?.focus({preventScroll:true});
   }
   return;
 }
 if(["tools","quota","settings","device","hub","check","model","update"].includes(page)){
   if(overlays.includes(section.value))section.value=base.value;
   configure(page==="update"?3:page==="device"||page==="hub"?2:page==="settings"?0:1);
   await nextTick();
 }else{
   settings.value=false;
   if(!back && ["files","history","processes","monitor","cleanup","report","tasks","protection"].includes(page)){
     clearOrigins();
     previousScroll=page==="cleanup"?cleanupTop:0;
     nextTick(()=>{if(window.scrollY!==previousScroll)window.scrollTo(0,previousScroll)});
   }
   switch(page){
     case "tasks":case "ticket-review":case "external-index":
       await showTasks(undefined, page === "tasks" && !back && !d.request ? 0 : undefined);
       if(d.request)return historyPanel.value?.locate(d.request);
       break;
     case "waza":section.value="waza";break;
     case "files":
       section.value="files";
       if(!back) {
         if(store.archived) await store.reopen(null);
         pane.value=undefined;
         windowToTop();
       }
       break;
     case "library":case "workflow":
       section.value="library";
       await nextTick();
       if(page==="workflow" && version===navigationVersion)modelLibrary.value?.revealWorkflow();
       break;
     case "monitor":
       if(d.id==="workflow-memory")metric.value="memory";
       openMonitor();break;
     case "docker":case "resident":case "processes":
       section.value="processes"; processesVisited.value=true;
       await nextTick();if(version===navigationVersion)processesPanel.value?.select(page);
       break;
     case "storage":case "scan":case "dupes":case "scanHistory":case "policies":case "restore":
       section.value=page;return;
     case "report":case "cleanup":case "protection":case "history":section.value=page;break;
   }
 }
 await nextTick();
 if(version!==navigationVersion || page==="settings")return;
 if(page==="cleanup" && d.id==="treeRestore") return cleanupPanel.value?.openTreeRecovery();
 if(!await reveal(page) && version===navigationVersion)skipToContent();
}
const ranking = ref(true);
const selection = ref<SpaceSelection>();
const modelSettings = ref(false);
const access = ref<InstanceType<typeof AccessSettings>>();
const settingsTab = ref(0);
function configure(index = 0) {
  settingsTab.value = index;
  if (settings.value) access.value?.select(index);
  else settings.value = true;
}
function skipToContent() {
  const title = Array.from(document.querySelectorAll<HTMLElement>("main h1, main")).find(el => el.getClientRects().length);
  if (!title) return;
  const heading = title.querySelector<HTMLElement>("h1") || title;
  heading.tabIndex = -1;
  heading.focus();
}
watch(settings, (open) => {
  if (!open) modelSettings.value = false;
});

function modelFiles() {
  ranking.value = false;
  void store.showModels(true);
  nextTick(() =>
    document
      .querySelector("[data-model-filter]")
      ?.scrollIntoView?.({ block: "center" }),
  );
}
const diskPanel = ref<InstanceType<typeof DiskScan>>();
const specialPreset = computed(() => diskPanel.value && diskPanel.value.mode !== "files" ? diskPanel.value.preset : "");
async function prepareCleanup() {
  section.value = "files";
  pane.value = "scope";
  await nextTick();
  await store.start(false, false, false);
}
const monitoring = computed(() => section.value === "monitor");
const monitorActive = ref(false);
const stopStatus = ref("");
const retryStop = ref(false);
function updateStop(status: string, retry: boolean) {
  stopStatus.value = status;
  retryStop.value = retry;
}
const monitor = ref<InstanceType<typeof LocalMonitor>>();
const historyPoint = ref<{ id: number; top: number }>();
async function showInventory(id: number) {
  // Retain the single-folder dialog in the back stack (change folder / batch cleanup).
  if (!store.history.some(row => row.id === id && row.available !== false)) return;
  if (!await go({page:"files"}) || section.value!=="files") return;
  if (store.last?.id !== id) await store.reopen(id);
  pane.value="results";
  windowToTop();
}
function openResult(id: number) {
  if (store.last?.id !== id) {
    if (!store.history.some((r) => r.id === id && r.available)) return;
    ranking.value = false;
    category.value = "map";
    void store.reopen(id);
  }
  pane.value = "results";
  cleanupOrigin.value = undefined;
  historyPoint.value = { id, top: window.scrollY };
  section.value = "files";
  nextTick(() =>
    document.querySelector<HTMLElement>("[data-back-history]")?.focus(),
  );
}
function backToHistory() {
  const saved = historyPoint.value;
  historyPoint.value = undefined;
  section.value = "history";
  nextTick(() => {
    if (!saved) return;
    const anchor = document.querySelector<HTMLElement>(`[data-scan-row="${saved.id}"]`);
    const group = anchor?.closest("details");
    if (group) group.open = true;
    anchor?.focus({ preventScroll: true });
    window.scrollTo(0, saved.top);
  });
}
const returnPoint = ref<{ top: number; focus: HTMLElement | null } | null>(null);
function openInventory(history: boolean, modelsOnly = false) {
  ranking.value = false;
  historyPoint.value = undefined;
  returnPoint.value = {
    top: window.scrollY,
    focus: document.activeElement as HTMLElement | null,
  };

  section.value = history ? "history" : "files";
  if (!history) void store.showModels(modelsOnly);
  nextTick(() => {
    window.scrollTo(0, 0);
    document.querySelector<HTMLElement>("[data-return]")?.focus();
  });
}
function openMonitor() {
  historyPoint.value = undefined;
  section.value = "monitor";
  const saved = returnPoint.value;
  returnPoint.value = null;
  if (saved)
    nextTick(() => {
      saved.focus?.focus({ preventScroll: true });
      window.scrollTo(0, saved.top);
    });
}
const startupChecks = {
  checking: "正在通过 Client 核对 Hub 执行记录…",
  expired: "Hub 授权已到期，请在设置中重新核对。",
  matched: "已核对 Hub 执行记录。此结果仅供查看。",
  mismatch: "绑定或执行记录与 Hub 不一致，未接管任务。",
  unavailable: "未能核对 Hub 执行记录。本机盘点仍可使用。",
};
const store = useInventory();
const maintenanceDismissed = ref(false);
const maintenance = computed(() => {
  const phase = store.state.inventory_maintenance;
  return store.stale || (phase === "complete" && maintenanceDismissed.value) ? null : phase;
});
const pane = ref<"results" | "scope" | "projects" | "disk">();
function openFiles() {
  if (pane.value === "projects") pane.value = undefined;
  section.value = "files";
}
const activePane = computed(
  () => pane.value === "projects" ? "scope" : pane.value ?? (store.last ? "results" : "disk"),
);
// Keep drive discoveries available after a narrow folder scan.
import type { Candidate } from "./suggestions";
const reviewId = ref<number>();
watch(()=>store.last?.id,()=>{reviewId.value=undefined});
async function reviewFolders(items: Candidate[] = []) {
  reviewId.value=store.last?.id;
  pane.value="scope";
  await nextTick();
  savedPanel.value?.review(items);
}
const catalogId = computed(() => {
  if (reviewId.value != null && reviewId.value === store.last?.id) return reviewId.value;
  if (activePane.value !== "scope" || store.archived || store.combined)
    return store.last?.id;
  const drives = new Map<string, number>();
  for (const scan of store.history) {
    if (!scan.available || !["complete", "partial"].includes(scan.status)) continue;
    for (const [i, range] of (scan.ranges ?? []).entries()) {
      const root = rangePath(range).toUpperCase();
      if (!/^[A-Z]:\\$/.test(root) || drives.has(root)) continue;
      if (range.length !== 3 && !range.startsWith(root[0] + "盘-" + (i+1) + " · ")) continue;
      drives.set(root, scan.id);
    }
  }
  const sources = new Set(drives.values());
  if (!sources.size) return store.last?.id;
  const anchor = Math.max(...sources);
  return sources.size > 1 ? -anchor : anchor;
});
const category = ref("map");
const duplicatePanel = ref(false);
function driveSource(range: string) {
  const root = rangePath(range);
  return store.history.find(
    (s) =>
      s.available &&
      ["partial", "complete"].includes(s.status) &&
      s.ranges?.some(
        (r) => rangePath(r).toLowerCase() === root.toLowerCase(),
      ),
  );
}
const clockNow=ref(new Date());
let dateTimer = 0;
const drives=computed(()=>(store.combined?.ranges??[]).flatMap(range=>{
  const scan=driveSource(range);
  const name=range.split(" · ")[0];
  const stale=!!scan && clockNow.value.getTime()-scan.started*1000>=7*86400000;
  return scan?[{range,scan,name,caption:name.replace(/^([a-z])盘$/i,"$1:"),stale}]:[];
}));
const currentDrive=computed(()=>store.last?.id===store.combined?.id?drives.value.find(d=>d.name===store.mapDirs[0]):undefined);
const shownScan=computed(()=>currentDrive.value?.scan??store.last);
const scanCaption = computed(() => {
  const scan = shownScan.value;
  if (historyView.value) return "按磁盘查看最近结果，展开可查看早期记录";
  if (!scan) return "选择要检查的范围，自动发现以后需要关注的位置。";
  const time = scanTime(scan.started, clockNow.value);
  if (store.archived) return tr("历史快照 · 盘点开始于 {0}", time);
  if (historyPoint.value?.id === scan.id) return tr("盘点开始于 {0}", time);
  if (currentDrive.value) return tr("{0} · 上次扫描 {1}", currentDrive.value.name, time);
  return tr(scan.id < 0 ? "最近更新 · " : "上次扫描 · ") + time;
});
const resultIssue=computed(()=>{
  const scan=shownScan.value;
  if (!scan || store.archived) return "";
  if (scan.available === false) return tr("明细已失效");
  const issue = [
    scan.errors ? tr("{0} 项无法读取", scan.errors) : "",
    scan.offline ? tr("{0} 项离线", scan.offline) : "",
  ].filter(Boolean).join(en.value ? ", " : "，") || (scan.status === "partial" ? tr("扫描部分完成") : "");
  return issue && currentDrive.value ? tr("来源扫描 · {0}", issue) : issue;
});
const combinedSources = computed(() => {
  const sources = new Map<number, { scan: (typeof store.history)[number]; roots: string[] }>();
  for (const range of store.combined?.ranges ?? []) {
    if(currentDrive.value && range!==currentDrive.value.range)continue;
    const scan = driveSource(range);
    if (!scan) continue;
    if (!sources.has(scan.id)) sources.set(scan.id, { scan, roots: [] });
    sources.get(scan.id)!.roots.push(range);
  }
  return [...sources.values()];
});
async function browseDrive(range: string) {
  if (store.last?.id !== store.combined?.id) await store.reopen(null);
  store.modelsOnly=false;
  store.mapDirs = [range.split(" · ")[0]];
  store.filter = "";
}
watch(
  [
    () => store.last?.id,
    () => store.mapDirs,
    () => store.state.busy,
  ],
  () => {
    selection.value = undefined;
    duplicatePanel.value = false;
  },
);
const catalogPanel = ref<InstanceType<typeof ScanCatalog>>();
async function toolsPage() {
  if (!store.last) return;
  section.value = "files";
  pane.value = "results";
  await nextTick();
  catalogPanel.value?.cachePage();
  await nextTick();
  const current = document.querySelector<HTMLElement>(".catalog [aria-pressed='true']");
  current?.focus({ preventScroll: true });
  current?.scrollIntoView?.({ block: "center" });
}
const rules = ref<HTMLDialogElement>();
const rangeSearch = ref("");
function rangePath(raw: string) {
  return raw.replace(/^[a-z]盘(?:-\d+)? · /i, "");
}
function rangeSummary(ranges?: string[]) {
  if (!ranges?.length) return "未记录范围";
  if (ranges.length <= 4 && ranges.every((r) => /^[a-z]盘$/i.test(r)))
    return ranges.join("、");
  const paths = ranges.map(rangePath);
  const disks = [
    ...new Set(
      paths
        .map((p) => p.match(/^([a-z]):/i)?.[1]?.toUpperCase())
        .filter(Boolean),
    ),
  ];
  const drives = paths.filter((p) => /^[a-z]:\\?$/i.test(p)).length;
  const dirs = paths.length - drives;
  if (paths.length === 1)
    return drives
      ? disks[0] + " 盘"
      : paths[0].split("\\").filter(Boolean).pop();
  const where =
    disks.length > 3
      ? disks.length + " 个磁盘"
      : disks.map((d) => d + " 盘").join("、");
  return [where, drives ? drives + " 个整盘" : "", dirs ? dirs + " 个目录" : ""]
    .filter(Boolean)
    .join(" · ");
}
const visibleRanges = computed(() =>
  (currentDrive.value?[currentDrive.value.range]:(store.last?.ranges ?? []))
    .map(rangePath)
    .filter((path) =>
      path.toLowerCase().includes(rangeSearch.value.trim().toLowerCase()),
    ),
);
const rangeDialog = ref<HTMLDialogElement>();
const cleanupPanel = ref<InstanceType<typeof Cleanup>>();
const cleanupVisited = ref(section.value === "cleanup");
async function openWorkspaceCleanup(event: Event) {
  const id = (event as CustomEvent).detail;
  if (typeof id !== "string") return;
  await navigate({page:"cleanup"});
  if (section.value !== "cleanup") return;
  await nextTick();
  cleanupPanel.value?.openWorkspace(id);
}
const processesVisited = ref(false);
let cleanupTop = 0;
function openScopedCleanup() {
  cleanupTop = 0;
  cleanupPanel.value?.scopeChanged();
  section.value = "cleanup";
}
const cleanupOrigin = ref<{ top: number; focus: HTMLElement | null }>();
function clearOrigins() {
  historyPoint.value = undefined;
  returnPoint.value = null;
  cleanupOrigin.value = undefined;
}
function leaveCleanup(target: "protection" | "tools" | "disk") {
  clearOrigins();
  cleanupOrigin.value = { top: window.scrollY, focus: document.activeElement as HTMLElement };
  if (target === "tools") return toolsPage();
  if (target === "disk") pane.value = "disk";
  section.value = target === "disk" ? "files" : "protection";
  if (target === "disk") nextTick(() => document.querySelector<HTMLElement>("[data-back-cleanup]")?.focus());
}
function backToCleanup() {
  const saved = cleanupOrigin.value;
  cleanupOrigin.value = undefined;
  section.value = "cleanup";
  nextTick(() => {
    saved?.focus?.focus({ preventScroll: true });
    window.scrollTo(0, saved?.top || 0);
  });
}
watch(section, dest => {
  if (dest !== "files" && dest !== "protection") cleanupOrigin.value = undefined;
  if (dest !== "files" && dest !== "history") {
    returnPoint.value = null;
    historyPoint.value = undefined;
  }
});
const projectPanel = ref<InstanceType<typeof Projects>>();
const savedPanel = ref<InstanceType<typeof ScanChoices>>();
watch(savedPanel, (panel) => {
  if (panel && activePane.value === "scope") panel.show();
});
function windowToTop(){
  nextTick(()=>{
    if (section.value !== "files") return;
    if (window.scrollY) window.scrollTo(0,0);
    document.querySelector(".inventory-view:not(.clean-view)")?.scrollTo?.({top:0});
  });

}
async function scopePanel() {
  pane.value = "scope";
  await nextTick();
  savedPanel.value?.show();
}
watch(
  () => store.latest?.id,
  (id, prev) => {
    if (activePane.value==="scope" && projectPanel.value?.editing) return;
    if (id && prev !== id && !store.state.busy) {
      pane.value = "results";
      category.value = "map";
      if (section.value === "files") windowToTop();
    }
  },
);
watch(
  () => store.last?.id,
  () => {
    category.value = "map";
  },
);
watch(section, (next, previous) => {
  selection.value=undefined;
  if (previous === "cleanup" && !settings.value) cleanupTop = window.scrollY;
  if (next === "cleanup") {
    cleanupVisited.value = true;
    nextTick(() => {
      if (section.value === "cleanup") window.scrollTo(0, cleanupTop);
    });
  }
  if(next==="processes") processesVisited.value=true;
});
watch(
  () => store.state.start_settings,
  (start) => {
    if (start) goFeature("device");
  },
  { once: true },
);
let previousScroll = 0;
watch(settings, (open) => {
  if (open) previousScroll = window.scrollY;
  nextTick(() => window.scrollTo(0, open ? 0 : previousScroll));
});
// A connectivity hint can invalidate a result, never grant access. Wait for
// the native sequence barrier before displaying either polling stream again.
const offline = ref(!navigator.onLine);
const bindingFloor = ref(0);
const masked = computed(
  () =>
    offline.value || store.stale || store.state.sequence < bindingFloor.value,
);
watchReminders(
  () => online.value && !masked.value,
  () => grants.value.budget,
  () => !document.hidden && (section.value==="tasks" || !!document.querySelector("dialog[open]")),
);
let transition = 0;
let resumeBinding = false;
async function connectionChanged(event?: Event) {
  const token = ++transition;
  resumeBinding = false;
  offline.value = event ? event.type === "offline" : !navigator.onLine;
  bindingFloor.value = Infinity;
  try {
    const sequence = await invoke<number>("invalidate_binding");
    if (
      !active ||
      token !== transition ||
      !Number.isSafeInteger(sequence) ||
      sequence < 0
    )
      return;
    bindingFloor.value = sequence;
    if (!offline.value && store.state.startup_check) {
      if (document.hidden) resumeBinding = true;
      else await invoke("recheck_binding");
    }
    if (active && token === transition) void store.refresh(true);
  } catch {
    // Keep an unconfirmed barrier masked. Local controls stay independent.
  }
}
const excludePrivate = ref(false);
const historyView = computed(() => section.value === "history");
async function showInspectionHistory() {
  settings.value = false;
  section.value = "history";
  await nextTick();
  document.querySelector<HTMLElement>(".inspection-history [data-health]")?.focus();
}
const hash = false,
  reconcile = false;
const panel = ref<InstanceType<typeof DeskPanel>>();
const size = (n: number | null) => {
  if (n === null) return "未知";
  const index =
    n > 0 ? Math.min(4, Math.floor(Math.log(n) / Math.log(1024))) : 0;
  return (
    (n / 1024 ** index).toLocaleString(language(), { maximumFractionDigits: 1 }) +
    " " +
    ["B", "KiB", "MiB", "GiB", "TiB"][index]
  );
};
const date = (n: number) =>
  new Date(n * 1000).toLocaleString(language(), { hour12: false });
const labels: Record<string, string> = {
  complete: "已完成",
  pending: "准备中",
  running: "扫描中",
  interrupted: "已中断",
  offline: "卷离线",
  partial: "部分完成",
  cancelled: "已取消",
  other: "普通文件",
  model: "模型",
  model_disabled: "已停用",
  model_partial: "下载未完成",
  model_blob: "缓存候选",
  temporary: "临时文件",
  protected: "受保护",
};
let timer = 0,
  debounce = 0,
  active = true;
let pollGeneration = 0;
async function tick(generation: number) {
  if (!active || document.hidden || generation !== pollGeneration) return;
  await store.refresh(true);
  if (active && generation === pollGeneration)
    timer = window.setTimeout(
      () => tick(generation),
      store.busy ||
            store.state.batch?.some((t) =>
              ["checking", "running", "sending", "syncing"].includes(t.status),
            ) ||
            (store.state.proposal &&
              ![
                "proposed",
                "applied",
                "unknown",
                "declined",
                "withdrawn",
                "stopped",
              ].includes(store.state.proposal.phase))
          ? 250
          : 1500,
    );
}
watch(
  () => store.filter,
  () => {
    clearTimeout(debounce);
    debounce = window.setTimeout(() => store.load(), 180);
  },
);
watch(
  () => store.modelsOnly,
  () => {
    clearTimeout(debounce);
    void store.load();
  },
);
const workspaceError = ref(false);
const historyPanel = ref<InstanceType<typeof TaskHistory>>();
async function workspaceTask(event: Event) {
  const request = (event as CustomEvent).detail;
  if (typeof request !== "string") return;
  await showTasks();
  if (request) historyPanel.value?.locate(request);
}
async function showTasks(request?: string, view?: 0 | 1) {
  settings.value = false;
  section.value = "tasks";
  await nextTick();
  if (view !== undefined) historyPanel.value?.showView(view);
  if (request) {
    const target = Array.from(
      document.querySelectorAll<HTMLElement>("[data-proposal-request]"),
    ).find((el) => el.dataset.proposalRequest === request);
    if (target) {
      target.focus();
      target.scrollIntoView?.({ block: "center" });
      return;
    }
  }
  document.querySelector<HTMLElement>("[data-tasks]")?.focus();
}
function keys(e: KeyboardEvent) {
  if (
    !panel.value?.$el.isConnected ||
    e.defaultPrevented ||
    e.isComposing ||
    e.metaKey ||
    document.querySelector("dialog[open]")
  )
    return;
  const plain = !e.altKey && !e.ctrlKey && !e.shiftKey;
  if(plain && e.key==="Escape" && (navOpen.value||more.value)){
    e.preventDefault();more.value=false;hideNav();return;
  }
  if(navOpen.value && e.key==="Tab" && navigation.value){
    const choices=Array.from(navigation.value.querySelectorAll<HTMLButtonElement>("button:enabled")).filter(el=>el.getClientRects().length);
    if(choices.length){
      e.preventDefault();
      const at=choices.indexOf(document.activeElement as HTMLButtonElement);
      choices[(at+(e.shiftKey?-1:1)+choices.length)%choices.length].focus();
    }
    return;
  }
  const page =
    plain && e.key === "F1"
      ? "help"
      : e.altKey && !e.ctrlKey && !e.shiftKey && e.key === "Home"
        ? "inbox"
        : e.ctrlKey && e.shiftKey && !e.altKey && e.key.toLowerCase() === "e"
          ? "access"
          : null;
  if (page) {
    hideNav();
    e.preventDefault();
    if (!e.repeat) {
      if (page === "access") goFeature("settings");
      else panel.value?.open(page);
    }
    return;
  }
  if (settings.value) {
    if (plain && !e.repeat && e.key === "Escape") void goBack();
    return;
  }
  const filter = !navOpen.value && (section.value === "files" || historyView.value) ? document.querySelector<HTMLInputElement>(
    "main input[data-filter]",
  ) : null;
  if (
    e.ctrlKey &&
    !e.altKey &&
    !e.shiftKey &&
    e.key.toLowerCase() === "f" &&
    filter
  ) {
    e.preventDefault();
    filter.focus();
    filter.select();
    return;
  }
  if (!plain) return;
  const focus = document.activeElement;
  if (e.key === "Escape" && filter && focus === filter) {
    e.preventDefault();
    filter.value = "";
    filter.dispatchEvent(new Event("input", { bubbles: true }));
    return;
  }
  const details = focus?.closest<HTMLDetailsElement>(
    "main td details[open],main details.install[open]",
  );
  if (e.key === "Escape" && details) {
    e.preventDefault();
    details.open = false;
    details.querySelector("summary")?.focus();
    return;
  }
  if(e.key==="Escape"&&!e.repeat && trail.length){
    e.preventDefault();void goBack();return;
  }
  if (!focus?.matches("main td details summary")) return;
  if (e.key === "Enter" && focus instanceof HTMLElement) {
    e.preventDefault();
    if (!e.repeat) focus.click();
    return;
  }
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    const list = Array.from(
      document.querySelectorAll<HTMLElement>("main td details summary"),
    );
    const index = list.findIndex((node) => node === focus);
    e.preventDefault();
    list[index + (e.key === "ArrowUp" ? -1 : 1)]?.focus();
  }
}
function visibilityChanged() {
  store.invalidateSnapshot();
  if (resumeBinding && !document.hidden) {
    resumeBinding = false;
    void invoke("recheck_binding").catch(() => {});
  }
  startVisibleReads();
}
function startVisibleReads() {
  ++pollGeneration;
  clearTimeout(timer);
  clearInterval(dateTimer);
  void checkDevice();
  if (document.hidden) return;
  clockNow.value = new Date();
  dateTimer = window.setInterval(() => clockNow.value = new Date(), 60000);
  void tick(pollGeneration);
}
const visibleGrowth = computed(() => store.stale ? [] : store.state.patrol_growth ?? []);
const patrolAlert = computed(() => !store.stale && !store.state.patrol_snoozed &&
  (store.state.capacity_notice || visibleGrowth.value.length || store.state.patrol_trends?.length));
const trayFailed = ref(false);
async function showTray() {
  trayFailed.value = false;
  try {
    await invoke("show_tray_menu");
  } catch {
    trayFailed.value = true;
  }
}
watch(() => store.state.paused, () => { trayFailed.value = false; });
const startupText = computed(() => {
  const phase = store.state.startup_check;
  return phase ? (masked.value ? startupChecks.unavailable : startupChecks[phase]) : "";
});
const blockingText = computed(() => store.error ||
  (store.state.failure ? "扫描中断，请检查目录权限和文件组件。上次完成的结果已保留。"
    : !store.state.ready && store.state.sequence >= 0 ? "文件组件未验证，扫描暂不可用。请使用原安装包修复后重新启动。" : ""));
function openProjectProcesses() {
  if (document.querySelector("dialog[open]")) return;
  settings.value=false;
  section.value="processes";
}
function openPatrol() {
  clearOrigins();
  settings.value=false;
  section.value="report";
  void store.refresh();
  nextTick(()=>document.querySelector<HTMLElement>(".patrol-growth, [data-patrol-title]")?.scrollIntoView?.({block:"start"}));
}
function trayScan() {
  if (!document.querySelector("dialog[open]")) {
    settings.value = false;
    section.value = "files";
    void store.start(false, false);
  }
}
onMounted(() => {
  window.addEventListener("wumode-cleanup", openWorkspaceCleanup);
  window.addEventListener("wumode-show-task", workspaceTask);
  window.addEventListener("offline", connectionChanged);
  window.addEventListener("online", connectionChanged);
  if (offline.value) void connectionChanged();
  document.addEventListener("visibilitychange", visibilityChanged);
  window.addEventListener("wumode-tray-scan", trayScan);
  window.addEventListener("wumode-patrol", openPatrol);
  window.addEventListener("wumode-project-processes", openProjectProcesses);
  startVisibleReads();
  window.addEventListener("keydown", keys);
});
onUnmounted(() => {
  window.removeEventListener("wumode-cleanup", openWorkspaceCleanup);
  window.removeEventListener("wumode-show-task", workspaceTask);
  document.removeEventListener("visibilitychange", visibilityChanged);
  active = false;
  ++deviceRead;
  clearTimeout(connectionTimer);
  clearInterval(dateTimer);
  window.removeEventListener("offline", connectionChanged);
  window.removeEventListener("online", connectionChanged);
  clearTimeout(timer);
  clearTimeout(debounce);
  window.removeEventListener("keydown", keys);
  window.removeEventListener("wumode-tray-scan", trayScan);
  window.removeEventListener("wumode-patrol", openPatrol);
  window.removeEventListener("wumode-project-processes", openProjectProcesses);
});
</script>
<template>
  <button class="skip-main" @click="skipToContent">{{ ui.skip }}</button>
  <div class="discovery-skin" :class="{secondaryView: !onBase,collapsed: mini,configuring: settings}">
   <div class="desk dk-surface" :class="{mini,navOpen}">
    <div v-if="navOpen" class="scrim" @click="hideNav"></div>
    <nav id="deck-navigation" ref="navigation" :aria-label="ui.nav">
     <div class="brand"><img :src="logo" alt="WuMode"/><span>WuMode <b>Deck</b></span>
       <button v-if="navOpen" :aria-label="en?'Close navigation':'关闭导航'" @click="hideNav"><X/></button>
     </div>
     <button v-for="id in ['home','all']" :key="id" :data-home="id==='home'||undefined" :data-all="id==='all'||undefined"
       :title="info(id).title" :aria-label="info(id).title" :aria-current="id===activeRail()?'page':undefined" @click="goFeature(id)">
       <component :is="info(id).icon"/><span>{{info(id).title}}</span>
     </button>
     <div class="sep" data-rail-divider></div>
     <template v-if="grouped && !mini">
    <div class="rail-pages" :aria-label="ui.nav" @focusin="revealShortcut">
      <div role="group" id="rail-local" :aria-label="en ? 'This PC' : '本机管理'">
        <button v-for="id in localKeys" :key="id" :aria-current="id===localPage()?'page':undefined"
          :data-files="id==='files'||undefined" :data-history="id==='history'||undefined"
          :data-saved-folders="id==='savedFolders'||undefined" :data-local-projects="id==='projects'||undefined"
          @click="visitRail(id)">
          <component :is="railInfo(id).icon"/>{{ railInfo(id).title }}
        </button>
      </div>
      <div role="group" aria-labelledby="rail-maintenance">
        <p id="rail-maintenance">{{ en ? "Maintenance" : "自动维护" }}</p>
        <button data-cleanup :aria-current="current('cleanup')" @click="goFeature('cleanup')">
          <Brush />{{ ui.cleanup }}
        </button>
        <button class="inv-protection" :aria-current="current('protection')" @click="goFeature('protection')">
          <ShieldCheck />{{ ui.protection }}
        </button>
        <button data-report :aria-current="current('report')" @click="goFeature('report')">
          <Clock3 />{{ ui.reports }}<span v-if="patrolAlert" class="patrol-badge">{{ ui.alert }}</span>
        </button>
      </div>
      <div role="group" aria-labelledby="rail-computer">
        <p id="rail-computer">{{ en ? "System & AI" : "系统与 AI" }}</p>
        <button data-monitor :aria-current="current('monitor')" @click="goFeature('monitor')">
          <Activity />{{ en ? "System monitor" : "系统监控" }}
        </button>
        <button data-processes :aria-current="current('processes')" @click="goFeature('processes')">
          <Cpu />{{ ui.processes }}
        </button>
        <button v-if="monitorActive && !monitoring" data-stop-monitor
          :disabled="!!stopStatus && !retryStop" @click="monitor?.stop()">
          <Square />{{ retryStop ? ui.retryStop : stopStatus || ui.stop }}
        </button>
        <small v-if="stopStatus && !monitoring" role="alert">{{ stopStatus }}</small>
        <button data-tools :aria-current="current('tools')" @click="goFeature('tools')">
          <Boxes />{{ en ? "Tools & models" : "工具与模型" }}
        </button>
        <button data-library :aria-current="current('library')" @click="goFeature('library')">
          <BookOpen />{{ en ? "Model library" : "模型库" }}
        </button>
      </div>
      <div role="group" aria-labelledby="rail-development">
        <p id="rail-development">{{ en ? "Development & collaboration" : "开发与协作" }}</p>
      <button class="panel-link" data-inbox :title="ui.inbox + ' (Alt + Home)'"
        aria-keyshortcuts="Alt+Home" @click="panel?.open('inbox')">
        <Inbox />{{ en ? "Inbox" : "待处理" }}
      </button>
        <button data-workspace class="workspace-link" :title="newWindow" @click="goFeature('trees')">
          <GitBranch />{{ en ? "Worktrees" : "工作树" }}<ExternalLink :aria-label="newWindow" role="img" />
        </button>
        <button data-tasks :aria-current="current('tasks')" @click="goFeature('tasks')">
          <ListChecks />{{ en ? "Tasks" : "任务" }}<span v-if="taskCount" class="rail-count">{{ taskCount }}</span>
        </button>
        <button data-sessions class="workspace-link" :title="newWindow" @click="goFeature('sessions')">
          <MessagesSquare />{{ en ? "AI sessions" : "AI 会话" }}<ExternalLink :aria-label="newWindow" role="img" />
        </button>
        <button data-usage class="workspace-link" :title="newWindow" @click="goFeature('usage')">
          <ChartPie />{{ en ? "Usage & cost" : "用量与费用" }}<ExternalLink :aria-label="newWindow" role="img" />
        </button>
        <button data-workspace-overview class="workspace-link" :title="ui.openWorkspace" @click="goFeature('overview')">
          <PanelsTopLeft />{{ en ? "Workspace" : "工作区总览" }}<ExternalLink :aria-label="newWindow" role="img" />
        </button>

      </div>

    </div>
    <button data-access :aria-current="current('settings')" @click="goFeature('settings')"><Settings/><span>{{ui.settings}}</span></button>
    <div class="sep"></div>
    <button class="device" data-device :aria-current="current('device')" @click="go({page:'device',id:'details'})">
      <Monitor/><span>{{ui.computer}}<small><i :class="{orange:paired&&!online}"></i>{{pairingLabel}}</small></span><ChevronRight class="tail"/>
    </button>
     </template>
     <template v-else>
     <div class="rail-pages" @focusin="revealShortcut">
     <button v-for="id in railKeys" :data-files="id==='files'||undefined" :data-history="id==='history'||undefined"
       :data-saved-folders="id==='savedFolders'||undefined" :data-local-projects="id==='projects'||undefined" :key="id" :title="railInfo(id).title" :aria-label="railInfo(id).title"
       :data-tasks="id==='tasks'||undefined" :data-monitor="id==='monitor'||undefined"
       :data-workspace="id==='overview'||undefined" :data-tools="id==='tools'||undefined" :data-usage="id==='usage'||undefined" :data-storage="id==='storage'||undefined"
       :aria-current="id===activeRail()?'page':undefined"
       :class="{boundary:id==='overview'}" @click="visitRail(id)">
       <component :is="railInfo(id).icon"/><span>{{railInfo(id).title}}</span><span v-if="id==='storage'&&patrolAlert" class="patrol-badge">{{ui.alert}}</span>
       <ExternalLink v-if="railInfo(id).workspace" class="window-icon" :aria-label="en?'In workspace':'在工作区窗口打开'"/>
     </button>
     <button v-if="monitorActive && !monitoring" data-stop-monitor :disabled="!!stopStatus && !retryStop" :aria-label="retryStop ? ui.retryStop : stopStatus || ui.stop" @click="monitor?.stop()">
       <Square/><span>{{retryStop ? ui.retryStop : stopStatus || ui.stop}}</span>
     </button>
     <small v-if="stopStatus && !monitoring" role="alert">{{stopStatus}}</small>
     </div>
     <button data-access :title="ui.settings" :aria-label="ui.settings" :aria-current="activeRail()==='settings'?'page':undefined" @click="goFeature('settings')"><Settings/><span>{{ui.settings}}</span></button>
     <div class="sep"></div>
     <button class="device" data-access :title="en?'This computer':'这台电脑'" :aria-label="en?'This computer':'这台电脑'" @click="goFeature('device')">
       <Monitor/><span>{{en?'This computer':'这台电脑'}}<small><i :class="{orange:paired&&!online}"></i>{{ pairingLabel }}</small></span><ChevronRight class="tail"/>
     </button>
     </template>
    </nav>
    <main ref="content" class="discovery-main" :inert="navOpen" v-show="onBase">
     <div class="wrap">
      <div class="top">
       <div class="inline"><button class="icon" ref="opener" aria-controls="deck-navigation" :aria-label="en?'Toggle navigation':'切换导航'" :title="en?'Toggle navigation':'切换导航'" @click="toggleMenu"><PanelLeft class="wide"/><Menu class="narrow"/></button>
       <h1 tabindex="-1">{{ info(base).title }}</h1></div>
      <button class="icon" :aria-label="ui.actions" :aria-expanded="more" @click="more=!more"><MoreHorizontal/></button>
      </div>
      <FunctionSearch ref="finder" active full @opening="hideNav"/>
      <FeatureDirectory ref="directoryPanel" v-show="base==='all'" @go="goFeature"/>
      <div v-show="base==='home'" class="home-host">
        <DiscoveryHome v-if="homeVisited" :size="size" :active="onBase && base==='home'" @local-projects="openProjectIndex" :stale="masked" :online="online" :pairing="pairing" @follow="followNotice"
          :resources="monitorActive ? monitor?.overview : undefined" @folders="openHomeFolders" @go="goFeature"/>
      </div>
     </div>
    </main>
    <div class="subnav" v-if="!onBase" :inert="navOpen">
      <button ref="altOpener" aria-controls="deck-navigation" class="icon" @click="toggleMenu" :aria-label="en?'Toggle navigation':'切换导航'"><Menu/></button>
      <button class="text" @click="goBack"><ArrowLeft/>{{en?'Back':'返回'}}</button>
       <small v-if="maintenanceFolder()" class="maintenance-source" :title="maintenanceFolder()">{{ maintenanceFolder() }}</small>
      <button class="icon" :aria-label="ui.actions" :aria-expanded="more" @click="more=!more"><MoreHorizontal/></button>
      <button class="text" @click="finder?.open()"><Search/>{{en?'Search':'搜索'}}<kbd>Ctrl K</kbd></button>
    </div>
    <div v-show="more" class="extras">
      <button data-grouped-nav :aria-pressed="grouped" @click="switchRail"><PanelLeft/>{{ grouped ? (en?'Compact navigation':'精简导航') : (en?'Grouped navigation':'分组导航') }}</button>
      <button data-inbox @click="more=false;panel?.open('inbox')"><Inbox/>{{ui.inbox}}</button>
      <button aria-keyshortcuts="F1" :aria-label="ui.keys" @click="more=false;panel?.open('help')"><Keyboard/>{{ui.keys}} · F1</button>

      <ProjectStar/>
      <button @click="invoke('quit_desktop')"><Power/>{{ui.quit}}</button>
    </div>
    <div v-if="localNotice||workspaceError" class="route-alert" :inert="navOpen" role="alert">
      <template v-if="localNotice==='terminal' && !workspaceError">
        <span>{{ en ? 'Remote terminals are unavailable in this version. No session was started.' : '当前版本不支持远程终端，未发起会话。' }}</span>
        <button type="button" class="text" @click="inspectUnavailableRoute">{{ en ? 'View device status' : '查看设备状态' }}</button>
      </template>
      <span v-else>{{ workspaceError?ui.openFailed:(en?'Access unavailable':'当前没有访问权限') }}</span>
      <button type="button" :aria-label="en?'Dismiss notice':'关闭提示'" @click="dismissRouteAlert"><X/></button>
    </div>
    <DeviceSummary v-if="deviceDrawer" :online="online" :receiving="connected" :paired="paired" :restricted="restricted" :paused="!store.stale && store.state.paused"
      @dismiss="deviceDrawer=false" @inspect="inspectDevice('device')" @configure="inspectDevice('hub')" />
    <DiscoveryPanels ref="discoveryPanels" :online="online" @go="goFeature" @complete="completed"/>
   </div>
  </div>
  <SavedAnswer ref="saved" />
  <WazaPage v-if="section==='waza' && !settings" @back="goBack" />
  <main v-if="section==='library'" class="library-page"><ModelLibrary ref="modelLibrary" @model-folders="chooseModelFolders" /></main>
  <AccessSettings
    ref="access" :start-tab="modelSettings ? 1 : settingsTab" :models="modelSettings"
    :project-label="projectScope"
    v-if="settings"
    :offline="offline"
    :binding-floor="bindingFloor"
    @history="showInspectionHistory"
    @retry="connectionChanged()"
    :paused="store.state.paused"
    @tasks="
      settings = false;
      showTasks();
    "
    @close="goBack"
    @refresh="store.refresh(); refreshPairing(); checkDevice()"
  />
  <Proposal
    v-if="store.state.proposal && !(onBase && base==='home' && ['review','change_review'].includes(store.state.proposal.phase))"
    :key="store.state.proposal.request"
    :stale="masked"
    :card="store.state.proposal"
    :paused="store.state.paused"
    @refresh="store.refresh"
  />
  <LocalMonitor
    v-if="monitoring || monitorActive"
    v-show="monitoring"
    ref="monitor"
    :hub="store.state.paused ? 'paused' : monitorLink"
    @connect="goFeature('device')"
    v-model:metric="metric"
    v-model:limit="historyLimit"
    :visible="monitoring && !settings"
    @active="monitorActive = $event"
    @stopping="updateStop"
    @inventory="openInventory"
    :busy="!store.stale && store.state.busy"
    :files="store.state.progress?.files"
    :phase="store.stale ? undefined : store.state.proposal?.phase"
    :native="store.state.proposal?.native"
    :last="store.last"
  />
  <Cleanup ref="cleanupPanel" v-if="cleanupVisited"
    v-show="section === 'cleanup'"
    @tools="leaveCleanup('tools')" @inventory="leaveCleanup('disk')"
    @protection="leaveCleanup('protection')" @prepare="prepareCleanup" />
  <Cleanup v-if="section === 'protection'" protection-only
    :from-cleanup="!!cleanupOrigin" @changed="cleanupPanel?.rulesChanged()" @back="backToCleanup" />
  <Processes ref="processesPanel" v-if="processesVisited" v-show="section==='processes'" :active="section==='processes'" :size="size" />
  <KeepAlive>
    <LocalEdits v-if="section === 'edits'" />
  </KeepAlive>
  <Report
    v-if="section === 'report'"
    @manage="section = 'files'; scopePanel()"
    :paused="store.state.paused"
    :size="size"
    :stale="store.stale || store.state.sequence < 0"
    :notice="store.state.capacity_notice"
    :has-alert="!!patrolAlert"
    :snoozed="store.state.patrol_snoozed"
    :message="store.state.patrol_message"
    :trends="store.state.patrol_trends"
    @refresh="store.refresh()"
  >
    <PatrolGrowth v-for="alert in visibleGrowth" :key="alert.scan" :alert="alert" @cleanup="section = 'cleanup'" :history="store.history" :size="size" />
  </Report>

  <KeepAlive>
    <TaskHistory
      ref="historyPanel"
      :connected="connected"
      @settings="goFeature('device')"
      v-if="section === 'tasks'"
      @open="saved?.select($event)"
    />
  </KeepAlive>
  <StorageCenter :folder="maintenanceFolder()" @drives="openHomeFolders('drives')" @inventory="showInventory" :page="section" :return-page="maintenanceFolder() ? 'savedFolders' : trail.at(-1)?.dest.page" :size="size" @navigate="goFeature" @back="goBack" />
  <main v-show="section==='files' || historyView" class="inventory-view">
    <button v-if="cleanupOrigin" data-back-cleanup @click="backToCleanup"><ChevronLeft />{{ tr('返回清理与恢复') }}</button>
    <button v-if="historyPoint && !historyView" data-back-history @click="backToHistory">
      <ChevronLeft />{{ tr('返回扫描历史 ') }}</button>
    <p
      v-if="!historyView && historyPoint && historyPoint.id !== store.last?.id"
      role="status"
      class="notice"
    >{{ tr(' 所选记录的明细已被更新，以下显示最近可查的盘点。 ') }}</p>
    <button v-if="returnPoint && !historyPoint" data-return @click="openMonitor">
      <ChevronLeft />{{ tr('返回本机监控 ') }}</button>
    <header>
      <div>
        <h1>{{ historyView ? tr('扫描历史') : pane==='projects' ? (en ? 'Local projects' : '项目列表') : activePane==='scope' ? tr('常用目录') : info('files').title }}</h1>
        <span :title="!historyView && shownScan ? date(shownScan.started) : undefined">{{ displayMessage(scanCaption) }}</span>
      </div>
      <CancelScan v-if="store.state.busy" />
      <button
        v-else-if="historyView"
        class="primary"
        :disabled="
          store.stale || store.busy || store.state.paused || !store.state.ready
        "
        @click="store.start(hash, hash && reconcile, excludePrivate)"
      >
        <FolderOpen />{{ store.pending ? tr('等待选择…') : tr('选目录并扫描一次') }}
      </button>
      <div v-else-if="store.last" class="inv-buttons">
        <button class="outline" @click="toolsPage"><Package />{{ tr('工具缓存') }}</button>
        <button class="primary" @click="section = 'cleanup'">
          <Brush />{{ tr('清理与恢复 ') }}</button>
      </div>
    </header>
    <div v-if="historyView || (activePane === 'scope' && pane!=='projects')" class="once-scope">
    <label class="once-option">
      <input type="checkbox" v-model="excludePrivate" :disabled="store.busy" data-exclude-private />{{ tr(' 单次扫描时排除子目录 ') }}<span>{{ excludePrivate ? tr('先选扫描目录，再选要跳过的子目录，核对后开始。') : tr('不影响常用目录或磁盘扫描。') }}</span>
    </label>
    <button v-if="!historyView" class="outline" :disabled="store.busy || store.stale || !store.state.ready || store.state.paused" @click="store.start(hash, hash && reconcile, excludePrivate)">
      <FolderOpen />{{ tr('选目录并扫描一次 ') }}</button>
    </div>
    <Feedback v-if="blockingText" tone="error" urgent class="inventory-feedback"
      :title="blockingText" />
    <Feedback v-if="store.state.paused" tone="warning" class="inventory-feedback"
      :title="tr('已暂停新任务')" :detail="trayFailed ? tr('无法打开菜单，请右键点击系统托盘中的 WuMode 图标。') : tr('从托盘菜单恢复后即可扫描。')">
      <button @click="showTray">{{ tr('打开托盘菜单') }}</button>
    </Feedback>
    <div class="scan-notices">
      <component :is="activePane === 'results' && !historyView ? 'details' : 'div'" v-if="startupText || patrolAlert || maintenance">
        <summary v-if="activePane === 'results' && !historyView">
          {{ en ? 'Other notices' : '其他提醒' }} · {{ [startupText, patrolAlert, maintenance].filter(Boolean).length }}
        </summary>
        <div class="inventory-reminders">
          <div v-if="maintenance" class="reminder-row">
            <HardDrive aria-hidden="true" />
            <div role="status">
              <template v-if="maintenance === 'deferred'">{{ tr('旧索引整理失败。可查看已保留的历史，检查磁盘空间后重启 Deck，下次启动时会重试。') }}</template>
              <template v-else-if="maintenance === 'complete'">{{ tr('旧索引整理完成，可查看保留的盘点明细。') }}</template>
              <template v-else-if="maintenance === 'waiting' || store.state.busy || store.state.paused">{{ tr('旧索引整理已暂停，等待前台扫描结束或恢复任务。可查看保留的历史。') }}</template>
              <template v-else>{{ tr('正在后台整理旧盘点索引，可以继续扫描和查看历史。') }}</template>
              <span v-if="store.state.maintenance_batches">{{ tr(' · 已处理 {0} 批', store.state.maintenance_batches) }}</span>
              <small v-if="maintenance !== 'complete'">{{ tr(' 明细对比需要可用索引。新扫描完成后可查看新明细，已失效的旧明细不会恢复。') }}</small>
            </div>
            <button v-if="maintenance === 'complete'" class="inv-link" @click="maintenanceDismissed = true">{{ tr('知道了') }}</button>
          </div>
          <div v-if="startupText" class="reminder-row">
            <ShieldCheck aria-hidden="true" />
            <div role="status">{{ displayMessage(startupText) }}</div>
            <button class="inv-link" v-if="masked || !['matched', 'checking'].includes(store.state.startup_check ?? '')"
              @click="goFeature('device')">{{ tr('检查连接') }}</button>
          </div>
          <div v-if="patrolAlert" class="reminder-row">
            <HardDrive aria-hidden="true" />
            <div role="status">{{ store.state.capacity_notice || tr('巡检发现目录增长') }}</div>
            <button class="inv-link" @click="openPatrol">{{ tr('查看变化和处理选项') }}</button>
          </div>
        </div>
      </component>
      <ScanStatus v-if="!historyView && !store.state.busy" />
    </div>
    <div class="notice" v-if="store.stale" role="status">{{ tr(' 本机任务状态未知，等待重新核对。历史记录仍可查看。 ') }}</div>
    <div class="notice" v-else-if="store.state.busy" role="status">
      <progress :aria-label="tr('扫描进度')" />{{ tr('正在扫描 · ') }}{{ store.state.progress?.files || 0 }}{{ tr(' 个文件 · ') }}{{ size(store.state.progress?.bytes || 0) }}
    </div>
    <ScanStatus v-if="!historyView && store.state.busy" />
    <nav class="inv-tabs" v-if="!historyView" :aria-label="tr('文件盘点')">
      <button
        v-if="store.last"
        :aria-pressed="activePane === 'results'"
        @click="pane = 'results'"
      >{{ tr(' 扫描结果 ') }}</button>
      <button
        v-else
        :aria-pressed="activePane === 'disk'"
        @click="pane = 'disk'"
      >
        {{ specialPreset || tr('选择磁盘') }}
      </button>
      <button :aria-pressed="pane==='projects'" @click="openProjectIndex">{{ en ? "Local projects" : "项目列表" }}</button>
      <button data-folder-scope :aria-pressed="activePane === 'scope' && pane!=='projects'" @click="scopePanel">{{ tr(' 常用目录 ') }}</button>
      <button
        v-if="store.last"
        :aria-pressed="activePane === 'disk'"
        @click="pane = 'disk'"
      >
        {{ specialPreset || tr('磁盘扫描') }}
      </button>
    </nav>
    <p v-if="historyView || (activePane === 'scope' && pane!=='projects')" class="scope-disclosure">
      {{ tr('AI 工具目录按名称识别，不读对话或密钥。') }}
      <button class="inv-link" @click="rules?.showModal()">{{ tr('AI 目录发现范围') }}</button>
    </p>
    <dialog class="inv-dialog scope-info" ref="rules" aria-labelledby="ai-scope-title">
      <h2 id="ai-scope-title">{{ tr('AI 目录发现范围') }}</h2>
      <p>{{ tr(' 只在本次选择的磁盘和文件夹内识别。发现以下工具目录时，仅记录目录存在，不进入私密目录。 ') }}</p>
      <p class="tool-names">
        Codex、DSH、Claude、Gemini、OpenCode、Antigravity、Hermes、Cursor、Windsurf、Cline、Roo、Aider、Continue、Kiro、Qwen、Trae、Kilo、Copilot、OpenClaw
      </p>
      <p>{{ tr(' 另按可见的名称归纳模型、工作流、Skills、MCP 和插件，不读取会话正文与凭据。 ') }}</p>
      <button class="primary" autofocus @click="rules?.close()">{{ tr('知道了') }}</button>
    </dialog>
    <div v-show="activePane !== 'results' && pane!=='projects'">
      <DiskScan
        :inactive="section!=='files'"
        v-show="activePane === 'disk'"
        ref="diskPanel"
        @rules="rules?.showModal()"
        v-if="!historyView"
        :hash="hash"
        :reconcile="reconcile"
        :size="size"
      />
    <div
      class="inv-hero"
      v-if="section==='files' && !store.state.busy && activePane === 'disk' && !specialPreset"
    >
      <div>
        <h2>{{ en ? 'Other ways to scan' : '其他扫描方式' }}</h2>
        <label class="once-option">
          <input type="checkbox" v-model="excludePrivate" :disabled="store.busy" data-exclude-private />{{ tr(' 单次扫描时排除子目录 ') }}<span>{{ excludePrivate ? tr('先选扫描目录，再选排除项，核对后开始。') : tr('不影响下方磁盘扫描。') }}</span>
        </label>
        <div class="inv-buttons">
          <button
            class="outline"
            :disabled="
              store.busy ||
              store.stale ||
              !store.state.ready ||
              store.state.paused
            "
            @click="store.start(hash, hash && reconcile, excludePrivate)"
          >
            <FolderOpen />{{ tr('选目录并扫描一次 ') }}</button>
          <button class="outline" @click="diskPanel?.focusScope()">{{ tr('组合扫描 · 选磁盘与目录') }}</button>
          <button
            class="outline"
            data-import-list
            @click="
              pane = 'scope';
              savedPanel?.importFolders();
            "
          >
            <FileText />{{ tr('导入目录 ') }}</button>
        </div>
        <p>{{ tr('单次选好即扫，不保存。组合扫描需核对后开始。导入只合并到常用目录。') }}</p>
      </div>
      <img src="./scan-folder.svg" alt="" width="210" height="140" />
    </div>
      <ScanChoices
        v-if="!historyView"
        v-show="activePane === 'scope'"
        ref="savedPanel"
        :size="size"
        @started="pane='results';category='map';windowToTop()"
        :catalog="catalogPanel"
        :scan-id="catalogId"
        :cleanup-enabled="folderCleanup"
        @projects="fromFolder"
        :count-candidates="activePane==='results' && !store.archived"
        @changed="diskPanel?.reconcileChoices($event);projectPanel?.updateChoices($event)"
        :hash="hash"
        :reconcile="reconcile"
      >
        <template #patrol="{ folders, pending }">
          <Report
            v-if="activePane === 'scope'"
            :folders="folders"
            @cleanup-state="folderCleanup=$event"
            :pending="pending"
            compact
            :size="size"
            :enabled="store.state.patrol_enabled"
            :observing="store.state.patrol_observing"
            @observe="openPatrol"
            :stale="store.stale || store.state.sequence < 0"
            :paused="store.state.paused"
            :notice="store.state.capacity_notice"
            :has-alert="!!patrolAlert"
            :snoozed="store.state.patrol_snoozed"
            :message="store.state.patrol_message"
            :trends="store.state.patrol_trends"
            @refresh="store.refresh()"
          >
            <PatrolGrowth v-for="alert in visibleGrowth" :key="alert.scan" :alert="alert" @cleanup="section = 'cleanup'" :history="store.history" :size="size" />
          </Report>
        </template>
      </ScanChoices>

    </div>
    <Projects
      v-show="activePane === 'scope'"
      v-if="!historyView && !store.archived"
      ref="projectPanel"
      :hits="savedPanel?.projectHits"
      :stale="store.stale"
      @folder="fromProject"
      :scanning="store.busy"
      @added="savedPanel?.show()"
      :partial="store.latest?.status==='partial'"
      :content="store.latest?.content_check"
      @refresh="store.refresh()"
      :scan="store.latest?.id ?? null"
    />

    <p
      class="notice"
      v-if="!historyView && store.history[0]?.status === 'cancelled'"
    >{{ tr(' 上次扫描已取消。{0}', store.last ? store.last.id < 0 ? tr('已保留各盘上次的结果。') : tr('下方保留的是第 {0} 次扫描的结果。', store.last.id) : tr('尚无可用结果。')) }}
    </p>
    <p role="status" v-if="store.history[0]?.status === 'offline'">{{ tr(' 卷离线，本次未更新盘点。恢复后请重新选择目录。 ') }}</p>
    <template v-if="historyView">
      <section class="inspection-history" :aria-label="tr('本次扫描与上次完整盘点')">
        <ServiceStatus />
      </section>
      <ScanHistory
        v-if="store.history.length"
        :rows="store.history"
        :current="store.last?.id"
        :date="date"
        :size="size"
        :labels="labels"
        :scope="rangeSummary"
        @open="openResult"
      />
      <section v-else-if="!blockingText && !store.stale && store.state.sequence >= 0" class="empty page-empty">
        <Clock3 aria-hidden="true" />
        <h2>{{ tr('暂无扫描记录') }}</h2>
        <span>{{ tr('完成或取消一次扫描后，记录会显示在这里。') }}</span>
      </section>
    </template>
    <div v-if="store.last" v-show="!historyView && activePane === 'results'" data-scan-results>
      <div v-if="trail.at(-1)?.dest.page==='scan'" class="folder-return">
        <button class="inv-link" @click="goBack"><ArrowLeft />{{en ? "Change folder or review batch cleanup" : "换一个目录或查看批量清理"}}</button>
      </div>
      <div class="result-summary">
        <div class="drive-history" v-if="drives.length && !store.archived" role="group" :aria-label="tr('磁盘')">
          <button :aria-pressed="store.last.id < 0 && !currentDrive" @click="store.reopen(null)">{{ tr('全部') }}</button>
          <button v-for="d in drives" :key="d.range" :aria-pressed="currentDrive?.range===d.range"
            :title="d.name + ' · ' + date(d.scan.started) + ' · ' + displayMessage(labels[d.scan.status]) + (d.stale ? tr(' · 已超过一周，建议重新扫描') : '')"
            @click="browseDrive(d.range)">{{ displayMessage(d.caption) }}<i v-if="d.stale" :aria-label="tr('已超过一周')"></i></button>
        </div>
        <span v-if="!currentDrive" data-scan-totals>
          {{ store.last.id<0 ? tr('{0} 个磁盘', drives.length) : displayMessage(rangeSummary(store.last.ranges)) }}
          · {{ tr("{0} 个文件 · {1}",store.last.files.toLocaleString(language()),size(store.last.bytes)) }}
        </span>
        <span v-if="shownScan" :title="currentDrive ? tr('状态按来源扫描统计') : undefined">{{ displayMessage(labels[shownScan.status]) }}</span>
        <button class="inv-link" @click="rangeSearch='';rangeDialog?.showModal()">{{ tr('本次范围') }}</button>
        <button v-if="store.archived" class="outline" @click="historyPoint=undefined;store.reopen(null)">{{ tr('返回最新结果') }}</button>
        <button class="primary" data-review-folders v-if="!store.archived" @click="reviewFolders()">
          {{ en ? "Choose frequent folders" : "选择常用目录" }} · {{ savedPanel?.candidateCount ?? "…" }}
        </button>
        <details class="result-more">
          <summary :aria-label="tr('更多扫描选项')">{{ tr('更多') }}</summary>
          <button class="inv-link" @click="rules?.showModal()">{{ tr('AI 目录发现范围') }}</button>
        </details>
      </div>
      <dialog
        ref="rangeDialog"
        class="inv-dialog range-detail"
        aria-labelledby="range-title"
      >
        <h2 id="range-title">{{ tr('本次扫描范围') }}</h2>
        <input
          v-if="(store.last.ranges?.length ?? 0) > 5"
          type="search"
          v-model="rangeSearch"
          :placeholder="tr('搜索目录名称或路径')"
          :aria-label="tr('搜索扫描范围')"
        />
        <ul v-if="visibleRanges.length">
          <li v-for="r in visibleRanges" :key="r"><FolderOpen />{{ r }}</li>
        </ul>
        <p v-else>{{ rangeSearch ? tr('没有匹配的路径') : tr('未记录范围') }}</p>
        <p>
          {{ tr('{0}排除 {1} · 跳过链接 {2} · 离线 {3} · 无法读取 {4}', currentDrive ? tr('来源扫描 · ') : "", shownScan?.excluded, shownScan?.links, shownScan?.offline, shownScan?.errors) }}
        </p>
        <p v-if="store.last.quick">{{ tr('未读取文件内容，未核实分配空间。') }}</p>
        <button class="primary" @click="rangeDialog?.close()">{{ tr('知道了') }}</button>
      </dialog>
      <div>
        <section class="inventory-results" :aria-label="tr('空间地图')">
          <p v-if="store.modelsOnly" class="meta">{{ tr(' 按相对路径、扩展名和大小筛选，包含下载片段、停用文件和缓存候选。精度来自文件名，未解析模型张量。模型驻留和推理活动未知。 ') }}</p>
          <ScanTreemap
            :key="store.last.id"
            :id="store.last.id"
            :size="size"
            v-model:ranking="ranking"
            :hide-list="category !== 'map'"
            @select="selection = $event"
          >
            <template #categories="{ bytes, ready }">
              <ScanCatalog
                ref="catalogPanel"
                @model-folders="chooseModelFolders"
                :issue="resultIssue"
                :key="catalogId"
                :id="catalogId ?? store.last.id"
                :size="size"
                @settings="
                  modelSettings = true;
                  settings = true;
                "
                @tab="category = $event"
                @quick="openScopedCleanup"
                @models="modelFiles"
                @scope="scopePanel"
                @review="reviewFolders"
                :map-bytes="ready ? bytes : undefined"
              />
            </template>
            <template #review>
              <details data-scan-review class="scan-extra" v-if="shownScan">
                <summary>
                  {{ coverage(shownScan,en) }}
                  <template v-if="catalogPanel?.largest">
                    · {{ en ? "Largest identified category" : "已识别的最大类别" }}
                    {{ displayMessage(catalogPanel.largest.label) }} · {{ size(catalogPanel.largest.bytes) }}
                  </template>
                </summary>
                <p>{{ en ? "Scan scope" : "盘点范围" }} · {{ displayMessage(rangeSummary(shownScan.ranges)) }}
                  · {{ tr('{0} 项无法读取', shownScan.errors ?? 0) }} · {{ tr('{0} 项离线', shownScan.offline ?? 0) }}</p>
                <p v-if="catalogPanel?.largest?.kind==='cache'">{{ en ? "Check current use and rebuild cost before reviewing caches." : "先核对缓存是否仍在使用、能否重建，再看清理候选。" }}</p>
                <p>{{ en ? "Keep shared models and protect artwork. Track frequently changing folders in Saved folders." : "共享模型建议保留，绘画输出建议保护。需要长期关注的目录可加入常用目录。" }}</p>
                <button v-if="!store.archived" class="inv-link" @click="scopePanel">{{ tr(' 常用目录 ') }}</button>
              </details>
            </template>
            <template #controls>
              <div class="result-controls">
                <button
                  class="model-filter"
                  data-model-filter
                  :aria-pressed="store.modelsOnly"
                  @click="store.showModels(!store.modelsOnly)"
                >
                  <ListFilter />{{ tr('只看模型候选 ') }}</button>
                <button
                  v-if="!store.archived && store.last.available !== false"
                  class="model-filter"
                  data-check-files
                  :aria-expanded="duplicatePanel"
                  @click="duplicatePanel = !duplicatePanel"
                >
                  <CopyCheck />{{ tr('查重复文件 ') }}</button>
                <div class="search">
                  <Search /><input
                    data-filter
                    v-model="store.filter"
                    type="search"
                    :placeholder="tr('搜索当前目录')"
                    :aria-label="tr('搜索文件')"
                  /><button
                    v-if="store.filter"
                    type="button"
                    class="inv-link"
                    :aria-label="tr('清除搜索')"
                    @click="store.filter = ''"
                  >
                    <X />
                  </button>
                </div>
              </div>
            </template>
            <template #duplicates>
              <DuplicateCheck
                v-if="duplicatePanel && !store.archived"
                :id="store.last.id"
                :folder="store.mapDirs.join('\\')"
                :models="store.modelsOnly"
                :partial="store.last.status === 'partial'"
                :size="size"
                @close="duplicatePanel = false"
              />
            </template>
          </ScanTreemap>
          <details class="scan-extra" v-if="!store.archived && store.latest"><summary>{{ tr('分析最近一次扫描') }}</summary>
        <p class="meta" v-if="store.last.mft_directories != null">
          <template v-if="store.last.mft_directories">{{ tr(' MFT 索引覆盖 {0} 个目录 ', store.last.mft_directories) }}</template>
          <template v-else-if="store.last.journal_directories != null">{{ tr(' 已用 USN 更新本地索引 ') }}</template>
          <template v-else>{{ tr('未使用 MFT，已按普通权限盘点') }}</template>
        </p>
        <p class="meta" v-if="store.last.journal_directories != null">{{ tr(' NTFS 变更日志 · 本次枚举 {0} 个目录 ', store.last.journal_directories) }}</p>
        <p class="meta" v-if="store.last.usn_checked">{{ tr(' 已核对 {0} 个文件的 USN，复用 {1} 个哈希 ', store.last.usn_checked, store.last.reused) }}</p>
          </details>
          <SpaceDetails
            :key="selection?.path"
            v-if="selection"
            v-bind="selection"
            :id="store.last.id"
            :size="size"
            @close="selection = undefined"
            @scope="
              selection = undefined;
              scopePanel();
            "
            @settings="
              selection = undefined;
              modelSettings = true;
              settings = true;
            "
          />
          <div class="space-files" v-show="!ranking && category === 'map'">
            <ModelReview
              v-if="store.modelsOnly && !store.archived"
              :key="
                [store.last.id, store.files.map((f) => f.entry).join(',')].join(
                  ':',
                )
              "
              :id="store.last.id"
              :files="store.files"
            />
            <p v-if="store.modelsOnly" class="meta">{{ tr(' 按当前扫描的相对路径、扩展名和大小筛选。精度来自文件名，未解析模型张量。 ') }}</p>
            <table>
              <thead>
                <tr>
                  <th>{{ tr('相对路径') }}</th>
                  <th>{{ tr('分类') }}</th>
                  <th v-if="store.modelsOnly">{{ tr('标注精度') }}</th>
                  <th>{{ tr('逻辑大小') }}</th>
                  <th v-if="!store.last.quick">{{ tr('分配空间') }}</th>
                  <th>{{ tr('操作') }}</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="file in store.files" :key="file.path">
                  <td :title="file.path">
                    <div class="name">
                      <Files /><span>{{ file.path }}</span>
                    </div>
                  </td>
                  <td :data-field="tr('分类')">
                    {{ displayMessage(labels[file.category]) }}
                  </td>
                  <td v-if="store.modelsOnly" :data-field="tr('标注精度')">
                    {{ file.precision || tr('未知') }}
                  </td>
                  <td :data-field="tr('逻辑大小')">{{ size(file.bytes) }}</td>
                  <td v-if="!store.last.quick" :data-field="tr('分配空间')">{{ size(file.allocated) }}</td>
                  <td>
                    <div class="result-actions">
                      <button
                        :title="tr('详情')"
                        :aria-label="tr('详情')"
                        @click="
                          selection = {
                            path: file.path,
                            bytes: file.bytes,
                            folder: false,
                            ask: false,
                          }
                        "
                      >
                        <Info />
                      </button>
                      <AskIcon
                        :label="tr('问这个文件')"
                        v-if="!store.archived"
                        @click="
                          selection = {
                            path: file.path,
                            bytes: file.bytes,
                            folder: false,
                            ask: true,
                          }
                        "
                      />
                      <FolderButton
                        :id="store.last.id"
                        :path="file.path"
                        :folder="false"
                      />
                    </div>
                    <FileReview
                      :id="store.last.id"
                      :file="file"
                      :readonly="
                        !!store.last.quick ||
                        store.archived ||
                        (store.last.ranges?.length ?? 0) > 1
                      "
                    />
                  </td>
                </tr>
              </tbody>
            </table>
            <p class="meta" v-if="!store.files.length">{{ tr('当前页没有匹配文件。') }}</p>
            <footer>
              <button
                :aria-label="tr('上一页')"
                :disabled="!store.offset"
                @click="store.load(store.offset - 50)"
              >
                <ChevronLeft /></button
              >{{ tr('第 {0} 页', 1 + store.offset / 50) }}<button
                :aria-label="tr('下一页')"
                :disabled="!store.more"
                @click="store.load(store.offset + 50)"
              >
                <ChevronRight />
              </button>
            </footer>
          </div>
        </section>
      </div>
      <ExplainScan
        v-if="!store.archived && store.latest && store.latest.available !== false && !store.state.busy"
        :key="store.latest.id"
        :id="store.latest.id"
        :started="store.latest.started"
        :status="store.latest.status"
        :scope="rangeSummary(store.latest.ranges)"
      />
      <details class="changes-summary" :key="currentDrive?.name ?? store.last.id">
        <summary>{{ tr('空间变化与扫描统计') }}</summary>
      <ScanChanges
        v-if="store.last.id > 0"
        :key="store.last.id"
        :scan="store.last"
        :size="size"
        :label="displayMessage(rangeSummary(store.last.ranges)) || tr('扫描范围')"
      />
      <template v-else>
        <ScanChanges
          v-for="{ scan, roots } in combinedSources"
          :key="scan.id"
          :scan="scan"
          :size="size"
          :label="displayMessage(rangeSummary(scan.ranges)) || tr('扫描范围')"
          :roots="roots"
        />
      </template>
        <p v-if="shownScan">
          {{ tr('{0}排除 {1} · 跳过链接 {2} · 离线 {3} · 无法读取 {4}', store.last.id < 0 ? tr('来源扫描 · ') : "", shownScan.excluded, shownScan.links, shownScan.offline, shownScan.errors) }}
        </p>
        <small>{{ tr('逻辑大小按路径累计，硬链接可能重复计入。') }}</small>
        <p v-if="!currentDrive">{{ tr('扫描文件总数 ') }}{{store.last.files.toLocaleString(language())}}{{ tr(' · 扫描逻辑总量 ') }}{{size(store.last.bytes)}} <span v-if="store.last.allocated!=null">{{ tr(' · 扫描分配空间 {0}', size(store.last.allocated)) }}</span></p>
      </details>
    </div>
    <section class="empty" v-else-if="store.state.busy">
      <FolderSearch />
      <h2>{{ store.state.busy ? tr('等待扫描完成') : tr('还没有盘点结果') }}</h2>
      <span>{{ tr('文件保留在原位置。关闭窗口后，扫描会在托盘中继续。') }}</span>
    </section>
  </main>
  <DeskPanel ref="panel" @tasks="showTasks" />
</template>

<style scoped>
.maintenance-source { min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
[data-import-list]:focus, :deep(.disk-scan select:focus) {
  outline: 2px solid var(--wu-accent);
  outline-offset: 3px;
}
main.inventory-view:has(.inv-tabs){padding-top:24px}
main.inventory-view:has(.inv-tabs)>header{margin-bottom:10px;min-height:60px}
main.inventory-view .inv-tabs{margin-bottom:14px}
.result-summary,.drive-history{display:flex;align-items:center;gap:8px;flex-wrap:wrap}
.result-summary{font-size:14px;gap:12px;color:#625b72}
.drive-history{background:#ece8f5;padding:4px;border-radius:12px;gap:2px;max-width:100%}
.drive-history button{min-width:46px;justify-content:center;padding:6px 12px;color:#42395b;gap:5px}
.drive-history button[aria-pressed=false]:hover{background:#fff9}
.drive-history button[aria-pressed="true"] {background:#6242b5;color:white}
.drive-history i{width:7px;height:7px;background:#f39227;border-radius:50%}
.changes-summary,.result-more,.scan-extra{font-size:14px;color:#574b72}
.changes-summary{margin:8px 0 12px}
.inspection-history{margin-block:10px;padding:8px 14px}
@media (max-height:680px), (max-width:900px) {
  .inventory-view .page-empty {min-height: 164px; padding: 14px;}
  .inventory-view:has(.result-summary) {padding: 8px 14px;}
  main.inventory-view:has(.result-summary) > header { margin-bottom: 4px; min-height: 36px; }
  main.inventory-view:has(.result-summary) .inv-tabs { margin-bottom: 5px; }
  .inventory-view .result-summary {gap:4px 8px}
  .inventory-view .changes-summary {margin:3px 0}
  .inventory-view .inventory-results {padding:6px 8px}
  .inventory-view .inventory-results .result-toolbar {gap:3px}
  .inventory-view .result-controls {gap:4px}
}
.scan-extra{margin:14px 0}
.result-summary summary,.changes-summary summary,.scan-extra summary{cursor:pointer}
.result-summary .inv-link {padding:5px}
</style>
