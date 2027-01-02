---
name: WuMode Deck
description: 本机优先的 Windows 桌面工作台，按当前任务组织信息与操作。
colors:
  primary: "#6142b8"
  primary-hover: "#4a2d96"
  selected-bg: "#eee7fb"
  neutral-bg: "#f7f6fa"
  paper: "#ffffff"
  ink: "#211a30"
  muted: "#615971"
  line: "#e4dfed"
  rail: "#211834"
  rail-ink: "#f7f2ff"
  rail-selected: "#453260"
  focus: "#855bdb"
  warning-ink: "#854619"
  success-ink: "#245d50"
  danger: "#ad263b"
typography:
  display:
    fontFamily: 'Aptos, "Segoe UI", "Microsoft YaHei UI", "Microsoft YaHei", sans-serif'
    fontSize: "26px"
    fontWeight: 700
    lineHeight: 1.35
  body:
    fontFamily: 'Aptos, "Segoe UI", "Microsoft YaHei UI", "Microsoft YaHei", sans-serif'
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.55
rounded:
  nav: "8px"
  control: "9px"
  panel: "12px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "16px"
  lg: "24px"
  xl: "32px"
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.paper}"
    rounded: "{rounded.control}"
    padding: "8px 16px"
  button-primary-hover:
    backgroundColor: "{colors.primary-hover}"
---

# WuMode Deck 桌面交互规范

## Overview

打开 Deck 的人可能正在追一条失败的任务、检查一个目录，也可能第一次在没有 Hub 的电脑上工作。每一屏要让人看清**我在处理什么、下一步做什么、操作会改变什么**。先给结论和动作，再按需展示证据。

本规范用于 Deck 新界面和逐页迁移。共享品牌源为 WuMode Space 的 `data/spaces/wumode/DESIGN.md`，以 Hub 看板为视觉参照。桌面窗口、键盘与本机执行采用下文约定。[产品规则](PRODUCT.md)约束实际授权、数据去向和删除行为。旧页面保留原功能，不能仅凭范例推断已有能力或权限。

**先看可运行范例。** 在 [desktop/ui](desktop/ui) 执行 `npm run patterns`，或运行 `npm run patterns:build` 后双击 `patterns-dist/Deck.html`。离线文件只用虚构数据。示例中的导航用于挑选模板。正式 Deck 保留自己的业务导航。工作台采用 WI-193 确认稿中的首次使用、本机工作、已连接 Hub 三态。工作台、全部功能和搜索使用相同的目的地表。工作台优先提供磁盘扫描与常用目录，保留当前任务和 Hub 请求。目录按七组用途列出可用功能，搜索只定位入口。

**主窗导航。** 左上保留 WuMode Deck 标志。精简和分组导航都从「工作台」「全部功能」开始。标志、工作台、全部功能和下方设置、这台电脑固定。只有中间入口可滚动，隐藏滚动条。保留 14px 导航文字、42px 最小行高和 4px 行间距。沿用原分隔线，线下依次为「磁盘扫描」「常用目录」「项目列表」「扫描历史」。空间地图和分类 Tab 留在扫描结果内。随后依次呈现维护、系统与 AI、开发与协作。已有开关和操作仍使用原窗口与确认流程。

| 设计问题 | 查看哪里 |
|---|---|
| 颜色、间距、尺寸 | [tokens.css](desktop/ui/src/design/tokens.css) 与「视觉基础」 |
| 主次按钮、提示、弹窗 | [组件入口](desktop/ui/src/design/index.ts) 与「交互组件」 |
| 选一个页面结构 | 下文八个范例。地址后加对应的 # 片段可以直达 |
| 已有高风险流程 | [工作树决策](docs/interaction-redesign-implementation.md)、[模型配置](.impeccable/surfaces/desktop-ui-src-modelsettings-vue.md) |

## Colors

在组件中引用语义变量。色值由上方设计记录和 [tokens.css](desktop/ui/src/design/tokens.css) 对照维护。沿用 Deck 原有的正文辅助色与分隔线，保留现有 `--wu-*` 接口。页面不得另起一套品牌色。

| 变量 | 使用位置 |
|---|---|
| `--wu-accent`、`--deck-primary-hover`、`--deck-selected` | 唯一主操作、悬停加深、浅色选中底 |
| `--deck-rail`、`--deck-rail-active`、`--deck-rail-text` | 深紫导航、当前入口、侧栏文字 |
| `--deck-canvas`、`--deck-paper`、`--wu-divider` | 纯色背景、白色工作面、细分隔线 |
| `--wu-ink`、`--wu-muted`、`--deck-field-line` | 标题与正文、次要信息、输入框边界 |
| `--deck-success`、`--deck-warning`、`--deck-danger` | 已完成、需要注意、错误与不可撤销动作。配文字和图标 |
| `--deck-focus` | 键盘焦点，浅底用 3px 外轮廓，深色导航用浅色轮廓 |

普通文本对比度至少 4.5∶1，大字与重要控件边界至少 3∶1。强制色下用系统颜色、边框和轮廓保留选中、聚焦及危险动作的区别。浅色圆点和图表不能单独承担状态含义。

## Typography

- 系统字体按 `--deck-font` 回退。路径、分支、提交与技术标识用 `--deck-mono`，数字列等宽对齐。
- 页面标题 26px / 1.35，区块标题 18px / 1.45，列表主行 15px，正文与导航 14px，元信息 13px，短分组标签 12px。缩放时先折行与调整布局。
- 每页一个一级标题。列表主行放用户识别的名称，次行说明路径、来源或时间。长项目名可换行。截断的路径必须能在详情读全。错误、权限范围、不可逆后果必须完整显示。
- 动作用动词和对象，例如「继续任务」「登记项目」「永久删除 2 项」。状态用「尚未核对」「已保存，尚未验证」「已完成 3 项，失败 1 项」。避免只有「确定」「异常」「处理失败」。
- 图标采用 Lucide 线性图标，常用 18px，辅助 16px。只有图标的控件有可访问名称与悬停提示。导航折叠时保留名称。

## Layout

页面自上而下放定位与返回、页名与范围、首要工作、次要证据。只有一个任务时，省去不必要的筛选栏。列表与详情共享一个工作面。设置的说明靠近受影响字段。批量操作只在有选择时出现并始终显示对象数和范围。

Deck 仅面向 Windows 桌面，不做手机适配。原型、范例和回归测试以实际桌面窗口及 WebView 缩放为准。旧稿中的手机视口不再作为设计或验收目标。

| 场景 | 导航与内容 |
|---|---|
| 常用 1140 × 760 | 范例导航 210px，页面留白 32px 左右，双栏支持连续选择 |
| 宽度 ≤1060px | 导航缩至 177px，工作面内边距 20px |
| 宽度 ≤970px | 列表与详情先后显示，保留返回入口、筛选、选中与焦点 |
| 840 × 570 | 优先保留主动作与首条有意义的记录，次要证据可滚动，收紧纵向空白 |
| 高缩放，可用宽度 ≤760px | 导航按需打开，关掉后回到触发按钮，禁止页面级横向滚动 |
| 主窗 840 × 570，WebView 放大至 125% | 内容区 672 × 456，保留主操作、风险说明和恢复入口 |
| 独立工作区 960 × 700，最小 720 × 500 | 按工作区实际宽度排布，最小窗放大至 125% 时内容区为 576 × 400 |

以上为范例采用的桌面断点，主应用旧导航与旧字体逐页迁移。窗口内的分栏按实际容器宽度判断。空间以 4、8、16、24、32px 分级。项目之间比标签与字段之间更疏。工作面内边距通常 20–28px。主按钮最小高度 44px，导航常规行高 40px，紧凑工具至少 32px。图标本身不代表点击面积。

| 用户意图 | 交互容器 | 退出与返回 |
|---|---|---|
| 去另一个持续工作区域 | 当前窗口切页 | 导航有选中态，焦点落在页标题。保留草稿和任务 |
| 在同一集合比较对象 | 分栏详情或窄窗详情 | 返回原选中项和滚动位置 |
| 临时查看依据、帮助 | 侧抽屉 | 关闭后回到发起者 |
| 有一个明确决定 | 模态对话框 | 显式取消和 Esc 等效，不因点遮罩执行或丢稿 |
| 必须同时观察两个上下文 | 独立窗口 | 入口预告「在新窗口打开」，复用已有窗口，传递准确对象，失败时留在原处 |

## Elevation & Depth

背景、白色工作面与 1px 边线承担层次。列表按行分隔，不在每行套卡片。阴影优先留给对话框、抽屉和分段选择器的选中项。普通正文不做舞台式入场。抽屉只做短距离过渡，尊重减少动态效果设置。加载中始终有文字。

## Shapes

导航 8px，主次按钮 9px，工作面与对话框 12px。抽屉贴窗口边。小圆点只辅助状态，标签只用于短状态。避免把筛选、统计、说明和操作都做成同一种胶囊。

## Components

### 页面范例

| 直达 | 任务与操作 | 要验收的行为 |
|---|---|---|
| [#home](desktop/ui/src/patterns/Home.vue) | 工作台 | 首次使用只给本机起点。有历史时继续最近任务。Hub 已连接且有待处理时优先呈现请求，用户明确授权一次。无 Hub 仍能使用本机工具 |
| [#list](desktop/ui/src/patterns/Browse.vue) | 查项目、对比详情 | 搜索无匹配时可清空。窄窗返回同一行，键盘可继续操作 |
| [#files](desktop/ui/src/patterns/Browse.vue) | 查目录和文件占用 | 标明当前范围、大小和单位。下钻后有上级入口。查看文件不能触发清理 |
| [#setup](desktop/ui/src/patterns/Forms.vue) | 选择目录、命名、核对登记 | 上一步保留输入。缺值和重名就地提示。完成后回到项目列表可见新增对象 |
| [#settings](desktop/ui/src/patterns/Forms.vue) | 配置与测试 | 作用范围、草稿、已保存值、连接结果分开。保存只写当前范围，验证只测试已保存值 |
| [#progress](desktop/ui/src/patterns/Feedback.vue) | 任务、进度与暂停 | 显示分母和当前阶段。跨页继续。停止后交代已经处理与剩余数量 |
| [#confirm](desktop/ui/src/patterns/Feedback.vue) | 删除前的一次确认 | 明确会丢什么、会保留什么、能否恢复。默认焦点在取消。逐项说明结果，成功为零也要显示 |
| [#states](desktop/ui/src/patterns/Feedback.vue) | 空列表、加载、部分失败、离线、无权限、读取失败 | 只有成功读取且无记录才显示空列表。保留来源和时间。重试限定失败来源。权限不足时提供可走的本机路径 |

### 复用接口

从 `src/design` 引入组件，在迁移区域外层添加 `dk-surface`。组件样式由入口导入。只用变量时引入 `design/tokens.css`。不要把范例的项目数组、计时器或假授权引入真实应用。

| 组件 | 接口与行为 |
|---|---|
| DeckButton | `kind` 为 primary、secondary、quiet、danger、destructive。默认 secondary 和 button。提交表单显式设 type。busy 阻止重复点击，同时更新按钮文字 |
| DeckChoice | 数字索引 v-model、label、options。切换同一视图的互斥范围。用 aria-pressed 表达当前选择 |
| DeckNotice | tone 为 info、success、warning、error。普通消息用 status，错误用 alert。操作失败后保留纠正入口 |
| DeckEmpty | title、detail、icon 插槽与动作插槽。解释为什么没有内容，给一个具体起点 |
| DeckDialog | title、可选 drawer、actions 插槽、dismiss 事件。原生模态管理焦点。用 data-initial 指定安全焦点。父级决定是否允许关闭。发起者被移除时将焦点转到结果 |
| 字段与操作区 | label.dk-field 包含控件。错误用 aria-invalid 和 aria-describedby 关联。dk-actions 排列取消与确认，窄窗折行 |

```vue
<script setup lang="ts">
import { DeckButton, DeckNotice } from "./design"
defineProps<{ saving: boolean; error?: string }>()
defineEmits<{ save: [] }>()
</script>
<template>
  <div class="dk-surface">
    <DeckNotice v-if="error" tone="error">{{ error }}</DeckNotice>
    <DeckButton kind="primary" :busy="saving" @click="$emit('save')">
      {{ saving ? "正在保存" : "保存配置" }}
    </DeckButton>
  </div>
</template>
```

### 真实操作的边界

- 未配对时收起依赖 Hub 的操作。曾连接但离线时标明上次核对时间。权限撤销后立即停止受限操作，不据缓存继续授权。
- 发送内容前说明目的、接收方和范围。保存超时先回读，结果未知时避免重发。禁用动作附近说明原因。
- 手动删除遵守产品宪章。仅处理用户选中的范围，一次确认。预览失败明确未执行，部分成功保留逐项结果。无法安全重试时先给出恢复步骤。

## Do's and Don'ts

后续交付按以下顺序复核。

1. 选最接近的范例，列出用户目标、作用范围、主动作和返回位置。修改共享控件时同步更新「交互组件」及相关范例。
2. 先用本机空白、本机有历史、Hub 已连接三种数据核对层级。只显示相关模块。逐页检查长中英文名称、路径、草稿与失效数据。
3. 检查键盘 Tab、Enter、Esc、焦点回退、强制色、减少动态效果、125% 缩放和小窗口。不要只凭单张空白截图验收。
4. 在 `desktop/ui` 运行 `npm run patterns:build` 和 `npm run patterns:check`。后者沿用现有回放环境的 playwright-core 与 CHROMIUM_PATH。再执行 `npm run build` 和 `npm test`，确认正式构建不包含预览入口。
5. 记录改前、改后、异常与恢复。回放通过只能证明测过的行为，整页仍要由人判断能否找到下一步。正式迁移还需做双语与原生窗口验证。
