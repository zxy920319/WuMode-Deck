import {
  House,
  PanelsLeftBottom,
  FolderOpen,
  Waypoints,
  SlidersHorizontal,
  ListChecks,
  ShieldAlert,
  Inbox,
  SwatchBook,
  Component,
} from "@lucide/vue";
export const pages = [
  [
    "home",
    "工作台",
    House,
    "上次的任务、首次登记和等待授权各有一个主操作。",
    "首次使用时收起空模块。已有项目时继续最近任务。连接 Hub 后，确实需要本人决定的请求优先。",
  ],
  [
    "list",
    "列表与详情",
    PanelsLeftBottom,
    "在列表中选择对象，右侧查看同一对象的详情。",
    "窄窗口改为先列表后详情。返回时保留搜索词、选中项和焦点。",
  ],
  [
    "files",
    "资源管理器",
    FolderOpen,
    "先选择范围，再按占用定位目录。",
    "路径支持逐级返回。当前目录与整盘统计分开。进入清理前要重新核对目标。",
  ],
  [
    "setup",
    "多步骤配置",
    Waypoints,
    "登记项目时一次只做一个决定。",
    "先选目录，再填写名称，最后核对。上一步保留输入，完成之前不写入。",
  ],
  [
    "settings",
    "设置表单",
    SlidersHorizontal,
    "保存配置和验证连接是两个操作。",
    "切页保留草稿，字段附近显示错误。保存后才允许验证，不把保存成功说成连接成功。",
  ],
  [
    "progress",
    "任务执行",
    ListChecks,
    "用户始终能看到对象、进度与可用动作。",
    "暂停后可以继续，停止后明确已做和未做的部分。跨页时保留任务。",
  ],
  [
    "confirm",
    "操作确认",
    ShieldAlert,
    "一次确认讲清对象、损失与保留范围。",
    "默认聚焦取消，Esc 不执行。分别反馈成功、失败和未执行，给出失败原因。",
  ],
  [
    "states",
    "空与异常状态",
    Inbox,
    "没有内容、读取失败和未授权是三种情况。",
    "错误靠近来源，保留已经读到的记录和核对时间。没有 Hub 的用户仍可使用本机功能。",
  ],
  [
    "tokens",
    "视觉基础",
    SwatchBook,
    "同一语义在各页面使用同一变量。",
    "颜色、字体、间距、圆角来自 design/tokens.css。示例直接使用运行时变量。",
  ],
  [
    "controls",
    "交互组件",
    Component,
    "每个独立决策区只强调一个主动作。",
    "键盘可见焦点，状态配文字。弹窗关闭后焦点回到发起控件。",
  ],
  ["quick", "Waza 快捷面板", Component, "从标题或正文查找，复制完整正文。", "方向键选择，Enter 复制，Esc 取消。此范例不修改剪贴板。"],
] as const;
export type Page = (typeof pages)[number][0];
import { reactive } from "vue";
const initial = [
  {
    name: "Atlas 客户端",
    dir: "atlas-desktop",
    task: "修复离线缓存同步",
    branch: "fix/offline-sync",
    time: "12 分钟前",
    status: "已暂停",
    color: "purple",
  },
  {
    name: "Orion 设计系统",
    dir: "orion-ui",
    task: "核对按钮的键盘焦点",
    branch: "feat/controls",
    time: "1 小时前",
    status: "已完成",
    color: "green",
  },
  {
    name: "文档站",
    dir: "docs-site",
    task: "更新安装指南",
    branch: "main",
    time: "昨天",
    status: "已完成",
    color: "blue",
  },
  {
    name: "本地模型服务",
    dir: "model-server",
    task: "整理请求日志",
    branch: "dev",
    time: "周一",
    status: "待开始",
    color: "amber",
  },
];
export const projects = reactive(initial.map((p) => ({ ...p })));
export function resetProjects() {
  projects.splice(0, projects.length, ...initial.map((p) => ({ ...p })));
}
export const path = (dir: string) => "D:\\Projects\\" + dir;
export const steps = ["读取目录", "核对文件索引", "生成变更清单"];
