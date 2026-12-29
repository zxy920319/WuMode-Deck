<!-- witchup:start -->
## Witchup 协作

从 `.wumode/project.yaml` 核对项目；若尚未迁移，同时接受 `.witchup/project.yaml`。只有 slug 时通过项目登记表核对 UUID。先运行 `wumode projects --access`，旧版 CLI 仍可用 `witchup projects --access`。按 Hub 来源和项目 UUID 匹配授权。新任务优先使用权限匹配的统一设备，已有执行保持原身份。`use_device_flag` 为真时全程使用 `wumode --device <设备 UUID> --project <项目 UUID>`，否则使用 `wumode --project <项目 UUID>`。旧版 CLI 将上述命令中的 `wumode` 换成 `witchup`。用 `status` 核对设备、范围和有效期。旧版 CLI 不支持此查询时先检查版本和已知设备。默认列表缺项或离线时请先排查连接，不要直接要求重新授权。

用同一前缀向 `overview`、`history` 的标准输入传入 `{}`，核对已发布指令和任务。跨项目先查接口所属项目的权威文档与授权。使用 Memory 前运行 `memory status`。无法访问时说明验证缺口，不推断批准或发布状态。

产品设计、评审和协作取舍按需查 Witchup Memory 的 data/spaces/witchup/space.md。Hub 确认来源切换前沿用当前发布版；切换后核对共享正文 reference:witchup-collaboration 与当前主分支提交。无权、离线或版本不一致时说明缺口，暂停相关判断。保留本仓库特有规则，不复制全文。

用户要求创建项目时，先查目标工作区 `project_create` 为真的连接，核对 `status` 中的 `workspace_scopes["project:create"]` 后按 WuMode 技能调用 `manage` 的 `create_project`。新项目访问权单独核对。目标不明确时先确认，拒绝后不得切换身份重试。
<!-- witchup:end -->

## Deck 桌面界面

**Deck 仅支持 Windows 桌面，不做手机适配。** 新工单、原型、实现、截图与验收都遵守此范围。旧工单或通用模板中的手机尺寸不再执行，也不补做手机布局。主窗验证 1140×760、840×570 和最小窗内 WebView 放大至 125% 的 672×456。工作区按自身窗口下限验证。容器分栏依据桌面窗口内的实际可用空间调整。

涉及桌面 UI 时，先读 [DESIGN.md](DESIGN.md) 和 [PRODUCT.md](PRODUCT.md)，在 `desktop/ui` 用 `npm run patterns` 查看对应范例。复用 `src/design` 的变量与组件。新增交互模式要补充可运行范例，记录桌面缩放、键盘与异常恢复结果。范例使用模拟数据，正式应用不能依赖 `src/patterns`。
