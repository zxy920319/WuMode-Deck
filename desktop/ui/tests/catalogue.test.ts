import {describe,it,expect} from "vitest";
import {accessible,features,lookup,related,independent,byLocale} from "../src/catalogue";
import {destination,workspacePages,featureId} from "../src/deckNavigation";
const all={hub:true,budget:true,terminal:true};
describe("Discovery contract",()=>{
 it("binds every title to the right window and an existing destination",()=>{
  expect(new Set(features.map(f=>f.id)).size).toBe(45);
  for(const rows of [features,byLocale(true)]) for(const f of rows){
   const target=destination(f.id)!;
   expect(target,f.id).toBeDefined();
   expect(featureId(target.page)).toBe(f.id);
   expect(workspacePages.some(p=>p===target.page)).toBe(f.workspace);
   expect(lookup(f.title,rows)[0].id,f.title).toBe(f.id);
   for(const id of related[f.id]||[])expect(destination(id),id).toBeDefined();
  }
 });
 it('independently gates configuration, budget and remote device',()=>{
  const visible=(g:typeof all)=>features.filter(f=>f.g && accessible(f,g));
  expect(visible(independent)).toHaveLength(40);
  expect(visible(all)).toHaveLength(43);
  expect(visible({...all,hub:false})).toEqual(visible(independent));
  for (const key of ["budget","terminal"])expect(visible({...all,[key]:false}).map(f=>f.id)).toEqual(visible(all).filter(f=>f.id!==key).map(f=>f.id))
 });
 it("matches exact words and questions without short substring collisions",()=>{
  for(const q of ["pr","PR","ＰＲ"])expect(lookup(q).map(f=>f.id)).toEqual(["pulls"]);
  for(const [q,id] of Object.entries({"我想找重复文件":"dupes","怎么查显存不足":"monitor","管理 AI 工具":"tools","查看资源":"monitor","文件盘点":"scan","用量与预算":"usage","设备连接":"device","空间管理":"trees","CLI":"check","Git":"newTask","CPU":"monitor"}))expect(lookup(q)[0]?.id,q).toBe(id);
 });
});
