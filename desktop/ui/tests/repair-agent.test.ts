// @vitest-environment jsdom
import { mount, flushPromises } from "@vue/test-utils";
import { it, expect, vi } from "vitest";
import RepairAgent from "../src/RepairAgent.vue";
const call = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: call }));
it("keeps agent choice, local consent and revocation separate", async () => {
  const v = {
    choice: "default",
    revision: 0,
    state: "analysis_only",
    executor: null,
  };
  const selected = {
    choice: "codex",
    revision: 1,
    state: "permission_required",
    executor: "Codex",
    version: "0.175.0",
  };
  call
    .mockResolvedValueOnce(v)
    .mockResolvedValueOnce(selected)
    .mockResolvedValueOnce({
      ...selected,
      state: "authorized",
      revision: 2,
      expires_at: 2000000000,
    })
    .mockRejectedValueOnce(new Error("lost"));
  const w = mount(RepairAgent);
  await flushPromises();
  expect(w.findAll("button")).toHaveLength(1);
  await w.get("select").setValue("codex");
  await flushPromises();
  expect(w.text()).toContain("OpenAI");
  expect(call.mock.calls[1][1].change).toMatchObject({
    revision: 0,
    action: "codex",
  });
  await w.findAll("button")[1].trigger("click");
  await flushPromises();
  expect(call.mock.calls[2][1].change.action).toBe("allow_continuous");
  await w.findAll("button")[1].trigger("click");
  await flushPromises();
  expect(call.mock.calls[3][1].change).toMatchObject({
    revision: 2,
    action: "revoke",
  });
  expect(w.get("select").attributes("disabled")).toBeDefined();
  expect(w.findAll("button")).toHaveLength(1);
});
