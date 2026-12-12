// The technician gets one file. Exercise it directly from disk, including
// the copy downloaded from an engineering viewer and the finished record.
import test, {before, after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {artifact, bom, browser, enter, open, setUp, tearDown, temp} from './browser.mjs';

before(setUp);
after(tearDown);
const button=(page,name)=>page.getByRole('button',{name:new RegExp('^'+name+'$','i')});
const checks=page=>page.locator('tbody input[type=checkbox]');
const select=(page,name)=>page.getByLabel(/assembly/i).selectOption(name);
async function work(t,name,setup) {
  const page=await browser.newPage();
  const errors=[];
  page.on('pageerror',error=>errors.push(error.message));
  page.on('request',req=>{if(/^https?:/.test(req.url())) errors.push(req.url());});
  t.after(async()=>{await page.close();assert.deepEqual(errors,[]);});
  if (setup) await page.addInitScript(setup);
  await page.goto(pathToFileURL(artifact(name,'manufacturing.html')).href);
  return page;
}
async function start(page,who='Alex') {
  await page.getByLabel(/technician/i).fill(who);
  await button(page,'Start work').click();
}
async function checkAll(page) {
  await checks(page).evaluateAll(inputs=>{for (const el of inputs) if (!el.checked) el.click();});
}
async function download(page,name,file) {
  const ready=page.waitForEvent('download');
  await button(page,name).click();
  const result=await ready;
  await result.saveAs(join(temp,file));
  return join(temp,file);
}

test('the offline document shows connector work inline and resumes one assembly at a time',async t=>{
  const page=await work(t,'methalox');
  await select(page,'plant/VEHICLE/W-VEH-1');
  assert.match(await page.locator('#canvas').textContent(),/M5 ring/);
  assert.match(await page.locator('table[aria-label=SP3]').innerText(),/W29.*M5/s);
  const first=page.getByRole('table',{name:'J-UMB',exact:true}).locator('tbody tr').first();
  const text=await first.innerText();
  for (const word of ['A','W27/1','WHRD','22 AWG','1780 mm','Cable W27','Core 1','Marker W27/1 J-UMB-A','P3:E','crimp','M39029/58-363'])
    assert(text.includes(word),word);
  const spare=page.getByRole('table',{name:'P1',exact:true}).locator('tbody tr').nth(7);
  assert.match(await spare.innerText(),/Spare.*M39029\/56-351.*MS27488-20-2/s);
  assert.doesNotMatch(await page.locator('body').innerText(),/net:|\bnet\b|\bundefined\b/i);
  assert.equal(await first.getByRole('checkbox').isDisabled(),true);
  await page.getByLabel(/technician/i).fill('   ');
  assert(await button(page,'Start work').isDisabled());
  await start(page,'  Mira  ');
  assert(await page.locator('#canvas [data-placed]').count()>10);
  assert.equal(await page.locator('#face .pin-region').count(),12);
  await button(page,'Enlarge').click();
  assert(await page.locator('#canvas').isHidden());
  await page.getByLabel('Connector side').selectOption({index:0});
  assert.equal(await page.locator('#face [data-port-id$=":face.A"].highlight').count(),1);
  await page.getByLabel('Connector side').selectOption({index:1});
  await button(page,'Show layout').click();
  await page.locator('#face [data-port-id$=":back.C"]').click();
  assert.match(await page.locator('.stepbar').innerText(),/Cavity C/);
  await button(page,'Check & next').click();
  assert.match(await page.locator('.stepbar').innerText(),/Cavity D/);
  assert.equal(await page.locator('#face .done').count(),1);
  await first.getByRole('checkbox').check();
  assert.match(await page.locator('.stepbar').innerText(),/Cavity B/);
  await page.getByLabel(/unfinished only/i).check();
  assert.doesNotMatch(await first.innerText(),/W27\/1\b/);
  await button(page,'Cut list').click();
  assert.equal(await page.getByRole('cell',{name:'W27',exact:true}).count(),1);
  await button(page,'Markers').click();
  assert.match(await page.locator('table').innerText(),/W27\/1 J-UMB-A/);
  await page.reload();
  assert.equal(await page.locator('h1').innerText(),'W-VEH-1');
  assert.equal(await page.locator('.session b').innerText(),'Mira');
  assert(await first.getByRole('checkbox').isChecked());
  await select(page,'plant/W-UMB-1');
  assert(await button(page,'Start work').isVisible());
  assert.equal(await page.locator('tbody :checked').count(),0);
  await select(page,'plant/VEHICLE/W-VEH-1');
  await page.setViewportSize({width:390,height:844});
  assert(await page.evaluate(()=>{
    const list=document.querySelector('.checklist');
    const drawing=document.querySelector('#canvas').getBoundingClientRect();
    const active=list.querySelector('tr[aria-current]').getBoundingClientRect();
    return drawing.height>100 && drawing.bottom<active.top && active.bottom<=innerHeight &&
      list.scrollHeight>list.clientHeight && document.documentElement.scrollHeight<=innerHeight;
  }));
  await button(page,'Report').click();
  assert.match(await page.locator('#record h1').innerText(),/Unfinished/);
  assert(await button(page,'Finish work').isDisabled());
  await page.setViewportSize({width:370,height:750});
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
});

test('a late check wraps to the skipped pin and the report leads back to it',async t=>{
  const page=await work(t,'methalox');
  await select(page,'plant/STATION/W-FLD-1');
  await start(page);
  assert.match(await page.locator('tbody tr').first().innerText(),/0.75 mm².*Strip 8 mm/s);
  await checks(page).evaluateAll(inputs=>{for(const input of inputs.slice(1)) input.click();});
  assert.match(await page.locator('.stepbar').innerText(),/Cavity 1\b/);
  await button(page,'Cut list').click();
  await checkAll(page);
  assert.equal(await page.locator('nav [aria-current]').textContent(),'Connectors');
  await button(page,'Report').click();
  assert.match(await page.locator('#record').innerText(),/1 open · 0 for review/);
  await button(page,'Review 1 open').click();
  assert.equal(await checks(page).count(),1);
  await button(page,'Check & next').click();
  assert.equal(await page.locator('nav [aria-current]').textContent(),'Report');
  assert(await button(page,'Finish work').isEnabled());
});

test('cabinet placement and wiring allow any order and completed work is a printable, static report',async t=>{
  const page=await work(t,'panel');
  assert.equal(await page.locator('nav [aria-current]').textContent(),'Placement');
  const layout=JSON.parse(await page.locator('#work').textContent()).bench[0].layout;
  const rail=page.getByRole('table',{name:'Rail R1',exact:true});
  assert.deepEqual(await rail.locator('tbody td:nth-child(2)').allTextContents(),
    layout.rails.R1.holds.map(id=>layout.parts[id]?.name||id));
  await start(page,'Kim <QA>');
  await button(page,'Wiring').click();
  assert(await checks(page).first().isEnabled());
  assert.match(await page.locator('#canvas [data-wire]').getAttribute('data-wire'),/:W1$/);
  assert.equal(await page.locator('.landings span:visible').count(),2);
  const initial=await page.locator('#canvas').getAttribute('viewBox');
  await button(page,'Zoom in').click();
  assert.notEqual(await page.locator('#canvas').getAttribute('viewBox'),initial);
  await button(page,'Fit').click();
  assert.equal(await button(page,'Follow wire').getAttribute('aria-pressed'),'false');
  await button(page,'Follow wire').click();
  assert.equal(await page.locator('#canvas').getAttribute('viewBox'),initial);
  await checks(page).nth(1).check();
  assert.match(await page.locator('#canvas [data-wire]').getAttribute('data-wire'),/:W3$/);
  await button(page,'Terminal strips').click();
  const terminal=await page.locator('tbody tr').first().locator('td').nth(1).textContent();
  await checks(page).first().check();
  await button(page,'Placement').click();
  assert.equal(await page.locator('tbody :checked').count(),1);
  assert((await page.locator('tr:has(:checked)').innerText()).includes(terminal.split('\n')[0]));
  await button(page,'Report').click();
  assert.match(await page.locator('#record').innerText(),/2 \/ \d+ steps/);
  await page.getByRole('button',{name:/review .* open/i}).click();
  assert.equal(await page.locator('nav [aria-current]').textContent(),'Placement');
  await button(page,'Placement').click();
  await checkAll(page);
  await page.reload();
  assert.equal(await page.locator('nav [aria-current]').textContent(),'Wiring');
  assert.match(await page.locator('table').innerText(),/ferrule/);
  assert.match(await page.locator('table').innerText(),/Strip \d+.*mm/);
  assert.equal(await checks(page).count(),19);
  await checks(page).first().check();
  await button(page,'Terminal strips').click();
  assert(await checks(page).count()>0);
  assert.equal(await page.locator('tbody input:not(:checked)').count(),0);
  assert.match(await page.locator('body').innerText(),/W1 →/);
  await button(page,'Wiring').click();
  await checkAll(page);
  await button(page,'Report').click();
  await button(page,'Finish work').click();
  await page.reload();
  const report=page.locator('#record');
  assert.match(await report.innerText(),/Completed/);
  assert.match(await report.innerText(),/Kim <QA>/);
  assert.match(await report.innerText(),/0 open · 0 for review/);
  const file=await download(page,'Download report','finished.html');
  const html=readFileSync(file,'utf8');
  assert.doesNotMatch(html,/<script|<button|<input|<QA>/i);
  assert.match(html,/Kim &lt;QA&gt;/);
  assert.match(html,/Placement/);
  assert.match(html,/Wiring/);
  await button(page,'Placement').click();
  assert(await checks(page).first().isDisabled());
  assert((await page.pdf({preferCSSPageSize:true})).length>10000);
  await page.goto(pathToFileURL(file).href);
  assert.match(await page.locator('h1').innerText(),/Completed/);
});

test('missing placements, empty cavities and short cuts stay on hold',async t=>{
  const cabinet=await work(t,'cabinet-io');
  assert.match(await cabinet.locator('body').innerText(),/ENCLOSURE.*Position missing/s);
  const page=await work(t,'harness');
  await select(page,'plant/MATED-PAIR');
  assert.match(await page.locator('table[aria-label=X1]').innerText(),/Failed check · fit/);
  const empty=page.locator('table[aria-label=X1] tbody tr').last();
  assert.match(await empty.innerText(),/No conductor or spare designation/);
  assert.equal(await empty.locator('input').count(),0);
  await start(page);
  await checkAll(page);
  await button(page,'Cut list').click();
  await checkAll(page);
  await button(page,'Report').click();
  await button(page,'Close for review').click();
  assert.match(await page.locator('#record h1').innerText(),/Needs review/);
  await select(page,'plant/SPLIT-HARNESS');
  await button(page,'Cut list').click();
  assert.match(await page.locator('tr').filter({hasText:'W5'}).innerText(),/900 mm.*1100 mm.*Cut shorter/s);
});

test('assemblies without boards still have work and blocked storage is explicit',async t=>{
  const page=await work(t,'branched',()=>Object.defineProperty(window,'localStorage',{get(){throw Error('disabled');}}));
  await start(page);
  assert.match(await page.getByRole('alert').innerText(),/cannot save/);
  assert.match(await page.locator('table[aria-label=X1]').innerText(),/W-S\/1.*Flying lead.*ferrule/s);
  await checks(page).first().check();
  assert(await checks(page).first().isChecked());
});

test('engineering BOM exports only the current assembly and keeps CSV',async t=>{
  const {page,errors}=await open('harness');
  t.after(async()=>{await page.close();assert.deepEqual(errors,[]);});
  await enter(page,'plant/SPLIT-HARNESS');
  await bom(page);
  assert(await button(page,'Export CSV').isVisible());
  const file=await download(page,'Manufacturing HTML','one-harness.html');
  await page.goto(pathToFileURL(file).href);
  assert.equal(await page.locator('h1').innerText(),'SPLIT-HARNESS');
  assert.equal(await page.locator('#design,#sources,.masthead select').count(),0);
  assert(await page.locator('#canvas [data-placed]').count()>0);
  assert.equal(JSON.parse(await page.locator('#work').textContent()).bench.length,1);
  assert.match(await page.locator('table[aria-label=X1]').innerText(),/W1.*RD.*0.5 mm².*700 mm/s);
});
