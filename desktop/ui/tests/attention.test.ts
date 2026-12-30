import { it, expect } from "vitest";
import { decisionKey, taskBreakdown, attentionKind } from "../src/attention";
it("matches request identities across views without merging independent actions",()=>{
  const entry={token:"a",targets:[{request:"r"}],reason:"等待你答复"};
  expect(decisionKey(entry)).toBe(decisionKey({...entry,token:"b",reason:"委托等待答复"}));
  expect(decisionKey(entry)).not.toBe(decisionKey({...entry,reason:"等待你审批"}));
  const remote=["r","r","s"].map(request=>({request,phase:"needs_input"}));
  expect(taskBreakdown([["r","review"]],remote)).toEqual({here:1,replies:1});
  expect(taskBreakdown(undefined,undefined)).toEqual({here:"—",replies:"—"});
});
it("does not infer a stall or a user question from silence",()=>{
  const row={ref:"a",state:"running",time:1};
  expect(attentionKind(row,999999)).toBe("activity");
  expect(attentionKind({...row,state:"waiting",waitingFor:"approval"},5)).toBe("approval");
  expect(attentionKind({...row,state:"waiting",localPhase:"needs_input",pendingReceipt:true},5)).toBe("check");
});
