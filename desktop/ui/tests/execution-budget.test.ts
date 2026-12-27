// @vitest-environment jsdom
import { setLanguage } from "../src/i18n";
import { expect, it, vi } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { invoke } from "@tauri-apps/api/core";
import ExecutionBudget from "../src/ExecutionBudget.vue";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

it("reports partial coverage without inventing costs, edits only selected scope and retains remote cap", async () => {
  setLanguage("zh-CN");
  const entry = {
    level: "run",
    scope: "run",
    version: 2,
    label: "WI-test",
    tokens: 9000,
    usd: null,
    remote: 10000,
    policy: { tokens: 0, cents: 0, pause: false, price: null },
    known: 6,
    attempts: 10,
    runs: 10,
    metered: 6,
    priced: 0,
    models: ["test-model"],
    unknownModel: true,
    status: "incomplete",
  };
  const call = vi.mocked(invoke);
  call.mockResolvedValue({ items: [entry] });
  const v = mount(ExecutionBudget);
  expect(call).not.toHaveBeenCalled();
  const details = v.get("details");
  details.element.open = true;
  await details.trigger("toggle");
  await flushPromises();
  expect(v.text()).toContain("费用未知");
  expect(v.text()).toContain("6 / 10");
  expect(v.text()).toContain("模型未知");
  expect(v.text()).toContain("10,000");
  const fields = v.findAll("input");
  await fields[0].setValue("12000");
  await fields[1].setValue("0.25");
  await fields[2].setValue("test-model");
  await v.get("form").trigger("submit");
  expect(v.text()).toContain("需要三项单价");
  await fields[3].setValue("5.02");
  await fields[4].setValue("0.5");
  await fields[5].setValue("12");
  await v.findAll("select")[1].setValue("true");
  await v.get("form").trigger("submit");
  await flushPromises();
  expect(call).toHaveBeenLastCalledWith("token_meter", {
    request: {
      action: "save_budget",
      scope: "run",
      version: 2,
      policy: {
        tokens: 12000,
        cents: 25,
        pause: true,
        price: {
          model: "test-model",
          input: 5020000,
          cached: 500000,
          output: 12000000,
        },
      },
    },
  });
  v.unmount();
});
