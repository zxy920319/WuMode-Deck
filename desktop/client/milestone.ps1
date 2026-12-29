#requires -Version 7.4
<#
.SYNOPSIS
Review or advance one Hub milestone from its authorized coordinator session.
.DESCRIPTION
Run Status first. Use its Manifest in each Record, refresh between steps,
and retain the same RequestId and reviewed input when retrying a write.
The default action is read-only. This script never deploys or merges PRs.
.PARAMETER Record
Integrate uses ResultId and Before (current integration SHA). Direct integration
requires the trusted Hub milestone-git executable and its pinned SHA256.
Protected integration and PullRequest use reviewed public Title and Body.
After required checks and merge, repeat Integrate to record the internal PR.
Candidate uses Head, Base, Checks (integration, e2e, build, regression, goal,
each with passed and evidence), Remaining and optional Extra.
PullRequest and Delivery use Head. Supply GitHubId for a secondary repository.
Review uses Summary, Issue and Ticket for ticket-specific repair.
Close uses Summary, original Goal, Entry, Scenarios, Evidence and any required
resolution, groups or runtime records.
.EXAMPLE
./milestone.ps1 -Project $projectId -Device $deviceId -Milestone $milestoneId
#>
# Run in a trusted checkout as the authorized milestone coordinator.
# Every mutation is explicit. Never execute commands taken from a ticket.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][guid]$Project,
    [Parameter(Mandatory)][guid]$Device,
    [Parameter(Mandatory)][guid]$Milestone,
    [ValidateSet('Status','Integrate','Candidate','PullRequest','Delivery','Review','Close')]
    [string]$Action='Status',
    [guid]$RequestId,
    [hashtable]$Record=@{},
    [string]$MilestoneGit,
    [string]$HelperSha256
)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
function Invoke-Board([string]$Operation,[hashtable]$Body) {
    $reply=$Body | ConvertTo-Json -Compress -Depth 40 |
        wumode --device $Device --project $Project $Operation | ConvertFrom-Json -Depth 80
    if ($reply.device_id -ne "$Device" -or !$reply.session_id -or
        ($script:reporter -and $reply.session_id -ne $script:reporter)) { throw 'Device or session changed' }
    $script:reporter=$reply.session_id
    return $reply
}
function Read-Progress {
    $p=(Invoke-Board manage @{kind='milestone_progress'; ticket_id="$Milestone"}).context
    if ($p.milestone_id -ne "$Milestone" -or !$p.manifest -or !$p.goal) { throw 'Check milestone and original goal' }
    return $p
}
function Get-RemoteHead([string]$Branch) {
    $ref="refs/heads/$Branch"
    $observed=git ls-remote --exit-code origin $ref
    if ($observed -isnot [string] -or $observed -cnotmatch '^([0-9a-f]{40})\t(.+)$' -or
        $Matches[2] -cne $ref) {throw 'Remote branch unavailable'}
    return $Matches[1]
}
function Get-VerifiedPull([string]$Source,[string]$Target,[string]$Head,[switch]$Create) {
    $rows=@(gh pr list -R $repo --head $Source --base $Target --state all --limit 1000 --json number,state,headRefOid,headRefName,baseRefName,isCrossRepository,mergeCommit,url |
        ConvertFrom-Json | Where-Object { !$_.isCrossRepository -and $_.headRefName -ceq $Source -and $_.baseRefName -ceq $Target })
    $matching=@($rows | Where-Object { $_.headRefOid -ceq $Head })
    if ($matching.Count -eq 1 -and $matching[0].state -in @('OPEN','MERGED')) { return $matching[0] }
    if (!$Create -or $rows.Count -or (Get-RemoteHead $Source) -cne $Head -or
        !$Record.Title -or !$Record.Body) {throw 'Reconcile PR history, candidate and reviewed public summary'}
    # The caller supplies public copy. Never paste private Hub content into GitHub.
    $null=gh pr create -R $repo --head $Source --base $Target --title $Record.Title --body $Record.Body
    return Get-VerifiedPull $Source $Target $Head
}
function Submit-Receipt([string]$Operation,[string]$Kind,[hashtable]$Task) {
    $data=@{kind=$Kind; ticket_id="$Milestone"; row_version=$progress.row_version
        snapshot_id=$progress.snapshot_id; request_id="$RequestId"; task=$Task}
    if ($Operation -eq 'complete') {
        if (!$Record.Summary) {throw 'Provide a reviewed summary'}
        $data.summary=$Record.Summary
        if ($Kind -eq 'milestone_close') {$data.evidence=$Record.Evidence}
    }
    $null=Invoke-Board $Operation $data
    return Read-Progress
}
$script:reporter=$null
$access=(Invoke-Board status @{}).context
if ($access.project_id -ne "$Project" -or $access.access_pending -or !$access.project_scopes.read) {throw 'Check project access'}
$context=Invoke-Board context @{ticket_id="$Milestone"}
if ($context.ticket_id -ne "$Milestone" -or $context.context.ticket.project_id -ne "$Project" -or
    $context.context.milestone.ticket_id -ne "$Milestone") { throw 'Select the actual milestone' }
$progress=Read-Progress
if ($Action -eq 'Status' -or $progress.state -eq 'done' -or $progress.review.status -eq 'validated') {return $progress}
if (!$access.project_scopes.'execution:complete' -or !$RequestId -or $RequestId -eq [guid]::Empty -or
    $Record.Manifest -cne $progress.manifest -or $context.snapshot_id -ne $progress.snapshot_id -or
    $context.row_version -ne $progress.row_version) { throw 'Refresh scope, permissions and request identity' }
if ($Action -eq 'Review') {
    $task=@{manifest=$progress.manifest;issue=$Record.Issue}
    if ($Record.Issue -eq 'ticket') {
        if (!$Record.Ticket -or $Record.Ticket -notin $progress.items.ticket_id) {throw 'Unknown contribution'}
        $task.ticket_id=$Record.Ticket
    } elseif ($Record.Issue -notin @('contract','omission','addition','release')) {throw 'Invalid issue'}
    return Submit-Receipt complete milestone_review $task
}
if ($Action -eq 'Close') {
    if (!$progress.ready_for_validation -or $progress.gaps -or $progress.delivery_gaps -or
        $Record.Goal -cne $progress.goal -or !$Record.Scenarios -or !$Record.Entry -or
        $Record.Evidence.'goal.status' -ne 'achieved') {throw 'Recheck delivery and goal evidence'}
    $task=@{manifest=$progress.manifest;goal=$progress.goal;entry=$Record.Entry;scenarios=$Record.Scenarios}
    foreach ($k in 'resolution','groups','runtime') {if ($Record[$k]) {$task[$k]=$Record[$k]}}
    return Submit-Receipt complete milestone_close $task
}
$baseline=Invoke-Board manage @{kind='milestone_baseline_read';object_id="$Milestone"}
$b=$baseline.context
if ($b.milestone_id -ne "$Milestone" -or $baseline.row_version -ne $progress.baseline_revision) { throw 'Stale baseline' }
if ($Record.GitHubId -and $Record.GitHubId -ne $b.github_id) {
    if ($Action -eq 'Integrate') {throw 'Integrate on the bound repository'}
    $b=$b.additional | Where-Object github_id -EQ $Record.GitHubId
}
$repo=$b.repository
if (!$b.github_id -or $repo -cnotmatch '^[a-zA-Z0-9_.-]+/[a-zA-Z0-9_.-]+$' -or
    (git remote get-url origin) -cne "https://github.com/$repo.git" -or
    (git remote get-url --push origin) -cne "https://github.com/$repo.git" -or
    (gh api --hostname github.com "repos/$repo" --jq .id) -ne "$($b.github_id)" -or
    $b.branch -eq 'main' -or $b.branch -eq $b.target_branch -or
    ($progress.parent_id -and $progress.parent_id -ne [guid]::Empty.ToString() -and $b.target_branch -eq 'main')) {throw 'Check repository and nested delivery target'}
if ($Action -eq 'Integrate') {
    $row=$progress.items | Where-Object status -EQ pending_integration | Select-Object -First 1
    if (!$row -or $row.result.id -ne $Record.ResultId -or $Record.Before -cnotmatch '^[0-9a-f]{40}$') {throw 'Refresh the next pending contribution and integration head'}
    $view=(Invoke-Board manage @{kind='milestone_results';ticket_id=$row.ticket_id}).context
    $r=$view.current
    if (!$r.id -or $r.id -ne $row.result.id -or $r.ticket_id -ne $row.ticket_id -or
        $r.milestone_id -ne "$Milestone" -or $view.status -ne 'pending_integration' -or
        $r.target_branch -cne $b.branch -or $r.github_id -ne $b.github_id -or $r.unit_tests.status -ne 'passed') {throw 'Refresh current result and unit tests'}
    if ($b.protection -eq 'pr') {
        $pr=Get-VerifiedPull $r.branch $b.branch $r.result_commit -Create
        if ($pr.state -ne 'MERGED') {return $pr}
        $receipt=@{result_id=$r.id;baseline_revision=$baseline.row_version;before=$Record.Before;after=$pr.mergeCommit.oid;pr=$pr.number}
    } elseif ($b.protection -eq 'direct') {
        if (!$MilestoneGit -or $HelperSha256 -notmatch '^[0-9a-f]{64}$' -or
            (Get-FileHash -LiteralPath $MilestoneGit -Algorithm SHA256).Hash -ne $HelperSha256) {throw 'Verify the trusted Hub milestone-git executable'}
        $packet=@{ticket_id=$row.ticket_id;milestone_id="$Milestone";baseline_revision=$baseline.row_version;work_branch=$r.branch
            merge=@{result_id=$r.id;base_commit=$r.base_commit;result_commit=$r.result_commit;changed_paths=$r.changed_paths;before=$Record.Before}}
        foreach ($k in 'branch','target_branch','github_id','repository','base_commit','rules_hash','protection') {$packet[$k]=$b.$k}
        $receipt=($packet | ConvertTo-Json -Depth 12 -Compress | & $MilestoneGit | ConvertFrom-Json).integration
    } else {throw 'Unknown protection'}
    if (!$receipt.after -or $receipt.result_id -ne $r.id -or $receipt.before -cne $Record.Before) { throw 'Check the integration receipt' }
    $null=Invoke-Board manage @{kind='milestone_integrate';ticket_id=$row.ticket_id;request_id="$RequestId"
        row_version=$r.version;snapshot_id=$r.snapshot_id;task=$receipt}
    return Read-Progress
}
if (!$progress.ready_for_validation -or $progress.gaps -or $progress.implemented -ne $progress.total) {throw 'Pending contributions or repairs'}
$pub=$progress.deliveries.("$($b.github_id)")
if ($pub.result) {return $progress}
$task=@{manifest=$progress.manifest;github_id=$b.github_id;previous=[long]$pub.revision;head=$Record.Head}
if (!$Record.Head -or $Record.Head -cnotmatch '^[a-f0-9]{40}$') {throw 'Specify a verified head'}
if ($Action -eq 'Candidate') {
    if ($pub.head -ceq $Record.Head -and $pub.base -ceq $Record.Base) {return $progress}
    if ((Get-RemoteHead $b.branch) -cne $Record.Head -or (Get-RemoteHead $b.target_branch) -cne $Record.Base) {throw 'Rebase validation on current heads'}
    foreach ($check in 'integration','e2e','build','regression','goal') {
        if ($Record.Checks[$check].passed -isnot [bool] -or !$Record.Checks[$check].passed -or !$Record.Checks[$check].evidence) {throw "Verify $check on this candidate"}
    }
    $task.base=$Record.Base
    $task.checks=$Record.Checks
    $task.remaining=$Record.Remaining
    if ($Record.Extra) {$task.extra=$Record.Extra}
    return Submit-Receipt manage milestone_candidate $task
}
if ($pub.head -cne $Record.Head -or $pub.manifest -cne $progress.manifest) {throw 'Validate this candidate first'}
if ($Action -eq 'PullRequest') {
    if ((Get-RemoteHead $b.target_branch) -cne $pub.base -or (Get-RemoteHead $b.branch) -cne $pub.head) {throw 'Heads changed, reconcile and revalidate'}
    return Get-VerifiedPull $b.branch $b.target_branch $pub.head -Create
}
$pr=Get-VerifiedPull $b.branch $b.target_branch $pub.head
if ($pr.state -ne 'MERGED' -or !$pr.mergeCommit.oid) {throw 'Await required reviews, checks and merge'}
$task.pr=$pr.number
$task.result=$pr.mergeCommit.oid
return Submit-Receipt manage milestone_delivery $task
