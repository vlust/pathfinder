// Racks and solids on the Layout and in 3D: a rack's elevations to scale, what its elevation leaves out, a rack in space, and a part drawn as its maker's model.
import test, {before, after} from 'node:test';
import assert from 'node:assert/strict';
import {setUp, tearDown, ready, open, enter, view, bom, bomRows, pick} from './browser.mjs';

before(setUp);
after(tearDown);

// A rack's Layout is its elevations, to scale as a cabinet's plate is: the
// front and the rear as seen from the rear, the posts numbered by unit,
// each unit across its ears, each panel's plate at its unit with its rails
// and parts, and what stands on each shelf.
const RACK='plant/RACK-19';
test("a rack's Layout draws its elevations to scale, each unit at its units and each panel as a cabinet's plate",async()=>{
  const {page,errors}=await open('rack');
  await enter(page,RACK);
  assert.equal(await page.locator('button[data-view-choice="layout"]').isDisabled(),false);
  await view(page,'layout');
  const canvas=page.locator('#canvas');
  for (const [name,value] of [['provider','panel'],['availability','ready'],['sheets','front rear'],['units','3'],
    ['rails','1'],['ducts','1'],['unplaced','0']])
    assert.equal(await canvas.getAttribute(`data-${name}`),value,name);
  assert.equal(await page.locator('#canvas [data-sheet="front"] [data-u]').count(),24);
  assert.deepEqual(await page.locator('#canvas [data-unit] text').allTextContents(),[
    'U12 · 19-inch cantilever shelf, 1 U, 350 mm deep','U20–U23 · 19-inch DIN-rail panel, 4 U, two rail mounts','U22 · Q0']);
  // The panel's plate stands in its units on the front, and its rail on it.
  const box=selector=>page.locator(selector).first().evaluate(one=>{const b=one.getBBox();return {x:b.x,y:b.y,w:b.width,h:b.height};});
  const front=await box('#canvas [data-sheet="front"] .rack-opening'), rear=await box('#canvas [data-sheet="rear"] .rack-opening');
  const plate=await box('#canvas [data-plate="front-U20"]'), rail=await box('#canvas [data-rail="front-U20/R2"] rect');
  assert.ok(plate.x>=front.x-1 && plate.x+plate.w<=front.x+front.w+1,'the plate is within the opening');
  assert.ok(rail.y>plate.y && rail.y+rail.h<plate.y+plate.h,'the rail is on its plate');
  // Two scopes stand one on the other on the shelf; the inlet is on the
  // rear posts.
  const m1=await box(`#canvas [data-placed="${RACK}/M1"] rect`), m2=await box(`#canvas [data-placed="${RACK}/M2"] rect`);
  assert.ok(Math.abs(m1.x-m2.x)<.01 && Math.abs(m2.y+m2.h-m1.y)<.01,'M2 stands on M1');
  const q0=await box(`#canvas [data-placed="${RACK}/Q0"] rect`);
  assert.ok(q0.x+q0.w/2>rear.x && q0.x+q0.w/2<rear.x+rear.w,'Q0 is in the rear view');
  // A part is picked as on a cabinet's plate; a unit is mounting hardware.
  await page.locator(`#canvas [data-placed="${RACK}/M1"] rect`).click();await ready(page);
  assert.equal(await canvas.getAttribute('data-selected'),`${RACK}/M1`);
  await page.locator('#canvas [data-unit="front-U12"] rect').dispatchEvent('click');await ready(page);
  assert.equal(await page.locator('#canvas [data-unit="front-U12"]').getAttribute('class').then(c=>c.includes('selected')),true);
  // The rack's hardware is on its bill: the rack, the panel, the shelf,
  // the duct on the panel's first rail mount and the end brackets.
  await bom(page);
  const rows=await bomRows(page);
  for (const part of ['enclosure','rack-panel','Phoenix Contact 3240389','Phoenix Contact 3022218'])
    assert.ok(rows.includes(part),`${part} in ${rows}`);
  assert.deepEqual(errors,[]);await page.close();
});

test("what a rack's elevation leaves out is listed under it, each selectable",async()=>{
  const {page,errors}=await open('rack-off-shelf');
  await enter(page,RACK);await view(page,'layout');
  const canvas=page.locator('#canvas');
  assert.equal(await canvas.getAttribute('data-availability'),'partial');
  assert.deepEqual(await page.locator('#canvas [data-unplaced-part]').allTextContents(),['M4']);
  await page.locator('#canvas [data-unplaced-part]').dispatchEvent('click');await ready(page);
  assert.equal(await canvas.getAttribute('data-selected'),`${RACK}/M4`);
  assert.deepEqual(errors,[]);await page.close();
});

test('a rack stands in 3D as its elevation places it',async()=>{
  const {page,errors}=await open('rack');
  await enter(page,RACK);
  assert.equal(await page.locator('button[data-view-choice="scene"]').isDisabled(),false);
  await view(page,'scene');
  const canvas=page.locator('#canvas');
  assert.equal(await canvas.getAttribute('data-provider'),'scene');
  // Front and rear: the inlet on the rear posts stands behind the panel,
  // the shelf below it.
  const at=await page.evaluate(()=>{
    const scene=JSON.parse(document.getElementById('design').textContent).derived.scenes.find(one=>one.assembly==='plant/RACK-19');
    const corner=path=>scene.items.find(one=>one.instance===path).transform.slice(12,15);
    return {q0:corner('plant/RACK-19/Q0'),g1:corner('plant/RACK-19/G1'),m1:corner('plant/RACK-19/M1')};
  });
  assert.ok(at.q0[1]>at.g1[1],'Q0 is behind G1');
  assert.ok(at.m1[2]<at.g1[2],'the shelf is below the panel');
  assert.deepEqual(errors,[]);await page.close();
});

// Something whose part states a solid is drawn as its maker's model seen
// from the front, as the build projected it, where its body is: a part, and
// mounting hardware, an end bracket and a duct cut to its length. Its
// silhouette is filled and hides what is behind it, the rail under a block;
// one whose model does not read stays its box. A part with a face as well
// has the face's terminal points drawn over its model, and not the face's
// own outline.
test('a part with a solid is drawn as its model seen from the front, hiding what is behind it, with its terminal points over it',async()=>{
  const {page,errors}=await open('solids');
  await view(page,'layout');
  assert.deepEqual(await page.locator('#canvas [data-placed] [data-solid]').evaluateAll(all=>all.map(one=>one.closest('[data-placed]').dataset.placed)),
    ['cabinet/X1','cabinet/X2']);
  assert.equal(await page.locator('#canvas [data-placed="cabinet/X3"] [data-solid]').count(),0);
  assert.match(await page.locator('#canvas [data-placed="cabinet/X1"] rect.box').getAttribute('class'),/modelled/);
  // The brackets and every duct are their models too.
  assert.equal(await page.locator('#canvas [data-item] [data-solid]').count(),2);
  assert.equal(await page.locator('#canvas [data-duct] [data-solid]').count(),
    await page.locator('#canvas [data-duct]').count());
  // A block's silhouette is filled opaque with the sheet, and drawn after
  // the rail it stands on.
  const fill=await page.locator('#canvas [data-placed="cabinet/X1"] .panel-silhouette').evaluate(one=>
    ({fill:getComputedStyle(one).fill,opacity:getComputedStyle(one).fillOpacity}));
  assert.notEqual(fill.fill,'none');assert.equal(fill.opacity,'1');
  assert.equal(await page.evaluate(()=>{
    const rail=document.querySelector('#canvas [data-rail]'), block=document.querySelector('#canvas [data-placed="cabinet/X1"]');
    return !!(rail.compareDocumentPosition(block)&Node.DOCUMENT_POSITION_FOLLOWING);
  }),true);
  // The outline fills the body it stands for: 5.2 by 48.45 mm, both.
  const boxes=await page.locator('#canvas [data-placed="cabinet/X1"]').evaluate(group=>{
    const r=group.querySelector('rect.box').getBoundingClientRect(), p=group.querySelector('.panel-outline').getBoundingClientRect();
    return {r:[r.left,r.top,r.right,r.bottom],p:[p.left,p.top,p.right,p.bottom],scale:r.height/48.45};
  });
  boxes.r.forEach((v,n)=>assert.ok(Math.abs(v-boxes.p[n])<boxes.scale*.1,`${boxes.r} ${boxes.p}`));
  // Over the model, the face's two terminal points, each a pin region, and
  // none of the face's art: the model draws the part.
  const points=page.locator('#canvas [data-placed="cabinet/X1"] svg.panel-points');
  assert.equal(await points.count(),1);
  assert.equal(await points.locator('.pin-region').count(),2);
  assert.equal(await points.locator('.view-art').count(),0);
  // Each where the face measured it, on the model's opening: point 1's
  // centre 2.6 mm from the block's left and 4.3 mm below its top.
  const first=await page.locator('#canvas [data-placed="cabinet/X1"]').evaluate(group=>{
    const r=group.querySelector('rect.box').getBoundingClientRect(),
      c=group.querySelector('svg.panel-points .pin-region').getBoundingClientRect(), k=r.height/48.45;
    return [(c.left+c.width/2-r.left)/k,(c.top+c.height/2-r.top)/k];
  });
  assert.ok(Math.abs(first[0]-2.6)<.1&&Math.abs(first[1]-4.3)<.1,`${first}`);
  // It is still the part that is picked.
  await page.locator('#canvas [data-placed="cabinet/X1"] rect.box').click();await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-selected'),'cabinet/X1');
  assert.deepEqual(errors,[]);await page.close();
});

// A printed part is made, not bought: the bill lists it after what is
// bought, under a heading of its own, and says what it is made from. A
// stand stands on the shelf as any part does, drawn as its model; a guard
// fitted to a scope is drawn over the scope on the Layout, and stands with
// it in 3D, where its placing in the scope's frame puts it: in front of it.
test('printed parts are made, not bought, and fitted and standalone ones stand where they are placed',async()=>{
  const {page,errors}=await open('rack');
  await enter(page,RACK);
  await bom(page);
  const canvas=page.locator('#canvas');
  assert.equal(await canvas.getAttribute('data-made'),'2');
  const supply=await page.locator('.bom-table tbody tr[data-bom-row]').evaluateAll(rows=>rows.map(row=>
    [row.dataset.supply,row.querySelector('.bom-title').textContent]));
  const made=supply.filter(([one])=>one==='make').map(([,title])=>title);
  assert.deepEqual(made.sort(),['printed-guard','printed-stand']);
  // What is made comes after everything bought, under its heading.
  const first=supply.findIndex(([one])=>one==='make');
  assert.ok(supply.slice(first).every(([one])=>one==='make'),'made after bought');
  assert.deepEqual(await page.locator('.bom-table tr.bom-make th').allTextContents(),['Made']);
  const guard=page.locator('.bom-table tr[data-supply="make"]').filter({hasText:'printed-guard'});
  await guard.locator('.bom-part').click();
  assert.match(await page.locator('.bom-details [data-field="made process"] dd').textContent(),/3D print/);
  assert.match(await page.locator('.bom-details [data-field="made source"] dd').textContent(),/bnc-guard\.scad$/);
  assert.equal(await guard.locator('[data-bom-instance]').textContent(),'BNC guard of M1');
  // On the Layout: the stand as its model, the guard over M1.
  await view(page,'layout');
  assert.equal(await page.locator(`#canvas [data-placed="${RACK}/H1"] [data-solid]`).count(),1);
  assert.equal(await page.locator(`#canvas [data-placed="${RACK}/M1"] [data-fitted="BNC guard"]`).count(),1);
  const within=await page.evaluate(rack=>{
    const host=document.querySelector(`#canvas [data-placed="${rack}/M1"] rect.box`).getBoundingClientRect();
    const guard=document.querySelector(`#canvas [data-placed="${rack}/M1"] [data-fitted] .panel-outline`).getBoundingClientRect();
    const near=(a,b)=>Math.abs(a-b)<1;
    return near(guard.left,host.left) && near(guard.right,host.right) && near(guard.bottom,host.bottom) && guard.top>host.top;
  },RACK);
  assert.ok(within,'the guard is across the bottom of M1');
  // In 3D: the stand under M1, and the guard in front of M1.
  const at=await page.evaluate(rack=>{
    const scene=JSON.parse(document.getElementById('design').textContent).derived.scenes.find(one=>one.assembly===rack);
    const corners=path=>scene.items.filter(one=>one.instance===path).map(one=>one.transform.slice(12,15));
    return {h1:corners(`${rack}/H1`),m1:corners(`${rack}/M1`)};
  },RACK);
  assert.equal(at.h1.length,1);
  assert.equal(at.m1.length,2);
  const [box,fitted]=[...at.m1].sort((a,b)=>b[1]-a[1]);
  assert.ok(fitted[1]<box[1],'the guard is in front of M1');
  assert.ok(at.h1[0][2]<box[2],'the stand is under M1');
  // The sidebar's 3D shows M1 with its guard, or either alone, by chips,
  // each with its size over it.
  await pick(page,`${RACK}/M1`);
  await page.locator('#picture-tabs [data-view="3d"]').click();
  const chips=()=>page.locator('#picture-solids [data-solid]').evaluateAll(all=>all.map(one=>
    [one.dataset.solid,one.textContent,one.closest('[aria-selected]')?.getAttribute('aria-selected')??one.getAttribute('aria-selected')]));
  const sizes=()=>page.locator('#picture-dimensions text').allTextContents();
  assert.deepEqual((await chips()).map(([id,label])=>[id,label]),[['all','all'],['own','M1'],['fitted:BNC guard','BNC guard']]);
  // All of it: M1, 142 wide, 92 deep and the guard's 15 in front, 18.8 tall.
  assert.deepEqual(await sizes(),['142 mm','107 mm','18.8 mm']);
  await page.locator('#picture-solids [data-solid="fitted:BNC guard"]').click();
  assert.deepEqual(await sizes(),['142 mm','15 mm','12 mm']);
  const seen=path=>page.evaluate(path=>document.getElementById('picture-solid')?.locate({instance:path})??null,path);
  assert.ok(await seen(`${RACK}/M1`),'the guard is drawn');
  await page.locator('#picture-solids [data-solid="own"]').click();
  assert.deepEqual(await sizes(),['142 mm','92 mm','18.8 mm']);
  // The choice is kept for M1, and another part has no chips.
  await pick(page,`${RACK}/M2`);
  assert.deepEqual(await chips(),[]);
  await pick(page,`${RACK}/M1`);
  assert.deepEqual(await sizes(),['142 mm','92 mm','18.8 mm']);
  assert.deepEqual(errors,[]);await page.close();
});
