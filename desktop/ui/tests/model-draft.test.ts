// @vitest-environment jsdom
import { mount, flushPromises } from "@vue/test-utils";
import { it, expect, vi } from "vitest";
import ModelSettings from "../src/ModelSettings.vue";
const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
const empty = { revision: 1, preference: null };
it("distinguishes routing, forwarding and clearing from verification in the purpose editor",async()=>{
  invoke.mockReset().mockResolvedValue({revision:2,preference:{protocol:"ollama",model:"old",endpoint:"http://127.0.0.1:11434",credential:"anonymous",timeout_seconds:30}});
  const v=mount(ModelSettings,{props:{followers:"解释",initialPurpose:"default"}});
  await flushPromises();
  await v.get("[data-model]").setValue("demo");
  expect(v.get("[data-save-scope]").text()).toContain("解释");
  expect(v.get("[data-save-scope]").text()).toContain("另行测试");
  expect(v.get("[data-forwarding]").text()).toContain("转发");
  expect(v.get("[data-clear-scope]").text()).toContain("单独配置保留");
  expect(invoke.mock.calls.map(([op])=>op)).toEqual(["model_settings_read"]);
  v.unmount();
});
it("retains a modified profile on cancel, and discards only after explicit acceptance", async () => {
  invoke.mockResolvedValue(empty);
  const v = mount(ModelSettings, { props: { initialPurpose: "default" } });
  await flushPromises();
  const dialog = v.get<HTMLDialogElement>(".discard-model").element;
  dialog.showModal = () => { dialog.open = true; };
  dialog.close = () => { dialog.open = false; };
  const closed = vi.fn();
  await v.get("[data-model]").setValue("demo");
  v.vm.beforeLeave(closed);
  expect(dialog.open).toBe(true);
  await v.get("[data-keep]").trigger("click");
  expect(closed).not.toHaveBeenCalled();
  await v.get("[data-purpose]").setValue("ticket_review");
  expect(v.get<HTMLSelectElement>("[data-purpose]").element.value).toBe("default");
  expect(v.get<HTMLInputElement>("[data-model]").element.value).toBe("demo");
  await v.get("[data-discard]").trigger("click");
  await flushPromises();
  expect(invoke).toHaveBeenLastCalledWith("model_settings_read", { purpose: "ticket_review" });
  expect(v.get<HTMLInputElement>("[data-model]").element.value).toBe("");
  v.vm.beforeLeave(closed);
  expect(closed).toHaveBeenCalledOnce();
  v.unmount();
});
it("retries discovery without replacing a typed name and tests only the saved profile", async () => {
  const preference = { protocol:"ollama", model:"demo", endpoint:"http://127.0.0.1:11434", credential:"anonymous", timeout_seconds:30 };
  invoke.mockReset().mockResolvedValueOnce(empty).mockRejectedValueOnce("failed")
    .mockResolvedValueOnce(["other"]).mockResolvedValueOnce(false)
    .mockResolvedValueOnce({ revision:2, preference }).mockResolvedValueOnce(undefined);
  const v = mount(ModelSettings, { props: { initialPurpose: "default" } });
  await flushPromises();
  await v.get("[data-preset='11434']").trigger("click");
  await flushPromises();
  await v.get("[data-model]").setValue("demo");
  await v.get("[data-refresh-models]").trigger("click");
  await flushPromises();
  expect(v.get<HTMLInputElement>("[data-model]").element.value).toBe("demo");
  expect(v.get("[data-test-profile]").attributes("disabled")).toBeDefined();
  await v.get("[data-save-profile]").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("尚未验证连接");
  await v.get("[data-test-profile]").trigger("click");
  await flushPromises();
  expect(invoke).toHaveBeenLastCalledWith("test_ai_connection", { purpose:"default", preference });
  expect(v.text()).toContain("连接测试成功");
  v.unmount();
});
