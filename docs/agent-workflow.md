## Deck 桌面界面

**Deck 仅支持 Windows 桌面，不做手机适配。** 新工单、原型、实现、截图与验收都遵守此范围。旧工单或通用模板中的手机尺寸不再执行，也不补做手机布局。主窗验证 1140×760、840×570 和最小窗内 WebView 放大至 125% 的 672×456。工作区按自身窗口下限验证。容器分栏依据桌面窗口内的实际可用空间调整。

涉及桌面 UI 时，先读 [DESIGN.md](../DESIGN.md) 和 [PRODUCT.md](../PRODUCT.md)，在 `desktop/ui` 用 `npm run patterns` 查看对应范例。复用 `src/design` 的变量与组件。新增交互模式要补充可运行范例，记录桌面缩放、键盘与异常恢复结果。范例使用模拟数据，正式应用不能依赖 `src/patterns`。

## 写入前和异常时
普通查票直接用 brief。准备变更时按 .wumode/project.yaml 核对身份，用同一来源、项目和会话查 status、overview、history 及关联 context。设备不明时查 projects --access-read-only，按 use_device_flag 选择已授权设备。禁止拒绝后换身份。离线时先诊断，未核实的版本或授权不得冒充有效。

涉及产品取舍时核对当前发布的愿景与宪章，先 memory status 再 memory local-charter，对照树莓派 5 本地 main 和生效索引。涉及跨项目接口时另核对所属项目和授权。

仅用户要求创建项目时检查 project_create 与 workspace_scopes 中的 project:create，按 wumode guide access 和项目 Skill 调用 manage create_project，另核对新项目权限。
