// @vitest-environment jsdom
import {it,expect,vi} from "vitest";
import {createPinia,setActivePinia} from "pinia";
import {mount} from "@vue/test-utils";
import {nextTick} from "vue";
import {useInventory} from "../src/inventory";
import FollowUps from "../src/FollowUps.vue";
import {useDevelopment} from "../src/development";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));

it("retains the selected notice, uses the queue identity and removes remote rows on disconnect",async()=>{
  setActivePinia(createPinia());
  const s=useInventory(),dev=useDevelopment();
  s.lastSnapshotAt=Date.now(); s.state.sequence=1; s.state.failure=false;
  s.state.batch=["a","a"].map(request=>({request,card:{request,ticket:"WI-1",phase:"review"}})) as any;
  dev.checkedAt=Date.now();
  dev.rows=[{request:"a",phase:"needs_input",turn:1,ticket:"WI-1"}];
  s.state.capacity_notice="C: warning";
  s.history=[{id:2,status:"partial"}] as any;
  const v=mount(FollowUps,{props:{online:true},attachTo:document.body});
  await v.get("summary").trigger("click");
  expect(v.findAll("button")).toHaveLength(2);
  expect(v.text()).toContain("核对漏扫范围");
  await v.get("select").setValue("Hub");
  const button=v.get("button");
  button.element.focus();
  await button.trigger("click");
  expect(v.emitted("open")![0][0]).toMatchObject({request:"a",proposal:true});
  expect(v.get("button").attributes("aria-pressed")).toBe("true");
  expect(document.activeElement).toBe(button.element);
  expect(v.findAll("button")).toHaveLength(1);
  await v.setProps({online:false});
  expect(v.text()).not.toContain("WI-1");
  await v.get("select").setValue("local");
  s.history=[{id:3,status:"complete"}] as any;
  await nextTick();
  expect(v.text()).toContain("查看剩余空间和候选");
  v.unmount();
});
