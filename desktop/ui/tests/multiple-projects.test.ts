// @vitest-environment jsdom
import { mount, flushPromises } from "@vue/test-utils";
import { expect, it, vi } from "vitest";
import DeviceConnections from "../src/DeviceConnections.vue";
const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke, Channel: class {} }));
const projects = ["spring","autumn"].map(project_id => ({
  workspace_id: "one", device_id: "device", project_id, origin: "https://demo.invalid",
  name: project_id, business_access: true, access_pending: false, use_device_flag: true,
}));
it("checks the browsed project's published source without selecting a default or binding a checkout", async () => {
  invoke.mockImplementation(async (op, args) => {
    if (op === "hub_projects" && args.request.kind === "list") return {
      revision: 7, projects: [...projects, { ...projects[0], device_id: "another" }], selected: null,
    };
    if (op === "assistant_connection") return { projects: 2, connected: true };
    if (op === "project_browser") return {
      state: "ready", projects: ["spring","autumn"], receiver: true,
      summary: { project_id:args.query.project, name:args.query.project, repository:null },
    };
    if (op === "deck_project_brief") return {
      project_id: args.project, goal: "spring outcome", instruction_revision: 3, gaps: [],
      guidance:{ status:"available", rules:[], sources:[] },
    };
    throw Error(op);
  });
  const v=mount(DeviceConnections,{ props:{check:"verified"},attachTo:document.body });
  const click=async (label:string) => {
    const b=v.findAll("button").find(b=>b.text().trim()===label);
    expect(b,label).toBeDefined();
    await b!.trigger("click"); await flushPromises();
  };
  try {
    await flushPromises();
    await click("spring");
    expect(v.text()).toContain("无需选择目录");
    await click("核对项目依据");
    expect(invoke).toHaveBeenCalledWith("deck_project_brief", {
      project: "spring", ticket: null, browse: { revision: 7, index: 0 },
    });
    expect(v.text()).toContain("spring outcome");
    expect(v.text()).toContain("Instructions · 3");
    await click("autumn");
    expect(v.text()).not.toContain("spring outcome");
    expect(invoke.mock.calls.filter(([op])=>op==="deck_project_brief")).toHaveLength(1);
    expect(invoke.mock.calls.filter(([op])=>op==="hub_projects").every(([,args])=>args.request.kind==="list")).toBe(true);
  } finally { v.unmount(); }
});
