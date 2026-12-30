## Deck 桌面界面

**Deck 仅支持 Windows 桌面，不做手机适配。** 新工单、原型、实现、截图与验收都遵守此范围。旧工单或通用模板中的手机尺寸不再执行，也不补做手机布局。主窗验证 1140×760、840×570 和最小窗内 WebView 放大至 125% 的 672×456。工作区按自身窗口下限验证。容器分栏依据桌面窗口内的实际可用空间调整。

涉及桌面 UI 时，先读 [DESIGN.md](DESIGN.md) 和 [PRODUCT.md](PRODUCT.md)，在 `desktop/ui` 用 `npm run patterns` 查看对应范例。复用 `src/design` 的变量与组件。新增交互模式要补充可运行范例，记录桌面缩放、键盘与异常恢复结果。范例使用模拟数据，正式应用不能依赖 `src/patterns`。

## WuMode 协作

从 `.wumode/project.yaml` 核对项目。运行 `wumode projects --access` 并匹配 Hub 与项目 UUID。按需指定设备，保持同一会话。使用 `status`、`overview`、`history` 核对授权与项目要求。先查 `memory status`，再用 `memory local-charter` 读取共享宪章。
