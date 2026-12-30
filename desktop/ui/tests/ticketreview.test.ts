// @vitest-environment jsdom
import { it, expect, vi } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { invoke } from "@tauri-apps/api/core";
import Review from "../src/TicketReview.vue";
it("identifies missing fields without sending or echoing private input", async () => {
  const v = mount(Review);
  await v.get("textarea").setValue('{"extra":"private-input"}');
  expect(v.get("[data-review]").attributes("disabled")).toBeDefined();
  expect(v.get('p[role="status"]').text()).toContain(
    "reviewId, version, snapshot.Ticket",
  );
  expect(v.text()).not.toContain("private-input");
  await v.get("[data-stop-review]").trigger("click");
  expect(v.get("textarea").element.value).toBe("");
  v.unmount();
});
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
it("explains how to repair the source version without importing a made-up snapshot",async()=>{
  const call=vi.mocked(invoke).mockReset();
  const v=mount(Review);
  const source={reviewId:"job7",snapshot:{Ticket:{Title:"Local",Definition:{Description:"Check",Acceptance:[{ID:"1",Text:"test",Required:true}]}}}};
  await v.get("textarea").setValue(JSON.stringify(source));
  expect(v.get("[data-review-source]").text()).toContain("发起方");
  expect(v.get("[data-version-help]").text()).toContain("最外层");
  expect(v.get("[data-review]").attributes("disabled")).toBeDefined();
  const edited=JSON.stringify({...source,version:"r17"});
  await v.get("textarea").setValue(edited);
  expect(v.find("[data-version-help]").exists()).toBe(false);
  expect(v.get("textarea").element.value).toBe(edited);
  expect(call).not.toHaveBeenCalled();
  v.unmount();
});
it("keeps local review separate from inventory and resets on refusal", async () => {
  const call = vi.mocked(invoke);
  call.mockReset();
  const config = {
    name: "saved",
    endpoint: { protocol: "ollama", port: 11434 },
  };
  call.mockResolvedValueOnce({ config, models: [] }).mockResolvedValueOnce({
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
  await v
    .get("textarea")
    .setValue(
      '{"reviewId":"demo_1","version":"v1","snapshot":{"Ticket":{"Title":"Preview export","Definition":{"Description":"Show a preview","Acceptance":[{"ID":"AC1","Text":"Preview opens","Required":true}]}}}}',
    );
  const selected = { config, models: [{ name: "review", id: "once" }] };
  call
    .mockResolvedValueOnce(selected)
    .mockResolvedValueOnce(selected)
    .mockRejectedValueOnce("已取消，未发送数据。");
  await v.get("[data-review]").trigger("click");
  await flushPromises();
  expect(call.mock.calls.some(([op]) => op === "ticket_review")).toBe(false);
  await v.get("[data-review-confirm]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenLastCalledWith("ticket_review", {
    input:
      '{"reviewId":"demo_1","version":"v1","snapshot":{"Ticket":{"Title":"Preview export","Definition":{"Description":"Show a preview","Acceptance":[{"ID":"AC1","Text":"Preview opens","Required":true}]}}}}',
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
    .mockResolvedValueOnce({
      config: { name: "saved", endpoint: { port: 11434 } },
      models: [],
    })
    .mockResolvedValueOnce({
      config: { name: "saved", endpoint: { port: 11434 } },
      models: [],
    })
    .mockReturnValueOnce(new Promise((r) => (finish = r)));
  const v = mount(Review);
  (v.element as HTMLDetailsElement).open = true;
  await new Promise((r) => setTimeout(r, 20));
  await flushPromises();
  await v
    .get("textarea")
    .setValue(
      '{"reviewId":"demo_1","version":"v1","snapshot":{"Ticket":{"Title":"Preview export","Definition":{"Description":"Show a preview","Acceptance":[{"ID":"AC1","Text":"Preview opens","Required":true}]}}}}',
    );
  await v.get("[data-review]").trigger("click");
  await flushPromises();
  await v.get("[data-review-confirm]").trigger("click");
  await flushPromises();
  await v.get("[data-stop-review]").trigger("click");
  finish([{ review: "late" }]);
  await flushPromises();
  expect(v.text()).not.toContain("late");
  expect(call.mock.calls.map((c) => c[0])).toEqual([
    "local_analysis_sources",
    "local_analysis_sources",
    "local_analysis_sources",
    "ticket_review",
    "close_explanation",
  ]);
  v.unmount();
});

const job = JSON.stringify({
  reviewId: "job_1",
  version: "v1",
  snapshot: {
    Ticket: {
      Title: "Local review",
      Definition: {
        Description: "Review",
        Acceptance: [{ ID: "A", Text: "Example", Required: true }],
      },
    },
  },
});
const source = {
  config: {
    name: "review-only",
    endpoint: { port: 11434, protocol: "ollama" },
  },
  models: [],
};
async function openReview() {
  const v = mount(Review);
  (v.element as HTMLDetailsElement).open = true;
  await new Promise((resolve) => setTimeout(resolve, 20));
  await flushPromises();
  await v.get("textarea").setValue(job);
  return v;
}
it("blocks absent configuration and offers model repair without dispatching ticket content", async () => {
  const call = vi.mocked(invoke).mockReset().mockResolvedValue(null);
  const v = await openReview();
  expect(v.get("[data-review]").attributes("disabled")).toBeDefined();
  expect(v.text()).toContain("本机审核模型设置");
  expect(call.mock.calls).toEqual([
    ["local_analysis_sources", { purpose: "review", refresh: false }],
  ]);
  v.unmount();
});
it("binds confirmation to the visible endpoint and ticket, keeps input after cancellation and revocation", async () => {
  const call = vi.mocked(invoke).mockReset().mockResolvedValue(source);
  const v = await openReview();
  await v.get("[data-review]").trigger("click");
  await flushPromises();
  expect(v.get(".review-confirm").text()).toContain(
    "review-only · ollama · 127.0.0.1:11434",
  );
  await v.get("[data-review-cancel]").trigger("click");
  expect(v.get("textarea").element.value).toBe(job);
  await v.get("[data-review]").trigger("click");
  await flushPromises();
  call.mockResolvedValueOnce(null);
  await v.get("[data-review-confirm]").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("未发送");
  expect(v.get("textarea").element.value).toBe(job);
  expect(call.mock.calls.every(([op]) => op === "local_analysis_sources")).toBe(
    true,
  );
  v.unmount();
});
it("accepts only one confirmation and retains input on service failure, with return to tasks", async () => {
  const call = vi
    .mocked(invoke)
    .mockReset()
    .mockImplementation(async (op) => {
      if (op === "ticket_review") throw "服务不可用";
      return source;
    });
  const v = await openReview();
  await v.get("[data-review]").trigger("click");
  await flushPromises();
  const button = v.get("[data-review-confirm]");
  await Promise.all([button.trigger("click"), button.trigger("click")]);
  await flushPromises();
  expect(call.mock.calls.filter(([op]) => op === "ticket_review")).toEqual([
    ["ticket_review", { input: job }],
  ]);
  expect(v.get("textarea").element.value).toBe(job);
  const back = vi.fn();
  window.addEventListener("deck-go", back);
  await v
    .findAll("button")
    .find((b) => b.text() === "返回本机任务")!
    .trigger("click");
  window.removeEventListener("deck-go", back);
  expect(back.mock.calls[0][0].detail).toBe("tasks");
  v.unmount();
});
