// @vitest-environment jsdom
import { mount,flushPromises } from "@vue/test-utils";
import {it,expect,vi} from "vitest";
import RunExpectations from "../src/RunExpectations.vue";
import RepeatReview from "../src/RepeatReview.vue";
const invoke=vi.hoisted(()=>vi.fn());
vi.mock("@tauri-apps/api/core",()=>({invoke}));
it("saves only by explicit scope, drops stale requirements and never sends an instruction",async()=>{
 const run={request:"a",execution:"b",turn:1};
 const rules={snapshot:"v",conflict:true,rules:{full:true,clauses:[]},levels:[{level:"session",revision:2,choices:{}}],effective:{test:{value:"full",source:"required",revision:"v"}}};
 invoke.mockResolvedValueOnce(rules).mockRejectedValueOnce(Error());
 const w=mount(RunExpectations,{props:{run}});
 expect(invoke).not.toHaveBeenCalled();await w.get("button").trigger("click");await flushPromises();
 expect(w.text()).toContain("强制全测");await w.get("select").setValue("session");
 await w.findAll("select")[1].setValue("local");
 expect(invoke).toHaveBeenCalledTimes(1);await w.findAll("button").at(-1)!.trigger("click");await flushPromises();
 expect(invoke.mock.calls.at(-1)?.[1].request).toEqual({...run,snapshot:"v",action:"set_expectations",revision:2,confirm:true,level:"session",choices:{test:"local"}});
 expect(w.text()).not.toContain("强制全测");w.unmount();
 const r=mount(RepeatReview,{props:{restricted:true,review:{turns:1,testTurns:1,tokens:10,sequences:[{events:[],kind:"full",sameError:false,recovered:false,failures:0,afterChange:true}]}}});
 expect(r.get("option[value=local]").attributes("disabled")).toBeDefined();
 await r.get("select").setValue("local");expect(r.text()).not.toContain("可先运行");r.unmount();
});
