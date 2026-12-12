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
async function select(page,name) {
  await button(page,'Switch assembly').click();
  await page.getByRole('dialog').getByRole('button',{name,exact:true}).click();
}
const task=page=>page.locator('.task').innerText();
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
  assert.deepEqual(await page.locator('nav button').allTextContents(),['Preparation','Connectors','Report']);
  assert.equal(await page.locator('nav [aria-current]').textContent(),'Preparation');
  await button(page,'Connectors').click();
  assert.match(await page.locator('#canvas').textContent(),/M5 ring/);
  assert.equal(await page.locator('select').count(),0);
  assert.doesNotMatch(await page.locator('.checklist').innerText(),/Marker |AWG|crimp|M39029/);
  assert.match(await page.locator('table[aria-label=SP3]').innerText(),/W29/);
  const first=page.getByRole('table',{name:'J-UMB',exact:true}).locator('tbody tr').first();
  assert.deepEqual(await page.locator('.attributes dl > div').evaluateAll(fields=>
    Object.fromEntries(fields.map(field=>[field.querySelector('dt').textContent,field.querySelector('dd').textContent]))),{
    Conductor:'W27/1',Colour:'white with red stripe (WHRD)',Size:'22 AWG',Length:'1780 mm',
    Cable:'W27',Core:'1',Pair:'P1','Opposite end':'P3:E',Marker:'W27/1 J-UMB-A',Termination:'crimp',Part:'M39029/58-363',
  });
  const spare=page.getByRole('table',{name:'P1',exact:true}).locator('tbody tr').nth(7);
  await spare.locator('.step-name').click();
  assert.match(await task(page),/Spare.*M39029\/56-351.*MS27488-20-2/s);
  await first.locator('.step-name').click();
  assert.doesNotMatch(await page.locator('body').innerText(),/net:|\bnet\b|\bundefined\b/i);
  assert.equal(await first.getByRole('checkbox').isDisabled(),true);
  await page.getByLabel(/technician/i).fill('   ');
  assert(await button(page,'Start work').isDisabled());
  await start(page,'  Mira  ');
  assert(await page.locator('#canvas [data-placed]').count()>10);
  assert(await page.evaluate(()=>{
    const drawing=document.querySelector('#canvas').getBoundingClientRect();
    const list=document.querySelector('.checklist').getBoundingClientRect();
    const face=document.querySelector('#face').getBoundingClientRect();
    return drawing.width>innerWidth*0.65 && face.bottom<=list.top && face.left>=drawing.right &&
      document.querySelectorAll('header.toolbar').length===1;
  }));
  assert.equal(await page.locator('#face .pin-region').count(),12);
  await button(page,'Enlarge').click();
  assert(await page.locator('#canvas').isHidden());
  await button(page,'Mating face').click();
  assert.equal(await page.locator('#face [data-port-id$=":face.A"].highlight').count(),1);
  await button(page,'Wire entry').click();
  await button(page,'Show layout').click();
  await page.locator('#face [data-port-id$=":back.C"]').click();
  assert.match(await page.locator('.stepbar').innerText(),/Cavity C/);
  await button(page,'Check & next').click();
  assert.match(await page.locator('.stepbar').innerText(),/Cavity D/);
  assert.equal(await page.locator('#face .done').count(),1);
  await first.getByRole('checkbox').check();
  assert.match(await page.locator('.stepbar').innerText(),/Cavity B/);
  await button(page,'Unfinished only').click();
  assert.doesNotMatch(await first.innerText(),/W27\/1\b/);
  await button(page,'Preparation').click();
  const group=name=>page.getByRole('table',{name,exact:true});
  assert.equal(await group('Cut list').getByRole('cell',{name:'W27',exact:true}).count(),1);
  assert.equal(await checks(group('Sleeves')).count(),3);
  assert.equal(await checks(group('Wire labels')).count(),61);
  assert.equal(await checks(group('Cable labels')).count(),10);
  await group('Wire labels').locator('.step-name').first().click();
  assert.match(await task(page),/W1\/1.*P4 \/ Cavity 1/s);
  await checks(group('Wire labels')).first().check();
  assert(await page.evaluate(()=>Object.keys(localStorage).some(key=>localStorage.getItem(key).includes('"Markers-0"'))));
  assert.match(await group('Wire labels').innerText(),/W27\/1 J-UMB-A/);
  await page.reload();
  assert.equal(await page.locator('h1').innerText(),'W-VEH-1');
  assert.equal(await button(page,'Check & next').isVisible(),true);
  assert.equal(await page.locator('nav [aria-current]').textContent(),'Preparation');
  assert(await checks(group('Wire labels')).first().isChecked());
  await button(page,'Connectors').click();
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
  assert.match(await page.locator('#record').innerText(),/Technician Mira/);
  assert(await button(page,'Finish work').isDisabled());
  await page.setViewportSize({width:370,height:750});
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
});

test('advancing keeps the sheet, checklist, details and controls in place',async t=>{
  const page=await work(t,'methalox');
  await select(page,'plant/VEHICLE/W-VEH-1');
  await start(page);
  await button(page,'Connectors').click();
  const boxes=()=>page.evaluate(()=>['#canvas','.checklist','.task','.instructions','.primary','#face'].map(selector=>{
    const rect=document.querySelector(selector)?.getBoundingClientRect();
    return rect && [rect.x,rect.y,rect.width,rect.height];
  }));
  for (const [width,height] of [[1440,900],[900,680],[390,844]]) {
    await page.setViewportSize({width,height});
    await page.locator('table[aria-label="J-UMB"] .step-name').nth(2).click();
    const before=await boxes();
    await button(page,'Next').click();
    assert.match(await task(page),/Spare/);
    assert.deepEqual(await boxes(),before);
    await button(page,'Next').click();
    assert.deepEqual(await boxes(),before);
    await button(page,'Back').click();
    assert.deepEqual(await boxes(),before);
  }
  await page.setViewportSize({width:1440,height:900});
  const before=await boxes();
  await button(page,'Check & next').click();
  assert.deepEqual(await boxes(),before);
  await page.locator('table[aria-label="P1"] .step-name').first().click();
  const list=page.locator('.checklist');
  await list.evaluate(el=>{
    const row=el.querySelector('tr[aria-current]');
    el.scrollTop+=row.getBoundingClientRect().bottom-el.getBoundingClientRect().bottom;
  });
  const top=await list.evaluate(el=>el.scrollTop);
  await button(page,'Check & next').click();
  const delta=await list.evaluate(el=>el.scrollTop)-top;
  assert(delta>0 && delta<50,'scrolls one row, not a whole page');
  await select(page,'plant/STATION/CAB-1');
  await start(page);
  const placement=await boxes();
  await button(page,'Check & next').click();
  assert.deepEqual(await boxes(),placement);
  await button(page,'Wiring').click();
  assert.deepEqual(await boxes(),placement);
  await button(page,'Check & next').click();
  assert.deepEqual(await boxes(),placement);
  await button(page,'Next').click();
  for (const [width,height] of [[1440,900],[900,680],[390,844]]) {
    await page.setViewportSize({width,height});
    const ends=page.locator('.landing .endpoint');
    const names=page.locator('.landings span:visible');
    assert.deepEqual(await names.allTextContents(),['X3.P1:1','K1:Up +24 V']);
    assert.doesNotMatch(await task(page),/\b(?:from|to)\b|→/i);
    await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
    const [a,b]=await names.evaluateAll(labels=>labels.map(l=>l.getBoundingClientRect()));
    assert(a.right<=b.left || b.right<=a.left || a.bottom<=b.top || b.bottom<=a.top);
    const [from,to]=await ends.evaluateAll(rows=>rows.map(r=>r.getBoundingClientRect()));
    assert.equal(from.top,to.top);
    assert(from.right<to.left && to.right<=width);
    assert.deepEqual(await ends.locator('dd').allTextContents(),['X3.P1:1','K1:Up +24 V']);
  }
});

test('a late check wraps to the skipped pin and the report leads back to it',async t=>{
  const page=await work(t,'methalox');
  await select(page,'plant/STATION/W-FLD-1');
  await start(page);
  assert.equal(await page.locator('nav [aria-current]').textContent(),'Preparation');
  await checkAll(page);
  assert.equal(await page.locator('nav [aria-current]').textContent(),'Connectors');
  await page.reload();
  assert.equal(await page.locator('nav [aria-current]').textContent(),'Connectors');
  assert.match(await task(page),/0.75 mm².*Strip\s+8 mm/s);
  await checks(page).evaluateAll(inputs=>{for(const input of inputs.slice(1)) input.click();});
  assert.match(await page.locator('.stepbar').innerText(),/Cavity 1\b/);
  await button(page,'Report').click();
  assert.deepEqual(await page.locator('#record h2').allTextContents(),['Preparation','Connectors']);
  assert.match(await page.locator('#record').innerText(),/1 open · 0 for review/);
  await button(page,'Review 1 open').click();
  assert.equal(await checks(page).count(),1);
  await button(page,'Check & next').click();
  assert.equal(await page.locator('nav [aria-current]').textContent(),'Report');
  assert(await button(page,'Finish work').isEnabled());
});

test('placement follows a single part by name and keeps pin centres open at fit',async t=>{
  const page=await work(t,'methalox');
  await select(page,'plant/STATION/CAB-1');
  const label=page.locator('.landings span:visible');
  const choose=async name=>{
    await page.getByRole('button',{name,exact:true}).click();
    assert.deepEqual(await label.allTextContents(),[name]);
  };
  await start(page);
  assert.deepEqual(await label.allTextContents(),['Enclosure']);
  await button(page,'Check & next').click();
  assert.deepEqual(await label.allTextContents(),['R1']);
  for (const name of ['D1','R1.1','X0.L','X10','K3']) await choose(name);
  const component=page.locator('#canvas [data-placed="plant/STATION/CAB-1/K3"]');
  const pin=component.locator('.pin-region.wired').first();
  const measure=()=>pin.evaluate(one=>({
    size:one.getBoundingClientRect().width, rim:parseFloat(getComputedStyle(one).strokeWidth),
    label:Number(getComputedStyle(one.nextElementSibling).opacity),
  }));
  const small=await measure();
  assert(small.rim>0 && small.rim<=small.size/4);
  assert.equal(small.label,0);
  const part=await component.locator('.panel-part').boundingBox();
  const tag=await label.boundingBox();
  assert(Math.abs(tag.x+tag.width/2-part.x-part.width/2)<2);
  await page.mouse.move(part.x+part.width/2,part.y+part.height/2);
  await page.mouse.wheel(0,-2000);
  await page.mouse.move(2,2);
  for(let n=0;n<8;n++) await button(page,'Zoom in').click();
  const large=await measure();
  assert(large.rim>small.rim && large.rim<=2.5);
  assert.equal(large.label,1);
  await button(page,'Fit').click();
  assert.deepEqual(await measure(),small);
  assert.deepEqual(await label.allTextContents(),['K3']);
  await page.setViewportSize({width:900,height:680});
  await page.waitForFunction(()=>{
    const sheet=document.querySelector('#canvas');
    return Number(sheet.style.getPropertyValue('--sheet-zoom'))===sheet.getScreenCTM().a;
  });
  const resized=await measure();
  assert(resized.rim>0 && resized.rim<=resized.size/4 && resized.rim<small.rim);
  await button(page,'Wiring').click();
  assert.deepEqual(await label.allTextContents(),['F1:1','G1:+']);
  await button(page,'Placement').click();
  assert.deepEqual(await label.allTextContents(),['R1']);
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
  assert.equal(await page.locator('#canvas .panel-wire-label:visible').count(),0);
  assert.equal(await page.locator('#canvas .panel-wire-end:visible').count(),2);
  const initial=await page.locator('#canvas').getAttribute('viewBox');
  await button(page,'Zoom in').click();
  assert.notEqual(await page.locator('#canvas').getAttribute('viewBox'),initial);
  await button(page,'Fit').click();
  assert.equal(await button(page,'Follow wire').getAttribute('aria-pressed'),'false');
  await button(page,'Follow wire').click();
  assert.equal(await page.locator('#canvas').getAttribute('viewBox'),initial);
  await checks(page).nth(1).check();
  assert.match(await page.locator('#canvas [data-wire]').getAttribute('data-wire'),/:W3$/);
  assert.doesNotMatch(await task(page),/duct route/i);
  assert.deepEqual(await page.locator('nav button').allTextContents(),['Placement','Wiring','Report']);
  await button(page,'Placement').click();
  const terminal=page.getByRole('button',{name:'X1.P1',exact:true});
  await terminal.click();
  assert.match(await task(page),/Position.*Point.*W1 —/s);
  await button(page,'Check & next').click();
  assert.equal(await page.locator('tbody :checked').count(),1);
  assert.match(await page.locator('tr:has(:checked)').innerText(),/X1\.P1/);
  await button(page,'Report').click();
  assert.match(await page.locator('#record').innerText(),/2 \/ \d+ steps/);
  await page.getByRole('button',{name:/review .* open/i}).click();
  assert.equal(await page.locator('nav [aria-current]').textContent(),'Placement');
  await button(page,'Placement').click();
  await checkAll(page);
  await page.reload();
  assert.equal(await page.locator('nav [aria-current]').textContent(),'Wiring');
  assert.match(await task(page),/ferrule/);
  assert.match(await task(page),/Strip\s+\d+.*mm/);
  assert.equal(await checks(page).count(),19);
  await checks(page).first().check();
  await button(page,'Placement').click();
  assert(await checks(page).count()>0);
  assert.equal(await page.locator('tbody input:not(:checked)').count(),0);
  await terminal.click();
  assert.match(await task(page),/W1 —/);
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
  await cabinet.locator('.step-name').filter({hasText:'ENCLOSURE'}).first().click();
  assert.match(await task(cabinet),/ENCLOSURE.*Position missing/s);
  const page=await work(t,'harness');
  await select(page,'plant/MATED-PAIR');
  await button(page,'Connectors').click();
  await page.locator('table[aria-label=X1] tr:has(.hint .warning) .step-name').first().click();
  assert.match(await task(page),/Failed check · fit/);
  const empty=page.locator('table[aria-label=X1] tbody tr').last();
  await empty.locator('.step-name').click();
  assert.match(await task(page),/No conductor or spare designation/);
  assert.equal(await empty.locator('input').count(),0);
  await start(page);
  await checkAll(page);
  await button(page,'Preparation').click();
  await checkAll(page);
  await button(page,'Report').click();
  await button(page,'Close for review').click();
  assert.match(await page.locator('#record h1').innerText(),/Needs review/);
  await select(page,'plant/SPLIT-HARNESS');
  await button(page,'Preparation').click();
  await page.locator('.step-name').filter({hasText:'W5'}).first().click();
  assert.match(await task(page),/Cut shorter.*900 mm.*1100 mm/s);
});

test('assemblies without boards still have work and blocked storage is explicit',async t=>{
  const page=await work(t,'branched',()=>Object.defineProperty(window,'localStorage',{get(){throw Error('disabled');}}));
  await start(page);
  assert.match(await page.getByRole('alert').innerText(),/cannot save/);
  await button(page,'Connectors').click();
  await page.locator('table[aria-label=X1] tr').filter({hasText:'W-S/1'}).locator('.step-name').click();
  assert.match(await task(page),/W-S\/1.*Flying lead.*ferrule/s);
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
  assert.equal(await page.locator('#design,#sources,select,[aria-label="Switch assembly"]').count(),0);
  assert(await page.locator('#canvas [data-placed]').count()>0);
  assert.equal(JSON.parse(await page.locator('#work').textContent()).bench.length,1);
  assert.equal(await page.locator('nav [aria-current]').textContent(),'Preparation');
  await button(page,'Connectors').click();
  assert.match(await task(page),/W1.*RD.*0.5 mm².*700 mm/s);
});
