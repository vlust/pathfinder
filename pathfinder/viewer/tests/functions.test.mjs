import assert from 'node:assert/strict';
import {after, before, test} from 'node:test';
import {browse, domain, enter, follow, open, ready, selectedPath, setUp, tearDown} from './browser.mjs';

before(setUp);
after(tearDown);

const card='plant/CAB/K2';
const device=path=>'#canvas g[data-instance="'+path+'"]';
const pins=async (page,path)=>page.locator(device(path)+' [data-port-id]').evaluateAll(
  rows=>rows.map(row=>row.dataset.portId).sort());

test('distributed functions open with their cables and locations inside, and can be collapsed',async()=>{
  const {page,errors}=await open('pump-station');
  try {
    await domain(page,'electrical');
    for (const [pump,n,tag] of [['Feed',1,101],['Return',2,201]]) {
      const frame=page.locator(`#canvas g[data-frame="plant/${pump}/Pressure"]`);
      const cable=page.locator(device('cable:plant/W'+tag));
      const [outer,inner]=await Promise.all([frame.boundingBox(),cable.boundingBox()]);
      assert.ok(inner.x>=outer.x && inner.x+inner.width<=outer.x+outer.width);
      assert.ok(inner.y>=outer.y && inner.y+inner.height<=outer.y+outer.height);
      assert.equal(await page.locator(`#canvas g[data-location="plant/SKID-${n}"]`).count(),1);
    }
    assert.equal(await page.locator(device(card)).count(),1);
    await page.locator('#collapse-all').click();
    await page.locator(device('plant/Feed')).waitFor();
    assert.equal(await page.locator('#canvas g[data-frame]').count(),0);
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});

test('each pump sees its two physical pins of one K2, the parent sees the complete card',async()=>{
  const {page,errors}=await open('pump-station');
  page.setDefaultTimeout(15000);
  try {
    await browse(page);
    const tree=await page.locator('#instances .tree-name').allTextContents();
    assert.ok(tree.includes('=Feed') && tree.indexOf('=Feed')<tree.indexOf('+CAB'),tree);
    for(const [name,n,number,expected] of [['Feed',1,101,[1,2]],['Return',2,201,[4,5]]]) {
      await enter(page,'plant/'+name+'/Pressure');
      await domain(page,'electrical');
      const unit=page.locator(device(card));
      assert.equal(await unit.getAttribute('data-unit'),'ch'+n);
      assert.equal(await unit.getAttribute('data-symbol'),'beckhoff.EL3054.input');
      assert.deepEqual(await pins(page,card),expected.map(pin=>card+':'+pin));
      assert.deepEqual(await page.locator('#canvas g[data-location]').evaluateAll(gs=>gs.map(g=>g.dataset.location).sort()),
        ['plant/CAB','plant/SKID-'+n]);
      assert.equal(await page.locator(device('cable:plant/W'+number)).count(),1);
      await unit.locator('.node-title').first().click();await ready(page);
      assert.equal(await selectedPath(page),card);
    }
    await page.locator(device('plant/CAB/X201.1')+' rect.box').click();
    await page.locator('.identity-source').click();
    await page.waitForFunction(()=>document.querySelector('#canvas').dataset.view==='source');
    assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant/Return/Pressure');
    await page.locator('.source-line.picked .source-instance[data-instance="plant/CAB/X201.1"]').click();
    await page.waitForFunction(()=>document.querySelector('#canvas').dataset.view==='schematic');
    assert.equal(await selectedPath(page),'plant/CAB/X201.1');
    await enter(page,'plant');await domain(page,'electrical');
    assert.equal(await page.locator(device(card)).count(),1);
    assert.equal(await page.locator(device(card)).getAttribute('data-unit'),null);
    assert.ok((await pins(page,card)).length>=8);
    await follow(page,card+':1');
    await enter(page,'plant/Feed/Pressure');
    assert.equal(await page.locator(device(card)+'.on-trace').count(),1);
    await enter(page,'plant/Return/Pressure');
    assert.equal(await page.locator(device(card)+'.on-trace').count(),0);
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});

test('vehicle pressure follows only the matching harness cores to the two wall contacts',async()=>{
  const {page,errors}=await open('methalox');
  page.setDefaultTimeout(15000);
  try {
    const vehicle='plant/VEHICLE/', av=vehicle+'AV-1', harness=vehicle+'W-VEH-1';
    await enter(page,vehicle+'LOX monitoring/Pressure');
    await domain(page,'electrical');
    assert.deepEqual(await page.locator('#canvas g[data-instance]').evaluateAll(gs=>gs.map(g=>g.dataset.instance).sort()),
      ['cable:'+harness+'/W1',av,vehicle+'PT-101',harness+'/P1',harness+'/P4']);
    assert.equal(await page.locator('#canvas g[data-location="'+harness+'"]').count(),1);
    assert.deepEqual(await pins(page,harness+'/P1'),['back.A','back.B','face.A','face.B'].map(pin=>harness+'/P1:'+pin));
    assert.equal(await page.locator(device('cable:'+harness+'/W1')+' .node-title').textContent(),'-W1');
    const wall=page.locator(device(av));
    const text=await wall.textContent();
    assert.match(text,/J1:face.A/);assert.match(text,/J1:face.B/);
    assert.doesNotMatch(text,/face.C|ADC|A1\//);
    await wall.locator('rect.box').dblclick();
    await page.waitForFunction(path=>document.querySelector('#canvas').dataset.scope===path,av);
    await ready(page);
    assert.equal(await page.locator(device(av+'/A1')).count(),1);
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});

test('both valve functions use the same return splice and show their own leg and the common leg',async()=>{
  const {page,errors}=await open('methalox');
  try {
    const harness='plant/VEHICLE/W-VEH-1', splice=harness+'/SP1';
    for (const [sheet,leg,cavity,wires] of [['fill','B1','E',[3,4,7]],['vent','B2','F',[5,6,7]]]) {
      await enter(page,'plant/VEHICLE/LOX '+sheet);
      await domain(page,'electrical');
      assert.deepEqual(await pins(page,splice),[splice+':A',splice+':'+leg]);
      const plug=harness+'/P1';
      assert.deepEqual(await pins(page,plug),['back.'+cavity,'back.G','face.'+cavity,'face.G'].map(pin=>plug+':'+pin));
      const ids=await page.locator('#canvas g[data-connections]').evaluateAll(gs=>gs.map(g=>g.dataset.connections));
      assert.deepEqual(ids.filter(id=>id.startsWith(harness+'/connection:W')).sort(),wires.map(n=>harness+'/connection:W'+n));
    }
    assert.deepEqual(errors,[]);
  } finally {await page.close();}
});
