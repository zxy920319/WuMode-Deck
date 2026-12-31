# Local task transport

Run WuMode.exe --local-client-info with redirected stdout before
submitting a new plan. Protocol 1 reports local prerequisites only. Exit 45
identifies an unavailable distribution, WebView2 or Client. No Hub permission
or remote protocol support is implied. Existing handles can still query or
cancel their live host if the installed Client subsequently disappears.

The versioned installer includes one signed cli/wumode.exe. Desktop RPC uses
WUMODE_DESKTOP_RPC_V1_SHA256. The build checks that discovery and RPC approve
the same CLI. Missing or modified bundled files stop the affected operation.
The independent CLI in the user profile remains untouched. For debug builds,
place the reviewed CLI under target/debug/cli and set the RPC digest before
building the host.

Use task.ps1 submit -NewPlan -OperationId <execution UUID> -Desktop <path>
-DesktopSha256 <digest> with the canonical plan on stdin. The launcher
connects to the running Desktop in this Windows session or starts it when
absent. Add -Follow to stream changed JSON snapshots every two seconds.
The first request submits once. All subsequent requests only read status.
Interrupting the stream leaves the task running.

Use status or cancel with the same operation ID, executable and digest
without sending the plan again. After restart or handle expiry, recover
accepts the exact original plan on stdin and queries the ledger without
submitting work. A running host must finish its active delegation first.
The external Client must provide the original plan and the desktop RPCs.

history reads the last observed progress snapshot for this operation under
the current Windows account, even after Desktop exits. It includes the
project, request, phase, bounded events and observation time. The snapshot
is historical, does not contact Hub and cannot confirm a later outcome.
Read the approved answer in Desktop when answerAvailableInDesktop is true.

Windows launch regression check
-------------------------------

Use an isolated Desktop identity and a temporary Hub binding. Start with
Desktop closed. Invoke submit from a process that captures both stdout and
stderr through pipes and waits for EOF (for example Go CombinedOutput).
Require the caller to return while Desktop is still running. In separate
processes, check status, reject a changed plan with the same operation ID,
then cancel during review. Confirm the final declined state in status,
history and Hub. A cancellation before approval has no execution ledger
to recover. Never resubmit the plan to manufacture a recovery result.
