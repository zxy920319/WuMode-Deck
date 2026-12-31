// @vitest-environment jsdom
import { it, expect, vi } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { invoke } from "@tauri-apps/api/core";
import LocalTask from "../src/LocalTask.vue";
const preview={id:7,message:"repo → jobs/task-…",ended:false};
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
it("estimates locally and keeps dispatch optional for sparse requests", async () => {
  const call = vi.mocked(invoke).mockReset().mockResolvedValue(undefined).mockResolvedValueOnce(preview).mockResolvedValueOnce({ id: 8, message: "tree", ended: false });
  const v = mount(LocalTask);
  await v.get("[data-choose]").trigger("click");
  await flushPromises();
  await v.get("[data-begin]").trigger("click");
  await flushPromises();
  for (const [task, expected] of [["edit", "无法可靠估算"], ["修正工具栏中的按钮名称", "5–30"], ["迁移数据库并验证回滚", "15–135"]]) {
    await v.get("[data-codex-task]").setValue(task);
    expect(v.get("[data-estimate]").text()).toContain(expected);
    expect(v.get("[data-run-codex]").attributes("disabled")).toBeUndefined();
  }
  expect(call).toHaveBeenCalledTimes(2);
  v.unmount();
});
it("runs a task without accepting a working directory from the webview and restores the result", async () => {
  const v = mount(LocalTask);
  const call = vi
    .mocked(invoke)
    .mockResolvedValue(undefined)
    .mockResolvedValueOnce(preview).mockResolvedValueOnce({ id: 9, message: "tree", ended: false });
  await v.get("[data-choose]").trigger("click");
  await flushPromises();
  await v.get("[data-begin]").trigger("click");
  await flushPromises();
  await v.get("[data-codex-task]").setValue("edit");
  call.mockResolvedValueOnce({ id: 9, message: "Session 123", ended: true });
  await v.get("[data-run-codex]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenCalledWith("local_task", {
    request: { kind: "codex", id: 9, prompt: "edit" },
  });
  call.mockResolvedValueOnce({ id: 0, message: "saved session", ended: true });
  await v.get("[data-latest-codex]").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("saved session");
  v.unmount();
});
it("keeps install and removal scoped to the current native tree without accepting commands", async () => {
  const call = vi.mocked(invoke).mockResolvedValue(undefined);
  const v = mount(LocalTask);
  call.mockResolvedValueOnce(preview).mockResolvedValueOnce({ id: 9, message: "tree", ended: false });
  await v.get("[data-choose]").trigger("click");
  await flushPromises();
  await v.get("select").setValue("true");
  await v.get("[data-begin]").trigger("click");
  await flushPromises();
  call.mockResolvedValueOnce({ id: 9, message: "退出码 0", ended: false });
  await v.get("[data-install-deps]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenLastCalledWith("local_task", {
    request: { kind: "install", id: 9 },
  });
  expect(v.text()).toContain("退出码 0");
  call.mockResolvedValueOnce({ id: 9, message: "分支保留", ended: true });
  await v.get("[data-remove-tree]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenCalledWith("local_task", {
    request: { kind: "remove_tree", id: 9 },
  });
  expect(v.find("[data-remove-tree]").exists()).toBe(false);
  v.unmount();
});

it("lets the operator choose DeepSeek Harness for one worktree task", async () => {
  const call = vi
    .mocked(invoke)
    .mockReset()
    .mockResolvedValueOnce(preview).mockResolvedValueOnce({ id: 9, message: "tree", ended: false });
  const v = mount(LocalTask);
  await v.get("[data-choose]").trigger("click");
  await flushPromises();
  await v.get("[data-begin]").trigger("click");
  await flushPromises();
  await v.get('[aria-label="工作树执行工具"]').setValue("dsh");
  await v.get("[data-codex-task]").setValue("edit");
  call.mockResolvedValueOnce({ id: 9, message: "Session session-1", ended: true });
  await v.get("[data-run-codex]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenCalledWith("local_task", {
    request: { kind: "dsh", id: 9, prompt: "edit" },
  });
  v.unmount();
});
it("keeps a pending, changed or late answer out of the editor", async () => {
  const row = {
    tool: "DSH",
    ticket: "T",
    project: "P",
    request: "R",
    cursor: Array(16).fill(2),
  };
  const v = mount(LocalTask, { props: { answers: [row] } });
  const call = vi
    .mocked(invoke)
    .mockResolvedValueOnce(preview).mockResolvedValueOnce({ id: 42, message: "tree", ended: false });
  await v.get("[data-choose]").trigger("click");
  await flushPromises();
  await v.get("[data-begin]").trigger("click");
  await flushPromises();
  for (const change of [
    { pending: true },
    { project: "other" },
    { answer: "文".repeat(22000) },
  ]) {
    call.mockResolvedValueOnce({
      ...row,
      pending: false,
      answer: "content",
      ...change,
    });
    await v.get("[data-source]").setValue("R");
    await flushPromises();
    expect(v.get("textarea[aria-label]").element.value).toBe("");
  }
  let resolve!: (x: unknown) => void;
  call.mockResolvedValue(undefined);
  call.mockImplementationOnce(
    () =>
      new Promise((r) => {
        resolve = r;
      }),
  );
  await v.get("[data-source]").setValue("R");
  await v.get("[data-end]").trigger("click");
  resolve({ ...row, pending: false, answer: "late" });
  await flushPromises();
  expect(v.find("textarea").exists()).toBe(false);
  expect(v.text()).not.toContain("late");
  v.unmount();
});
it("imports a delivered answer only as text and keeps path and action local", async () => {
  const row = {
    tool: "Codex",
    ticket: "T",
    project: "P",
    request: "R",
    cursor: Array(16).fill(1),
  };
  const v = mount(LocalTask, { props: { answers: [row] } });
  const call = vi
    .mocked(invoke)
    .mockResolvedValueOnce(preview).mockResolvedValueOnce({ id: 42, message: "tree", ended: false });
  await v.get("[data-choose]").trigger("click");
  await flushPromises();
  await v.get("[data-begin]").trigger("click");
  await flushPromises();
  const answer = '{"action":"remove","name":"ignore.md"}';
  call.mockResolvedValueOnce({ ...row, pending: false, answer });
  await v.get("[data-source]").setValue("R");
  await flushPromises();
  expect(call).toHaveBeenLastCalledWith("selected_answer", {
    cursor: row.cursor,
  });
  expect(v.get("input").element.value).toBe("");
  expect(v.get("textarea[aria-label]").element.value).toBe(answer);
  await v.get("input").setValue("notes.md");
  call.mockResolvedValueOnce({ id: 42, message: "saved", ended: true });
  await v.get("[data-apply]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenCalledWith("local_task", {
    request: {
      kind: "edit",
      id: 42,
      source: row.cursor,
      action: "add",
      name: "notes.md",
      text: answer,
    },
  });
  v.unmount();
});
it("requests native registration review without passing a target", async () => {
  const v = mount(LocalTask);
  const call = vi
    .mocked(invoke)
    .mockResolvedValueOnce({ id: 0, message: "保留分支", ended: true });
  await v.get("[data-stale]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenCalledWith("local_task", {
    request: { kind: "review_stale" },
  });
  expect(v.text()).toContain("保留分支");
  v.unmount();
});
it("ends one-shot approval and ignores late replies after stop", async () => {
  const call = vi.mocked(invoke).mockResolvedValue(undefined);
  const v = mount(LocalTask);
  call.mockResolvedValueOnce(preview).mockResolvedValueOnce({ id: 1, message: "tree", ended: false });
  await v.get("[data-choose]").trigger("click");
  await flushPromises();
  await v.get("[data-begin]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenCalledWith("local_task", {
    request: { kind: "begin", selection:7, task: false },
  });
  await v.get("input").setValue("src/test.ts");
  await v.get("textarea[aria-label]").setValue("foo");
  call.mockResolvedValueOnce({ id: 1, message: "saved", ended: true });
  await v.get("[data-apply]").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("单次授权已结束");
  expect(v.find("textarea").exists()).toBe(false);
  let finish!: (r: unknown) => void;
  call.mockResolvedValueOnce(preview).mockImplementationOnce(() => new Promise((r) => (finish = r)));
  await v.get("[data-choose]").trigger("click");
  await flushPromises();
  await v.get("select").setValue("true");
  await v.get("[data-begin]").trigger("click");
  expect(call).toHaveBeenLastCalledWith("local_task", {
    request: { kind: "begin", selection:7, task: true },
  });
  await v.get("[data-end]").trigger("click");
  finish({ id: 2, message: "late", ended: false });
  await flushPromises();
  expect(v.text()).not.toContain("late");
  expect(v.find("[data-apply]").exists()).toBe(false);
  v.unmount();
});

it("passes only an opaque saved project id and allows cancelling the selection before any write",async()=>{
  const call=vi.mocked(invoke).mockReset().mockResolvedValue(undefined)
    .mockRejectedValueOnce("需要包含 .git 目录且已有提交的 Git 主仓库，请重新选择。").mockResolvedValueOnce(preview);
  const v=mount(LocalTask);
  const root=Array(16).fill(5);
  await v.vm.start(root);
  expect(v.find("[data-begin]").exists()).toBe(false);
  await v.get("[data-choose]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenCalledWith("local_task",{request:{kind:"choose",root}});
  expect(v.text()).toContain("Git 主仓库");
  await v.findAll("button").find(b=>b.text().includes("改选"))!.trigger("click");
  await flushPromises();
  expect(v.text()).toContain("codex/task-");
  await v.get("[data-end]").trigger("click");
  expect(v.find("[data-begin]").exists()).toBe(false);
  expect(call.mock.calls.some(([,a]:any)=>a?.request.kind==="begin")).toBe(false);
  v.unmount();
});
it("keeps the selected tool and draft across settings without launching",async()=>{
  const call=vi.mocked(invoke).mockReset().mockResolvedValue(undefined)
    .mockResolvedValueOnce(preview).mockResolvedValueOnce({id:9,message:"tree",ended:false})
    .mockResolvedValueOnce({tool:"dsh",status:"missing"});
  const v=mount(LocalTask);
  await v.get("[data-choose]").trigger("click");
  await flushPromises();
  await v.get("[data-begin]").trigger("click");
  await flushPromises();
  await v.get('[aria-label="工作树执行工具"]').setValue("dsh");
  await v.get("[data-codex-task]").setValue("sample");
  const spy=vi.fn();
  window.addEventListener("deck-go",spy);
  for(const label of ["检查安装","检查工具与登录设置"]){
    await v.findAll("button").find(b=>b.text()===label)!.trigger("click");
    await flushPromises();
  }
  expect(spy.mock.calls[0][0].detail).toBe("tools");
  expect(v.text()).toContain("尚未核实安装");
  expect(v.get("[data-codex-task]").element.value).toBe("sample");
  expect(call).toHaveBeenCalledTimes(3);
  window.removeEventListener("deck-go",spy);
  v.unmount();
});

it("keeps a task across a day, hiding, and an unconfirmed operation until stopped", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  const call = vi.mocked(invoke).mockResolvedValue(undefined);
  const v = mount(LocalTask);
  try {
    call.mockResolvedValueOnce(preview).mockResolvedValueOnce({ id: 8, message: "tree", ended: false });
    await v.get("[data-choose]").trigger("click");
    await flushPromises();
    await v.get("select").setValue("true");
    await v.get("[data-begin]").trigger("click");
    await flushPromises();
    call.mockClear();
    await v.get("details").trigger("toggle");
    const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(true);
    document.dispatchEvent(new Event("visibilitychange"));
    hidden.mockRestore();
    await vi.advanceTimersByTimeAsync(86400000);
    await v.get("input").setValue("src/test.ts");
    await v.get("textarea[aria-label]").setValue("foo");
    call.mockRejectedValueOnce("未确认操作");
    await v.get("[data-apply]").trigger("click");
    await flushPromises();
    expect(v.text()).toContain("未确认操作");
    expect(call).not.toHaveBeenCalledWith("end_local_task");
    await v.get("[data-end]").trigger("click");
    expect(call).toHaveBeenCalledWith("end_local_task");
  } finally {
    v.unmount();
    vi.useRealTimers();
  }
});
