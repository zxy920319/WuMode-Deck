// @vitest-environment jsdom
import { it, expect, vi } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { invoke } from "@tauri-apps/api/core";
import Review from "../src/TicketReview.vue";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
it("keeps local review separate from inventory and resets on refusal", async () => {
  const call = vi.mocked(invoke);
  call.mockReset();
  const config = {
    name: "saved",
    endpoint: { protocol: "ollama", port: 11434 },
  };
  call
    .mockResolvedValueOnce({ config, models: [] })
    .mockResolvedValueOnce({
      config,
      models: [{ name: "review", id: "once" }],
    });
  const v = mount(Review);
  (v.element as HTMLDetailsElement).open = true;
  await new Promise((r) => setTimeout(r, 20));
  await flushPromises();
  expect(call).toHaveBeenCalledWith("local_analysis_sources", {
    purpose: "review",
    refresh: false,
  });
  await v.get(".local-source button").trigger("click");
  await flushPromises();
  await v.get("select").setValue("once");
  expect(v.get(".local-source span").text()).toContain("review");
  await v.get("textarea").setValue("fixture");
  call.mockRejectedValueOnce("已取消，未发送数据。");
  await v.get("[data-review]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenLastCalledWith("ticket_review", {
    input: "fixture",
    choice: "once",
  });
  expect(v.get("select").element.value).toBe("");
  expect(v.get(".local-source span").text()).toContain("saved");
  expect(v.text()).toContain("未发送");
  v.unmount();
  call.mockReset();
});
it("clears late answers and does not send review history", async () => {
  const call = vi.mocked(invoke);
  let finish!: (v: unknown) => void;
  call
    .mockResolvedValueOnce({
      config: { name: "saved", endpoint: { port: 11434 } },
      models: [],
    })
    .mockReturnValueOnce(new Promise((r) => (finish = r)));
  const v = mount(Review);
  (v.element as HTMLDetailsElement).open = true;
  await new Promise((r) => setTimeout(r, 20));
  await flushPromises();
  await v.get("textarea").setValue("fixture");
  await v.get("[data-review]").trigger("click");
  await v.get("[data-stop-review]").trigger("click");
  finish([{ review: "late" }]);
  await flushPromises();
  expect(v.text()).not.toContain("late");
  expect(call.mock.calls.map((c) => c[0])).toEqual([
    "local_analysis_sources",
    "ticket_review",
    "close_explanation",
  ]);
  v.unmount();
});
