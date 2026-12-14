// The workspace `pf new` makes and `pf develop` serves, as an engineer works in
// it: a project made and opened in one command, a sheet changed and the
// change read in its lines, its records and its drawing before it is
// committed, questions asked about a line or a part and answered in a thread,
// and the change committed. T3 Code is stood in for by a script that keeps
// its threads in a file and answers each message.
import test, {before, after} from 'node:test';
import assert from 'node:assert/strict';
import {chromium} from 'playwright';
import {chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {execFileSync, spawn} from 'node:child_process';

const root=fileURLToPath(new URL('../../',import.meta.url));
const pf=process.env.PF_BIN || join(root,'pathfinder/target/debug/pf');
let browser, temp, project, threads, served, child;
const sheet=()=>join(project,'purge-bench/plant.star');
// The workspace and the simulated session both commit in the temporary repo.
const gitEnv={...process.env,GIT_AUTHOR_NAME:'Test',GIT_AUTHOR_EMAIL:'test@example.invalid',
  GIT_COMMITTER_NAME:'Test',GIT_COMMITTER_EMAIL:'test@example.invalid'};
const git=(...args)=>execFileSync('git',['-C',project,...args],{encoding:'utf8',env:gitEnv}).trim();

// An unregistered project rejects the first thread start. Once added,
// each thread is answered at once unless the test simulates a failure.
const T3=`#!${process.execPath}
const fs=require('fs'),store=${JSON.stringify('THREADS')};
const threads=fs.existsSync(store)?JSON.parse(fs.readFileSync(store,'utf8')):[];
const save=()=>fs.writeFileSync(store,JSON.stringify(threads));
const [what,act,...rest]=process.argv.slice(2);
const input=()=>fs.readFileSync(0,'utf8');
const bare=one=>{const {messages,...thread}=one;return thread;};
if (what==='--version') {console.log('t3 stand-in');process.exit(0);}
if (what==='project' && act==='add') {
  fs.writeFileSync(store+'.project',rest[0],{flag:'wx'});
} else if (act==='start') {
  const folder=rest.at(-2);
  if (!fs.existsSync(store+'.project')) {
    console.error("No T3 Code project matches '"+folder+"'. Pass a project id or a path inside a project.");
    process.exit(1);
  }
  if (fs.existsSync(store+'.fail')) {
    fs.unlinkSync(store+'.fail');
    console.error("Provider unavailable");
    process.exit(1);
  }
  const prompt=input(),id='mcp:thread-'+(threads.length+1);
  threads.push({threadId:id,title:rest[rest.indexOf('--title')+1],status:'completed',link:'https://t3.example/'+id,
    updatedAt:new Date().toISOString(),messages:[{role:'user',text:prompt},{role:'assistant',text:'**PR1** is set on line 18. [Design](t3-thread://v2/demo/mcp:thread-1)'}]});
  save();console.log(JSON.stringify({threadId:id}));
} else if (act==='list') console.log(JSON.stringify(threads.map(bare)));
else if (act==='show') {
  const one=threads.find(t=>t.threadId===rest[rest.length-1]);
  console.log(JSON.stringify({thread:bare(one),messages:one.messages}));
} else if (act==='send') {
  const one=threads.find(t=>t.threadId===rest[0]),text=input();
  one.messages.push({role:'user',text},{role:'assistant',text:'Done: '+text.trim()});save();
} else process.exit(2);
`;

before(async()=>{
  temp=mkdtempSync(join(tmpdir(),'pf-workspace-'));
  const bin=join(temp,'bin');mkdirSync(bin);
  threads=join(temp,'threads.json');
  writeFileSync(join(bin,'t3'),T3.replace(JSON.stringify('THREADS'),JSON.stringify(threads)));chmodSync(join(bin,'t3'),0o755);
  project=join(temp,'bench');
  const env={...gitEnv,PATH:`${bin}:${process.env.PATH}`,PF_CACHE:join(temp,'cache')};
  // One command makes the project and opens its workspace.
  child=spawn(pf,['new',project,'--no-browser','--serve','127.0.0.1:0'],{env,stdio:['ignore','ignore','pipe']});
  let log='';
  served=await new Promise((resolve,reject)=>{
    child.stderr.on('data',chunk=>{log+=chunk;const found=log.match(/serving (http:\/\/[^/]+\/)/);if(found)resolve(found[1]);});
    child.on('exit',code=>reject(new Error(`pf new exited ${code}: ${log}`)));
  });
  browser=await chromium.launch({headless:true,...(process.env.PF_BROWSER?{executablePath:process.env.PF_BROWSER}:{})});
});
after(async()=>{
  await browser?.close();child?.kill();
  if (temp) rmSync(temp,{recursive:true,force:true});
});

async function open(hash='',colorScheme='dark') {
  const page=await browser.newPage({colorScheme,viewport:{width:1600,height:950}});
  const errors=[];page.on('pageerror',e=>errors.push(e.stack));
  await page.goto(served+hash);
  page.setDefaultTimeout(30000);
  await page.locator('.switcher .state-mark[data-state]').waitFor({state:'attached'});
  return {page,errors};
}
// The viewer in the frame a key names, once it has drawn.
async function frame(page,key) {
  const handle=await page.locator(`iframe[data-frame="${key}"]`).elementHandle();
  const inside=await handle.contentFrame();
  await inside.waitForFunction(()=>document.getElementById('canvas')?.dataset.render && window.pfViewer);
  return inside;
}
const changed=(page,files)=>page.waitForFunction(n=>parseInt(document.querySelector('.diff-toggle')?.textContent||'0',10)===n,files);
const files=async page=>{
  if(!await page.locator('.file-head').isVisible())await page.locator('.diff-toggle').click();
  await page.locator('.file-head').waitFor();
};
const drawing=async page=>{
  await page.locator('.nav-item[data-env=design]').click();
  await page.locator('iframe[data-frame^="design:"]:visible').waitFor();
};
const browse=async(page,query)=>{
  await page.getByLabel('Browse designs').click();
  await page.getByLabel('Find a design').fill(query);
  await page.locator('.design-row').click();
};

test('one command makes a project, commits it, and opens its workspace on the design it names',async()=>{
  assert.equal(git('log','--format=%s').split('\n').length,1);
  assert.equal(git('status','--porcelain'),'');
  const {page,errors}=await open();
  try {
    assert.deepEqual((await page.locator('.topbar nav button').allTextContents()).map(text=>text.trim()),['Design','Library']);
    assert.equal(await page.locator('.project').textContent(),'bench');
    assert.equal(await page.locator('.session-toggle').getAttribute('aria-expanded'),'false');
    await page.locator('.switcher',{hasText:'purge-bench'}).waitFor();
    await page.waitForFunction(()=>document.querySelector('.switcher .state-mark')?.dataset.state==='ready');
    const view=await frame(page,'design:purge-bench');
    assert.equal(await view.evaluate(()=>window.pfViewer.root()),'plant');
    // One workspace switch governs the drawing, chat and library, even when hidden.
    const theme=frame=>frame.locator('html').getAttribute('data-theme');
    assert.equal(await view.locator('#theme').count(),0);
    assert.equal(await theme(page),'dark');
    await page.locator('#theme .theme-sun').waitFor();
    await page.getByLabel('Switch to light theme').click();
    await page.locator('#theme .theme-moon').waitFor();
    assert.equal(await theme(view),'light');
    // The library the project names is explored beside it.
    await page.locator('.nav-item[data-env=library]').click();
    const library=page.frameLocator('iframe[data-frame="library:parts"]');
    assert.equal(await page.locator('.session-toggle').count(),0);
    await library.locator('#library',{hasText:'parts'}).waitFor();
    assert.equal(await page.getByLabel('Select library').count(),0);
    const top=await page.locator('.topbar').boundingBox();
    assert.equal((await page.locator('iframe[data-frame="library:parts"]').boundingBox()).y,top.y+top.height);
    assert.equal(await library.locator('#theme').count(),0);
    assert.equal(await theme(library),'light');
    // When the system catches up with the override, subsequent changes still apply.
    await page.emulateMedia({colorScheme:'light'});
    await page.waitForFunction(()=>!sessionStorage.getItem('pf-theme-override'));
    await page.emulateMedia({colorScheme:'dark'});
    await page.getByLabel('Switch to light theme').waitFor();
    for(const frame of [page,view,library])assert.equal(await theme(frame),'dark');
    await drawing(page);
    assert.equal(await page.locator('.diff-toggle').count(),0);
    assert.equal(await page.locator('.session').count(),0);
    assert.equal(await page.locator('.records').count(),0);
    assert.equal(await page.locator('iframe[data-frame^="design:"]:visible').count(),1);
    await page.getByLabel('Switch to light theme').click();
    for(const frame of [page,view,library])assert.equal(await theme(frame),'light');
    await page.reload();
    await page.getByLabel('Switch to dark theme').waitFor();
    assert.equal(await theme(await frame(page,'design:purge-bench')),'light');
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});

test('a fresh workspace follows a light system and switches live in both directions',async()=>{
  const {page,errors}=await open('','light');
  try {
    const view=await frame(page,'design:purge-bench');
    for (const scheme of ['light','dark','light']) {
      await page.emulateMedia({colorScheme:scheme});
      const icon=scheme==='light'?'moon':'sun';
      await page.locator('#theme .theme-'+icon).waitFor();
      assert.equal(await page.locator('#theme svg:visible').count(),1);
      assert.equal(await view.locator('html').getAttribute('data-theme'),scheme);
    }
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});

test('a saved change shows before it is committed: the file, its lines, the records it moved, and the drawing',async()=>{
  const text=readFileSync(sheet(),'utf8');
  assert.match(text,/outlet_pressure = bar\(4\)/);
  const {page,errors}=await open();
  try {
    const live=await frame(page,'design:purge-bench');
    // Count real polls, not wall-clock delays. The graph in index.html
    // must not be fetched again until a new build is published.
    const polls=async n=>live.waitForFunction(count=>performance.getEntriesByType('resource')
      .filter(r=>r.name.endsWith('/build-status.json')).length>=count,n);
    const reads=(file='design.json')=>live.evaluate(name=>performance.getEntriesByType('resource')
      .filter(r=>r.name.endsWith('/'+name)).length,file);
    await polls(3);
    assert.equal(await reads(),0);
    assert.equal(await reads('baseline.json'),0,'an unchanged drawing needs no second copy');
    writeFileSync(sheet(),text.replace('outlet_pressure = bar(4)','outlet_pressure = bar(6)')+'h2 = Lamp("H2", a = plus, b = zero)\n');
    await changed(page,1);
    await live.waitForFunction(()=>window.pfViewer.affected().includes('plant/H2'));
    assert.equal(await page.locator('.session').count(),0);
    assert.equal(await page.locator('.records').count(),0);
    // The change is visible without opening Chat or the source diff.
    await live.locator('[data-domain-choice="electrical"]').click();
    await live.locator('#canvas g[data-instance="plant/H2"] rect.added').first().waitFor();
    await files(page);
    const row=page.locator('.file-head');
    assert.equal(await row.locator('select').inputValue(),'purge-bench/plant.star');
    assert.equal(await row.locator('.file-counts').textContent(),'+2 −1');
    // The lines, as they were and as they are.
    const added=await page.locator('tr.line.added').evaluateAll(rows=>rows.map(one=>one.textContent));
    assert(added.some(one=>one.includes('bar(6)')),added.join('\n'));
    assert(added.some(one=>one.includes('h2 = Lamp("H2"')),added.join('\n'));
    assert.deepEqual(await page.locator('tr.line mark').allTextContents(),['4','6']);
    // The records the change moved, each field as it was and as it is.
    const chat=page.locator('.session-toggle');
    const before=await chat.boundingBox();
    await chat.click();
    assert.equal(await chat.getAttribute('aria-expanded'),'true');
    assert.deepEqual(await chat.boundingBox(),before,'Chat stays above the panel it opens');
    assert.equal(await page.locator('.file-head').isVisible(),true);
    await page.locator('.records summary').click();
    await page.locator('.record',{hasText:'PR1'}).click();
    await page.locator('iframe[data-frame^="design:"]:visible').waitFor();
    const records=await page.locator('.record').evaluateAll(rows=>rows.map(one=>one.textContent.replace(/\s+/g,' ').trim()));
    assert(records.includes('+instanceH2'),records.join(' | '));
    assert(records.includes('~instancePR1'),records.join(' | '));
    const field=page.locator('.record-group',{hasText:'PR1'}).locator('.fields li').first();
    assert.equal(await field.locator('.field-name').textContent(),'attributes.outlet_pressure');
    assert.equal(await field.locator('.field-old').textContent(),'4 bar');
    assert.equal(await field.locator('.field-new').textContent(),'6 bar');
    // Picking a record selects it in the drawing, in the domain it is
    // drawn in, and marks the line it is written on.
    const review=await frame(page,'design:purge-bench');
    await review.waitForFunction(()=>document.querySelector('.identity-title')?.textContent==='PR1');
    assert.equal(await review.locator('#canvas').getAttribute('data-domains'),'fluidic');
    await files(page);
    await page.locator('tr.line[data-target][data-new="18"]').waitFor();
    // The drawing marks what the change added.
    await review.waitForFunction(()=>window.pfViewer.affected().includes('plant/H2'));
    assert.equal(await reads(),1,'one graph fetch for one saved edit');
    assert.equal(await reads('baseline.json'),1,'load the comparison once the drawing changes');
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});

test('asking about a changed line starts a thread on it, and a reply goes to the same thread',async()=>{
  const {page,errors}=await open('#changes');
  try {
    await changed(page,1);
    await files(page);
    const line=page.locator('tr.line[data-new="18"]').first();
    await line.hover();
    await line.locator('.ask-line').click();
    assert.equal(existsSync(threads+'.project'),false,'browsing does not register a T3 project');
    await page.locator('.reply textarea').fill('Why 6 bar? The solenoid valve is rated for 5.');
    await page.locator('.reply button.primary').click();
    // The thread opens beside the work, on the comment and its answer.
    await page.locator('.session .about').waitFor();
    assert.equal(await page.locator('.session .about').textContent(),'plant.star:18');
    await page.locator('.message.assistant',{hasText:'PR1 is set on line 18.'}).waitFor();
    assert.equal(await page.locator('.message.assistant a').getAttribute('href'),'t3-thread://v2/demo/mcp:thread-1');
    // The agent was told the line, as it reads now, and where the person reads it.
    assert.equal(readFileSync(threads+'.project','utf8'),project);
    const [started]=JSON.parse(readFileSync(threads,'utf8'));
    const prompt=started.messages[0].text;
    assert.match(prompt,/On `plant\.star` line 18/);
    assert.match(prompt,/outlet_pressure = bar\(6\)/);
    assert.match(prompt,/> Why 6 bar\? The solenoid valve is rated for 5\./);
    assert(prompt.includes(served),prompt);
    // A reply is the thread's next message.
    await page.locator('.reply textarea').fill('Set it back to 4 bar.');
    await page.locator('.reply button.primary').click();
    await page.locator('.message.assistant',{hasText:'Done: Set it back to 4 bar.'}).waitFor();
    assert.equal(JSON.parse(readFileSync(threads,'utf8')).length,1);
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});

test('a part comment can wait, then joins the active design session in order',async()=>{
  const {page,errors}=await open('#design');
  try {
    const view=await frame(page,'design:purge-bench');
    await view.evaluate(()=>window.pfViewer.select('instances','plant/SV1'));
    const frameBox=()=>page.locator('iframe[data-frame="design:purge-bench"]').boundingBox();
    const before=await frameBox();
    await view.locator('.identity-comment').focus();
    await page.keyboard.press('c');
    await view.locator('#composer-on',{hasText:'SV1'}).waitFor();
    await view.locator('#composer-text').fill('Is SV1 rated for 6 bar?');
    assert.equal(await page.locator('.session').count(),0);
    assert.deepEqual(await frameBox(),before);
    await view.getByText('Save for later').click();
    await page.locator('.receipt',{hasText:'Comment saved'}).waitFor();
    assert.deepEqual(await frameBox(),before);
    assert.equal(await page.locator('.session').count(),0);
    await page.locator('.session-toggle').click();
    const waiting=page.locator('.comment[data-state=open]',{hasText:'Is SV1 rated for 6 bar?'});
    await waiting.waitFor();
    await waiting.getByText('Send',{exact:true}).click();
    await page.locator('.comment[data-state=sent]',{hasText:'Is SV1 rated'}).waitFor();
    const all=JSON.parse(readFileSync(threads,'utf8'));
    assert.equal(all.length,1);
    assert.match(all[0].messages.at(-2).text,/plant\/SV1/);
    await page.locator('.session .about',{hasText:'SV1'}).click();
    await view.waitForFunction(()=>document.querySelector('.identity-title')?.textContent==='SV1');
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});

test('a popup sends to the same conversation without stealing the chat draft or duplicating a failed send',async()=>{
  const {page,errors}=await open('#design');
  try {
    const view=await frame(page,'design:purge-bench');
    await view.evaluate(()=>window.pfViewer.select('instances','plant/H2'));
    await page.locator('.session-toggle').click();
    await page.getByLabel('Message').fill('Draft about another part');
    const before=await page.locator('iframe[data-frame="design:purge-bench"]').boundingBox();
    await view.locator('.identity-comment').click();
    await view.locator('#composer-text').fill('Check the new lamp');
    await page.route('**/comments/sessions',route=>route.fulfill({status:503,json:{error:'No connection'}}),{times:1});
    await view.locator('#composer-text').press('Control+Enter');
    await view.locator('#composer-status',{hasText:'No connection'}).waitFor();
    await view.locator('#composer-start').click();
    await page.locator('.receipt',{hasText:'Sent to chat'}).waitFor();
    assert.equal(await page.getByLabel('Message').inputValue(),'Draft about another part');
    assert.deepEqual(await page.locator('iframe[data-frame="design:purge-bench"]').boundingBox(),before);
    const comments=(await (await page.request.get(served+'workspace/threads')).json()).comments;
    assert.equal(comments.filter(one=>one.text==='Check the new lamp').length,1);
    const all=JSON.parse(readFileSync(threads,'utf8'));
    assert.equal(all.length,1);
    assert.match(all[0].messages.at(-2).text,/plant\/H2/);
    await page.locator('.session-toggle').click();
    await view.locator('.identity-comment').click();
    await view.locator('#composer-text').fill('Cancel this comment');
    await view.locator('#composer-text').press('Escape');
    await view.locator('#composer-text').waitFor({state:'hidden'});
    assert.equal(await page.locator('.session').count(),0);
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});

test('a sheet that does not build says so in the browser and in the diff, and builds again when fixed',async()=>{
  const good=readFileSync(sheet(),'utf8');
  writeFileSync(sheet(),good+'broken = Lamp("H3", a = nowhere)\n');
  const {page,errors}=await open('#changes');
  try {
    await page.locator('.build-failed',{hasText:'purge-bench does not build'}).waitFor();
    assert.match(await page.locator('.build-failed pre').textContent(),/nowhere/);
    await page.locator('.nav-item[data-env=design]').click();
    await page.waitForFunction(()=>document.querySelector('.switcher .state-mark')?.dataset.state==='failed');
    writeFileSync(sheet(),good);
    await page.waitForFunction(()=>document.querySelector('.switcher .state-mark')?.dataset.state==='ready');
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});

test('approval goes to the session, and its commit updates the review baseline',async()=>{
  const {page,errors}=await open('#changes');
  try {
    await changed(page,1);
    assert.equal(await page.locator('#commit-message').count(),0);
    await page.getByRole('button',{name:'Approve & commit'}).click();
    await page.locator('.message.user',{hasText:'Approved · Commit requested'}).waitFor();
    const all=JSON.parse(readFileSync(threads,'utf8'));
    assert.equal(all.length,1);
    assert.match(all[0].messages.at(-2).text,/Commit only the reviewed changes for design purge-bench/);
    assert.match(git('status','--porcelain'),/plant.star/);
    git('commit','-am','PR1 at 6 bar, and a second lamp');
    await changed(page,0);
    assert.equal(git('status','--porcelain'),'');
    await page.locator('.base-subject',{hasText:'PR1 at 6 bar'}).waitFor();
    await page.waitForFunction(()=>!document.querySelector('.record'));
    await page.locator('.base-button').click();
    await page.locator('.base-menu button',{hasText:'A new Pathfinder project'}).click();
    await changed(page,1);
    await page.locator('.records summary').click();
    await page.locator('.record[title="plant/H2"]').waitFor();
    assert.equal(await page.locator('.approve').count(),0);
    await page.locator('.base-button').click();
    await page.locator('.base-menu button',{hasText:'the last commit'}).click();
    await changed(page,0);
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});

test('create, ask, switch and reload keep drafts, diffs and sessions scoped to the design',async()=>{
  const {page,errors}=await open();
  try {
    await page.getByLabel('Browse designs').click();
    await page.locator('.browser .primary').click();
    await page.getByLabel('Design name').fill('purge-bench');
    await page.getByText('Create design').click();
    await page.getByRole('alert').filter({hasText:'already exists'}).waitFor();
    await page.getByLabel('Design name').fill('second-rig');
    await page.getByText('Create design').click();
    await page.locator('.session-head strong',{hasText:'second-rig'}).waitFor();
    await frame(page,'design:second-rig');
    assert.equal(JSON.parse(readFileSync(join(project,'pathfinder.json'))).designs['second-rig'],'second-rig/plant.star');
    assert.equal(await page.locator('.message').count(),0);
    writeFileSync(threads+'.fail','');
    await page.getByLabel('Message').fill('Add a lamp');
    await page.getByRole('button',{name:'Start session'}).click();
    await page.getByRole('alert').filter({hasText:'Provider unavailable'}).waitFor();
    assert.equal(JSON.parse(readFileSync(threads,'utf8')).length,1,'an unrelated failure is not retried');
    const pending=page.locator('.comment[data-state=open]',{hasText:'Add a lamp'});
    await pending.getByText('Send',{exact:true}).click();
    await page.locator('.message.assistant').waitFor();
    const all=JSON.parse(readFileSync(threads,'utf8'));
    assert.equal(all.length,2);
    assert.match(all[1].messages[0].text,/second-rig\/plant.star/);
    const first=served+'workspace/threads/'+encodeURIComponent(all[0].threadId);
    assert.equal((await page.request.get(first+'/purge-bench')).status(),200);
    assert.equal((await page.request.get(served+'workspace/threads/mcp%253Athread-1/purge-bench')).status(),409);
    const wrongDesign=first+'/second-rig';
    assert.equal((await page.request.get(wrongDesign)).status(),409);
    assert.equal((await page.request.post(wrongDesign,{data:{text:'wrong design'}})).status(),409);
    await page.getByLabel('Message').fill('still typing');
    await browse(page,'purge');
    await page.locator('.session .about',{hasText:'SV1'}).waitFor();
    assert.equal(await page.getByLabel('Message').inputValue(),'');
    await files(page);
    await page.locator('.file-head select').waitFor();
    assert.deepEqual(await page.locator('.file-head option').allTextContents(),['pathfinder.json']);
    await browse(page,'second');
    await drawing(page);
    await page.locator('iframe[data-frame="design:second-rig"]:visible').waitFor();
    assert.equal(await page.locator('.records').count(),0,'a new design has no comparison strip');
    assert.equal(await page.getByLabel('Message').inputValue(),'still typing');
    await page.reload();
    await page.locator('.switcher',{hasText:'second-rig'}).waitFor();
    await page.locator('.session-toggle').click();
    await page.locator('.message.user',{hasText:'Add a lamp'}).waitFor();
    assert.equal(await page.locator('.session .about',{hasText:'SV1'}).count(),0);
    await page.getByLabel('Message').fill('Change the lamp');
    await page.locator('.reply .primary').click();
    await page.locator('.message.assistant',{hasText:'Done: Change the lamp'}).waitFor();
    await page.getByLabel('Message').fill('lgtm');
    await page.getByLabel('Message').press('Control+Enter');
    await page.locator('.message.user',{hasText:'Approved · Commit requested'}).waitFor();
    const updated=JSON.parse(readFileSync(threads,'utf8'));
    assert.equal(updated.length,2);
    assert.deepEqual(updated[0],all[0]);
    assert.match(updated[1].messages.at(-2).text,/Commit only the reviewed changes for design second-rig/);
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});

test('projects with multiple libraries switch from the top bar and remember the choice',async()=>{
  const path=join(project,'pathfinder.json');
  const manifest=JSON.parse(readFileSync(path,'utf8'));
  manifest.libraries.extra=manifest.libraries.parts;
  writeFileSync(path,JSON.stringify(manifest));
  const {page,errors}=await open('#library/parts');
  try {
    const picker=page.getByLabel('Select library');
    await picker.selectOption('extra');
    await page.locator('iframe[data-frame="library:extra"]:visible').waitFor();
    // On startup the design mounts are available before the library catalogue.
    // Keep the requested library without opening an iframe that would 404.
    await page.route('**/workspace/state',async route=>{
      const state=await (await route.fetch()).json();
      await route.fulfill({json:{...state,revision:0,loadingLibraries:true,libraries:[]}});
    });
    await page.reload();
    await page.getByText('Opening libraries…').waitFor();
    assert.equal(await page.locator('iframe[data-frame^="library:"]').count(),0);
    await page.unroute('**/workspace/state');
    await page.locator('iframe[data-frame="library:extra"]:visible').waitFor();
    assert.equal(await picker.inputValue(),'extra');
    await picker.selectOption('parts');
    await page.locator('iframe[data-frame="library:parts"]:visible').waitFor();
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});
