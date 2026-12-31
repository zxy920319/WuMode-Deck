<img src="desktop/ui/src/logo.svg" alt="WuMode Deck" height="70">

# WuMode Deck

**English** · [简体中文](README.zh-CN.md) · [Getting started](#getting-started) · [Website](https://wumode.com/)

**The local execution environment of WuMode.**

WuMode Deck connects a Windows x64 computer, its tools and its AI agents to your projects. You can inspect storage and local services on the computer itself, without connecting an AI provider.

Connect Deck to Hub to delegate work to an authorized agent on that PC. The agent can use the tools and files you have made available there, and you can review its progress from another device.

## About WuMode

**WuMode is a personal, model-independent AI operating environment.** Your knowledge, decisions, working methods, project history and ability to run tasks should stay with you when you change models, computers or conversations.

### Intelligence beyond the model

**The AI can change while your accumulated intelligence remains.** You can develop an idea with one agent, delegate work to another on your computer, review the result from your phone and save a lesson in Memory. Months later, a different model can pick up the work from the records you share.

| Principle | Meaning |
| --- | --- |
| **Models are replaceable** | Change providers while keeping your work. |
| **Roles persist** | The next agent can see its responsibilities and the criteria for success. |
| **Skills are versioned** | Save, test and refine working methods over time. |
| **Knowledge is shared within authorization** | Agents can reuse experience within the access you grant. |
| **Decisions are auditable** | Trace a decision back to its reasons, evidence and consequences. |
| **Autonomy is earned** | You decide what to delegate based on demonstrated performance. Agents cannot grant themselves more access. |

### Headless operation

WuMode is designed so authorized agents can discover capabilities, read context, act, track progress, recover from interruptions and verify results through supported APIs and command-line tools. Daily work should continue with the browser closed, without simulated clicks. You control access and can revoke it.

## Core capabilities

- **Storage analysis.** Compare folder sizes and find model weights, incomplete downloads and possible caches.
- **Service monitoring.** Review recent observations. A listening port alone cannot confirm that a model is running inference.
- **AI tools.** Choose a provider and model for a supported task. Check the displayed data scope before sending a request. A local endpoint may forward it.
- **Delegated work.** Receive an authorized task from Hub, monitor execution and return the result.
- **Access control.** Review the scope of local access and revoke permissions when needed.

## Architecture

```mermaid
flowchart LR
    UI[Vue interface] --> Host[Rust desktop host]
    Host --> Worker[Isolated file worker]
    Host --> Models[Optional model provider]
    Hub[WuMode Hub] <--> Host
    Host --> Agent[Local AI agent]
```

The desktop host verifies the worker before launching it. The isolated worker inspects the approved storage scope. Choosing to send information to a model is a separate operation.

For delegated work, Deck records a request identity and receipt. After a lost response it can check what Hub accepted before retrying. Accepting a request and returning a verified result are separate steps.

## Getting started

For a local Windows build, install MSVC, the Windows SDK, WebView2, stable Rust with Cargo, Node.js and npm. Run in PowerShell from the repository root.

```powershell
npm ci --prefix desktop/ui
npm --prefix desktop/ui run build
cargo build --locked -p wumode-file-worker
cargo build --locked -p wumode-desktop
.\target\debug\WuMode.exe
```

Build the worker first. The host embeds its SHA-256 digest, so rebuild the host whenever the worker changes. Open the storage view and select a test folder to try Deck without Hub.

<details>
<summary>Build verification</summary>

```powershell
npm --prefix desktop/ui test
cargo test --locked --workspace --all-targets -- --test-threads=1
```

Copy tests need scratch space on two volumes. Read the [test setup](desktop/README.md) before running them.

</details>

## WuMode Ecosystem

![Hub coordinates work across Deck, Client, Memory and Messenger](assets/wumode-ecosystem.svg)

| Component | Role | Responsibility |
| --- | --- | --- |
| [WuMode Hub](https://github.com/zxy920319/WuMode-Hub) | Coordination | Track projects, requirements, decisions and delivery evidence. |
| **WuMode Deck** | Execution | Connect computers, local resources and AI agents. |
| [WuMode Client](https://github.com/zxy920319/WuMode-Cli) | Integration | Give agents a command-line interface and official Skills. |
| WuMode Memory | Knowledge | Preserve knowledge, experience and working methods. |
| [WuMode Messenger](https://github.com/zxy920319/WuMode-Messenger) | Communication | Deliver notifications and synchronize device state. |

---

**Documentation** · [Desktop guide](desktop/README.md) · [Local release candidate](desktop/local-release.md) · [Installer rehearsal](desktop/installer/README.md) · [Architecture experiments](validation/README.md)

A signed per-user candidate is available for local testing. See the [release notes for local builds](desktop/local-release.md) for its scope.

First-party work in this version is available under the [MIT + No Capture License 1.1](LICENSE) (`LicenseRef-MITNC-1.1`), a source-available license. Third-party materials retain their own licenses. For earlier versions, see the license shipped with that version.
