// Run after npm run build. A fresh Playwright context, no app origin or live IPC.
const {chromium}=require("playwright-core");
const {readFileSync}=require("node:fs");
const {join}=require("node:path");
const assert=require("node:assert/strict");
const {mkdirSync,writeFileSync}=require("node:fs");
const capture=process.env.DECK_CAPTURE;
if(capture)mkdirSync(capture,{recursive:true});
const aliases={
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
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROMIUM_PATH||undefined,headless:true});
 const errors=[],results=[];
 const shot=async(p,id)=>{if(capture)await p.screenshot({path:join(capture,id+".png")})};
 let page;
 try{
 const lang="zh-CN";
 const make=async(scene,width=1140,height=760)=>{
 const ctx=await browser.newContext({locale:lang,viewport:{width,height},reducedMotion:"reduce"});
  await ctx.route("**/*",route=>{
   const url=new URL(route.request().url());
   if(url.origin!=="https://fixture.invalid"||!/^\/(assets\/[\w.-]+)?$/.test(url.pathname)) return route.abort();
   const file=url.pathname==="/"?"index.html":url.pathname;
   return route.fulfill({body:readFileSync(join(__dirname,"../dist",file)),contentType:file.endsWith("html")?"text/html;charset=utf-8":file.endsWith("css")?"text/css":"text/javascript"});
  });
  const ws=await ctx.newPage(), main=await ctx.newPage();
  for(const p of [main,ws]){
   p.setDefaultTimeout(3800);
   p.on("pageerror",err=>errors.push(err.message));
   await p.addInitScript(({lang,label,scene})=>{
    localStorage.setItem("wumode.deck.language",lang);
    window.calls=[];
    const local=scene!=="首次使用",hub=scene==="已连接 Hub";
    const projects=["Atlas 客户端","Orion 设计系统","文档站","本地模型服务"].map((name,i)=>({name,location:"D:\\Projects\\"+["atlas-desktop","orion-ui","docs-site","model-server"][i],id:Array(16).fill(i+1),root:Array(16).fill(i+1),archived:false}));
    const tasks=projects.map((p,i)=>({repo:p.location,path:p.location+"-copy",branch:["fix/offline-sync","feat/controls","main","dev"][i],title:["修复离线缓存同步","检查组件键盘焦点","更新 Windows 安装指南","梳理推理服务日志"][i],updated:Date.now()-(i+1)*720000,phase:i?"completed":"paused",codex:false,result:""}));
    const batch=projects.slice(0,2).map((p,i)=>({request:"test-"+i,card:{activity:[{at_ms:Date.now()-(i+1)*60000}],request:"test-"+i,ticket:"DEMO-"+i,revision:1,project:p.name,codex:true,phase:"review",native:true,text_task:true,execution:"example",prompt:"核对项目变更清单",preview:{device:"笔记本",proof:"synthetic",expires:Math.floor(Date.now()/1000)+3600,version:1,epoch:1}}}));

    window.__TAURI_INTERNALS__={metadata:{currentWindow:{label},currentWebview:{label}},invoke:async(op,args={})=>{
     window.calls.push([op,args]);
     if(op==="deck_pairing")return hub;
     if(op==="deck_device_summary")return hub?{workspace:"Studio",device:"Laptop",agent:"codex",workspace_access:true,pending:true}:null;
     if(op==="deck_budget_scopes")return hub&&!window.noBudget?["studio/deck"]:[];
     if(op==="project_index")return {items:local?projects:[],choices:local?[]:["sky-notes","image-studio","knowledge"].map((x,i)=>({label:"D:\\Projects\\"+x,id:Array(16).fill(i+1)})),tasks:local?tasks:[]};
     if(op==="token_meter"&&args.request.action==="list")return [];
     if(op==="snapshot")return {sequence:1,batch:hub?batch:[],busy:false,ready:true,paused:false,failure:false,progress:null};
     if(op==="workspace_read")return {scope:"isolated",fetchedAt:Date.now()/1000,items:[],events:[],decisions:[]};
     if(op==="workspace_layout")return {revision:0,panels:["journal","decisions","sessions","trees","pulls"].map(id=>({id,hidden:false,wide:false}))};
     if(op==="list_disks")return [{letter:"D",token:"D",total:2**40,free:2**39,mft:true}];
     if(op==="access_status")return {sequence:1};
     if(op==="cleanup_records")return {rules:[],holds:[],operations:[]};
     if(op==="model_settings_read")return {revision:1,preference:null,invalid:false};
     if(["scans","scan_choices","ai_catalog","results","recent_tasks","development_history"].includes(op))return [];
     if(["deck_destination","worktree_manager","assistant_connection","set_deck_language","deck_main"].includes(op))return null;
     throw Error("Unavailable: "+op);
    }};
   },{lang,scene,label:p===ws?"worktrees":"main"});
  }

  await main.goto("https://fixture.invalid/");
  await main.waitForSelector(".find-start");
  return {main,ws,ctx};
 };
 const checkOverflow=async(p,name)=>{
   const over=await p.evaluate(()=>[document.documentElement,...document.querySelectorAll(".wrap, .top, .paper, .dk-dialog-body, dialog[open], .ws-width, .catalog-list, .finder")].filter(e=>e.clientWidth&&e.scrollWidth>e.clientWidth+1).map(e=>[e.className,e.scrollWidth,e.clientWidth]));
   if(over.length)errors.push([name,over]);
 };
 const key=(p,k)=>p.keyboard.press(k);
 const open=async p=>{await key(p,"Control+k");await p.locator(".finder input").waitFor()};
 const fill=async(p,q,id)=>{
   await p.locator(".finder input").fill(q);
   if(id)assert.equal(await p.locator(".finder [role=option]").first().getAttribute("data-id"),id,q);
 };
 const find=async(p,q,id)=>{await open(p);await fill(p,q,id);await key(p,"Enter");await p.locator(".finder").waitFor({state:"detached"})};
 {
   const {main:p,ctx}=await make("首次使用",1600,900);
   const rail=p.locator(".desk > nav"), toggle=p.locator(".top .inline button");
   const focused=target=>target.evaluate(el=>document.activeElement===el);
   assert.equal(await p.locator(".discovery-main > .wrap").evaluate(el=>el.offsetWidth),1180);
   assert.deepEqual(await rail.locator("[data-home],[data-all],.rail-pages button").evaluateAll(nodes=>nodes.map(n=>n.title)),
     ["工作台","全部功能","磁盘扫描","常用目录","项目列表","扫描历史","存储与清理","系统监控","工具与模型","项目与工作区","会话与任务","AI 用量与费用"]);
   assert.deepEqual(await rail.locator("button:has(.window-icon)").evaluateAll(ns=>ns.map(n=>n.title)),["项目与工作区","AI 用量与费用"]);
   assert.match(await p.locator(".find-start").innerText(),/显存不足.*重复文件.*PR/s);
   for(const width of [1140,1061,1060,840,761]){
     await p.setViewportSize({width,height:570});
     assert.equal(await rail.evaluate(el=>el.offsetWidth),width>1060?210:177);
     await toggle.click();
     assert.equal(await rail.evaluate(el=>el.offsetWidth),72);
     assert(await rail.locator("button").evaluateAll(ns=>ns.every(n=>n.title&&n.getAttribute("aria-label"))));
     await toggle.click();
     assert.equal(await rail.locator("[aria-current=page]").count(),1);
     assert(await rail.locator("[data-home]").getAttribute("aria-current"));
   }
   for(const width of [760,672]){
     await p.setViewportSize({width,height:456});
     assert.equal(await p.locator(".discovery-main .top h1").evaluate(h=>getComputedStyle(h).fontSize),"23px");
     await p.locator(".discovery-main .top > button").click();
     await toggle.click();
     assert(!await p.locator(".extras").isVisible(),"More must close before opening the drawer");
     assert(await focused(rail.locator("[data-home]")));
     assert(await p.locator(".discovery-main").evaluate(el=>el.inert));
     await rail.locator(".device").focus();
     await p.keyboard.press("Tab");
     assert(await focused(rail.locator(".brand button")));
     await rail.locator(".brand button").click();
     assert(await focused(toggle));
     await toggle.click();
     await p.mouse.click(width-10,230);
     assert(await focused(toggle));
     await toggle.click();
     await rail.locator("[data-all]").click();
     assert(await focused(p.locator(".discovery-main .top h1")));
     await p.locator(".directory .filters button").nth(2).click();
     await toggle.click();
     await p.locator(".discovery-main").evaluate(el=>el.scrollTop=500);
     assert(await focused(rail.locator("[data-all]")));
     await rail.locator("[data-all]").click();
     assert.equal(await p.locator(".catalog-list button").count(),42);
     assert.equal(await p.locator(".discovery-main").evaluate(el=>el.scrollTop),0);
     await toggle.click();
     await p.setViewportSize({width:840,height:570});
     await p.locator(".scrim").waitFor({state:"detached"});
     await rail.locator("[data-home]").click();
   }
   await rail.locator("[data-tasks]").click();
   await p.setViewportSize({width:672,height:456});
   const alternate=p.locator(".subnav .icon").first();
   await alternate.click();
   assert(await p.locator("#app > main:visible").evaluateAll(els=>els.length>0&&els.every(el=>el.inert)));
   await key(p,"Escape");
   assert(await focused(alternate));
   assert.equal(await p.locator("#app > main:visible[inert]").count(),0);
   await ctx.close();
   console.log("Rail widths, current page, narrow overlay isolation, return focus and resize passed");
 }
 for(const [width,height] of [[1140,760],[840,570],[672,456]]){
   for(const scene of ["首次使用","本机工作","已连接 Hub"]){
    const {main:p,ctx}=await make(scene,width,height);page=p;
    await p.waitForSelector(scene==="首次使用"?".starts .row":scene==="已连接 Hub"?".queue .request":".ongoing");
    await checkOverflow(p,scene+width);
    await shot(p,scene+width);
    if(width>=840 && scene!=="本机工作"){
      await p.locator(".desk nav .device").click();
      const dlg=p.locator("dialog[open][data-ux=device]");
      await dlg.waitFor();
      await dlg.getByText(scene==="已连接 Hub"?"等待同步":"独立运行",{exact:true}).waitFor();
      assert.equal(await dlg.getByText("远程终端").count(),0);
      assert.equal(await p.evaluate(()=>window.calls.some(([op])=>["hub_projects","pair_hub","workspace_access"].includes(op))),false);
      await shot(p,"设备-"+scene+width);
      if(scene==="已连接 Hub"){
        await ctx.setOffline(true);
        await dlg.getByText("Hub 已离线",{exact:true}).waitFor();
        assert.equal(await dlg.getByText("Studio").count(),0);
        await ctx.setOffline(false);await dlg.getByText("等待同步",{exact:true}).waitFor();
      }
      await key(p,"Escape");await p.locator(".desk nav .device:focus").waitFor();
      await p.locator(".desk nav [data-access]:not(.device)").click();
      await p.locator(".wu-settings .related-list button").filter({hasText:"设备连接"}).first().click();
      await dlg.waitFor();await key(p,"Escape");
      await p.locator(".wu-settings .related-list button:focus").waitFor();
      await key(p,"Escape");await p.locator(".find-start").waitFor();
    }
    if(scene==="已连接 Hub" && width===1140){
     await p.locator("nav [data-all]").click();
     const ids=()=>p.locator(".catalog-list button").evaluateAll(nodes=>nodes.map(el=>el.dataset.id));
     await p.waitForSelector('[data-id="budget"]');
     assert.equal((await ids()).length,44);
     const denyRemoteTerminal = async () => {
       assert(!(await ids()).includes("terminal"));
       await open(p);
       await fill(p, "远程终端");
       assert.equal(await p.locator('.finder [data-id="terminal"]').count(), 0);
       await key(p, "Escape");
       await p.evaluate(() => {
         const event = new CustomEvent("deck-go", {detail: {page: "terminal"}});
         event.onOpened = () => { window.remoteOpened = true; };
         dispatchEvent(event);
       });
       const alert = p.locator(".route-alert");
       await alert.filter({hasText:"当前版本不支持远程终端，未发起会话"}).waitFor();
       assert.equal(await alert.getByRole("button", {name:"关闭提示"}).count(), 1);
       assert.equal(await p.locator("dialog[open]").count(), 0);
       assert.equal(await p.locator('[data-ux="terminal"][open]').count(), 0);
       assert(await p.evaluate(() => !window.remoteOpened &&
         !window.calls.some(([op]) => /terminal|shell_connect/.test(op))));
       await alert.getByRole("button", {name:"查看设备状态"}).press("Enter");
       await p.locator("dialog[open][data-ux=device]").waitFor();
       await alert.waitFor({state:"detached"});
       await key(p,"Escape");
       await p.locator(".desk nav .device:focus").waitFor();
       assert(await p.evaluate(() => !window.calls.some(([op]) =>
         /terminal|shell_connect|^pair_hub$|^workspace_access$/.test(op))));
     };
     await denyRemoteTerminal();
     for(const via of ["directory","search"]){
      if(via==="directory")await p.locator('.catalog-list [data-id="budget"]').click();
      else await find(p,"执行预算","budget");
      assert.equal(await p.evaluate(()=>JSON.parse(window.calls.filter(([op,a])=>op==="worktree_manager"&&a.action==="overview").at(-1)[1].values[0]).page),"budget");
      if(via==="directory")await p.locator('.catalog-list [data-id="hub"]').click();
      else await find(p,"Hub 连接配置","hub");
      await p.waitForSelector('[data-ux="hub"]');
      await key(p,"Escape");
      await p.locator("nav [data-all]").click();
     }
     await open(p);await fill(p,"执行预算","budget");
     await ctx.setOffline(true);
     await p.locator('.finder [data-id="budget"]').waitFor({state:"detached"});
     await key(p,"Escape");
     assert.equal((await ids()).length,42);
     await denyRemoteTerminal();
     await ctx.setOffline(false);
     await p.waitForSelector('.catalog-list [data-id="budget"]');
     const filters=p.locator(".directory .filters button");
     await filters.nth(4).press("Space");
     const budget=p.locator('.catalog-list [data-id="budget"]');
     await budget.focus();
     await ctx.setOffline(true);
     await budget.waitFor({state:"detached"});
     assert(await filters.nth(4).evaluate(el=>el===document.activeElement),"revoked row must return focus to selected group");
     assert.equal(await p.locator(".directory section").count(),1);
     await ctx.setOffline(false);
     await budget.waitFor();
     assert(await filters.nth(4).evaluate(el=>el===document.activeElement));
     await filters.first().press("Enter");
     const original=await ids();
     for(let group=1;group<=7;group++){
       await filters.nth(group).press("Enter");
       assert.deepEqual(await p.locator(".directory h2").allTextContents(),[await filters.nth(group).innerText()]);
       assert.equal(await p.locator('.directory .filters [aria-pressed=true]').count(),1);
       const subset=await ids();
       assert(subset.length>0);
       assert.deepEqual(subset,original.filter(id=>subset.includes(id)));
     }
     await filters.first().press("Space");
     assert.deepEqual(await ids(),original);
     await ctx.setOffline(true);
     await budget.waitFor({state:"detached"});
     await p.evaluate(()=>{window.noBudget=true});
     await ctx.setOffline(false);
     await p.locator('.catalog-list [data-id="hub"]').waitFor();
     assert.deepEqual(await ids(),original.filter(id=>id!=="budget"));
     await open(p);await fill(p,"执行预算");
     assert.equal(await p.locator('.finder [data-id="budget"]').count(),0);
     await key(p,"Escape");
     console.log("Partial access: 43 entries, no budget in directory or search");
     console.log("All seven filters, keyboard, Hub + budget navigation, revocation focus and reconnection OK");
    }
    if(scene==="首次使用"){
     const entries=p.locator(".start-row");
     assert.deepEqual(await entries.evaluateAll(nodes=>nodes.map(el=>el.dataset.start)),["monitor","scan","newTask"]);
     for(const [id,target] of [["monitor",'[data-ux="monitor"]'],["scan","[data-storage-center][open]"],["newTask","dialog[open]"]]){
       const row=p.locator('[data-start="'+id+'"]');
       assert(await row.evaluate(b=>document.getElementById(b.getAttribute("aria-describedby"))?.textContent.length>0));
       for(const action of ["Enter","Space",".symbol",".name","svg:last-child"]){
         await p.evaluate(()=>{window.calls.length=0});
         if(action==="Enter"||action==="Space")await row.press(action);
         else await row.locator(":scope > "+action).click();
         await p.locator(target).first().waitFor({timeout:3000});
         const writes=await p.evaluate(()=>window.calls.filter(([op,a])=>/start_monitor|start_inventory_folder|start_scan|run_task|local_task|approve_proposal/.test(op)||a?.action?.kind==="register"));
         assert.deepEqual(writes,[]);
         await key(p,"Escape");
         await p.locator('[data-start="'+id+'"]:focus').waitFor({timeout:3000});
       }
     }
     console.log("Starter rows, keyboard, hit targets, no writes and focus restoration",width);
     await p.locator(".find-start").focus();await open(p);
     if(width===840){
       await fill(p,"自动删除","policies");await key(p,"Enter");
       await p.waitForSelector("[data-storage-center][open]");await key(p,"Escape");
       await p.waitForSelector("[data-storage-center][open]",{state:"hidden"});
       await p.locator(".find-start").focus();await open(p);
     }
     await checkOverflow(p,"search"+width);await shot(p,"搜索"+width);
     const field = p.locator(".finder input");
     await field.fill("");
     const ime = await p.context().newCDPSession(p);
     try {
       for (const text of ["sao", "扫描", "扫描文件夹"]) {
         await ime.send("Input.imeSetComposition", {
           text, selectionStart: text.length, selectionEnd: text.length,
         });
         assert.equal(await field.inputValue(), text);
         assert.equal(await p.locator("dialog[data-storage-center][open]").count(), 0);
       }
       await ime.send("Input.insertText", {text: "扫描文件夹"});
       assert.equal(await field.inputValue(), "扫描文件夹");
       assert.equal(await field.getAttribute("aria-activedescendant"), "result-scan");
       assert.equal(await p.evaluate(() => window.calls.some(([op]) =>
         op === "start_inventory_folder")), false);
     } finally {
       await ime.detach();
     }
     for(const [q,id] of Object.entries(aliases))await fill(p,q,id);
     for(const [q,id] of Object.entries({"电脑卡":"monitor","为什么没动":"tasks","找 GGUF":"library","恢复":"restore","查额度":"quota"}))
       await fill(p,q,id);
     await fill(p,"PR","pulls");assert.equal(await p.locator(".finder [role=option]").count(),1);
     await p.locator(".finder input").evaluate(field=>{
       for(const key of ["ArrowDown","Enter","Escape"])field.dispatchEvent(new KeyboardEvent("keydown",{key,bubbles:true,cancelable:true,isComposing:true}));
     });
     assert.equal(await p.locator(".finder [aria-selected=true]").getAttribute("data-id"),"pulls");
     await fill(p,"无此功能");assert(await p.locator(".miss").isVisible());
     await p.locator("[data-clear-search]").press("Enter");
     assert.equal(await p.locator(".finder input:focus").inputValue(),"");
     assert(await p.locator(".finder [role=option]").count());
     await fill(p,"无此功能");
     await p.locator(".miss button").first().click();assert.equal(await p.locator(".finder input").inputValue(),"重复文件");
     await key(p,"Escape");assert(await p.locator(".find-start:focus").count());
     if(width===840){await p.reload();await p.waitForSelector(".starts .row")}
     await open(p);
     for(const k of ["Tab","Tab","Tab","Tab","ArrowDown","Shift+Tab","ArrowUp","ArrowDown"])await key(p,k);
     assert(await p.locator(".finder input").evaluate(el=>document.activeElement===el&&document.querySelector(".finder [aria-selected=true]")?.id===el.getAttribute("aria-activedescendant")));
     assert.equal(await p.locator(".finder [aria-selected=true]").getAttribute("data-id"),"scan");
     await key(p,"Enter");await p.waitForSelector("[data-storage-center][open]");await key(p,"Escape");
     await p.waitForSelector("[data-storage-center][open]",{state:"hidden"});
     if(width<=760){
       const opener=p.locator(".top .icon").first();
       await opener.click(); await p.waitForSelector('nav [aria-current=page]:focus');
       for(let i=0;i<15;i++)await key(p,"Tab");
       assert(await p.locator(".desk nav button:focus").count());
       await key(p,"Escape");assert(await opener.evaluate(el=>el===document.activeElement));
       await opener.click();
     }
     await p.locator("nav [data-all]").click();await p.waitForSelector(".directory");
     assert.equal(await p.locator(".catalog-list button").count(),42);
     if(width===840) {
       const ax=await p.context().newCDPSession(p);
       const tree=async()=> (await ax.send("Accessibility.getFullAXTree")).nodes;
       const buttons=(await tree()).filter(n=>n.role.value==="button"&&n.name?.value.includes("在工作区窗口打开"));
       // The tenth workspace target (execution budget) requires an authorized project.
       assert.equal(buttons.length,9,buttons.map(b=>b.name.value).join(", "));
       await open(p);await fill(p,"PR","pulls");
       const nodes=await tree();
       const combo=nodes.find(n=>n.role.value==="combobox"&&n.name.value==="搜索功能");
       const selected=nodes.find(n=>n.role.value==="option"&&n.properties?.some(prop=>prop.name==="selected"&&prop.value.value));
       assert(selected?.name.value.includes("在工作区窗口打开"));
       assert.equal(combo.properties.find(prop=>prop.name==="activedescendant")?.value.relatedNodes[0].backendDOMNodeId,selected.backendDOMNodeId);
       console.log("Accessibility tree:",buttons.length,"workspace labels, active option:",selected.name.value);
       await key(p,"Escape");await ax.detach();
     }
     await shot(p,"功能"+width);await checkOverflow(p,"directory"+width);
     await p.locator(".directory .filters button").nth(6).click();
     assert.equal(await p.locator(".catalog-list button").count(),11);
     const row=p.locator('.catalog-list button[data-id="policies"]');
     await row.focus();const pos=await p.locator(".discovery-main").evaluate(el=>el.scrollTop);
     await key(p,"Enter");await p.waitForSelector("[data-storage-center][open]");
     await key(p,"Escape");await p.waitForSelector('.catalog-list button[data-id="policies"]:focus');
     assert.equal(await p.locator(".catalog-list button").count(),11);
     assert.equal(await p.locator(".discovery-main").evaluate(el=>el.scrollTop),pos);
     await p.locator(".directory .filters button").first().click();
     if(width===840){
      await find(p,"自动删除","policies");await p.waitForSelector("[data-storage-center][open]");
      await shot(p,"规则"+width);await key(p,"Escape");
      await p.locator("nav [data-home]").click();

      await find(p,"登记项目","register");await p.waitForSelector("dialog[open]");
      await p.locator("dialog[open] .entry").first().click();
      await shot(p,"register");await key(p,"Escape");
     }
     if(width===1140){
      await find(p,"自动删除","policies");await p.waitForSelector("[data-storage-center][open]");
      await shot(p,"规则"+width);await key(p,"Escape");
     }
    }
    await ctx.close();
   }
   console.log("Scene, directory, keyboard and search",width,height);
 }
 const {main,ws,ctx}=await make("首次使用",1140,760);page=main;
 await main.locator("nav [data-all]").click();
 const labels=await main.locator(".catalog-list button").evaluateAll(rows=>rows.map(el=>[el.dataset.id,el.querySelector("strong").innerText,!!el.querySelector(".lucide-external-link")]));
 assert.equal(labels.length,42);
 for(const [id,title,external] of labels){
   for(const via of ["directory","search"]){
    await main.evaluate(()=>{window.calls.length=0});
    if(via==="directory")await main.locator('.catalog-list button[data-id="'+id+'"]').click();
    else await find(main,title,id);
    await main.evaluate(()=>new Promise(r=>setTimeout(r,25)));
    const state=await main.evaluate(()=>({
     window:window.calls.find(([op,a])=>op==="worktree_manager"&&a.action==="overview")?.[1],
     dangerous:window.calls.filter(([op,a])=>/confirm_commit|run_task|start_task|cleanup_hold|start_scan|start_inventory_folder|agy_usage|model_test|approve_proposal|start_monitor|start_local|waza_(copy|media|hub|clear|play|connect|disconnect|cache_session)/.test(op)||a.refresh===true),
     dialog:document.querySelector("dialog[open] h2,dialog[open] h1")?.innerText,
     active:[...document.querySelectorAll("main h1,dialog[open] [role=heading]")].find(el=>el.getClientRects().length)?.innerText,
     target:document.activeElement?.closest("[data-ux]")?.dataset.ux
    }));
    results.push({id,title,via,...state});
    // Opening the library reads the authorized catalog once. It must not
    // copy a submission, fetch media, start playback or refresh other data.
    assert.deepEqual(state.dangerous,id==="waza"?[["waza_list",{query:"",refresh:true}]]:[],id);
    if(external){
      assert(state.window,"Missing workspace nav "+id);
      assert.equal(state.window.values.length?JSON.parse(state.window.values[0]).page:"overview",id);
    }else{
      assert(!state.window,"Wrong window "+id);
      if(state.target)assert.equal(state.target,({external:"external-index",reviewTicket:"ticket-review"})[id]||id,"wrong focus "+id);
      if(!state.dialog&&!state.target&&(!state.active||state.active==="全部功能"))errors.push(["No visible landing",id,via]);
    }
    if(via==="directory" && !external){
      await shot(main,"target-"+id);
      if(state.dialog){
        for(const [width,height] of [[840,570],[672,456]]){
          await main.setViewportSize({width,height});
          const bounds=await main.locator("dialog[open]").last().boundingBox();
          assert(bounds&&bounds.x>=-1&&bounds.y>=-1&&bounds.x+bounds.width<=width+1&&bounds.y+bounds.height<=height+1,id+" bounds "+width);
          await checkOverflow(main,id+width);
        }
        await main.setViewportSize({width:1140,height:760});
      }
    }
    if(via==="search"){
      const prior=results[results.length-2];
      assert.deepEqual([state.dialog,state.target,state.active],[prior.dialog,prior.target,prior.active],id);
    }
    if(!external){
     await key(main,"Escape");
     if(!await main.locator(".directory").isVisible()||await main.locator("dialog[open]").count()){
       await main.reload();await main.locator("nav [data-all]").click();
     }
    }
   }
   console.log("Checked",id);
 }
 await main.reload();
 await main.locator(".find-start").waitFor();
 await main.evaluate(()=>{
   const api=window.__TAURI_INTERNALS__,original=api.invoke;
   api.invoke=(op,args)=>op==="worktree_manager"&&args.action==="overview"?Promise.reject("Simulated unavailable window"):original(op,args);
 });
 await find(main,"PR","pulls"); await main.locator(".route-alert").waitFor();
 await open(main);
 assert.equal(await main.locator('.finder [data-id="pulls"]').count(),0);
 await key(main,"Escape");
 for(const word of ["scan","monitor","scan"]){
   await find(main,word==="scan"?"扫描文件夹":"系统监控",word);
   if(word==="scan")await main.locator("[data-storage-center][open]").waitFor();
   else await main.locator("[data-monitor-start]").waitFor();
   await key(main,"Escape");
 }
 await open(main);
 assert.deepEqual(await main.locator(".finder [role=option]").evaluateAll(rows=>rows.slice(0,2).map(el=>el.dataset.id)),["scan","monitor"]);
 assert.equal(await main.locator('.finder [data-id="scan"]').count(),1);
 await key(main,"Escape");
 for(const [title,id] of [["重复文件","dupes"],["扫描历史","scanHistory"],["自动删除规则","policies"]]){
    await find(main,title,id);await main.locator("[data-storage-center][open]").waitFor();await key(main,"Escape");
    await main.locator("[data-storage-center][open]").waitFor({state:"hidden"});
 }
 await open(main);
 assert.deepEqual(await main.locator(".finder [role=option]").evaluateAll(rows=>rows.slice(0,4).map(el=>el.dataset.id)),["policies","scanHistory","dupes","scan"]);
 await key(main,"Escape");
 await main.evaluate(()=>{const el=document.createElement("button");el.id="volatile";document.body.appendChild(el);el.focus()});
 await open(main);await main.evaluate(()=>document.querySelector("#volatile").remove());
 await key(main,"Escape");
 assert(await main.evaluate(()=>document.activeElement?.matches("[data-find-feature],.priority,main h1,.subnav button")));
 await main.emulateMedia({forcedColors:"active",reducedMotion:"reduce"});
 await open(main);await key(main,"ArrowDown");await shot(main,"high-contrast");
 assert.equal(await main.locator(".finder [aria-selected=true]").count(),1);
 await key(main,"Escape");
 console.log("Composing, failed window, recent deduplication and forced colors OK");
 await ws.goto("https://fixture.invalid/?overview");
 await ws.waitForSelector(".ws-tabs");page=ws;
 for(const [width,height] of [[1140,760],[960,700],[840,570],[720,500],[576,400]]){
   await ws.setViewportSize({width,height});await checkOverflow(ws,"workspace"+width);
   await shot(ws,"空间"+width);
 }
 await ws.setViewportSize({width:840,height:570});
 await find(ws,"PR","pulls");await ws.getByText("尚未读取 GitHub",{exact:false}).first().waitFor();
 await shot(ws,"pr");
 assert.equal(await ws.evaluate(()=>window.calls.some(([op,a])=>op==="workspace_read"&&a.source==="pulls"&&a.refresh)),false);
 await key(ws,"Escape");await ws.locator(".ws-discovery-lead").first().waitFor();
 await ctx.close();
 console.log("Checked",results.length,"paths",errors);
 assert.deepEqual(errors,[]);
 }catch(e){if(page&&!page.isClosed()){console.log(await page.locator("body").innerText().then(s=>s.slice(0,480)),errors.slice(-6));await shot(page,"failure")}throw e}
 finally{if(capture)writeFileSync(join(capture,"destinations.json"),JSON.stringify({results,errors},null,2));await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
