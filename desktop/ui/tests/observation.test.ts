// @vitest-environment jsdom
import {it,expect,vi} from "vitest";
import {mount} from "@vue/test-utils";
import Settings from "../src/ObservationSettings.vue";
const folder={label:"E:/fixture",id:Array(16).fill(2)};
const props={choices:[folder,{label:null}],legacy:false,blocked:false};
it("previews the complete scope, saves only selected IDs and stops when cleared",async()=>{
  const v=mount(Settings,{props});
  const dialog=v.get("dialog").element;
  dialog.showModal=vi.fn();
  dialog.close=vi.fn();
  expect(v.get("[data-review-observation]").attributes("disabled")).toBeDefined();
  await v.get("input").setValue(true);
  await v.findAll("select")[0].setValue("7");
  await v.findAll("select")[3].setValue("5");
  await v.get("[data-review-observation]").trigger("click");
  expect(dialog.textContent).toContain(folder.label);
  await v.get("dialog button").trigger("click");
  expect(v.emitted("apply")).toBeUndefined();
  await v.get("[data-save-observation]").trigger("click");
  const config={roots:[{id:folder.id,threshold:5}],days:7,idle:5};
  expect(v.emitted("apply")?.[0]).toEqual([{kind:"observe",duration:30,...config}]);
  await v.setProps({current:{...config,since:0,expires:30*86400}});
  await v.get("input").setValue(false);
  await v.get("[data-review-observation]").trigger("click");
  await v.get("[data-save-observation]").trigger("click");
  expect(v.emitted("apply")?.[1]).toEqual([{kind:"unobserve"}]);
  v.unmount();
});
