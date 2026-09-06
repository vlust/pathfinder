import test, {before, after} from 'node:test';
import assert from 'node:assert/strict';
import {chromium} from 'playwright';
import {mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {resolve, join} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {execFileSync} from 'node:child_process';
import {createServer} from 'node:http';

const root=fileURLToPath(new URL('../../',import.meta.url));
const pf=process.env.PF_BIN || join(root,'pathfinder/target/debug/pf');
const source=join(root,'examples/stand-1/plant.star');
let browser, temp;
const build=(out,...args)=>execFileSync(pf,['build',source,'-o',join(temp,out),...args],{encoding:'utf8'});
const artifact=(dir,file)=>join(temp,dir,file);
async function ready(page) {
  await page.waitForFunction(()=>document.getElementById('layout-status').textContent.includes(' boxes ·'));
}
async function open(name) {
  const page=await browser.newPage({viewport:{width:1600,height:1000}});
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.goto(pathToFileURL(artifact(name,'index.html')).href);await ready(page);
  return {page,errors};
}
async function enter(page,id) {
  await page.locator(`#instances button[data-instance="${id}"]`).click();
  await page.waitForFunction(id=>document.getElementById('layout-status').textContent.startsWith(id+' ·')&&document.getElementById('layout-status').textContent.includes(' boxes ·'),id);
}
before(async()=>{
  temp=mkdtempSync(join(tmpdir(),'pf-browser-'));
  build('one');build('two','--config','n_probes=2','--against',artifact('one','design.json'));
  build('removed','--against',artifact('two','design.json'));
  browser=await chromium.launch({headless:true, ...(process.env.PF_BROWSER ? {executablePath:process.env.PF_BROWSER} : {})});
});
after(async()=>{await browser?.close();if(temp)rmSync(temp,{recursive:true,force:true});});

test('offline assembly navigation, node badges, search and physical trace',async()=>{
  const {page,errors}=await open('one');
  const requests=[];page.on('request',r=>requests.push(r.url()));
  assert(await page.locator('#canvas g[data-instance="plant/CAB-1"]').count());
  await enter(page,'plant/CAB-1');
  await page.locator('circle[data-port-id="plant/CAB-1/A_RTD:ch1.p"]').click();
  await page.waitForFunction(()=>document.getElementById('layout-status').textContent.includes('18 highlighted ports'));
  await page.getByRole('button',{name:'Use as end',exact:true}).click();
  await page.locator('#trace-from').fill('plant/TT-101/TT:1');
  await page.locator('#trace-run').click();
  assert.match(await page.locator('#trace-result').innerText(),/18 ports · 8 segments/);
  await page.locator('#breadcrumb button').first().click();await ready(page);
  assert.equal(await page.locator('#canvas g[data-instance="plant/CAB-1"] .badge').textContent(),'5');
  assert.equal(await page.locator('#canvas g[data-instance="plant/W-FIELD-1"] .badge').textContent(),'6');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-root.png'),fullPage:true});
  await page.locator('#canvas g[data-instance="plant/W-FIELD-1"] rect.box').dblclick();
  await page.waitForFunction(()=>document.getElementById('layout-status').textContent.startsWith('plant/W-FIELD-1 ·'));
  await page.locator('#search').fill('TT-101');
  await page.locator('#results button').filter({hasText:'plant/TT-101/TT'}).click();await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),'plant/TT-101/TT');
  await page.locator('#trace-from').fill('plant/FV-201:a');await page.locator('#trace-to').fill('plant/FV-201:b');await page.locator('#trace-run').click();
  assert.match(await page.locator('#trace-result').innerText(),/No unconditional/);
  await ready(page);
  assert.equal(await page.locator('#canvas .highlight').count(),0);
  await page.waitForTimeout(1200);
  assert.deepEqual(requests,[],'file previews must not fetch anything');assert.deepEqual(errors,[]);
  await page.screenshot({path:join(root,'out/viewer-acceptance.png'),fullPage:true});
  await page.close();
});

test('comparison shows added and removed instances, ports and edges with changes-only navigation',async()=>{
  for(const [name,state] of [['two','added'],['removed','removed']]) {
    const {page,errors}=await open(name);
    assert(await page.locator(`#canvas g[data-instance="plant/TT-102"] rect.${state}`).count());
    assert(await page.locator(`#canvas path.edge.${state}`).count());
    await page.locator('#changes-only').check();await ready(page);
    assert(await page.locator('#instances button[data-instance="plant/TT-102"]').count());
    assert.equal(await page.locator('#instances button[data-instance="plant/FRAME"]').count(),0);
    await enter(page,'plant/CAB-1');
    assert(await page.locator(`circle[data-port-id="plant/CAB-1/A_RTD:ch2.p"].${state}`).count());
    await page.locator('#trace-snapshot').selectOption(name==='removed'?'previous':'current');
    await page.locator('#trace-from').fill('plant/TT-102/TT:1');await page.locator('#trace-to').fill('plant/CAB-1/A_RTD:ch2.p');await page.locator('#trace-run').click();
    assert.match(await page.locator('#trace-result').innerText(),/18 ports · 8 segments/);
    assert.deepEqual(errors,[]);await page.close();
  }
});

test('served preview refreshes while retaining scope, retries failures, and never evaluates authored HTML',async()=>{
  let content=readFileSync(artifact('one','design.json'),'utf8'), fail=false, hits=0;
  const server=createServer((req,res)=>{
    if(req.url==='/design.json') {hits++;res.statusCode=fail?503:200;res.setHeader('Content-Type','application/json');res.end(fail?'unavailable':content);}
    else {res.setHeader('Content-Type','text/html');res.end(readFileSync(artifact('one','index.html')));}
  });
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
  const page=await browser.newPage({viewport:{width:1600,height:1000}}); const errors=[];page.on('pageerror',e=>errors.push(e.message));
  try {
    await page.goto(`http://127.0.0.1:${server.address().port}/`);await ready(page);await enter(page,'plant/CAB-1');
    fail=true;await page.waitForFunction(()=>document.getElementById('live').textContent.includes('paused'));
    assert.match(await page.locator('#summary').textContent(),/60 instances/);
    content=readFileSync(artifact('two','design.json'),'utf8');fail=false;
    await page.waitForFunction(()=>document.getElementById('summary').textContent.includes('68 instances'));await ready(page);
    assert.match(await page.locator('#layout-status').textContent(),/^plant\/CAB-1 ·/);
    assert(await page.locator('circle[data-port-id="plant/CAB-1/A_RTD:ch2.p"]').count());
    const hostile=JSON.parse(content);hostile.instances.find(i=>i.path==='plant/CAB-1/A_RTD').tag='<img src=x onerror="window.injected=1">';content=JSON.stringify(hostile);
    await page.waitForTimeout(1300);
    await page.locator('#canvas g[data-instance="plant/CAB-1/A_RTD"] rect.box').click();
    assert.match(await page.locator('#detail').textContent(),/<img src=x/);
    assert.equal(await page.evaluate(()=>window.injected),undefined);
    assert.equal(await page.locator('#detail img').count(),0);assert(hits>=3);assert.deepEqual(errors,[]);
  } finally {await page.close();await new Promise(resolve=>server.close(resolve));}
});
