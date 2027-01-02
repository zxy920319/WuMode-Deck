// Run after npm run build. A fresh Playwright context, no app origin or live IPC.
const {chromium}=require("playwright-core");
const {readFileSync}=require("node:fs");
const {join}=require("node:path");
const assert=require("node:assert/strict");
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROMIUM_PATH||undefined,headless:true});
 const errors=[];
 try{
 for(const lang of ["zh-CN","en-US"]) for(const [width,height] of [[840,570],[1140,760],[1280,800]]){
  const ctx=await browser.newContext({locale:lang,viewport:{width,height},reducedMotion:"reduce"});
  await ctx.route("**/*",route=>{
   const url=new URL(route.request().url());
   if(url.origin!=="https://fixture.invalid"||!/^\/(assets\/[\w.-]+)?$/.test(url.pathname)) return route.abort();
   const file=url.pathname==="/"?"index.html":url.pathname;
   return route.fulfill({body:readFileSync(join(__dirname,"../dist",file)),contentType:file.endsWith("html")?"text/html;charset=utf-8":file.endsWith("css")?"text/css":"text/javascript"});
  });
  const main=await ctx.newPage(), ws=await ctx.newPage();
  for(const p of [main,ws]){
   p.setDefaultTimeout(3800);
   p.on("pageerror",err=>errors.push(err.message));
   await p.addInitScript(({lang,label})=>{
    localStorage.setItem("wumode.deck.language",lang);
    localStorage.setItem("wumode.deck.grouped","1");
    window.calls=[];
    window.__TAURI_INTERNALS__={metadata:{currentWindow:{label},currentWebview:{label}},invoke:async(op,args={})=>{
     window.calls.push([op,args]);
     if(op==="project_index" && args.action.kind==="home")return {items:[],tasks:[],choices:[]};
     if(op==="project_index" && args.action.kind==="list")return {items:[],choices:[],page:null};
     if(op==="deck_pairing")return false;
     if(op==="snapshot")return {sequence:1,busy:false,ready:true,paused:false,failure:false,progress:null};
     if(op==="workspace_read")return {scope:"isolated",fetchedAt:Date.now()/1000,items:[],events:[],decisions:[]};
     if(op==="workspace_layout")return {revision:0,panels:["journal","decisions","sessions","trees","pulls"].map(id=>({id,hidden:false,wide:false}))};
     if(op==="list_disks")return [{letter:"D",token:"D",total:2**40,free:2**39,mft:true}];
     if(op==="access_status")return {sequence:1};
     if(op==="cleanup_records")return {rules:[],holds:[],operations:[]};
     if(op==="model_settings_read")return {revision:1,preference:null,invalid:false};
     if(["scans","scan_choices","ai_catalog","results","recent_tasks","development_history"].includes(op))return [];
     if(op==="deck_destination")return window.destination??null;
     if(["worktree_manager","assistant_connection","set_deck_language","deck_main"].includes(op))return null;
     throw Error("Unavailable: "+op);
    }};
   },{lang,label:p===ws?"worktrees":"main"});
  }
  await main.goto("https://fixture.invalid/");
  await main.waitForSelector("[data-start=newTask]");
  const ready=await main.evaluate(()=>Math.round(performance.now()));
  assert.equal(await main.locator("[data-start]").count(),3);
  for(const id of ["home","inbox","saved-folders","local-projects","workspace","tasks","sessions","usage","workspace-overview","monitor","processes","files","history","cleanup","report","tools","library","device"])
   assert(await main.locator("[data-"+id+"]").first().isVisible(),id);
  const rail=main.locator(".rail-pages");
  const checkRail=async()=>{
    assert(await rail.evaluate(el=>{
      const buttons=[...el.querySelectorAll("button")];
      return el.scrollWidth<=el.clientWidth+1 && buttons.every((b,i)=>
        b.clientWidth>=el.clientWidth-1 && (!i||b.offsetTop>=buttons[i-1].offsetTop+buttons[i-1].offsetHeight));
    }),lang+" rail must stack without horizontal scrolling at "+width);
  };
  await checkRail();
  const position=()=>main.locator("#deck-navigation > :is(.brand,button,.sep)").evaluateAll(nodes=>nodes.map(n=>n.getBoundingClientRect().top));
  const top=await position();
  assert(await rail.evaluate(el=>el.scrollHeight>el.clientHeight && getComputedStyle(el).scrollbarWidth==="none"));
  if(process.env.DECK_CAPTURE)await main.screenshot({path:join(process.env.DECK_CAPTURE,lang+width+".png")});
  await rail.hover();
  await main.mouse.wheel(0,1200);
  await main.waitForFunction(()=>document.querySelector(".rail-pages").scrollTop>0);
  assert.deepEqual(await position(),top);
  await rail.locator("button").last().focus();
  assert(await rail.locator("button").last().evaluate(b=>b.getBoundingClientRect().bottom<=b.closest(".rail-pages").getBoundingClientRect().bottom+1));
  assert.deepEqual(await position(),top);
  await main.locator("#deck-navigation [data-all]").focus();
  await main.keyboard.press("Tab");
  assert(await rail.locator("[data-files]:focus").count());
  assert.deepEqual(await position(),top);
  assert.equal(await main.locator("body").evaluate(b=>b.scrollWidth>innerWidth),false);
  await main.locator("[data-home]").focus();
  await main.keyboard.press("Control+k");
  const input=main.locator(".feature-search input");
  await input.waitFor();
  const sensitive=()=>main.evaluate(()=>window.calls.filter(([op,a])=>/pair_hub|hub_projects|token_meter|confirm_commit|run_task|start_task|cleanup_hold|start_scan|tool_usage|model_test/.test(op)||a.refresh===true));
  const before=await sensitive();
  assert.equal(await main.locator("[data-result=terminal],[data-result=budget]").count(),0);
  for(const [zh,en,key] of [["余额","balance","quota"],["AI 花了多少钱","AI cost","usage"],["GGUF","GGUF","library"],["显存不够","low vram","monitor"],["自动删除","auto delete","policies"],["恢复文件","restore files","restore"],["AI 一直重复","AI repeats","repeat"],["缺少模型","missing model","workflow"]]){
   await input.fill(lang==="zh-CN"?zh:en);
   await main.waitForSelector("[data-result="+key+"][aria-selected=true]");
  }
  const labels=await main.locator("#deck-navigation :is([data-home],[data-all],.rail-pages button)").allTextContents();
  const targets=["home","all","files","savedFolders","projects","scanHistory","cleanup","protection","report","monitor","processes","tools","library","inbox","trees","tasks","sessions","usage","overview"];
  assert.equal(labels.length,targets.length);
  for(const [i,label] of labels.entries()){
    await input.fill(label.trim());
    const match=await main.locator("[data-result][aria-selected=true]").evaluateAll(rows=>rows[0]?.dataset.result);
    if(match!==targets[i])errors.push([label,match,targets[i]]);
  }
  await input.fill("");
  await input.press("ArrowDown");
  await main.waitForSelector("#result-scan[aria-selected=true]");
  await input.press("Escape");
  assert(await main.locator("[data-home]:focus").count());
  assert.deepEqual(await sensitive(),before);
  await main.keyboard.press("Control+k");
  await input.fill("AGY quota");
  await input.press("Enter");
  await main.waitForSelector('[data-ux="quota"]:focus');
  assert.equal(await main.evaluate(()=>window.calls.some(([op])=>op==="agy_usage")),false);
  await main.keyboard.press("Escape");
  await main.waitForSelector(".wu-settings",{state:"hidden"});
  await main.locator("[data-start=newTask]").click();
  await main.waitForSelector(".dk-dialog[open] .dk-field");
  await main.keyboard.press("Escape");
  await main.locator("[data-discovery-home] .more .inline button").first().click();
  await main.waitForSelector(".dk-dialog[open]");
  await main.keyboard.press("Escape");
  await main.locator("[data-start=scan]").click();
  await main.waitForSelector("[data-storage-center][open][data-page=scan]");
  await main.keyboard.press("Control+k");
  await input.fill("restore files");
  await input.press("Enter");
  await main.waitForSelector("[data-storage-center][open][data-page=restore]");
  await main.keyboard.press("Control+k");
  await input.fill("GGUF");
  await input.press("Enter");
  await main.waitForSelector(".library-page .library");
  await main.locator("[data-monitor]").click();
  await main.waitForSelector("[data-monitor-start]");
  await main.keyboard.press("Alt+Home");
  await main.waitForSelector("dialog[open][aria-labelledby=desk-title]");
  await main.keyboard.press("Escape");
  await main.locator("[data-workspace]").click();
  const route=await main.evaluate(()=>window.calls.filter(([op,a])=>op==="worktree_manager"&&a.action==="overview").at(-1)?.[1]);
  assert.equal(JSON.parse(route.values[0]).page,"trees");
  await ws.goto("https://fixture.invalid/?overview");
  await ws.waitForSelector(".ws-tabs");
  await ws.evaluate(detail=>window.dispatchEvent(new CustomEvent("deck-go",{detail})), JSON.parse(route.values[0]));
  await ws.waitForSelector(".ws-detail");
  // Reuse the workspace window. The overview command has an empty payload.
  for(const [key,target,selector] of [
    ["sessions","sessions",".ws-tabs button:nth-child(4)[aria-pressed=true]"],
    ["usage","usage",".token-meter"],
    ["workspace-overview","overview",".ws-tabs button:first-child[aria-pressed=true]"],
  ]){
    const count=await main.evaluate(()=>window.calls.length);
    await rail.locator("[data-"+key+"]").click();
    const values=await main.evaluate(i=>window.calls.slice(i).find(([op,a])=>op==="worktree_manager"&&a.action==="overview")?.[1].values,count);
    assert.deepEqual(values.length,target==="overview"?0:1);
    if(values.length)assert.equal(JSON.parse(values[0]).page,target);
    await ws.evaluate(values=>{
      window.destination=values.length?JSON.parse(values[0]):null;
      window.dispatchEvent(new Event("wumode-overview"));
    },values);
    await ws.waitForSelector(selector);
  }
  await ws.keyboard.press("Control+k");
  await ws.locator(".feature-search input").fill("restore files");
  await ws.keyboard.press("Enter");
  await ws.waitForFunction(()=>window.calls.some(([op,a])=>op==="deck_main"&&a.target.page==="restore"));
  assert.deepEqual(await sensitive(),[]);
  const open=async(key,selector)=>{
    const button=main.locator(".desk > nav "+key).first();
    await button.focus();
    await button.press("Enter");
    await main.waitForSelector(selector);
    assert.equal(await main.locator(".desk > nav [aria-current=page]").count(),1,key);
    assert.equal(await button.getAttribute("aria-current"),"page",key);
  };
  const draft=main.locator("[data-projects] input").first();
  await open("[data-local-projects]","[data-projects][open] summary:focus");
  await draft.fill("Keep this draft");
  await open("[data-home]","[data-start=newTask]");
  await open("[data-local-projects]","[data-projects][open] summary:focus");
  assert.equal(await draft.inputValue(),"Keep this draft");
  for(const [key,selector] of [
    ["[data-tasks]","[data-local-task]"],
    ["[data-processes]","[data-read-processes]"],
    ["[data-files]",".disk-scan"],
    ["[data-history]",".inventory-view:not(.clean-view) h1:visible"],
    ["[data-cleanup]",".clean-view [data-ux=restore]:visible"],
    [".inv-protection","[data-rules-title]"],
    ["[data-report]","[data-patrol-title]:visible"],
    ["[data-tools]",".settings-tabs button:nth-child(2)[aria-pressed=true]"],
    ["[data-library]",".library-page .library"],
    ["[data-device]",".settings-tabs button:nth-child(3)[aria-pressed=true]"],
    ["[data-access]",".settings-tabs button:first-child[aria-pressed=true]"],
  ])await open(key,selector);
  await main.locator(".settings-tabs button:nth-child(2)").click();
  await rail.locator("[data-tools][aria-current=page]").waitFor();
  await rail.locator("[data-inbox]").click();
  await main.waitForSelector("dialog[open][aria-labelledby=desk-title]");
  await main.keyboard.press("Escape");
  await open("[data-home]","[data-start=newTask]");
  assert.deepEqual(await main.evaluate(()=>window.calls.filter(([op,a])=>op==="project_index"&&!["list","home"].includes(a.action.kind))),[]);
  for(const p of [main,ws]){
   await p.evaluate(()=>document.documentElement.style.zoom="125%");
   if(p===main){
     await checkRail();
     await open("[data-library]",".library-page .library");
     assert(await rail.locator("[data-library]").evaluate(b=>
       b.getBoundingClientRect().bottom<=b.closest("nav").getBoundingClientRect().bottom+1));
     if(process.env.DECK_CAPTURE && width===840)await main.screenshot({path:join(process.env.DECK_CAPTURE,lang+"-zoom-library.png")});
   }
   await p.keyboard.press("Control+k");
   await p.waitForSelector(".feature-search input:focus");
   assert(await p.locator(".finder[open]").evaluate(d=>d.scrollWidth<=d.clientWidth+1));
   await p.keyboard.press("Escape");
  }
  assert.deepEqual(await sensitive(),[]);
  assert.deepEqual(errors,[]);
  console.log(lang,width+"×"+height,"first actions",ready+" ms","keyboard, local tasks, registration, scan, restore, dual window routes OK");
  await ctx.close();
 }
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
