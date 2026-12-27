# 合并后申请发布

仅支持由 Deck 接收并创建了 PR 的受托任务。默认只交付代码。无需给 Hub 或模型提供 GitHub 密钥。启用前确认执行电脑上 GitHub CLI 的现有账号可以读取目标库的工作流，并有权派发指定工作流。

1. 目标仓库自行审核和安装固定的 `.github/workflows/wumode-release.yml`。参见 [工作流示例](../validation/release/wumode-release.yml.example)。示例只在临时目录演练文件部署、读取实际版本、功能检查和恢复。正式接入时替换示例步骤，保留输入、批次名、版本防护和验证协议。工作流必须限制允许的环境、分支和目标，使用受保护的环境和最小权限。不得直接把输入拼进命令。
2. 在 Hub 的项目交付模板中选择本仓的交付物，填写环境和可选版本号，勾选 Deck 合并后申请发布。一次只能指定一个目标。环境和版本均为 1 至 64 个 ASCII 字母、数字、点、横线或下划线，以字母或数字开头，不包含连续点。缺省版本为合并 SHA。显式版本发布后应更新模板再发下一版。
3. 在受托电脑的用户主目录下创建 `.wumode/release-<项目 UUID>.json`。从当前项目及已授权的执行设备读取实际值。下例所有值均为样例。只允许本机用户写配置。删除此文件会阻止新的派发，已经启动的工作流仍须在 GitHub 上核对。

```json
{"repository":123,"device":"00000000-0000-4000-8000-000000000001","branch":"main","product":"Web","environment":"sandbox","kind":"service","workflow":"wumode-release.yml"}
```

4. 手机派发时允许创建 PR。Deck 核验合并、分支归属、提交和检查后，在交付详情记录实际提交和 PR 并申请批次。确认产品、环境、版本、范围及其他改动后再授权。授权只对应这个批次。当前目标分支已前移时不会派发旧版本。
5. 工作流名固定为 `WuMode <release>`。按类型提供成功的独立步骤，服务用 `WuMode deploy`，安装用 `WuMode install`，桌面用 `WuMode build`，包用 `WuMode build` 和 `WuMode publish`，站点用 `WuMode publish`。最后的 `WuMode verified <environment> <version> <commit>` 必须主动从实际目标读取版本并做功能探测。只信任经过审查的工作流，Deck 读取工作流步骤回执，不独立访问部署端点。失败时在工作流内恢复并验证前一版本，成功恢复后记录 `WuMode restored <environment> <release>`。恢复旧版仍代表新版本交付失败。
6. 未收到执行号、版本不符或验证证据缺失时，按批次号对账，不自动重发。失败可在原票重新申请授权。已恢复或撤销的交付用 Hub 现有回滚记录更新，勿以重跑同一 GitHub run 代替新批次。关闭模板前先处理待决批次，目标变更会暂停旧计划的自动推进。

GitHub [派发工作流](https://docs.github.com/en/rest/actions/workflows#create-a-workflow-dispatch-event) 和 [核对执行步骤](https://docs.github.com/en/rest/actions/workflow-jobs) 使用固定 GitHub API 版本 2026-03-10。
