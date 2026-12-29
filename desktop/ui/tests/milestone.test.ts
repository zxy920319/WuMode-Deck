import { expect, test } from "vitest";
import { stage } from "../src/development";

test("milestone handoffs wait for collective acceptance, never suggest a per-ticket PR", () => {
  const r = {ticket:"a",request:"b",phase:"review",turn:1};
  expect(stage(r)).toBe("已回传 · 待核对交付");
  expect(stage({...r,milestoneStatus:"pending_integration"})).toContain("待集成");
  expect(stage({...r,milestoneStatus:"integrated"})).toContain("待里程碑合验");
  expect(stage({...r,milestoneStatus:"repair"})).toContain("退回");
  expect(stage({...r,milestoneStatus:"unverified"})).toContain("请勿重复派发");
  expect(stage({...r,milestoneStatus:"integrated",phase:"pending"})).toContain("回执");
  expect(stage({...r,milestoneStatus:"integrated",phase:"done"})).toBe("已关票");
});
