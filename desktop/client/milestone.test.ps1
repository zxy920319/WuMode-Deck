#requires -Version 7.4
# Offline protocol replay. All external commands are local test doubles.
$ErrorActionPreference='Stop'
$case=@{ Project=[guid]::NewGuid();Device=[guid]::NewGuid();Milestone=[guid]::NewGuid();RequestId=[guid]::NewGuid() }
$fixture=@{goal='read back';milestone_id="$($case.Milestone)";snapshot_id='snapshot';row_version=7;baseline_revision=1;manifest='scope';implemented=1;total=1;ready_for_validation=$false;items=@();gaps=@('pending');deliveries=@{};delivery_gaps=@('candidate')}
$record=@{Manifest='scope';Head='a'*40;Base='b'*40;Title='test';Body='reviewed';Checks=@{}}
$writes=[System.Collections.Generic.List[string]]::new()
$pulls=[System.Collections.Generic.List[object]]::new()
$child=[guid]::NewGuid().ToString()
$source=@{id='result';ticket_id=$child;milestone_id=$fixture.milestone_id;github_id=7;target_branch='milestone/test';unit_tests=@{status='passed'};branch='codex/task';result_commit='c'*40;version=3;snapshot_id='child'}
$fixture.items=@(@{ticket_id=$child;status='pending_integration';result=$source})
$session=[guid]::NewGuid()
function wumode {
    $msg=$input | ConvertFrom-Json
    $reply=@{session_id="$session";device_id="$($case.Device)";snapshot_id='snapshot';row_version=7;ticket_id=$fixture.milestone_id}
    switch ($args[-1]) {
        status {$reply.context=@{project_id="$($case.Project)";project_scopes=@{read=$true;'execution:complete'=$true}}}
        context {$reply.context=@{ticket=@{project_id="$($case.Project)"};milestone=@{ticket_id=$fixture.milestone_id}}}
        default {
            switch ($msg.kind) {
                milestone_progress {$reply.context=$fixture}
                milestone_baseline_read {$reply.row_version=1;$reply.context=@{milestone_id=$fixture.milestone_id;repository='sample/deck';github_id=7;branch='milestone/test';target_branch='main';protection='pr'}}
                milestone_results {$reply.context=@{current=$source;status='pending_integration'}}
                milestone_integrate {
                    if ($msg.task.pr -ne 1 -or $msg.task.result_id -ne 'result') {throw 'Wrong contribution'}
                    $writes.Add($msg.kind)
                    $fixture.items[0].status='integrated'
                    $fixture.gaps=@()
                    $fixture.ready_for_validation=$true
                }
                milestone_candidate {$writes.Add($msg.kind);$fixture.deliveries['7']=@{head=$msg.task.head;base=$msg.task.base;manifest=$msg.task.manifest;revision=1}}
                milestone_delivery {$writes.Add($msg.kind);$fixture.deliveries['7'].result=$msg.task.result;$fixture.delivery_gaps=@()}
                milestone_review {if ($msg.task.ticket_id -ne $child) {throw 'Wrong repair owner'};$writes.Add($msg.kind)}
                milestone_close {$writes.Add($msg.kind);$fixture.state='done'}
                default {throw 'Unexpected request'}
            }
        }
    }
    $reply | ConvertTo-Json -Compress -Depth 20
}
function git {
    if ($args[0] -eq 'remote') {return 'https://github.com/sample/deck.git'}
    if ($args[0] -ne 'ls-remote') {throw 'Unexpected git write'}
    $oid=switch ($args[-1]) {'refs/heads/main' {'b'*40};'refs/heads/milestone/test' {'a'*40};default {'c'*40}}
    return "$oid$([char]9)$($args[-1])"
}
function gh {
    if ($args[0] -eq 'api') {return 7}
    if ($args[1] -eq 'list') {return ConvertTo-Json -InputObject $pulls -Depth 12 -Compress}
    if ($args[1] -ne 'create') {throw 'Unexpected GitHub write'}
    $src=$args[5]
    $oid=if ($src -eq 'codex/task') {'c'*40} else {'a'*40}
    $pulls.Add(@{number=1+$pulls.Count;headRefName=$src;baseRefName=$args[7];headRefOid=$oid;state='OPEN';isCrossRepository=$false})
}
function Invoke-Step([string]$Step){
    $case.RequestId=[guid]::NewGuid()
    & "$PSScriptRoot/milestone.ps1" @case -Action $Step -Record $record
}
function Assert-Blocked([string]$Step,[string]$Message){
    try {$null=Invoke-Step $Step} catch {if ($_.Exception.Message -like "*$Message*") {return};throw}
    throw "Should block $Step"
}
$record.ResultId='result'
$record.Before='d'*40
Assert-Blocked Candidate 'Pending contributions'
$null=Invoke-Step Integrate
$null=Invoke-Step Integrate
if ($pulls.Count -ne 1) {throw 'Repeated internal PR'}
$pulls[0].state='MERGED'
$pulls[0].mergeCommit=@{oid='e'*40}
$null=Invoke-Step Integrate
foreach ($key in 'integration','build','regression','goal') {$record.Checks[$key]=@{passed=$true;evidence='fixture'}}
Assert-Blocked Candidate 'Verify e2e'
$record.Checks.e2e=@{passed=$true;evidence='reviewed'}
$null=Invoke-Step Candidate
$null=Invoke-Step Candidate
$null=Invoke-Step PullRequest
$null=Invoke-Step PullRequest
if ($pulls.Count -ne 2) {throw 'Duplicate aggregate PR'}
Assert-Blocked Delivery 'Await required reviews'
$pulls[1].state='MERGED'
$pulls[1].mergeCommit=@{oid='f'*40}
$null=Invoke-Step Delivery
$null=Invoke-Step Delivery
$record.Issue='ticket';$record.Ticket=$child;$record.Summary='fixture'
$null=Invoke-Step Review
Assert-Blocked Close 'Recheck delivery'
$record.Goal=$fixture.goal;$record.Scenarios=@(@{passed=$true});$record.Entry='start';$record.Evidence=@{'goal.status'='achieved'}
$null=Invoke-Step Close
$null=Invoke-Step Close
if (($writes -join ',') -ne 'milestone_integrate,milestone_candidate,milestone_delivery,milestone_review,milestone_close'){throw "Unexpected writes $writes"}
'PASS protected integration, E2E gate, aggregate PR reuse, delivery, repair routing and close replay'
