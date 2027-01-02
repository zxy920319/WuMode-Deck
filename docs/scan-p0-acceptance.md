# Deck 选盘到项目回访验收

2027-01-02 · WI-317 专项首批 · Windows 桌面

对照起点为 0a13a469ecdaa3eb42acb97e0f6c2844ed537259。依赖顺序为 WI-318 选盘、WI-319 地图、WI-320 分类、WI-321 常用目录、WI-322 项目、WI-323 联验。首批未变更自动删除策略、项目绑定或用户启动偏好。

## 从主窗走一遍

1. 在精简或分组导航点「磁盘扫描与空间地图」，有历史时点「磁盘扫描」。可全选、取消、选一个或多个盘，也可组合目录。核对盘符和卷，再开始扫描。
2. 完成后看本次范围、完整性和空间地图。点击目录下钻，向上返回。地图下方直接选项目与工作树、Agents、Skills、MCP、插件、模型与绘画、Docker、目录与小文件、开发工具缓存。实时数据和用户目录补充信息有各自来源。
3. 点结果上方「选择常用目录」，或把当前目录、分类中选中的项加入待选。核对完整路径，可对同组仓库单选或整组选择。保存后核对回读。手动添加、导入、导出和移除仍在常用目录中。已知 Skills 目录也可能列在推荐里，候选数并非本次扫描的仓库数。
4. 点常用目录行的项目数查看归属，或从侧栏「项目列表」查看全部。项目候选不会自动登记。可定位、只登记位置、返回所属目录。现有登记、任务和 Hub 项目关系分别保留。

## 入口与动作核对

[逐项的窗口、条件和关联入口](deck-destinations.md)覆盖全部 42 个本机目的地和按权限提供的项目。下表按改动前的操作分组。证据文件名相对于 desktop/ui/tests，浏览器测试使用隔离接口。入口一致性和业务用例分开核对。

| 原入口和操作 | 当前路径与保留结果 | 数据、权限及验证 |
|---|---|---|
| 文件盘点、磁盘列表、单目录、组合、预设、排除、暂停或取消、重扫 | 双导航直达选盘，存储与清理仍可扫描单目录和组合位置 | 保留卷令牌、草稿、单次排除和可移动盘限制。disks、view、storage-center、原生取消和实扫 |
| 文件筛选、空间地图、下钻、排行、目录明细、历史与变化 | 扫描结果同屏，侧栏历史与按次历史均可用 | 按扫描号、盘和路径切换。storage、space、store::drives |
| 原分类菜单与分类明细、搜索、定位、工具与模型 | 地图下九个直接入口，保留明细动作与筛选词 | catalog-ai、双盘同名、分类失败重试、原生逐项切换。切换分类不授权文件变更 |
| 推荐、手选、导入、导出、分批、移除、基线 | 结果摘要和常用目录共用清单，地图和分类可补充 | choices、suggestions、scan::saved。取消和部分回读、超时核对、超过 32 项、替换目录和撤销。移除保留文件、历史和独立登记 |
| 本机登记、项目索引、工作树、项目任务、收藏与绑定 | 项目列表同时提供发现和登记，按最近已保存祖先归属。原登记和独立工作区照常可达 | projects、scan::projects、discovery-home、workspace-scope。无自动登记、发往 Hub 或创建工作区 |
| 查重、预览、批量暂存、清理、恢复、保护与巡检 | 结果工具、存储与清理、清理与恢复、巡检与报告 | duplicates、storage-center、batch、report 和 view。按原范围查重，未在个人磁盘执行清理 |
| 工作台、全部功能、快捷搜索、设备、设置、更新、Waza | 保留启动偏好、布局、返回焦点和受限入口 | discovery-parity、discovery、grouped、feedback。独立模式 42 项，目录与搜索共 84 条路径，模拟完整权限 45 项 |
| 系统监控、进程与服务、Docker、AI 工具、模型库、用量和预算 | 继续由原窗口与工具页面处理 | 目录和搜索逐项核对，受限操作仍核验原权限。进入页面不触发扫描或工具执行 |
| 独立工作区、工作树、会话、任务、待处理、委托、PR | 保留原窗口分工、回退、键盘与项目上下文 | journeys、grouped、workspace-scope、discovery-home。离线、重连、撤权、部分授权及无任务状态 |

## 实际运行记录

- 正式源码的 Windows 调试程序列出 4 个真实卷。核对全选、清空、单选、禁用、确认框取消。未读取整块个人磁盘。
- 隔离构建用测试目录模拟两个卷根，走原生 Windows 窗口、正式 UI 构建、真实 Worker、索引、确认框和持久化。测试进程的接收状态和一条待处理任务由夹具提供。未接入生产 Hub，未签名、安装或部署。
- 干净启动只选 Alpha，先取消再开始。扫描 #1 读到 7 个文件、270000 字节、五个一级目录。两个 Git 仓库、技能标记、模型和一对内容相同的文件均在样本内。未选 Beta 的第八个文件未计入。下钻 Projects 并返回，切换九个分类，再进入推荐。
- 初始勾选为零。键盘只选 Orchid，拒绝一次后保持勾选且保存数为零。再次确认后 1 项常用目录、1 个候选、0 项自动登记。Maple 未被一并纳入。重启保留分组偏好和选择结果。模拟接收在线且有一条任务时从主窗回访，同一结果仍可用。三次启动均核对样本文件清单和 SHA-256，巡检与自动清理均关闭。
- 另一路原生测试保存 Projects 父目录，显示两个候选。先取消登记，再只登记 Orchid。重启后保持一项已登记和一项候选。地图和分类混合待选、保存超时先读、部分成功只补缺项由无界面测试覆盖。
- 主窗核对 1140×760、840×570 和 125% 下有效区域 672×456。原生及浏览器检查还有中英文、键盘、返回焦点、强制色、减少动态效果、长路径、缺盘和错误重试。分组模式标准高度可见全部入口。双语地图十组窗口通过。11 个范例页在三种尺寸通过。feedback.browser.cjs 核对 161 处边界和遮挡，覆盖中英文设置、Waza、委托、手动清理回执和任务历史。
- 前端 108 文件、714 测试通过。核心筛选测试 18 项通过，另行运行实际卷容量与失效令牌用例通过。原生目录确认 2 项通过。两项需要发布版 Worker 或 Vault 的速度基准未运行。本批没有新增外部 CLI 命令。

## 重跑

在有 C、D 本地盘的中文 Windows 测试机使用 PowerShell 7、Python 3、Node 22、playwright-core、Git、Rust、WebView2 和已有离线构建依赖。测试使用用户目录下随机新建的 DeckTest- 前缀目录，独立应用标识和临时 DeckRun- 前缀目录。需有足够空间构建单独的 Rust 副本。只对该进程和精确样本路径操作确认框。请勿在产物中分发测试副本。截图留在本机，可能含本机路径。

```powershell
cargo build --locked -p wumode-file-worker
Set-Location desktop/ui
npm run build
npm test
npm run patterns:build
npm run patterns:check
Set-Location ../..
cargo build --locked -p wumode-desktop
cargo test --locked -p wumode-core --lib -- discovery:: scan::saved scan::projects store::drives scan::quick
cargo test --locked -p wumode-core --lib scan::saved::disks::drive_selection -- --ignored
cargo test --locked -p wumode-desktop -- folder_confirm::
pwsh -NoProfile -File desktop/ui/tests/scan-p0/prepare.ps1
```

在仓库根执行 desktop/ui/tests 下对应的 *.browser.cjs。按文件头设置 CHROMIUM_PATH 和 Playwright。batch.browser.cjs 使用 npm run patterns 启动的本地 1421 端口。原生脚本从 HEAD 取 Rust 源码并复制当前构建的 dist，运行前应确保二者来自同一版本。测试夹具仅存在于测试目录与一次性构建副本。
