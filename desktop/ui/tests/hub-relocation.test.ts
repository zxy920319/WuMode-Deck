// @vitest-environment jsdom
import { mount, flushPromises } from "@vue/test-utils";
import { afterEach, expect, it, vi } from "vitest";
import HubRelocation from "../src/HubRelocation.vue";
import DeviceConnections from "../src/DeviceConnections.vue";
const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke, Channel: class {} }));
const route = {
  key:"route", label:"Demo", checked:1710000000, previous:null,
  project:{origin:"https://old.invalid",project_id:"project",workspace_id:"workspace",device_id:"device"}
};
const target="https://new.invalid";
afterEach(()=>invoke.mockReset());
async function open(){
  const view=mount(HubRelocation,{props:{disabled:false}});
  invoke.mockResolvedValueOnce([route]);
  await view.get("button").trigger("click");
  await flushPromises();
  return view;
}
it("keeps the recovery entry available while offline",async()=>{
  const view=mount(DeviceConnections,{props:{offline:true}});
  expect(view.getComponent(HubRelocation).get("button").attributes("disabled")).toBeUndefined();
  view.unmount();
});
it("invalidates preview on edit and never submits a cancelled move",async()=>{
  const view=await open();
  const button=(s:string)=>view.findAll("button").find(b=>b.text().includes(s))!;
  for(const cancel of [true,false]){
    await view.get("input").setValue(target);
    invoke.mockResolvedValueOnce({origin:route.project.origin,target,hub:"verified",remembered:true,products:{memory:"unauthorized",cli:"verified_preview"}});
    await button("测试并预览").trigger("click");
    await flushPromises();
    expect(view.text()).toContain("可信身份已匹配");
    expect(view.text()).toContain("授权已失效");
    if(cancel)await button("放弃预览").trigger("click");
    else await view.get("input").setValue("https://other.invalid");
    expect(button("确认换址")).toBeUndefined();
  }
  expect(invoke.mock.calls.slice(1).every(([,args])=>args.request.action.kind==="preview")).toBe(true);
  view.unmount();
});
it("separates the receipt and permission from the CLI result",async()=>{
  const view=await open();
  const button=(s:string)=>view.findAll("button").find(b=>b.text().includes(s))!;
  await view.get("input").setValue(target);
  invoke.mockResolvedValueOnce({target,hub:"verified",remembered:true});
  await button("测试并预览").trigger("click");
  await flushPromises();
  invoke.mockResolvedValueOnce({origin:target,hub:"verified",remembered:true,project:"verified",products:{cli:"applied"}})
    .mockResolvedValueOnce([{...route,key:"new",previous:route.project.origin,project:{...route.project,origin:target}}])
    .mockResolvedValueOnce({receiver:"inactive",permission:"not_configured"});
  await button("确认换址").trigger("click");
  await flushPromises();
  expect(invoke.mock.calls[2][1].request).toEqual({kind:"run",key:"route",action:{kind:"apply",target}});
  expect(view.text()).toContain("已换址");
  expect(view.text()).toContain("授权已失效");
  expect(view.text()).toContain("未配置");
  expect(view.text()).not.toContain("已登记");
  expect(view.emitted("refresh")).toHaveLength(1);
  view.unmount();
});

it("checks Vault independently without overwriting receiver and project results",async()=>{
  const view=mount(HubRelocation,{props:{disabled:false}});
  const moved={...route,previous:"https://original.invalid"};
  invoke.mockResolvedValueOnce([moved]);
  await view.get("button").trigger("click");
  await flushPromises();
  const tap=async(s:string)=>{
    await view.findAll("button").find(b=>b.text().includes(s))!.trigger("click");
    await flushPromises();
  };
  invoke.mockResolvedValueOnce({origin:route.project.origin,hub:"verified",project:"verified",remembered:true})
    .mockResolvedValueOnce([moved])
    .mockResolvedValueOnce({receiver:"registered",permission:"not_configured"});
  await tap("重新核对连接");
  expect(view.text()).toContain("已登记");
  for (const [kind,label,state,text] of [
    ["vault_check","只读核对保险库","verified_preview","原授权可用"],
    ["vault","仅重试保险库","unauthorized","授权已失效"],
    ["vault","仅重试保险库","applied","已换址"]
  ]) {
    invoke.mockClear();
    invoke.mockResolvedValueOnce({origin:route.project.origin,hub:"verified",remembered:true,products:{vault:state}});
    await tap(label);
    expect(invoke).toHaveBeenCalledExactlyOnceWith("hub_relocation",{request:{kind:"run",key:route.key,action:{kind}}});
    expect(view.text()).toContain(text);
    expect(view.text()).toContain("已登记");
    expect(view.text()).toContain("项目连接");
  }
  expect(view.emitted("refresh")).toHaveLength(1);
  view.unmount();
});
