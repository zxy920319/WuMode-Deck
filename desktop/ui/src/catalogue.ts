import { inject, computed, ref, type Ref } from "vue";
import {
  House,
  LayoutGrid,
  PanelsTopLeft,
  FolderPlus,
  GitFork,
  GitPullRequest,
  GitBranch,
  Archive,
  Boxes,
  MessagesSquare,
  SquareTerminal,
  FileCheck2,
  Inbox,
  NotebookTabs,
  ClipboardCheck,
  CircleGauge,
  Monitor,
  Workflow,
  Box,
  ChartPie,
  Wallet,
  Activity,
  Cpu,
  Container,
  MemoryStick,
  HardDrive,
  FolderSearch,
  Files,
  History,
  ShieldCheck,
  Trash2,
  Undo2,
  ScanSearch,
  Settings,
  Network,
  RefreshCw,
  Sparkles,
  MonitorCog,
  Globe,
  Timer,
  Scale,
  BookOpen,
  CalendarClock,
  ListChecks,
  Database,
  FolderGit2,
  ShieldAlert,
  KeyRound,
  Cloud,
  SlidersHorizontal,
} from "@lucide/vue";
import { locale } from "./i18n";
export const groups = [
  "工作台",
  "项目与工作区",
  "会话与任务",
  "工具与模型",
  "AI 用量与费用",
  "系统监控",
  "存储与清理",
  "设置与设备",
];
type Entry = [string, number, string, typeof House, string, string, string?];
const items: Entry[] = [
  ["home", 0, "工作台", House, "回到当前场景", "首页|主页|最近工作|Home|dashboard"],
  [
    "all",
    0,
    "全部功能",
    LayoutGrid,
    "按用途浏览可用入口",
    "功能目录|功能地图|所有功能|全部入口|all features",
  ],
  [
    "overview",
    1,
    "项目与工作区",
    PanelsTopLeft,
    "查看项目、工作树与协作动态",
    "工作区总览|项目总览|工作区|overview|workspace|project workspace",
    "W",
  ],
  [
    "register",
    1,
    "登记本机项目",
    FolderPlus,
    "只保存目录位置，不扫描",
    "登记项目|添加目录|仅保存项目|添加仓库|register project",
  ],
  [
    "projects",
    1,
    "本机项目",
    FolderGit2,
    "查看已登记的目录与项目任务",
    "项目|项目列表|我的项目|projects|项目详情|Project list",
  ],
  [
    "trees",
    1,
    "管理工作树与缓存",
    GitBranch,
    "查看工作副本、占用和回收规则",
    "空间管理|工作区管理|工作树|管理工作树|缓存管理|worktrees",
    "W",
  ],
  [
    "pulls",
    1,
    "开放 PR",
    GitPullRequest,
    "需主动读取 GitHub",
    "PR|prs|pull request|pull requests|开放PR|GitHub|合并请求",
    "W",
  ],
  [
    "cache",
    1,
    "缓存预算与试算",
    Database,
    "按磁盘容量估算缓存占用",
    "缓存预算|试算|缓存限额|cache budget",
    "W",
  ],
  [
    "appdata",
    1,
    "AppData 清理",
    Archive,
    "查看应用缓存与保留范围",
    "AppData|应用缓存",
    "W",
  ],
  [
    "automation",
    1,
    "自动化状态",
    CalendarClock,
    "查看巡检与项目授权",
    "自动化|自动巡检|自动回收",
    "W",
  ],
  [
    "tasks",
    2,
    "会话与任务",
    MessagesSquare,
    "查看本机任务和执行状态",
    "任务|任务中心|任务历史|本机任务|为什么没动|任务没动|任务卡住了|tasks|why is my task stuck|task not running",
  ],
  [
    "newTask",
    2,
    "从 Git 仓库建任务",
    GitFork,
    "先选仓库，再核对独立工作副本",
    "新建本机任务|新建任务|创建任务|新建第一个任务|git|local task|Create a task from Git",
  ],
  [
    "sessions",
    2,
    "AI 会话",
    NotebookTabs,
    "查看会话来源和最近活动",
    "查看会话|最近会话|会话记录|sessions|继续任务|任务详情|开始任务|查看结果",
    "W",
  ],
  [
    "repeat",
    2,
    "检查重复动作",
    History,
    "按会话核对反复执行的步骤",
    "AI一直重复|重复执行|重复行为|重复动作检查|AI repeats|repeated activity",
    "W",
  ],
  [
    "inbox",
    2,
    "需要你处理",
    Inbox,
    "查看等待答复的事项",
    "待处理|需处理|等待回复|inbox",
  ],
  [
    "external",
    2,
    "核对外部会话",
    BookOpen,
    "检查索引来源与范围",
    "外部索引|导入会话|external index",
  ],
  [
    "reviewTicket",
    2,
    "本机工单审核",
    FileCheck2,
    "核对工单信息后再提交",
    "审核工单|ticket review",
  ],
  [
    "tools",
    3,
    "工具与模型",
    Boxes,
    "我的 AI · 本机工具与登录状态",
    "管理 AI 工具|配置 AI 工具|我的 AI|本机工具列表|配置工具与模型|AI tools|Codex",
  ],
  [
    "check",
    3,
    "本机工具检查",
    ClipboardCheck,
    "手动检查本机命令行工具",
    "检查工具|工具检查|CLI|tool check",
  ],
  [
    "model",
    3,
    "默认模型配置",
    SlidersHorizontal,
    "分别查看默认、本机分析与审核用途",
    "配置模型|默认模型|模型设置|default model",
  ],
  [
    "library",
    3,
    "模型库",
    Box,
    "按文件或目录定位模型",
    "找模型|查找本机模型文件|模型管理|gguf|找 GGUF|find GGUF|safetensors|models",
  ],
  [
    "workflow",
    3,
    "核对工作流依赖",
    Workflow,
    "需选择模型目录与工作流",
    "缺少模型|工作流检查|检查工作流缺失模型|missing model|ComfyUI|workflow",
  ],
  [
    "quota",
    3,
    "查看 AGY 账号额度",
    CircleGauge,
    "需登录，手动查询",
    "余额|查看余额|额度|查额度|还剩多少额度|还有多少钱|balance|credits|check quota",
  ],
  [
    "usage",
    4,
    "AI 用量与费用",
    ChartPie,
    "按工具查看 Token 与费用",
    "用量与费用|用量与预算|查看 AI 用量与费用|Token 用量|花了多少钱|usage|cost|Usage & cost",
    "W",
  ],
  [
    "budget",
    4,
    "执行预算",
    Wallet,
    "仅限已获预算权限的任务",
    "执行限额|预算设置|执行预算权限|execution budget",
    "B",
  ],
  [
    "monitor",
    5,
    "系统监控",
    Activity,
    "查看 CPU、内存和显存，手动开始采样",
    "显存不足|显存不够|显存|电脑卡|电脑很慢|电脑为什么这么卡|查看资源|查看电脑资源|查看系统资源|内存|GPU|CPU|VRAM|out of memory|system monitor|View system resources|my computer is slow|slow PC",
  ],
  ["processes", 5, "本机进程", Cpu, "按进程查看资源占用", "进程列表|processes"],
  [
    "docker",
    5,
    "Docker 资源",
    Container,
    "查看容器、镜像和卷占用",
    "docker|容器|镜像|docker resources",
  ],
  [
    "resident",
    5,
    "Ollama 驻留模型",
    MemoryStick,
    "查看当前载入的本机模型",
    "Ollama|驻留|查询驻留模型|resident models",
  ],
  [
    "storage",
    6,
    "存储与清理",
    HardDrive,
    "文件盘点、查重、自动删除与恢复",
    "磁盘空间|释放空间|storage",
  ],
  ["files", 6, "磁盘扫描与空间地图", HardDrive, "选盘、查看空间分布和分类清单", "全盘扫描|磁盘扫描|空间地图|文件盘点|Skills|Agents|MCP|treemap|File inventory"],
  ["savedFolders", 6, "常用目录", FolderSearch, "从扫描结果选择、添加或导入目录", "目录推荐|关注目录|saved folders"],
  [
    "scan",
    6,
    "扫描文件夹",
    FolderSearch,
    "文件盘点 · 手动开始，只读扫描",
    "扫描一个文件夹|扫描目录|只扫一次|scan folder",
  ],
  [
    "dupes",
    6,
    "重复文件",
    Files,
    "先选择已有索引或准备一次扫描",
    "重复文件查找|按范围查重|查重|找相同文件|找重复文件|重复项|duplicates",
  ],
  [
    "scanHistory",
    6,
    "扫描历史",
    History,
    "查看已完成的空间地图",
    "历史记录|历史结果|空间地图|scan history",
  ],
  [
    "policies",
    6,
    "自动删除规则",
    ShieldCheck,
    "只读核对开关、目录、授权和回收记录",
    "自动删除|查看自动删除规则|自动清理|定时删除|自动删|auto delete",
  ],
  [
    "restore",
    6,
    "恢复文件与记录",
    Undo2,
    "查看回收记录和可恢复范围",
    "恢复|恢复文件|找回|还原|回收站|回收记录|recover|restore files",
  ],
  [
    "cleanup",
    6,
    "清理与恢复",
    Trash2,
    "区分暂存、清缓存与永久移除",
    "清理预览|手动清理|cleanup|Cleanup & restore",
  ],
  [
    "protection",
    6,
    "保护清单",
    ShieldAlert,
    "核对保护与排除的目录",
    "白名单|排除|保护目录|exclusions|Protected items",
  ],
  [
    "report",
    6,
    "巡检与报告",
    ListChecks,
    "查看自动巡检与空间提醒",
    "巡检报告|空间提醒|巡检|Checks & reports",
  ],
  [
    "settings",
    7,
    "设置",
    Settings,
    "设备连接、更新与桌面偏好",
    "偏好设置|settings",
  ],
  [
    "device",
    7,
    "设备连接",
    Monitor,
    "本机状态与 Hub 连接",
    "这台电脑|This computer|设备与连接|连接配置|连接 Hub|配对|设备设置|hub|device",
  ],
  [
    "hub",
    7,
    "Hub 连接配置",
    Network,
    "核对当前配对与调度范围",
    "配对与调度|Hub 配置|Hub 连接",
    "H",
  ],
  [
    "terminal",
    7,
    "远程终端",
    SquareTerminal,
    "仅限已授权的远程设备",
    "终端集成|手机|远程|terminal",
    "H",
  ],
  [
    "update",
    7,
    "检查更新",
    RefreshCw,
    "组件与版本 · 手动检查",
    "更新版本|升级|版本|检查版本|update",
  ],
  [
    "layout",
    7,
    "自定义布局",
    LayoutGrid,
    "选择首页默认展示的列表",
    "布局|最近项目|最近工作布局",
  ],
  [
    "waza",
    3,
    "Waza 桌面特效",
    Sparkles,
    "搜索招式、复制正文与管理本机特效",
    "桌面特效|Waza|桌面宠物|招式|Alt+W",
  ],
];
const english:Record<string,string[]> = {
  "home": [
    "Home",
    "Return to your current work"
  ],
  "all": [
    "All features",
    "Browse by purpose"
  ],
  "overview": [
    "Projects & workspaces",
    "Projects, worktrees and collaboration"
  ],
  "register": [
    "Register local project",
    "Save a location without scanning"
  ],
  "projects": [
    "Local projects",
    "Registered folders and tasks"
  ],
  "trees": [
    "Manage worktrees and cache",
    "Copies, space and retention"
  ],
  "pulls": [
    "Open PRs",
    "Read GitHub on request"
  ],
  "cache": [
    "Cache budget estimate",
    "Estimate disk use"
  ],
  "appdata": [
    "AppData cleanup",
    "Review caches and retained data"
  ],
  "automation": [
    "Automation status",
    "Inspection and project permissions"
  ],
  "tasks": [
    "Sessions & tasks",
    "Local tasks and execution status"
  ],
  "newTask": [
    "Create task from Git",
    "Choose a repository and separate copy"
  ],
  "sessions": [
    "AI sessions",
    "Sources and recent activity"
  ],
  "repeat": [
    "Check repeated actions",
    "Review repeated steps by session"
  ],
  "inbox": [
    "Inbox",
    "Items awaiting your response"
  ],
  "external": [
    "Check external sessions",
    "Review index source and scope"
  ],
  "reviewTicket": [
    "Local ticket review",
    "Review before submitting"
  ],
  "tools": [
    "Tools & models",
    "My AI and local sign-in status"
  ],
  "check": [
    "Local tool check",
    "Check command-line tools manually"
  ],
  "model": [
    "Default models",
    "Default, local analysis and review"
  ],
  "library": [
    "Model library",
    "Find models by file or folder"
  ],
  "workflow": [
    "Workflow dependencies",
    "Requires a model folder and workflow"
  ],
  "quota": [
    "AGY account quota",
    "Sign in and query manually"
  ],
  "usage": [
    "AI usage & cost",
    "Tokens and costs by tool"
  ],
  "budget": [
    "Execution budget",
    "Authorized tasks only"
  ],
  "monitor": [
    "System monitor",
    "Start CPU, RAM and GPU sampling manually"
  ],
  "processes": [
    "Local processes",
    "Resource use per process"
  ],
  "docker": [
    "Docker resources",
    "Containers, images and volumes"
  ],
  "resident": [
    "Ollama resident models",
    "Currently loaded models"
  ],
  "storage": [
    "Storage & cleanup",
    "Scan, find duplicates and recover"
  ],
  "files": ["Disk scan & space map", "Select drives and browse space usage by category"],
  "savedFolders": ["Saved folders", "Choose folders from a scan, add or import"],
  "scan": [
    "Scan a folder",
    "Start a read-only scan manually"
  ],
  "dupes": [
    "Duplicate files",
    "Choose an index or scan first"
  ],
  "scanHistory": [
    "Scan history",
    "Open a completed space map"
  ],
  "policies": [
    "Automatic deletion rules",
    "Review settings, grants and history"
  ],
  "restore": [
    "Restore files and records",
    "Recoverable items and history"
  ],
  "cleanup": [
    "Cleanup & recovery",
    "Staging, cache and permanent removal"
  ],
  "protection": [
    "Protection list",
    "Protected and excluded folders"
  ],
  "report": [
    "Inspections & reports",
    "Schedules and space alerts"
  ],
  "settings": [
    "Settings",
    "Device, updates and preferences"
  ],
  "device": [
    "Device connection",
    "Local status and Hub"
  ],
  "hub": [
    "Hub connection settings",
    "Pairing and dispatch scope"
  ],
  "terminal": [
    "Remote terminal",
    "Authorized remote devices only"
  ],
  "update": [
    "Check for updates",
    "Versions and manual checks"
  ],
  "layout": [
    "Customize layout",
    "Select the default Home list"
  ],
  "waza": [
    "Waza desktop effects",
    "Search and copy prompts, manage local effects"
  ]
};
export const features = items.map(
  ([id, g, title, icon, hint, aliases, kind]) => ({
    id,
    g,
    title,
    icon,
    hint,
    aliases: [...new Set([...aliases.split("|"), english[id][0],title])],
    kind,
    workspace: kind === "W" || kind === "B",
  }),
);
export const byLocale=(en:boolean)=>en?features.map(f=>({...f,title:english[f.id][0],hint:english[f.id][1]})):features;
export const localized = computed(()=>byLocale(locale.value==="en-US"));
export const groupNames = computed(()=>locale.value==="en-US"?["Home","Projects & workspaces","Sessions & tasks","Tools & models","AI usage & cost","System monitor","Storage & cleanup","Settings & devices"]:groups);
export type Feature = (typeof features)[number];
export const info = (id: string) => localized.value.find((f) => f.id === id)!;
export type Grants = {hub:boolean;budget:boolean;terminal:boolean;configuration?:boolean};
export const independent:Grants = {hub:false,budget:false,terminal:false};
export function accessible(f:Feature, grants:Grants){
  if(f.kind==="B")return grants.hub && grants.budget;
  if(f.kind==="H")return grants.hub && (f.id==="terminal" ? grants.terminal : grants.configuration===true);
  return true;
}
export function useFeatureAccess(){
  const grants = inject<Ref<Grants>>("deckGrants",ref(independent));
  const repository = inject<Ref<string>>("deckRepository",ref(""));
  const visible = computed(()=>localized.value.filter(f=>accessible(f,grants.value)));
  function allowed(id:string){return visible.value.some(f=>f.id===id)}
  return {allowed, visible, grants,online:computed(()=>grants.value.hub),setRepository(name:string){repository.value=name||""}};
}
export const railKeys = [
  "home", "inbox", "files", "savedFolders", "projects", "scanHistory",
  "trees", "tasks", "sessions", "usage", "overview",
  "monitor", "processes", "cleanup", "protection", "report",
  "tools", "library", "device",
];
export const pinned = [
  "monitor",
  "scan",
  "newTask",
  "register",
  "tools",
  "policies",
];
export const norm = (t: string) =>
  t
    .normalize("NFKC")
    .toLowerCase()
    .replace(/[\s\p{P}&]+/gu, "");
export function match(q: string, f: Feature) {
  const query = norm(q);
  if (!query) return 1;
  const names = [f.title, ...f.aliases];
  if (query === norm(f.title)) return 100;
  if (names.slice(1).some((n) => norm(n) === query)) return 90;
  if (/^[a-z0-9]{1,3}$/.test(query))
    return names.some((n) =>
      n
        .toLowerCase()
        .split(/[^a-z0-9]+/)
        .includes(query),
    )
      ? 80
      : 0;
  if (norm(f.title).startsWith(query)) return 70;
  if (names.some((n) => norm(n).includes(query))) return 60;
  const request = query
    .replace(
      /^(我想要?|我要|怎么|如何|帮我|哪里能|在哪|请)(查看|查询|查|看|找|打开|设置)?/,
      "",
    )
    .replace(/(在哪里|在哪儿|在哪|怎么办|怎么弄|怎么查|一下|呢|吗)$/, "");
  if (request.length >= 2 &&
    request !== query &&
    names.some((n) => norm(n) === request)) return 55;
  if (norm(f.hint).includes(query)) return 40;
  const words = q
    .trim()
    .split(/[\s/]+/)
    .map(norm)
    .filter(Boolean);
  if (
    words.length > 1 &&
    words.every((w) => names.some((n) => norm(n).includes(w)))
  )
    return 30;
  return 0;
}
export function lookup(q: string, rows=features) {
  const seen = new Set<string>();
  return rows
    .map((f) => ({ f, score: match(q, f) }))
    .filter((x) => x.score)
    .sort((a, b) => b.score - a.score)
    .map((x) => x.f)
    .filter(({id}) => {
      if (seen.has(id)) return false;
      seen.add(id);
      return true;
    });
}

export const workspaceKeys = [
  "overview",
  "trees",
  "pulls",
  "sessions",
  "usage",
  "budget",
];
export const related: Record<string, string[]> = {
  overview: ["projects", "trees", "pulls", "sessions", "usage"],
  projects: ["register", "trees"],
  trees: ["cache", "appdata", "automation", "policies"],
  automation: ["policies", "restore"],
  tasks: [
    "newTask",
    "sessions",
    "repeat",
    "check",
    "external",
    "reviewTicket",
    "hub",
    "inbox",
  ],
  sessions: ["repeat", "usage"],
  tools: ["model", "library", "workflow", "check", "quota", "waza"],
  library: ["workflow", "scan"],
  usage: ["budget", "sessions", "repeat"],
  monitor: ["processes", "docker", "resident"],
  processes: ["docker", "resident"],
  storage: [
    "files", "savedFolders", "scan",
    "dupes",
    "scanHistory",
    "policies",
    "restore",
    "cleanup",
    "report",
    "protection",
  ],
  report: ["policies", "restore"],
  cleanup: ["policies", "restore", "protection"],
  device: ["hub", "terminal"],
  settings: ["device", "update", "waza", "model"],
  hub: ["terminal", "device"],
  policies: ["restore", "automation", "protection"],
  cache: ["trees", "automation"],
  appdata: ["cleanup", "restore"],
  inbox: ["home"],
  external: ["sessions"],
  reviewTicket: ["tasks"],
  protection: ["policies"],
  budget: ["usage"],
  model: ["tools"],
  repeat: ["sessions"],
  terminal: ["device"],
};
