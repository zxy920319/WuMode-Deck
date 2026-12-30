import {it,expect} from "vitest";
import {independent} from "../src/catalogue";
import {matches} from "../src/functionSearch";
it.each([
 ["电脑卡","my computer is slow","monitor"],["为什么没动","why is my task stuck","tasks"],
 ["找 GGUF","find GGUF","library"],["恢复","recover","restore"],["查额度","check quota","quota"],
 ["查看余额","balance","quota"],["AGY 额度","AGY quota","quota"],
 ["AI 花了多少钱","AI cost","usage"],["找模型","find models","library"],
 ["GGUF","GGUF","library"],["显存不够","low VRAM","monitor"],
 ["自动删除","auto delete","policies"],["恢复文件","restore files","restore"],
 ["AI 一直重复","AI repeats","repeat"],["缺少模型","missing model","workflow"]
])("finds %s without pairing",(zh,en,page)=>{
 expect(matches(zh,false,independent)[0]?.page).toBe(page);
 expect(matches(en,true,independent)[0]?.page).toBe(page);
});
it("keeps sign-in and manual lookup visible for quota questions",()=>{
 expect(matches("查额度",false,independent)[0]?.condition).toContain("需登录");
 expect(matches("check quota",true,independent)[0]?.condition).toContain("manually");
});
it("does not offer Hub-only destinations while unpaired",()=>{
 expect(matches("terminal",true,independent)).toEqual([]);
 expect(matches("terminal",true,{hub:true,terminal:true,budget:false})[0].page).toBe("terminal");
});
