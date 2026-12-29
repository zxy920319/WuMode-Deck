# Product

<!-- impeccable:product-schema 1 -->

## Platform

Windows desktop (Tauri and WebView2)

Deck is desktop-only. Do not design, implement or test phone layouts. Check the actual Windows window limits and WebView zoom described in [DESIGN.md](DESIGN.md).

## Users

Windows users of WuMode who monitor local storage, model files and services, and who explicitly choose an AI for local analysis and ticket review. Model connection settings are configured locally, usually for a personal or single-workstation setup.

## Product Purpose

WuMode makes local system activity, storage and delegated work visible and keeps sensitive actions under explicit user control. Model settings let a person choose, per purpose, which local runtime, compatible API service or installed command-line tool should answer. Success is a clear, local-first configuration flow that does not hide what will change or where content may go.

## Positioning

A local-first Windows desktop workbench: it combines read-only local evidence with explicit, reversible configuration choices. Model settings are stored locally and never imply that a connection, credential or data flow has been verified.

## Operating Context

The Vue 3 interface runs inside the Windows desktop WebView. The settings page is in Chinese and separates the default model from the “本机分析” and “工单审核” purposes. A default choice can be overridden per purpose. Local presets use Ollama on port 11434, llama.cpp on 8080 and LM Studio on 1234. Other HTTP endpoints require HTTPS, or HTTP on a loopback host. Command-line choices (Codex, DeepSeek Harness, Antigravity, Grok and CodeBuddy) use the installed tool's own login and are managed from the command-line tools dialog.

## Capabilities and Constraints

- Saving replaces only the selected purpose's own configuration; clearing a purpose override returns it to the default model.
- Saving stores a local preference. It does not test the service or prove that a connection works.
- Endpoints are canonical and limited to supported paths. Inline secrets are rejected; a protected credential slot is a separate opt-in and only works with HTTPS.
- The model configuration flow must preserve revision-checked writes, timeout handling and lost-reply recovery.
- Command-line preferences cannot be rewritten as HTTP preferences from this component.
- Existing Windows credentials remain managed by Windows Credential Manager.

## Brand Commitments

The product name is WuMode. The desktop interface uses a deep purple navigation rail, a restrained purple accent, light work surfaces, system UI type and the existing Lucide icon language. The tone is calm, direct and Chinese-first.

## Evidence on Hand

- `desktop/README.md` documents local monitoring, inventory and model boundaries.
- `desktop/ui/src/AiPage.vue` contains the existing model dialog and AI settings page.
- `desktop/ui/src/ModelSettings.vue` contains the existing model editor.
- `desktop/core/src/model_settings.rs` contains validation, persistence and revision rules.
- `desktop/ui/tests/model-settings.test.ts` covers the safety-critical write behavior.

## Product Principles

1. Local first: configuration stays on this computer, and content flow is never implied to be safe without user confirmation.
2. Explicit scope: every action names the purpose it changes.
3. Calm control: primary actions are obvious, destructive actions are separated, and no status is conveyed by color alone.
4. Truthful states: unverified connections, saved revisions, invalid stored data and command-line-managed choices are distinguishable.

### 产品宪章 · 手动删除由用户决定

**用户决定删什么，软件负责准确执行。** 自动清理的筛选条件只约束自动操作。用户明确选中的内容，即使尚未合并、存在本地修改、包含日志或缓存，也不能仅凭这些理由拒绝删除。

- **一次确认。** 直接说明选中的对象、会丢失的内容和会保留的内容。确认后立即执行，不要求用户理解内部检查、切换页面、逐项解锁或反复确认同一决定。
- **只处理所选范围。** 只有无法确认目标身份、可能影响选择范围之外的内容、存在明确的保护约束或系统无法执行时，才停止受影响的项目。其他独立项目继续执行。
- **结果看得见。** 操作开始即反馈。完成后明确显示成功、失败和未执行的数量，哪怕成功数为零。逐项说明实际原因和可执行的下一步。取消时明确告知未执行。不得用“复核未通过”代替解释。
- **验收标准。** 每个删除入口都要验证一次确认、部分成功、全部失败和取消。列表滚动后，进度和结果仍须可见。

## Accessibility & Inclusion

Controls keep visible labels, keyboard focus and semantic form elements. Validation is not announced before interaction. The interface respects reduced-motion preferences.
