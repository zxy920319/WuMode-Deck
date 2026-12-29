import { workspacePages,type Page } from "./deckNavigation";

type Entry = [Page,string,string,string,string?,string?,boolean?];
const entries:Entry[]=[
 ["quota","查看 AGY 账号额度","AGY account quota","余额 查看余额 AGY额度 还有多少钱 balance credits allowance remaining","需本机登录，查询需确认","Sign in locally, confirm to query"],
 ["usage","查看 AI 用量与费用","AI usage & cost","AI花了多少钱 花费 token spend cost how much did ai spend spending","费用需计量和单价","Requires metering and pricing"],
 ["library","查找本机模型文件","Find model files","找模型 GGUF 查找模型 模型库 search models find models safetensors","只查已授权范围","Authorized folders only"],
 ["monitor","检查显存和系统资源","GPU memory & system monitor","显存不够 显卡 GPU VRAM low vram out of memory memory cpu 内存","采样需手动开始","Start sampling manually"],
 ["policies","查看自动删除规则","Review automatic cleanup","自动删除 自动清理 定时 巡检 auto delete automatic deletion scheduled cleanup"],
 ["restore","恢复文件与记录","Restore files","恢复文件 找回 回收站 还原 隔离 restore files recover trash recycle bin","先核对隔离、回收站或永久删除","Check quarantine, recycle bin or permanent deletion"],
 ["repeat","排查会话重复行为","Investigate repeated activity","AI一直重复 重复执行 循环 AI repeats repeating stuck loop repeated requests","按会话核对证据","Inspect session evidence"],
 ["workflow","检查工作流缺失模型","Missing workflow models","缺少模型 缺失模型 缺权重 missing models missing model weights workflow comfyui"],
 ["home","工作台","Home","最近变化 最近工作 dashboard recent work"],
 ["projects","登记本机项目","Register local project","添加仓库 登记目录 add project repository folder"],
 ["trees","项目与工作区","Projects & workspaces","工作树 资源 缓存 worktrees cache"],
 ["workspaces","管理工作树","Manage worktrees","合并 merged branches"],
 ["sessions","查看会话","Sessions","会话记录 conversations"],
 ["tasks","任务中心","Tasks","会话与任务 任务历史 task history"],
 ["new-task","新建本机任务","New local task","创建任务 local cli","需仓库、工具及单次授权","Needs repository, tool and approval"],
 ["tools","配置工具与模型","Tools & models","登录 分析服务 codex dsh grok codebuddy login provider api"],
 ["external-index","核对外部会话","Check external sessions","导入 索引 import index"],
 ["ticket-review","本机工单审核","Local ticket review","粘贴审核 reviewId"],
 ["files","扫描文件夹","Scan a folder","直扫 盘点 磁盘 disk scan directory"],
 ["history","扫描历史","Scan history","历史结果 snapshots"],
 ["protection","保护清单","Protection list","白名单 exclusions whitelist"],
 ["cleanup","清理与恢复","Cleanup","释放空间 clean files"],
 ["processes","本机进程","Processes","进程列表 process list"],
 ["resident","查询驻留模型","Resident models","驻留 ollama resident models"],
 ["report","巡检与报告","Reports","巡检报告 patrol"],
 ["inbox","需处理","Inbox","待处理 待确认 pending"],
 ["device","设备与连接","Device connections","连接 配对 connect pair hub"],
 ["settings","设置","Settings","语言 启动页 language startup"],
 ["budget","执行预算","Execution budget","预算 上限 spending limit","需已授权的执行","Requires an authorized run",true],
 ["terminal","远程终端","Remote terminal","手机 远程 terminal","需有效授权","Requires permission",true],
];
const normalize=(s:string)=>s.toLowerCase().replace(/[\s/·&，]/gu,"");
export function matches(query:string,en:boolean,hub:boolean) {
 const q=normalize(query);
 return entries.flatMap(([page,zh,english,aliases,cn,us,remote])=>{
   if(remote&&!hub) return [];
   const names=[zh,english,...aliases.split(" ")].map(normalize);
   const full=normalize([zh,english,aliases].join(""));
   const score=!q?1:names.includes(q)?5:names.some(n=>n.startsWith(q))?4:full.includes(q)?3:
    query.toLowerCase().split(/[\s/]+/).every(t=>full.includes(normalize(t)))?2:0;
   if(!score) return [];
   const window=workspacePages.some(p=>p===page)?(en?"Workspace":"工作区窗口"):(en?"Main":"主窗口");
   return [{page,label:en?english:zh,scope:remote?"Hub":en?"Local":"本机",window,condition:en?us:cn,score}];
 }).sort((a,b)=>b.score-a.score);
}
