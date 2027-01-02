import {expect, it} from "vitest";
import {features, lookup, match, independent, byLocale} from "../src/catalogue";
import {matches} from "../src/functionSearch";
import {featurePage} from "../src/deckNavigation";

const all = {hub:true, configuration:true, terminal:true, budget:true};
const examples = {
      "管理 AI 工具": "tools",
      "配置 AI 工具": "tools",
      查看资源: "monitor",
      查看电脑资源: "monitor",
      文件盘点: "files",
      用量与预算: "usage",
      设备连接: "device",
      空间管理: "trees",
      检查更新: "update",
      重复文件: "dupes",
      Docker: "docker",
      显存不足: "monitor",
      显存不够: "monitor",
      余额: "quota",
      模型库: "library",
      恢复文件: "restore",
      工作区总览: "overview",
      PR: "pulls",
      自动删除: "policies",
      我想找重复文件: "dupes",
      怎么查显存不足: "monitor",
      Ollama: "resident",
      新建本机任务: "newTask",
      登记项目: "register",
      自定义布局: "layout",
      工作台: "home",
      全部功能: "all",
      这台电脑: "device",
    };

it("resolves all discovery examples and titles and never leaks revoked routes",()=>{
  expect(Object.keys(examples)).toHaveLength(28);
  for(const [term,id] of Object.entries(examples)){
    expect(matches(term,false,independent)[0]?.page,term).toBe(featurePage(id));
  }
  for(const en of [true,false]) for(const f of byLocale(en)){
    expect(matches(f.title,en,all)[0]?.page,f.title).toBe(featurePage(f.id));
    if(f.kind==="H" || f.kind==="B"){
      for(const q of f.aliases){
        expect(matches(q,en,independent).map(r=>r.page)).not.toContain(featurePage(f.id));
      }
    }
  }
  expect(matches("zz-nonexistent-09877",false,all)).toEqual([]);
  expect(matches("Ｐ．Ｒ！",false,all).map(r=>r.page)).toEqual(["pulls"]);
  expect(matches("GPU",true,independent)[0].page).toBe("monitor");
});

it("ranks a question above a matching hint or split phrase and breaks ties in catalogue order",()=>{
  const row={...features[0],title:"系统监控中心",aliases:["显存不足","GPU monitor"],hint:"怎么查显存不足，查看资源占用"};
  const scores = {"系统监控中心":100,"显存不足":90,"GPU":80,"系统监控":70,"监控":60,"怎么查显存不足":55,"资源":40,"监控 不足":30};
  for(const [q,score] of Object.entries(scores))expect(match(q,row),q).toBe(score);
  const next={...row,id:"second"};
  expect(lookup("监控",[row,next,row]).map(f=>f.id)).toEqual([row.id,next.id]);
});
