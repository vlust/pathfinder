// The workspace `pf new` makes and `pf develop` serves, as an engineer works in
// it: a project made and opened in one command, a sheet changed and the
// change read in its lines, its records and its drawing before it is
// committed, questions asked about a line or a part and answered in a thread,
// and the change committed. T3 Code is stood in for by a script that keeps
// its threads in a file and answers each message.
import test, {before, after} from 'node:test';
import assert from 'node:assert/strict';
import {chromium} from 'playwright';
import {chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {execFileSync, spawn} from 'node:child_process';

const root=fileURLToPath(new URL('../../',import.meta.url));
const pf=process.env.PF_BIN || join(root,'pathfinder/target/debug/pf');
let browser, temp, project, threads, served, child;
const sheet=()=>join(project,'purge-bench/plant.star');
const git=(...args)=>execFileSync('git',['-C',project,...args],{encoding:'utf8'}).trim();

// T3 Code's command line as the workspace uses it: start, list, show and
// send, each thread answered at once.
const T3=`#!${process.execPath}
const fs=require('fs'),store=${JSON.stringify('THREADS')};
const threads=fs.existsSync(store)?JSON.parse(fs.readFileSync(store,'utf8')):[];
const save=()=>fs.writeFileSync(store,JSON.stringify(threads));
const [what,act,...rest]=process.argv.slice(2);
const input=()=>fs.readFileSync(0,'utf8');
const bare=one=>{const {messages,...thread}=one;return thread;};
if (what==='--version') {console.log('t3 stand-in');process.exit(0);}
if (act==='start') {
  const prompt=input(),id='thread-'+(threads.length+1);
  threads.push({threadId:id,title:rest[rest.indexOf('--title')+1],status:'completed',link:'https://t3.example/'+id,
    updatedAt:new Date().toISOString(),messages:[{role:'user',text:prompt},{role:'assistant',text:'**PR1** is set on line 18.'}]});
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
  const env={...process.env,PATH:`${bin}:${process.env.PATH}`,PF_CACHE:join(temp,'cache'),
    GIT_AUTHOR_NAME:'Test',GIT_AUTHOR_EMAIL:'test@example.invalid',GIT_COMMITTER_NAME:'Test',GIT_COMMITTER_EMAIL:'test@example.invalid'};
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

async function open(hash='') {
  const page=await browser.newPage({viewport:{width:1600,height:950}});
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.goto(served+hash);
  await page.locator('.rail').waitFor();
  return {page,errors};
}
// The viewer in the frame a key names, once it has drawn.
async function frame(page,key) {
  const handle=await page.locator(`iframe[data-frame="${key}"]`).elementHandle();
  const inside=await handle.contentFrame();
  await inside.waitForFunction(()=>document.getElementById('canvas')?.dataset.render && window.pfViewer);
  return inside;
}
const rail=page=>page.locator('.rail .rail-button').evaluateAll(buttons=>buttons.map(one=>one.getAttribute('aria-label')));
// Wait for the workspace to have read a change from the disk.
const changed=(page,files)=>page.waitForFunction(n=>(document.querySelector('.rail-count[data-env=changes]')?.textContent??'')===n,String(files||''));

test('one command makes a project, commits it, and opens its workspace on the design it names',async()=>{
  assert.equal(git('log','--format=%s').split('\n').length,1);
  assert.equal(git('status','--porcelain'),'');
  const {page,errors}=await open();
  try {
    assert.deepEqual((await rail(page)).slice(0,5),['Design','Library','Changes','Simulation','Threads']);
    await page.locator('[data-env=design] .env-tab',{hasText:'purge-bench'}).waitFor();
    await page.waitForFunction(()=>document.querySelector('[data-env=design] .env-tab .state-mark')?.dataset.state==='ready');
    const view=await frame(page,'design:purge-bench');
    assert.equal(await view.evaluate(()=>window.pfViewer.root()),'plant');
    // The library the project names is explored beside it.
    await page.locator('.rail-button[data-env=library]').click();
    await page.locator('[data-env=library] .env-tab',{hasText:'@parts'}).waitFor();
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});

test('a saved change shows before it is committed: the file, its lines, the records it moved, and the drawing',async()=>{
  const text=readFileSync(sheet(),'utf8');
  assert.match(text,/outlet_pressure = bar\(4\)/);
  writeFileSync(sheet(),text.replace('outlet_pressure = bar(4)','outlet_pressure = bar(6)')+'h2 = Lamp("H2", a = plus, b = zero)\n');
  const {page,errors}=await open('#changes');
  try {
    await changed(page,1);
    const row=page.locator('.file-row');
    assert.equal(await row.locator('.file-path').textContent(),'purge-bench/plant.star');
    assert.equal(await row.locator('.file-counts').textContent(),'+2 −1');
    // The lines, as they were and as they are.
    const added=await page.locator('tr.line.added').evaluateAll(rows=>rows.map(one=>one.textContent));
    assert(added.some(one=>one.includes('bar(6)')),added.join('\n'));
    assert(added.some(one=>one.includes('h2 = Lamp("H2"')),added.join('\n'));
    // The records the change moved, each field as it was and as it is.
    await page.locator('.record',{hasText:'PR1'}).waitFor();
    const records=await page.locator('.record').evaluateAll(rows=>rows.map(one=>one.textContent.replace(/\s+/g,' ').trim()));
    assert(records.includes('+instanceH2'),records.join(' | '));
    assert(records.includes('~instancePR1'),records.join(' | '));
    const field=page.locator('.record-group',{hasText:'PR1'}).locator('.fields li').first();
    assert.equal(await field.locator('.field-name').textContent(),'attributes.outlet_pressure');
    assert.equal(await field.locator('.field-old').textContent(),'4 bar');
    assert.equal(await field.locator('.field-new').textContent(),'6 bar');
    // Picking a record selects it in the drawing, in the domain it is
    // drawn in, and marks the line it is written on.
    const review=await frame(page,'review:purge-bench');
    await page.locator('.record',{hasText:'PR1'}).click();
    await review.waitForFunction(()=>document.querySelector('.identity-title')?.textContent==='PR1');
    assert.equal(await review.locator('#canvas').getAttribute('data-domains'),'fluidic');
    await page.locator('tr.line[data-target][data-new="18"]').waitFor();
    // The drawing marks what the change added.
    await review.waitForFunction(()=>window.pfViewer.affected().includes('plant/H2'));
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});

test('asking about a changed line starts a thread on it, and a reply goes to the same thread',async()=>{
  const {page,errors}=await open('#changes');
  try {
    await changed(page,1);
    const line=page.locator('tr.line[data-new="18"]').first();
    await line.hover();
    await line.locator('.ask-line').click();
    await page.locator('.asking textarea').fill('Why 6 bar? The solenoid valve is rated for 5.');
    await page.locator('.asking button.primary').click();
    // The thread opens beside the work, on the comment and its answer.
    await page.locator('.conversation').waitFor();
    assert.equal(await page.locator('.conversation .about-label').textContent(),'plant.star:18');
    await page.locator('.message.assistant',{hasText:'PR1 is set on line 18.'}).waitFor();
    // The agent was told the line, as it reads now, and where the person reads it.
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

test('a comment on a part waits in Threads until a thread is started on it',async()=>{
  const {page,errors}=await open('#design');
  try {
    const view=await frame(page,'design:purge-bench');
    await view.evaluate(()=>window.pfViewer.select('instances','plant/SV1'));
    await view.locator('.identity-comment').click();
    await view.locator('#composer-text').fill('Is SV1 rated for 6 bar?');
    await view.locator('#composer-save').click();
    // Saved, it is not sent: Threads holds it until a thread is started.
    await page.locator('.rail-button[aria-label=Threads]').click();
    const waiting=page.locator('.waiting',{hasText:'Is SV1 rated for 6 bar?'});
    await waiting.waitFor();
    await waiting.locator('input[type=checkbox]').check();
    await page.locator('.thread-foot button.primary').click();
    await page.locator('.conversation .about-label',{hasText:'SV1'}).waitFor();
    assert.equal(JSON.parse(readFileSync(threads,'utf8')).length,2);
    // The comment's chip shows the part it is about in its design.
    await page.locator('.conversation .about').click();
    await view.waitForFunction(()=>document.querySelector('.identity-title')?.textContent==='SV1');
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});

test('a sheet that does not build says so on its tab and in Changes, and builds again when fixed',async()=>{
  const good=readFileSync(sheet(),'utf8');
  writeFileSync(sheet(),good+'broken = Lamp("H3", a = nowhere)\n');
  const {page,errors}=await open('#changes');
  try {
    await page.locator('.build-failed',{hasText:'purge-bench does not build'}).waitFor();
    assert.match(await page.locator('.build-failed pre').textContent(),/nowhere/);
    await page.locator('.rail-button[data-env=design]').click();
    await page.waitForFunction(()=>document.querySelector('[data-env=design] .env-tab .state-mark')?.dataset.state==='failed');
    writeFileSync(sheet(),good);
    await page.waitForFunction(()=>document.querySelector('[data-env=design] .env-tab .state-mark')?.dataset.state==='ready');
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});

test('committing moves the base, and the base can be any commit to read every change since',async()=>{
  const {page,errors}=await open('#changes');
  try {
    await changed(page,1);
    await page.locator('#commit-message').fill('PR1 at 6 bar, and a second lamp');
    await page.locator('#commit').click();
    await changed(page,0);
    assert.equal(git('log','-1','--format=%s'),'PR1 at 6 bar, and a second lamp');
    // What was said about the design stays the person's, beside it.
    assert.equal(git('status','--porcelain'),'');
    await page.locator('.base-subject',{hasText:'PR1 at 6 bar'}).waitFor();
    // The records follow once the design is compared with the new base.
    await page.waitForFunction(()=>!document.querySelector('.record'));
    // Against the first commit the same change is shown again.
    await page.locator('.base-button').click();
    await page.locator('.base-menu button',{hasText:'A new Pathfinder project'}).click();
    await page.locator('.file-row .file-path',{hasText:'purge-bench/plant.star'}).waitFor();
    await page.locator('.record[title="plant/H2"]').waitFor();
    // Nothing is uncommitted, so nothing is offered to commit or discard.
    assert.equal(await page.locator('.file-discard').count(),0);
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});
