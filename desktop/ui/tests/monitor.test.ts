// @vitest-environment jsdom
import { beforeEach, afterEach, expect, it, vi } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { invoke } from "@tauri-apps/api/core";
import { createPinia, setActivePinia } from "pinia";
import { trend, activeRequests, type Reading } from "../src/monitor";
import LocalMonitor from "../src/LocalMonitor.vue";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), Channel: class {} }));
const call = vi.mocked(invoke);
const sample = (generation: number) => ({
  generation,
  device: "local",
  source: "Win32",
  at_ms: Date.now(),
  ttl_ms: 6000,
  cpu_percent: null,
  available_bytes: 1024 ** 3,
  total_bytes: 3 * 1024 ** 3,
  process_count: 123,
});
beforeEach(() => {
  setActivePinia(createPinia());
  call.mockReset();
  call.mockResolvedValue(undefined);
});
afterEach(() => vi.useRealTimers());
it("grants tray sampling only for the current run and honors a reduced cadence", async () => {
  vi.useFakeTimers();
  const v=mount(LocalMonitor,{props:{visible:true}});
  call.mockImplementation(async op => op==="start_local" ? 7 : op==="read_local"
    ? [{...sample(7),at_ms:Date.now(),reduced_rate:true}] : undefined);
  try {
    const option = () => v.get<HTMLInputElement>("[data-monitor-background]");
    expect(option().element.checked).toBe(false);
    await option().setValue(true);
    await v.get("[data-monitor-start]").trigger("click");
    await vi.advanceTimersByTimeAsync(3999);
    expect(call.mock.calls[0][1]).toMatchObject({scope:{background:true}});
    const reads=()=>call.mock.calls.filter(([op])=>op==="read_local").length;
    expect(reads()).toBe(1);
    await vi.advanceTimersByTimeAsync(1);
    expect(reads()).toBe(2);
    await v.get("[data-monitor-stop]").trigger("click");
    await vi.advanceTimersByTimeAsync(30000);
    expect(reads()).toBe(2);
    expect(option().element.checked).toBe(false);
  } finally { v.unmount(); }
});
it("takes only manual readings, freezes aggregate values on stop and discards the previous generation on restart", async () => {
  const v=mount(LocalMonitor,{props:{visible:true}});
  const meters=()=>v.findAll(".discovery-meter b").map(el=>el.text());
  try {
    expect(meters()).toEqual(["未采样","未采样","未采样"]);
    expect(call).not.toHaveBeenCalled();
    const reading=sample(7);
    call.mockImplementation(async op => op==="start_local" ? 7 : op==="read_local"
      ? [{...reading,cpu_percent:23,performance:{at_ms:reading.at_ms,dedicated_bytes:1,dedicated_total:4}}] : []);
    await v.get("[data-monitor-start]").trigger("click");
    await flushPromises();
    await v.get("[data-monitor-stop]").trigger("click");
    await flushPromises();
    await v.setProps({visible:false});
    await v.setProps({visible:true});
    expect(call.mock.calls.filter(([op])=>op==="start_local")).toHaveLength(1);
    expect(meters()).toEqual(["25.0%","66.7%","23.0%"]);
    expect(call.mock.calls.filter(([op])=>op==="stop_local")).toHaveLength(1);
    expect(v.text()).toContain("保留最后一次结果");
    call.mockImplementation(async op=>op==="start_local" ? null : []);
    await v.get("[data-monitor-start]").trigger("click");
    await flushPromises();
    expect(meters()).toEqual(["未采样","未采样","未采样"]);
  } finally { v.unmount(); }
});
it("opens the CPU source from the card without sending readings, returns to the same generation",async () => {
  const v=mount(LocalMonitor,{props:{visible:true}});
  expect(v.get('[data-ux="resident"]').text()).toContain('未采样');
  expect(call).not.toHaveBeenCalled();
  call.mockImplementation(async op => op==="start_local" ? 7 : op==="read_local" ? [sample(7)] : []);
  await v.get("[data-monitor-start]").trigger("click");
  await flushPromises();
  await v.get("[data-explain-recent]").trigger("click");
  expect(v.get("[data-cpu-explanation]").element.closest("details")?.open).toBe(true);
  const listener=vi.fn();
  window.addEventListener("deck-go",listener);
  await v.get("[data-setup-cpu]").trigger("click");
  expect(listener.mock.calls[0][0].detail).toBe("tools");
  await v.setProps({visible:false});
  await v.setProps({visible:true});
  await flushPromises();
  expect(v.text()).toContain("原采样仍在");
  expect(call.mock.calls.some(([op])=>op==="explain_cpu")).toBe(false);
  window.removeEventListener("deck-go",listener);
  v.unmount();
});
it("preserves CPU and memory through missing GPU and expired counters, with a single manual retry in flight",async()=>{
  vi.useFakeTimers();
  const v=mount(LocalMonitor,{props:{visible:true}});
  const meter=(key:string)=>v.get('[data-meter="'+key+'"]').text();
  const basic={...sample(72),cpu_percent:16};
  const valid={at_ms:basic.at_ms,dedicated_bytes:3*1024**3,dedicated_total:4*1024**3,busiest_gpu_percent:62};
  const retry=()=>v.get("[data-retry-reading]").trigger("click");
  let release!:(data:unknown)=>void;
  let count=0;
  call.mockImplementation(async op=>{
    if(op==="start_local") return 72;
    if(op!=="read_local") return [];
    if(++count===1) return [basic];
    if(count===2) return new Promise(resolve=>{release=resolve;});
    return [{...basic,performance:valid}];
  });
  try {
    await v.get("[data-monitor-start]").trigger("click");
    await flushPromises();
    expect(meter("gpu")).toContain("未取得显卡引擎读数");
    expect(meter("vram")).toContain("未取得专用显存读数");
    expect(meter("memory")).toContain("67%");
    expect(meter("cpu")).toContain("16%");
    await retry();
    expect(v.get("[data-retry-reading]").attributes("disabled")).toBeDefined();
    await retry();
    expect(count).toBe(2);
    release([{...basic,performance:{...valid,at_ms:basic.at_ms-16000}}]);
    await flushPromises();
    expect(meter("vram")).toContain("计数器已过期");
    expect(meter("vram")).not.toContain("75%");
    expect(meter("gpu")).not.toContain("62%");
    expect(meter("cpu")).toContain("16%");
    await retry();
    await flushPromises();
    expect(meter("gpu")).toContain("62%");
    expect(meter("vram")).toContain("75%");
    expect(v.find("[data-retry-reading]").exists()).toBe(false);
    await vi.advanceTimersByTimeAsync(2001);
    const reads=call.mock.calls.filter(([op])=>op==="read_local");
    expect(reads).toHaveLength(4);
    expect(reads.every(([,args])=>(args as {generation:number}).generation===72)).toBe(true);
    expect(call.mock.calls.filter(([op])=>op==="start_local")).toHaveLength(1);
  } finally {v.unmount();}
});
it("recovers from denied startup, partial source failures and a broken stream without reusing stale samples",async()=>{
  const v=mount(LocalMonitor);
  const start=async()=>{await v.get("[data-monitor-start]").trigger("click");await flushPromises();};
  const cpu=()=>v.get('[data-meter="cpu"]').text();
  call.mockRejectedValueOnce(Error("private details"))
    .mockResolvedValueOnce(31)
    .mockResolvedValueOnce([{...sample(31),cpu_percent:45,available_bytes:null,service_status:"timeout"}])
    .mockRejectedValueOnce(Error("private details"))
    .mockResolvedValueOnce(null)
    .mockResolvedValueOnce(32)
    .mockResolvedValueOnce([{...sample(32),cpu_percent:28}]);
  try {
    await v.get("[data-services]").setValue(true);
    await start();
    expect(v.text()).toContain("核对本机监控权限后重试");
    expect(v.text()).not.toContain("private details");
    await start();
    expect(v.text()).toContain("查询超时");
    expect(v.get('[data-meter="memory"]').text()).toContain("缺少有效内存容量");
    expect(cpu()).toContain("45%");
    await v.get("[data-retry-reading]").trigger("click");
    await flushPromises();
    expect(v.text()).toContain("采样中断");
    expect(v.find('[data-meter="cpu"]').exists()).toBe(false);
    expect(call).toHaveBeenLastCalledWith("stop_local",{generation:31});
    await start();
    expect(cpu()).toContain("28%");
    expect(cpu()).not.toContain("45%");
    expect(v.text()).not.toContain("采样中断");
    expect(call).toHaveBeenLastCalledWith("read_local",{generation:32});
  } finally {v.unmount();}
});
it("requests a basic scope without optional service or PDH queries", async () => {
  const v = mount(LocalMonitor);
  await v.get("[data-performance]").setValue(false);
  await v.get("[data-services]").setValue(false);
  expect(call).not.toHaveBeenCalled();
  call
    .mockResolvedValueOnce(18)
    .mockResolvedValueOnce([{ ...sample(18), at_ms: Date.now() }]);
  await v.get("[data-monitor-start]").trigger("click");
  await flushPromises();
  expect(call.mock.calls[0][1]).toMatchObject({
    scope: { services: false, performance: false },
  });
  expect(v.text()).toContain("系统进程数");
  expect(v.text()).not.toContain("服务状态");
  expect(v.text()).toContain("请先停止监控");
  expect(v.find('option[value="gpu"]').exists()).toBe(false);
  v.unmount();
});
it("keeps a native completion receipt distinct from a delivered code proposal", async () => {
  call
    .mockResolvedValueOnce(7)
    .mockResolvedValueOnce([{ ...sample(7), at_ms: Date.now() }]);
  const v = mount(LocalMonitor, { props: { phase: "proposed", native: true } });
  await v.get("[data-monitor-start]").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("已向 Hub 发送完成回执");
  expect(v.text()).not.toContain("单轮提案");
  await v.setProps({ native: false });
  expect(v.text()).toContain("单轮提案已送达");
  v.unmount();
});
it("keeps one confirmed request separate from host processes and external activity", async () => {
  const v = mount(LocalMonitor, { props: { phase: "running" } });
  call
    .mockResolvedValueOnce(42)
    .mockResolvedValueOnce([{ ...sample(42), at_ms: Date.now() }]);
  await v.get("button").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("123");
  expect(v.text()).toContain("1 项受托任务");
  expect(v.text()).toContain("外部工具任务活动未知");
  await v.setProps({ phase: "stopping" });
  expect(v.text()).toContain("等待确认");
  expect(v.text()).not.toContain("已退出");
  await v.setProps({ phase: "stopped_pending" });
  expect(v.text()).toContain("停止回执待同步");
  await v.setProps({ phase: "unknown" });
  expect(v.text()).not.toContain("已退出");
  expect(call.mock.calls.map(([cmd]) => cmd)).toEqual([
    "start_local",
    "read_local",
  ]);
  v.unmount();
});
it("evaluates free space locally, ignores future volume data and clears stale warnings", async () => {
  vi.useFakeTimers();
  const at_ms = Date.now();
  const v = mount(LocalMonitor);
  call
    .mockResolvedValueOnce(12)
    .mockResolvedValueOnce([
      {
        ...sample(12),
        at_ms,
        total_bytes: 20 * 1024 ** 3,
        volume: { at_ms: at_ms + 1, total: 100, free: 1 },
      },
    ])
    .mockImplementationOnce(() => new Promise(() => {}));
  await v.get("button").trigger("click");
  await vi.advanceTimersByTimeAsync(1);
  expect(v.text()).toContain("内存可用 5.0%");
  expect(v.text()).toContain("低于 10%");
  expect(v.text()).not.toContain("系统盘可用 1.0%");
  await v.get('input[aria-label="余量提醒阈值"]').setValue("5");
  expect(v.text()).not.toContain("低于 5%");
  await vi.advanceTimersByTimeAsync(6200);
  expect(v.text()).not.toContain("内存可用 5.0%");
  expect(call.mock.calls.map(([cmd]) => cmd)).toEqual([
    "start_local",
    "read_local",
    "read_local",
  ]);
  v.unmount();
});
it("clears on tray revoke and ignores stale notifications after restart", async () => {
  const v = mount(LocalMonitor);
  call.mockResolvedValueOnce(7).mockResolvedValueOnce([sample(7)]);
  await v.get("button").trigger("click");
  await flushPromises();
  const { revoked } = call.mock.calls[0][1] as {
    revoked: { onmessage: (id: number) => void };
  };
  revoked.onmessage(7);
  await flushPromises();
  expect(v.text()).toContain("本机监控已停止");
  expect(v.text()).not.toContain("123");
  call
    .mockResolvedValueOnce(8)
    .mockResolvedValueOnce([{ ...sample(8), at_ms: Date.now() }]);
  await v.get("button").trigger("click");
  await flushPromises();
  revoked.onmessage(7);
  await flushPromises();
  expect(v.text()).toContain("123");
  v.unmount();
});
it("keeps measured zero distinct from missing counters and expires delayed PDH data", async () => {
  const v = mount(LocalMonitor);
  const at_ms = Date.now();
  const performance = {
    at_ms,
    read_bps: 0,
    write_bps: null,
    dedicated_bytes: 3 * 1024 ** 3,
    busiest_gpu_percent: 36.5,
  };
  call
    .mockResolvedValueOnce(13)
    .mockResolvedValueOnce([{ ...sample(13), at_ms, performance }]);
  await v.get("button").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("读取 0.0 KiB/s");
  expect(v.text()).toContain("写入 未知");
  expect(v.text()).toContain("3.00 GiB");
  expect(v.text()).toContain("GPU 最忙引擎 36.5%");
  expect(v.get<HTMLSelectElement>('[aria-label="监控指标"]').element.value).toBe("memory");
  await v.get('[aria-label="监控指标"]').setValue("gpu");
  await v.setProps({visible:false});
  await v.setProps({visible:true});
  expect(v.get<HTMLSelectElement>('[aria-label="监控指标"]').element.value).toBe("gpu");
  expect(v.findAll("figure circle")).toHaveLength(1);
  expect(v.get("figure").text()).toContain("100%");
  await v.get("button").trigger("click");
  call.mockResolvedValueOnce(14).mockResolvedValueOnce([
    {
      ...sample(14),
      at_ms,
      performance: { ...performance, at_ms: at_ms - 16000 },
    },
  ]);
  await v.get("button").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("读取 已过期");
  expect(v.text()).not.toContain("3.00 GiB");
  expect(v.text()).not.toContain("36.5%");
  expect(v.findAll("figure circle")).toHaveLength(0);
  v.unmount();
});
it("releases the grant when the document is discarded", async () => {
  const v = mount(LocalMonitor);
  call
    .mockResolvedValueOnce(9)
    .mockResolvedValueOnce([{ ...sample(9), at_ms: Date.now() }]);
  await v.get("button").trigger("click");
  await flushPromises();
  window.dispatchEvent(new Event("pagehide"));
  await flushPromises();
  expect(call).toHaveBeenLastCalledWith("stop_local", { generation: 9 });
  expect(v.find("table").exists()).toBe(false);
  v.unmount();
});
it("collects only after opt-in and clears the local view", async () => {
  const v = mount(LocalMonitor);
  expect(call).not.toHaveBeenCalled();
  call
    .mockResolvedValueOnce(1)
    .mockResolvedValueOnce([{ ...sample(1), at_ms: Date.now() }]);
  await v.get("button").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("未知");
  expect(v.text()).toContain("2.0 GiB");
  expect(v.text()).toContain("123");
  expect(v.text()).toContain("任务活动未知");
  expect(v.text()).toContain("GPU 最忙引擎 未知");
  await v.get("button").trigger("click");
  expect(v.find("table").exists()).toBe(false);
  expect(call).toHaveBeenLastCalledWith("stop_local", { generation: 1 });
  v.unmount();
});
it("retries only the stopped generation after a lost reply and ignores late failures", async () => {
  vi.useFakeTimers();
  const v = mount(LocalMonitor);
  let reject!: () => void;
  call
    .mockResolvedValueOnce(10)
    .mockResolvedValueOnce([])
    .mockImplementationOnce(() => new Promise((_, fail) => (reject = fail)))
    .mockResolvedValueOnce(undefined)
    .mockResolvedValueOnce(11)
    .mockResolvedValueOnce([]);
  await v.get("button").trigger("click");
  await vi.advanceTimersByTimeAsync(0);
  await v.get("button").trigger("click");
  expect(v.get("[data-retry-stop]").attributes("disabled")).toBeDefined();
  await vi.advanceTimersByTimeAsync(6100);
  expect(v.get('[role="alert"]').text()).toContain("停止未确认");
  expect(v.text()).not.toContain("正在停止监控");
  expect(v.find("[data-services]").exists()).toBe(false);
  await v.get("[data-retry-stop]").trigger("click");
  expect(call).toHaveBeenLastCalledWith("stop_local", { generation: 10 });
  await vi.advanceTimersByTimeAsync(0);
  await v.get("[data-monitor-start]").trigger("click");
  reject();
  await vi.advanceTimersByTimeAsync(0);
  expect(v.find("[data-monitor-stop]").exists()).toBe(true);
  expect(v.text()).not.toContain("停止未确认");
  v.unmount();
});
it("never confirms a timed out start, even if its reply arrives during a retry", async () => {
  vi.useFakeTimers();
  let finish!: (id: number) => void;
  call
    .mockImplementationOnce(() => new Promise((resolve) => (finish = resolve)))
    .mockResolvedValueOnce(12)
    .mockResolvedValueOnce([sample(12)]);
  const v = mount(LocalMonitor);
  try {
    await v.get("[data-monitor-start]").trigger("click");
    await vi.advanceTimersByTimeAsync(6100);
    expect(v.text()).toContain("暂不可用");
    await v.get("[data-monitor-start]").trigger("click");
    finish(11);
    await vi.advanceTimersByTimeAsync(1);
    expect(call.mock.calls.filter(([cmd]) => cmd === "read_local")).toEqual([
      ["read_local", { generation: 12 }],
    ]);
    expect(v.find("[data-monitor-stop]").exists()).toBe(true);
  } finally {
    v.unmount();
  }
});
it("discards a late reply after revocation", async () => {
  const v = mount(LocalMonitor);
  let done!: (data: unknown) => void;
  call
    .mockResolvedValueOnce(2)
    .mockImplementationOnce(() => new Promise((r) => (done = r)));
  await v.get("button").trigger("click");
  await flushPromises();
  await v.get("button").trigger("click");
  done([sample(2)]);
  await flushPromises();
  expect(v.find("table").exists()).toBe(false);
  v.unmount();
});
it("rejects other devices and retains no rows", async () => {
  const v = mount(LocalMonitor);
  call
    .mockResolvedValueOnce(3)
    .mockResolvedValueOnce([{ ...sample(3), device: "pi" }]);
  await v.get("button").trigger("click");
  await flushPromises();
  expect(v.find("table").exists()).toBe(false);
  expect(call).toHaveBeenLastCalledWith("stop_local", { generation: 3 });
  v.unmount();
});
it("stops a stalled first read and drops its late reply", async () => {
  vi.useFakeTimers();
  const v = mount(LocalMonitor);
  let done!: (rows: unknown[]) => void;
  call
    .mockResolvedValueOnce(12)
    .mockImplementationOnce(() => new Promise((r) => (done = r)))
    .mockResolvedValueOnce(undefined);
  await v.get("button").trigger("click");
  await vi.advanceTimersByTimeAsync(12001);
  expect(call).toHaveBeenLastCalledWith("stop_local", { generation: 12 });
  expect(v.text()).toContain("采样中断");
  done([{ ...sample(12), at_ms: Date.now() }]);
  await vi.advanceTimersByTimeAsync(2500);
  expect(v.find("table").exists()).toBe(false);
  expect(call).toHaveBeenCalledTimes(3);
  v.unmount();
});
it("expires cached counters, capacity and services independently between reads", async () => {
  vi.useFakeTimers();
  const v = mount(LocalMonitor);
  await v.get("[data-services]").setValue(true);
  const at_ms = Date.now();
  call.mockResolvedValueOnce(9).mockResolvedValueOnce([
    {
      ...sample(9),
      at_ms,
      performance: {
        at_ms: at_ms - 14800,
        read_bps: 0,
        write_bps: null,
        dedicated_bytes: null,
      },
      volume: { at_ms: at_ms - 59600, total: 100, free: 5 },
      services: {
        device: "local",
        source: "Windows SCM",
        generation: 9,
        at_ms: at_ms - 44400,
        ttl_ms: 45000,
        items: [{ name: "WSearch", state: "running" }],
      },
    },
  ]);
  await v.get("[data-monitor-start]").trigger("click");
  await vi.advanceTimersByTimeAsync(0);
  expect(v.text()).toContain("读取 0.0 KiB/s");
  expect(v.text()).toContain("系统盘可用 5.0%");
  expect(v.get(".services").text()).toContain("运行中");
  await vi.advanceTimersByTimeAsync(200);
  expect(v.text()).toContain("读取 已过期");
  expect(v.text()).toContain("系统盘可用 5.0%");
  await vi.advanceTimersByTimeAsync(200);
  expect(v.text()).not.toContain("系统盘可用 5.0%");
  expect(v.get(".services").text()).toContain("运行中");
  await vi.advanceTimersByTimeAsync(200);
  expect(v.get(".services").text()).toContain("已过期");
  expect(v.text()).toContain("123");
  expect(call).toHaveBeenCalledTimes(2);
  v.unmount();
});

it("expires a sample when its successor is stalled", async () => {
  vi.useFakeTimers();
  const v = mount(LocalMonitor);
  call
    .mockResolvedValueOnce(4)
    .mockResolvedValueOnce([{ ...sample(4), at_ms: Date.now() }])
    .mockImplementationOnce(() => new Promise(() => {}));
  await v.get("button").trigger("click");
  await vi.advanceTimersByTimeAsync(6100);
  expect(v.text()).toContain("已过期");
  v.unmount();
  expect(call).toHaveBeenLastCalledWith("stop_local", { generation: 4 });
});
it("clears the whole trend on a mixed local generation and stops only the current grant", async () => {
  vi.useFakeTimers();
  const v = mount(LocalMonitor);
  try {
    call
      .mockResolvedValueOnce(7)
      .mockResolvedValueOnce([sample(7)])
      .mockResolvedValueOnce([
        sample(7),
        { ...sample(6), process_count: 98765 },
      ]);
    await v.get("[data-monitor-start]").trigger("click");
    await vi.advanceTimersByTimeAsync(1);
    expect(v.text()).toContain("123");
    await vi.advanceTimersByTimeAsync(2100);
    expect(v.text()).not.toContain("98765");
    expect(v.text()).not.toContain("系统进程数");
    expect(call).toHaveBeenLastCalledWith("stop_local", { generation: 7 });
  } finally {
    v.unmount();
  }
});
it.each([null, 0])("resumes the same grant without duplicate timers with CPU %s", async (cpu_percent) => {
  vi.useFakeTimers();
  const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(false);
  const v = mount(LocalMonitor,{props:{visible:true}});
  try {
    const first = { ...sample(5), at_ms: Date.now(), cpu_percent };
    call.mockResolvedValueOnce(5).mockResolvedValueOnce([first]);
    if (cpu_percent !== null) call.mockResolvedValueOnce([]);
    await v.get("button").trigger("click");
    await vi.advanceTimersByTimeAsync(0);
    hidden.mockReturnValue(true);
    document.dispatchEvent(new Event("visibilitychange"));
    await vi.advanceTimersByTimeAsync(12000);
    expect(v.get<HTMLSelectElement>('[aria-label="监控指标"]').element.value)
      .toBe(cpu_percent === null ? "memory" : "cpu");
    expect(call.mock.calls.map(([cmd])=>cmd)).toEqual(cpu_percent === null
      ? ["start_local","read_local"]
      : ["start_local","read_local","analysis_sources"]);
    call.mockImplementation(async (cmd) => cmd === "read_local" ? [
      { ...first, at_ms: Date.now(), process_count: 77 },
      first,
    ] : []);
    hidden.mockReturnValue(false);
    document.dispatchEvent(new Event("visibilitychange"));
    await vi.advanceTimersByTimeAsync(2000);
    expect(v.findAll("tbody tr")).toHaveLength(2);
    expect(v.text()).toContain("77");
    expect(call.mock.calls.filter(([cmd])=>cmd==="read_local")).toHaveLength(3);
    expect(call.mock.calls.filter(([cmd])=>cmd==="system_timeline")).toHaveLength(1);
    expect(call).toHaveBeenLastCalledWith("read_local", { generation: 5 });
  } finally {
    hidden.mockRestore();
    v.unmount();
  }
});
it("leaves gaps, discards invalid data and needs three consecutive high readings", () => {
  const cpu = (n: number | null, i: number): Reading => ({
    ...sample(1),
    at_ms: 1000 * i,
    cpu_percent: n,
  });
  const observed = trend(
    [cpu(99, 10), cpu(95, 8), cpu(90, 6), cpu(null, 4), cpu(5, 2)],
    "cpu",
  );
  expect(observed.path.match(/M/g)).toHaveLength(2);
  expect(observed.high).toBe(true);
  expect(observed.median).toBe(92.5);
  expect(trend([cpu(98, 12), cpu(98, 6), cpu(98, 4)], "cpu").high).toBe(false);
  expect(trend([cpu(101, 12), cpu(null, 4)], "cpu").peak).toBeNull();
  expect(trend([{ ...sample(1), total_bytes: 2 }], "memory").latest).toBeNull();
  expect(trend([sample(1), sample(1), sample(1)], "processes").high).toBe(false);
});
it("counts requests once and keeps conflicting evidence unknown", () => {
  const running = { request: "a", phase: "running" };
  expect(
    activeRequests([running, running, { request: "b", phase: "review" }]),
  ).toEqual({ running: 1, waiting: 1, uncertain: 0 });
  expect(activeRequests([running, { ...running, phase: "unknown" }])).toEqual({
    running: 0,
    waiting: 0,
    uncertain: 1,
  });
});

it("refreshes only the current grant and shows timeout, recovery and failed requests", async () => {
  vi.useFakeTimers();
  const v = mount(LocalMonitor);
  expect(v.get("[data-services]").element.closest("details")).toBeNull();
  await v.get("[data-services]").setValue(true);
  const batch = (service_sequence: number, service_status: string) => [{
    ...sample(7), service_sequence, service_status,
    services: {
      device: "local", generation: 7, source: "Windows SCM",
      at_ms: Date.now(), ttl_ms: 45000,
      items: [{name: "EventLog", state: "running"}],
    },
  }];
  call.mockResolvedValueOnce(7).mockResolvedValueOnce(batch(1, "complete"));
  await v.get("[data-monitor-start]").trigger("click");
  await vi.advanceTimersByTimeAsync(0);
  const refresh = v.get("[data-refresh-services]");
  call.mockResolvedValueOnce(2);
  await refresh.trigger("click");
  expect(call).toHaveBeenLastCalledWith("refresh_services", { generation: 7 });
  expect(refresh.text()).toContain("刷新中");
  for (const [seq, status, message] of [
    [1, "complete", "刷新中"],
    [2, "timeout", "查询超时"],
    [3, "complete", "核对完成"],
  ] as const) {
    call.mockResolvedValueOnce(batch(seq, status));
    await vi.advanceTimersByTimeAsync(2000);
    expect(v.text()).toContain(message);
  }
  call.mockRejectedValueOnce(new Error());
  await refresh.trigger("click");
  await flushPromises();
  expect(v.text()).toContain("原因未知");
  await v.get("[data-monitor-stop]").trigger("click");
  expect(v.text()).not.toContain("EventLog");
  v.unmount();
});

it("reports an interrupted sample and never shows another generation", async () => {
  const v = mount(LocalMonitor);
  call.mockResolvedValueOnce(9).mockResolvedValueOnce([sample(10)]);
  await v.get("[data-monitor-start]").trigger("click");
  await flushPromises();
  expect(call).toHaveBeenLastCalledWith("stop_local", { generation: 9 });
  expect(v.text()).toContain("采样中断");
  expect(v.find(".stats").exists()).toBe(false);
  v.unmount();
});

it("cancels clearing history with Escape without sending a command", async () => {
  const v = mount(LocalMonitor);
  await v.get(".archive button:last-child").trigger("click");
  await v.get(".archive .outline").trigger("keydown", { key: "Escape" });
  expect(v.find(".archive .primary").exists()).toBe(false);
  expect(call).not.toHaveBeenCalled();
  v.unmount();
});

it.each([true, false])("reports history outcome beside its controls (success=%s)", async ok => {
  const v = mount(LocalMonitor);
  await flushPromises();
  await v.get(".archive button:last-child").trigger("click");
  if (!ok) call.mockRejectedValueOnce("timeout");
  await v.get(".archive .primary").trigger("click");
  await flushPromises();
  const role = ok ? "status" : "alert";
  expect(v.get(".history-feedback [role=" + role + "]").text()).toContain(ok ? "已清除" : "尚未确认");
  expect(v.get(".history-feedback + .archive [data-review]").text()).toContain("查看");
  expect(call.mock.calls.filter(([op]) => op === "clear_monitor_history")).toHaveLength(1);
  v.unmount();
});
