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
    window.calls=[];
    window.__TAURI_INTERNALS__={metadata:{currentWindow:{label},currentWebview:{label}},invoke:async(op,args={})=>{
     window.calls.push([op,args]);
     if(op==="deck_pairing")return false;
     if(op==="project_index")return {items:[],tasks:[],choices:[]};
     if(op==="snapshot")return {sequence:1,busy:false,ready:true,paused:false,failure:false,progress:null};
     if(op==="workspace_read")return {scope:"isolated",fetchedAt:Date.now()/1000,items:[],events:[],decisions:[]};
     if(op==="workspace_layout")return {revision:0,panels:["journal","decisions","sessions","trees","pulls"].map(id=>({id,hidden:false,wide:false}))};
     if(op==="list_disks")return [{letter:"D",token:"D",total:2**40,free:2**39,mft:true}];
     if(op==="access_status")return {sequence:1};
     if(op==="cleanup_records")return {rules:[],holds:[],operations:[]};
     if(op==="doctor"){
      const q=args.query;
      if(q.action==="routes")return [];
      if(q.action==="history")return window.savedRun?[window.savedRun]:[];
      if(q.action==="check")return {operation:q.operation,state:"attention",reason:"manifest_differs"};
      if(q.action==="repair"){
       window.savedRun={run_id:q.run,state:"complete",success:1,pending:0,unverified:0,updated_at:1800000000,items:[{operation:q.operation,executor:"client",state:"verified",rollback:"none"}]};
       return window.savedRun;
      }
      if(q.action==="status"&&window.savedRun?.run_id===q.run)return window.savedRun;
      throw Error("Unexpected Doctor action");
     }
     if(op==="repair_agent"){
      const choice=args.change?.action==="codex"?"codex":"default";
      return {choice,revision:1,executor:choice==="codex"?"Codex":null,version:"0.175.0",state:choice==="codex"?"permission_required":"analysis_only"};
     }
     if(op==="model_settings_read")return {revision:1,preference:null,invalid:false};
     if(["scans","scan_choices","ai_catalog","results","recent_tasks","development_history"].includes(op))return [];
     if(["deck_destination","worktree_manager","assistant_connection","set_deck_language","deck_main"].includes(op))return null;
     throw Error("Unavailable: "+op);
    }};
   },{lang,label:p===ws?"worktrees":"main"});
  }
  await main.goto("https://fixture.invalid/");
  await main.waitForSelector("[data-start=newTask]");
  const ready=await main.evaluate(()=>Math.round(performance.now()));
  assert.equal(await main.locator("[data-start]").count(),3);
  for(const id of ["home","workspace","tasks","tools","usage","monitor","storage"])
   assert(await main.locator("[data-"+id+"]").first().isVisible(),id);
  if(process.env.DECK_CAPTURE)await main.screenshot({path:join(process.env.DECK_CAPTURE,lang+width+".png")});
  assert.equal(await main.locator("body").evaluate(b=>b.scrollWidth>innerWidth),false);
  await main.locator("[data-tools]:visible").first().click();
  await main.locator(".repair-settings summary").click();
  const doctor=main.locator(".doctor");
  await doctor.locator("button").nth(0).click();
  await doctor.getByText(/manifest_differs/).waitFor();
  assert.equal(await main.evaluate(()=>window.calls.some(([op,a])=>op==="doctor"&&a.query.action==="repair")),false);
  await doctor.locator("button").nth(1).click();
  await doctor.locator(".result").waitFor();
  const run=await doctor.locator("code").innerText();
  assert.equal(await doctor.evaluate(e=>e.scrollWidth>e.clientWidth+1),false);
  await main.locator(".repair-settings > summary").click();
  await doctor.waitFor({state:"detached"});
  await main.locator(".repair-settings > summary").click();
  await doctor.locator("summary").click();
  await doctor.locator(".record").click();
  await doctor.locator(".result").waitFor();
  assert.equal(await doctor.locator("code").innerText(),run);
  await main.locator(".repair-agent select").selectOption("codex");
  await main.locator(".repair-agent .details button").first().waitFor();
  assert.equal(await main.locator(".repair-agent").evaluate(e=>e.scrollWidth>e.clientWidth+1),false);
  assert.deepEqual(await main.evaluate(()=>window.calls.filter(([op])=>op==="repair_agent").map(([,a])=>a.change?.action||"read")),["read","read","codex"]);
  await main.keyboard.press("Escape");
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
  assert.deepEqual(route.values,[]);
  await ws.goto("https://fixture.invalid/?overview");
  await ws.waitForSelector(".ws-tabs");
  await ws.evaluate(detail=>window.dispatchEvent(new CustomEvent("deck-go",{detail})), {page:"trees"});
  await ws.waitForSelector(".ws-detail");
  await ws.keyboard.press("Control+k");
  await ws.locator(".feature-search input").fill("restore files");
  await ws.keyboard.press("Enter");
  await ws.waitForFunction(()=>window.calls.some(([op,a])=>op==="deck_main"&&a.target.page==="restore"));
  for(const p of [main,ws]){
   await p.evaluate(()=>document.documentElement.style.zoom="125%");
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
