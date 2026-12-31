<img src="desktop/ui/src/logo.svg" alt="WuMode Deck" height="70">

# WuMode Deck

[English](README.md) · **简体中文** · [快速开始](#快速开始) · [官网](https://wumode.com/zh/)

**WuMode 的本地执行环境。**

WuMode Deck 把 Windows x64 电脑、本机工具和 AI Agent 接入你的项目。即使没有连接 AI 服务，你也能在这台电脑上查看磁盘占用和本地服务状态。

连接 Hub 后，你可以把工作委派给这台电脑上已获授权的 Agent。它可以使用你允许访问的工具和文件，你也能从其他设备查看进展。

## 关于 WuMode

**WuMode 是一个独立于特定 AI 模型的个人智能工作环境。** 无论更换模型、电脑，还是开启新对话，你的知识、决定、工作方法、项目历史和执行任务的能力都应当留在自己手中。

### 超越模型的智慧

**AI 可以更换，而你积累的智慧始终留存。** 你可以和一个 AI 完善想法，委派另一个 AI 在电脑上执行，用手机核对结果，再把经验存入 Memory。几个月后，即使换了模型，新的 AI 也能根据你分享的记录继续工作。

| 核心原则 | 含义 |
| --- | --- |
| **模型可替换** | 更换模型或服务提供方时，已有成果可以保留。 |
| **角色可延续** | 接手的 Agent 能知道自己负责什么，以及怎样才算完成。 |
| **技能有版本** | 有效的工作方法可以保存、测试并持续改进。 |
| **知识在授权内共享** | Agent 可以在你允许的范围内复用以往的经验。 |
| **关键决策可追溯** | 重要决定的原因、证据与后续影响有据可查。 |
| **自主权靠实证赢得** | 你根据实际表现决定委派范围，Agent 不能自行扩大权限。 |

### 无界面操作

WuMode 的设计目标是让获得授权的 Agent 通过正式 API 和命令行工具发现能力、读取上下文、执行操作、跟踪进度、恢复中断并验证结果。即使关掉浏览器，日常工作也应能继续，无需模拟点击。你可以管理和撤销授权。

## 核心能力

- **存储分析。** 比较文件夹大小，查找模型权重、未完成的下载和可能的缓存文件。
- **服务监测。** 查看近期观测记录。仅凭端口正在监听，无法判断模型是否正在推理。
- **AI 工具。** 为支持的操作选择服务和模型。发送请求前核对界面列出的数据范围，本机服务也可能把请求转发到外部。
- **任务委派。** 接收 Hub 发来的已授权任务，跟踪执行并回传成果。
- **权限管理。** 查看本机访问范围，按需撤销授权。

## 系统架构

```mermaid
flowchart LR
    UI[Vue 界面] --> Host[Rust 桌面宿主]
    Host --> Worker[隔离的文件工作进程]
    Host --> Models[可选模型服务]
    Hub[WuMode Hub] <--> Host
    Host --> Agent[本机 AI 智能体]
```

桌面宿主在启动文件工作进程前核验其身份。工作进程在隔离环境中检查已授权的存储范围。将资料发给模型是独立的操作。

接收委派时，Deck 会记录请求标识和回执。响应丢失后，可以先核对 Hub 已接收的内容，再决定是否重试。收到任务和交回经过验证的结果是两个独立步骤。

## 快速开始

在 Windows 上安装 MSVC、Windows SDK、WebView2、带 Cargo 的稳定版 Rust、Node.js 和 npm。在仓库根目录用 PowerShell 运行以下命令。

```powershell
npm ci --prefix desktop/ui
npm --prefix desktop/ui run build
cargo build --locked -p wumode-file-worker
cargo build --locked -p wumode-desktop
.\target\debug\WuMode.exe
```

先构建文件工作进程。宿主会嵌入该进程的 SHA-256 摘要，因此每次修改工作进程后都要重新构建宿主。打开存储视图并选择一个测试文件夹，无需连接 Hub 即可体验。

<details>
<summary>构建验证</summary>

```powershell
npm --prefix desktop/ui test
cargo test --locked --workspace --all-targets -- --test-threads=1
```

复制测试需要在两个卷上预留临时空间。运行前请阅读[测试环境说明](desktop/README.md)。

</details>

## WuMode 产品体系

![Hub 协调工作，连接 Deck、Client、Memory 和 Messenger](assets/wumode-ecosystem.svg)

| 组件 | 定位 | 职责 |
| --- | --- | --- |
| [WuMode Hub](https://github.com/zxy920319/WuMode-Hub) | 协作 | 管理项目、需求、决定与交付证据。 |
| **WuMode Deck** | 执行 | 连接电脑、本地资源与 AI Agent。 |
| [WuMode Client](https://github.com/zxy920319/WuMode-Cli) | 接入 | 为 Agent 提供命令行接口和官方 Skills。 |
| WuMode Memory | 知识 | 保存知识、经验和工作方法。 |
| [WuMode Messenger](https://github.com/zxy920319/WuMode-Messenger) | 通信 | 投递通知并在设备间同步状态。 |

---

**文档** · [桌面使用指南](desktop/README.md) · [本地候选版本](desktop/local-release.md) · [安装演练](desktop/installer/README.md) · [架构实验](validation/README.md)

已有带签名的单用户候选版本可供本地测试，适用范围见[本地发行说明](desktop/local-release.md)。

本版本的第一方作品采用 [MIT + No Capture License 1.1](LICENSE)（`LicenseRef-MITNC-1.1`），属于源码可用许可。第三方材料保留各自许可，历史版本以随附许可为准。
