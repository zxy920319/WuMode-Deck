// @vitest-environment jsdom
import { mount } from "@vue/test-utils";
import { it, expect } from "vitest";
import SessionPulse from "../src/SessionPulse.vue";
it("reconciles activity windows and drills into an exact response", async () => {
  const all = {
    total: 1015,
    count: 3,
    known: 3,
    start: 1,
    end: 1500000,
    failed: 2,
    untimed: 0,
    groups: { 开发: 1000, 测试: 15 },
  };
  const recent = {
    ...all,
    total: 15,
    count: 2,
    known: 2,
    groups: { 测试: 15 },
  };
  const pulse = {
    all,
    recent,
    sequences: 1,
    unassigned: 0,
    signals: [
      {
        kind: "failure",
        failures: 2,
        at: 1,
        events: [{ id: "b", turn: 2, result: "failed", manual: false }],
      },
    ],
  };
  const v = mount(SessionPulse, { props: { pulse, drill: true } });
  expect(v.findAll("meter")).toHaveLength(2);
  expect(v.text()).not.toContain("确认修改后");
  await v.findAll("button")[1].trigger("click");
  expect(v.findAll("meter")).toHaveLength(1);
  expect(v.get("strong").text()).toContain("15 Token");
  await v.findAll("button").at(-1)!.trigger("click");
  expect(v.emitted("focus")).toEqual([[["b"]]]);
  v.unmount();
});
