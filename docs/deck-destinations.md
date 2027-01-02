# Deck 入口与窗口对照

目录按七组用途展示。工作台和全部功能只作导航，独立模式保留 42 项。表中「条件」指入口显示前提，打开入口仅导航。读取数据、修改设置或启动操作时由原生接口重新核对权限。

配对、在线并有对应权限时才展示受限入口。完整样例额外展示配置、预算、远程终端三项。正式版本没有远程终端授权来源，保持隐藏。预算按已核验的项目范围展示。

传入参数由 `destination()` 校验。`projectRoot` 是 16 字节本机项目标识，`project` 和 `path` 定位项目或工作树，`id` 和 `request` 定位条目或请求。参数不授予访问权。磁盘扫描通过 files 打开，空间地图在结果中展示，常用目录通过 savedFolders 打开。侧栏历史进入盘点历史，存储与清理的扫描历史提供按次查看。未知 ID 不分发，失效的最近记录不展示。

## 主窗侧栏

两种布局以工作台、全部功能、分隔线、磁盘扫描、常用目录、项目列表、扫描历史开头。项目列表打开本机发现结果，项目管理面板和独立工作区保留原入口。

- 精简导航接着显示存储与清理、系统监控、工具与模型、项目与工作区、会话与任务、AI 用量与费用。
- 分组导航接着按自动维护、系统与 AI、开发与协作排列。待处理保留 Alt + Home。工作台、全部功能及底部的设置、这台电脑固定。中间区域可用滚轮或键盘滚动，滚动条隐藏。
- 工作台可选盘重扫，点击最近扫描回到图和分类。常用目录行的巡检与清理可定位原开关，打开自动删除规则、恢复记录、清理与恢复、保护和报告。规则与记录可按路径查看或切回全部。全局清理授权仍含后续新增的常用目录，只读计划和项目独立规则按原范围运行。

## 全部功能与搜索

| 组 | 标题 | ID | 路由 | 窗口 | 条件 | 提示 | 相关入口 |
|---|---|---|---|---|---|---|---|
| 导航 | 工作台 | home | home | 主窗 | 本机 | 回到当前场景 | — |
| 导航 | 全部功能 | all | all | 主窗 | 本机 | 按用途浏览可用入口 | — |
| 1 | 项目与工作区 | overview | overview | 工作区 | 本机 | 查看项目、工作树与协作动态 | projects、trees、pulls、sessions、usage |
| 1 | 登记本机项目 | register | register | 主窗 | 本机 | 只保存目录位置，不扫描 | — |
| 1 | 本机项目 | projects | projects | 主窗 | 本机 | 查看常用目录发现的项目、已有登记与任务 | register、trees |
| 1 | 管理工作树与缓存 | trees | trees | 工作区 | 本机 | 查看工作副本、占用和回收规则 | cache、appdata、automation、policies |
| 1 | 开放 PR | pulls | pulls | 工作区 | 本机 | 需主动读取 GitHub | — |
| 1 | 缓存预算与试算 | cache | cache | 工作区 | 本机 | 按磁盘容量估算缓存占用 | trees、automation |
| 1 | AppData 清理 | appdata | appdata | 工作区 | 本机 | 查看应用缓存与保留范围 | cleanup、restore |
| 1 | 自动化状态 | automation | automation | 工作区 | 本机 | 查看巡检与项目授权 | policies、restore |
| 2 | 会话与任务 | tasks | tasks | 主窗 | 本机 | 查看本机任务和执行状态 | newTask、sessions、repeat、check、external、reviewTicket、hub、inbox |
| 2 | 从 Git 仓库建任务 | newTask | new-task | 主窗 | 本机 | 先选仓库，再核对独立工作副本 | — |
| 2 | AI 会话 | sessions | sessions | 工作区 | 本机 | 查看会话来源和最近活动 | repeat、usage |
| 2 | 检查重复动作 | repeat | repeat | 工作区 | 本机 | 按会话核对反复执行的步骤 | sessions |
| 2 | 需要你处理 | inbox | inbox | 主窗 | 本机 | 查看等待答复的事项 | home |
| 2 | 核对外部会话 | external | external-index | 主窗 | 本机 | 检查索引来源与范围 | sessions |
| 2 | 本机工单审核 | reviewTicket | ticket-review | 主窗 | 本机 | 核对工单信息后再提交 | tasks |
| 3 | 工具与模型 | tools | tools | 主窗 | 本机 | 我的 AI · 本机工具与登录状态 | model、library、workflow、check、quota |
| 3 | 本机工具检查 | check | check | 主窗 | 本机 | 手动检查本机命令行工具 | — |
| 3 | 默认模型配置 | model | model | 主窗 | 本机 | 分别查看默认、本机分析与审核用途 | tools |
| 3 | 模型库 | library | library | 主窗 | 本机 | 按文件或目录定位模型 | workflow、scan |
| 3 | 核对工作流依赖 | workflow | workflow | 主窗 | 本机 | 需选择模型目录与工作流 | — |
| 3 | 查看 AGY 账号额度 | quota | quota | 主窗 | 本机 | 需登录，手动查询 | — |
| 4 | AI 用量与费用 | usage | usage | 工作区 | 本机 | 按工具查看 Token 与费用 | budget、sessions、repeat |
| 4 | 执行预算 | budget | budget | 工作区 | 预算权限 | 仅限已获预算权限的任务 | usage |
| 5 | 系统监控 | monitor | monitor | 主窗 | 本机 | 查看 CPU、内存和显存，手动开始采样 | processes、docker、resident |
| 5 | 本机进程 | processes | processes | 主窗 | 本机 | 按进程查看资源占用 | docker、resident |
| 5 | Docker 资源 | docker | docker | 主窗 | 本机 | 查看容器、镜像和卷占用 | — |
| 5 | Ollama 驻留模型 | resident | resident | 主窗 | 本机 | 查看当前载入的本机模型 | — |
| 6 | 存储与清理 | storage | storage | 主窗 | 本机 | 文件盘点、查重、自动删除与恢复 | files、savedFolders、scan、dupes、scanHistory、policies、restore、cleanup、report、protection |
| 6 | 磁盘扫描 | files | files | 主窗 | 本机 | 选盘、查看空间分布和分类清单 | 常用目录、历史 |
| 6 | 常用目录 | savedFolders | savedFolders | 主窗 | 本机 | 从扫描结果选择、添加或导入目录 | 扫描 |
| 6 | 扫描文件夹 | scan | scan | 主窗 | 本机 | 文件盘点 · 手动开始，只读扫描 | — |
| 6 | 重复文件 | dupes | dupes | 主窗 | 本机 | 先选择已有索引或准备一次扫描 | — |
| 6 | 扫描历史 | scanHistory | scanHistory | 主窗 | 本机 | 查看已完成的空间地图 | — |
| 6 | 自动删除规则 | policies | policies | 主窗 | 本机 | 只读核对开关、目录、授权和回收记录 | restore、automation、protection |
| 6 | 恢复文件与记录 | restore | restore | 主窗 | 本机 | 查看回收记录和可恢复范围 | — |
| 6 | 清理与恢复 | cleanup | cleanup | 主窗 | 本机 | 区分暂存、清缓存与永久移除 | policies、restore、protection |
| 6 | 保护清单 | protection | protection | 主窗 | 本机 | 核对保护与排除的目录 | policies |
| 6 | 巡检与报告 | report | report | 主窗 | 本机 | 查看自动巡检与空间提醒 | policies、restore |
| 7 | 设置 | settings | settings | 主窗 | 本机 | 设备连接、更新与桌面偏好 | device、update、waza、model |
| 7 | 设备连接 | device | device | 主窗 | 本机 | 本机状态与 Hub 连接 | hub、terminal |
| 7 | Hub 连接配置 | hub | hub | 主窗 | 配置权限 | 核对当前配对与调度范围 | terminal、device |
| 7 | 远程终端 | terminal | terminal | 主窗 | 远程设备授权 | 仅限已授权的远程设备 | device |
| 7 | 检查更新 | update | update | 主窗 | 本机 | 组件与版本 · 手动检查 | — |
| 7 | 自定义布局 | layout | layout | 主窗 | 本机 | 选择首页默认展示的列表 | — |
| 7 | Waza 桌面特效 | waza | waza | 主窗 | 本机 | 查看桌面效果与来源 | — |

图标、中英文标题、旧名称和全部检索别名见 [目录定义](../desktop/ui/src/catalogue.ts)。路由映射见 [导航实现](../desktop/ui/src/deckNavigation.ts)。

完整操作与验证记录见[选盘到项目回访](scan-p0-acceptance.md)。
