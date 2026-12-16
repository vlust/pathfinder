// Layouts kept and reviewed, traces across assemblies, the browser and search, the pane heads, comparison, a served preview and opening Source in an editor.
import test, {before, after} from 'node:test';
import assert from 'node:assert/strict';
import {chmodSync, readFileSync, realpathSync, rmSync, writeFileSync} from 'node:fs';
import {resolve, join} from 'node:path';
import {createServer} from 'node:http';
import * as PF from '../src/model.ts';
import {setUp, tearDown, root, pf, browser, build, artifact, theme, ready, open, browse, enter, view, domain, selectedPath, follow, pick, sidebar, widen, state, crumbs, hoverOf, watching, commentedProject, bom, contacts} from './browser.mjs';

before(setUp);
after(tearDown);
test('a rotated part that states no size is drawn at the nominal size and can be clicked',async()=>{
  const {page,errors}=await open('placements');
  await enter(page,'plant/CAB-1');await view(page,'layout');
  const size=selector=>page.locator(selector).evaluate(node=>{
    const box=node.getBoundingClientRect();return [Math.round(box.width),Math.round(box.height)];});
  // X1 is placed at 90 degrees and V1 unrotated; neither states a size.
  const turned=await size('#canvas [data-placed="plant/CAB-1/X1"] rect.box');
  assert(turned[0]>10 && turned[1]>10,`X1 is drawn with a size, got ${turned}`);
  assert.deepEqual(turned,await size('#canvas [data-placed="plant/CAB-1/V1"] rect.box'));
  await page.locator('#canvas [data-placed="plant/CAB-1/X1"] rect.box').click();await ready(page);
  assert.equal(await page.locator('#canvas [data-placed="plant/CAB-1/X1"] rect.box').getAttribute('class').then(c=>c.includes('selected')),true);
  assert.deepEqual(errors,[]);await page.close();
});

test('a selected component is named and outlined above both drawings at every zoom',async()=>{
  const {page,errors}=await open('methalox');
  const scope='plant/STATION/CAB-1',part=scope+'/F1';
  await enter(page,scope);
  const stage=page.locator('#components'),frame=page.locator('#canvas .pick-frame');
  const locate=page.getByRole('button',{name:'Locate F1 on drawing'});
  const check=async selector=>{
    assert.equal(await selectedPath(page),part);
    assert.equal(await page.locator('#identity .identity-title').textContent(),'F1');
    assert.equal(await page.locator('#canvas .pick-tag text').textContent(),'F1');
    const ink=await page.locator('#identity .identity-title').evaluate(node=>getComputedStyle(node).color);
    assert.deepEqual(await frame.evaluate(node=>{
      const style=getComputedStyle(node);
      return [style.stroke,style.vectorEffect,style.pointerEvents,node.parentElement===node.ownerSVGElement.lastElementChild];
    }),[ink,'non-scaling-stroke','none',true]);
    const bounds=el=>el.evaluate(node=>node.getBoundingClientRect().toJSON());
    const drawn=await bounds(page.locator(selector)),outline=await bounds(frame);
    for(const key of ['x','y','width','height']) assert(Math.abs(drawn[key]-outline[key])<1,JSON.stringify({drawn,outline}));
    assert(await locate.isVisible());
  };
  // Leave the layout zoomed into the opposite corner.
  await view(page,'layout');
  for(let n=0;n<6;n++) await page.locator('#zoom-in').click();
  const away=()=>stage.evaluate(node=>node.scrollTo(node.scrollWidth,node.scrollHeight));
  await away();
  await view(page,'schematic');
  const symbol=`#canvas [data-instance="${part}"] rect.box`;
  await page.locator(symbol).click();await ready(page);
  await check(symbol);
  await view(page,'layout');
  const body=`#canvas [data-placed="${part}"] rect.panel-part`;
  await check(body);
  const visible=()=>frame.evaluate(node=>{
    const v=document.getElementById('components').getBoundingClientRect(),b=node.getBoundingClientRect();
    return b.left>=v.left && b.right<=v.right && b.top>=v.top && b.bottom<=v.bottom;
  });
  assert(await visible(),'switching drawings reveals the component');
  await away();assert(!await visible());
  await locate.click();assert(await visible(),'locate brings the part back after panning');
  const height=async()=>Math.round((await page.locator('#canvas .pick-tag').boundingBox()).height);
  const before=await height();
  await theme(page,'light');await page.locator('#fit').click();
  await check(body);assert.equal(await height(),before);
  await view(page,'bom');assert(!await locate.isVisible());
  await view(page,'layout');
  await stage.dispatchEvent('click',{button:0});await ready(page);
  assert.equal(await frame.count(),0);assert(!await locate.isVisible());
  assert.deepEqual(errors,[]);await page.close();
});

test('Locate opens a hidden component’s own schematic only when requested',async()=>{
  const {page,errors}=await open('methalox');
  const scope='plant/STATION/CAB-1',part=scope+'/F1';
  await pick(page,part);
  assert.equal((await state(page)).scope,'plant');
  assert.equal(await page.locator('#canvas .picked-part').count(),0);
  await page.getByRole('button',{name:`Locate F1 in ${scope} schematic`}).click();await ready(page);
  assert.equal((await state(page)).scope,scope);
  assert.equal(await selectedPath(page),part);
  assert.equal(await page.locator('#canvas .pick-tag text').textContent(),'F1');
  assert.deepEqual(errors,[]);await page.close();
});

test('a removed cabinet keeps its previous layout',async()=>{
  const {page,errors}=await open('removed-placements');
  await enter(page,'plant/CAB-1');await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'panel');
  assert.equal(await page.locator('#canvas [data-placed]').count(),4);
  assert(await page.locator('#canvas .removed').count()>0,'what the current build no longer has is marked removed');
  assert.deepEqual(errors,[]);await page.close();
});

test('review examples distinguish a completed cabinet, a partial nested module, and a board with no layout',async()=>{
  const {page,errors}=await open('complete-placements');
  await enter(page,'plant/CAB-1');await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-availability'),'ready');
  assert.equal(await page.locator('#canvas [data-placed]').count(),5);
  assert.equal(await page.locator('#canvas [data-placed="plant/CAB-1/UNPLACED"]').count(),1);
  await enter(page,'plant/NESTED');
  assert.equal(await page.locator('#canvas').getAttribute('data-availability'),'partial');
  assert.equal(await page.locator('#canvas [data-placed="plant/NESTED/BANK/X1"]').count(),1);
  assert.equal(await page.locator('#canvas [data-placed="plant/NESTED/BANK/X2"]').count(),0);
  // Entering from the parent's layout opens the bank's own schematic.
  await enter(page,'plant/NESTED/BANK');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'schematic');
  await view(page,'schematic');
  // A board is, laid out or not: one nobody has laid out says so, and
  // names the two commands that make its layout.
  await enter(page,'plant/PCB-PLACED');
  assert.equal(await page.locator('button[data-view-choice="layout"]').isDisabled(),false);
  await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'board');
  assert.equal(await page.locator('#canvas').getAttribute('data-availability'),'unavailable');
  assert.equal(await page.locator('#view-note').isVisible(),true);
  assert.match(await page.locator('#view-note').textContent(),/No layout yet.*has no layout yet.*pf zen.*pcb layout/s);
  assert.equal(await page.locator('#view-note dt').allTextContents().then(all=>all.join(' ')),'pf zen pcb layout');
  // It has no scene either, so 3D is not offered.
  assert.equal(await page.locator('button[data-view-choice="scene"]').isDisabled(),true);
  // The note is the board's: another view does not keep it.
  await view(page,'schematic');
  assert.equal(await page.locator('#view-note').isHidden(),true);
  assert.deepEqual(errors,[]);await page.close();
});

test('a module selected on the schematic lights every part of it the layout places, however deep',async()=>{
  const {page,errors}=await open('complete-placements');
  await enter(page,'plant/NESTED');await page.keyboard.press('Escape');
  await page.locator('#canvas g[data-instance="plant/NESTED/BANK"] rect.box').first().click();await ready(page);
  assert.equal(await selectedPath(page),'plant/NESTED/BANK');
  await view(page,'layout');
  const lit=()=>page.locator('#canvas [data-placed] rect.selected').evaluateAll(all=>all.map(one=>one.closest('[data-placed]').dataset.placed));
  assert.deepEqual(await lit(),['plant/NESTED/BANK/X1'],'the bank\'s one placed part, and nothing beside it');
  // A part alone lights alone, as it always did.
  await page.locator('#canvas [data-placed="plant/NESTED/BANK/X1"] rect.box').click();await ready(page);
  assert.deepEqual(await lit(),['plant/NESTED/BANK/X1']);
  // The open module is no part of what is drawn: selecting it lights nothing.
  await pick(page,'plant/NESTED');await page.keyboard.press('Escape');
  assert.deepEqual(await lit(),[]);
  assert.deepEqual(errors,[]);await page.close();
});

test('a module with no layout of its own is seen in its parent\'s, its parts lit, and opens it',async()=>{
  const {page,errors}=await open('complete-placements');
  await enter(page,'plant/NESTED/BANK');await page.keyboard.press('Escape');
  assert.equal(await page.locator('button[data-view-choice="layout"]').isDisabled(),false);
  await view(page,'layout');
  const canvas=page.locator('#canvas');
  assert.equal(await canvas.getAttribute('data-scope'),'plant/NESTED/BANK','the bank stays the open module');
  assert.equal(await canvas.getAttribute('data-borrowed'),'plant/NESTED');
  assert.deepEqual(await crumbs(page),['plant','NESTED','BANK'],'and the breadcrumb says so');
  const lit=()=>page.locator('#canvas [data-placed] rect.selected').evaluateAll(all=>all.map(one=>one.closest('[data-placed]').dataset.placed));
  assert.deepEqual(await lit(),['plant/NESTED/BANK/X1'],'the bank\'s one placed part, and nothing beside it');
  assert.equal(await page.locator('#view-borrowed').count(),0);
  assert.equal(await selectedPath(page),'');
  await page.locator('#crumbs [data-crumb="plant/NESTED"]').click();
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.scope==='plant/NESTED');
  assert.equal(await canvas.getAttribute('data-view'),'layout');
  assert.equal(await canvas.getAttribute('data-borrowed'),null);
  await page.goBack();
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.scope==='plant/NESTED/BANK');
  assert.equal(await canvas.getAttribute('data-borrowed'),'plant/NESTED');
  await view(page,'schematic');
  assert.equal(await canvas.getAttribute('data-borrowed'),null);
  assert.deepEqual(errors,[]);await page.close();
});

test('a terminal body highlights only its landed conductors until Trace or T',async()=>{
  const {page,errors}=await open('cabinet-io');
  const graph=JSON.parse(readFileSync(artifact('cabinet-io','design.json'),'utf8'));
  const cabinet='plant/CAB-IO', block=cabinet+'/X1.L';
  await enter(page,cabinet);
  const local=graph.derived.conductors.filter(c=>[...c.a.lands,...c.b.lands].some(p=>p.startsWith(block+':')));
  const ends=new Set(local.flatMap(c=>[...c.a.lands,...c.b.lands]));
  const node=graph.derived.nodes.find(n=>n.ports.includes(block+':1'));
  const count=async()=>Number(await page.locator('#canvas').getAttribute('data-highlighted'));
  assert(local.length>1 && ends.size<node.ports.length);
  const body=page.locator(`#canvas g[data-instance="${block}"] rect.box`).first();
  await body.hover({timeout:5000});
  await page.keyboard.press('t');
  assert.equal(await count(),node.ports.length);
  await page.keyboard.press('t');
  assert.equal(await count(),ends.size);
  await page.mouse.move(1,1);
  await body.dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),block);
  assert.equal(await count(),ends.size);
  const wires=()=>page.locator('#canvas g[data-connections]:has(.edge.highlight)').evaluateAll(rows=>
    [...new Set(rows.map(r=>r.dataset.connections))].sort());
  assert.deepEqual(await wires(),local.map(c=>c.id).sort());
  await page.keyboard.press('t');await ready(page);
  assert.equal(await page.locator('#trace').isVisible(),false);
  assert.equal(await count(),node.ports.length);
  await page.keyboard.press('t');await ready(page);
  assert.deepEqual(await wires(),local.map(c=>c.id).sort(),'the complete set of landed conductors is restored');
  await page.keyboard.press('t');
  await body.dispatchEvent('click');await ready(page);
  assert.equal(await count(),ends.size,'picking the same terminal replaces the expanded trace');
  await view(page,'layout');
  await page.locator(`#canvas [data-placed="${block}"] rect.box`).first().dispatchEvent('click');await ready(page);
  assert.equal(await count(),ends.size);
  await page.locator('#trace-open').click();
  await page.locator('#trace-close').click();await ready(page);
  assert.equal(await count(),node.ports.length);
  // A jumper joins several blocks. A wire ending on its neighbour stays dim.
  await pick(page,cabinet+'/X1.N1');
  assert.equal(await count(),2);
  await pick(page,cabinet+'/X1.N3');
  assert.equal(await count(),0,'no conductor is landed here');
  await page.keyboard.press('t');await ready(page);
  assert.equal(await page.locator('#trace').isVisible(),false);
  assert.equal(await count(),graph.derived.nodes.find(n=>n.ports.includes(cabinet+'/X1.N3:1')).ports.length,
    'Trace can still follow the jumper');
  assert.deepEqual(errors,[]);await page.close();
});

test('a followed net shows each of its wires on the panel, and a picked wire is followed alone',async()=>{
  const graph=JSON.parse(readFileSync(artifact('cabinet-io','design.json'),'utf8'));
  const {estimates}=graph.derived.arrangements.find(one=>one.assembly==='plant/CAB-IO');
  const {page,errors}=await open('cabinet-io');
  await enter(page,'plant/CAB-IO');await view(page,'layout');
  const plate=await page.locator('#canvas [data-placed]').first().elementHandle();
  // At rest no wire is drawn: the plate is the parts as mounted.
  assert.equal(await page.locator('#canvas g[data-wire]').count(),0);
  await page.locator('.pin-region[data-port-id="plant/CAB-IO/X1.L:1"]').hover({timeout:5000});
  await page.keyboard.press('Shift+t');
  assert.equal(await page.locator('#trace').isVisible(),true);
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await page.mouse.move(1,1);
  await page.locator('.pin-region[data-port-id="plant/CAB-IO/X1.L:1"]').dispatchEvent('click');await ready(page);
  const pin='plant/CAB-IO/X1.L:1';
  const direct=graph.derived.conductors.filter(one=>[...one.a.lands,...one.b.lands].includes(pin));
  const local=estimates.filter(e=>direct.some(one=>one.id===e.conductor) && e.route?.length>1);
  assert.deepEqual(await page.locator('#canvas g[data-wire]').evaluateAll(gs=>gs.map(g=>g.dataset.wire).sort()),
    local.map(one=>one.conductor).sort(),'only the wires at the picked port');
  await page.keyboard.press('t');await ready(page);
  assert.equal(await page.locator('#trace').isVisible(),false);
  // The node W1 is on, through every terminal it crosses.
  const w1net=graph.connections.find(c=>c.id.endsWith('connection:W1')).net;
  const nets=new Set(graph.derived.nodes.find(node=>node.nets.includes(w1net))?.nets || [w1net]);
  const followed=new Set(graph.connections.filter(one=>nets.has(one.net)).map(one=>one.id));
  const routed=estimates.filter(one=>followed.has(one.conductor) && one.route?.length>1);
  assert(routed.length>=2,'the +24 V net has several wires on the plate');
  assert.deepEqual(await page.locator('#canvas g[data-wire]').evaluateAll(gs=>gs.map(g=>g.dataset.wire).sort()),
    routed.map(one=>one.conductor).sort(),'each wire on the net, and only those');
  // Each stands forward, in its insulation colour, and its ducts with it.
  const w1=page.locator('#canvas g[data-wire$="connection:W1"]');
  assert.equal(await w1.evaluate(g=>g.classList.contains('on-trace')),true);
  assert.match(await w1.locator('.wire-paint').first().getAttribute('style'),/--wire:/);
  for (const duct of new Set(routed.flatMap(one=>one.ducts||[])))
    assert.equal(await page.locator(`#canvas g[data-duct="${duct}"]`).evaluate(g=>g.classList.contains('on-trace')),true,duct);
  // It names itself and the length it covers.
  const one=routed.find(e=>e.conductor.endsWith('connection:W1'));
  assert.match(await w1.locator('.panel-wire-label').textContent(),new RegExp(`^W1 · ${Math.round(one.length*10)/10} mm$`));
  // A click on it selects the wire, and follows that wire alone: the rest
  // of the net goes back, and W1 is what the bottom bar names.
  await w1.locator('.edge-hit').dispatchEvent('click');await ready(page);
  assert(await plate.evaluate(part=>part.isConnected),'following a net then a wire keeps the mounted parts');
  const w1id='plant/CAB-IO/connection:W1';
  assert.equal((await state(page)).selected,`connections:${w1id}`);
  assert.equal((await state(page)).followed,w1id);
  assert.deepEqual(await page.locator('#canvas g[data-wire]').evaluateAll(gs=>gs.map(g=>g.dataset.wire)),[w1id]);
  assert.match(await page.locator('#followed-name').textContent(),/^W1( · |$)/);
  // Only the terminals it lands on stand forward.
  const lands=['a','b'].flatMap(end=>graph.derived.conductors.find(c=>c.id===w1id)[end].lands);
  assert.equal(Number(await page.locator('#canvas').getAttribute('data-highlighted')),lands.length);
  // The same trace is available directly from the wire.
  await page.locator('#trace-open').click();
  await page.locator('#trace-close').click();await ready(page);
  assert.equal(await page.locator('#canvas g[data-wire]').count(),routed.length);
  // Stopping the trace takes the wires away again.
  await page.keyboard.press('Escape');await ready(page);
  assert.equal(await page.locator('#canvas g[data-wire]').count(),0);
  assert.deepEqual(errors,[]);await page.close();
});

test('a part on a face lights up when the wire to it is followed, though the wire is not drawn there',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/STATION');await enter(page,'plant/STATION/CAB-1');await view(page,'layout');
  const lamp=page.locator('#canvas [data-on-face="plant/STATION/CAB-1/H1"]');
  assert.equal(await lamp.evaluate(rect=>rect.classList.contains('highlight')),false);
  // W15 runs from K3 to the door lamp: it has no route on the plate. The
  // wire's name is beside its mark from 430 px.
  await widen(page,480);
  await page.locator('.pin-region[data-port-id="plant/STATION/CAB-1/K3:1"]').first().dispatchEvent('click');await ready(page);
  await page.locator('#tab-panel button[data-connection="plant/STATION/CAB-1/connection:W15"]').first().click();await ready(page);
  assert.equal((await state(page)).followed,'plant/STATION/CAB-1/connection:W15');
  assert.equal(await lamp.evaluate(rect=>rect.classList.contains('highlight')),true,'the lamp it lands on');
  assert.equal(await page.locator('#canvas g[data-face="door"]').evaluate(g=>g.classList.contains('on-trace')),true,'its face stands forward');
  const button=page.locator('#canvas [data-on-face="plant/STATION/CAB-1/S1"]');
  assert.equal(await button.evaluate(rect=>rect.closest('.off-trace')!==null),true,'the button beside it stands back');
  assert.deepEqual(errors,[]);await page.close();
});

test('the bill of materials states each part\'s record as fields, never as JSON',async()=>{
  const {page,errors}=await open('cabinet-io');
  await enter(page,'plant/CAB-IO');await view(page,'bom');
  const row=page.locator('#report tr[data-bom-row]').filter({hasText:'EK1100'});
  assert.equal(await row.locator('.bom-title').textContent(),'Beckhoff EK1100');
  assert.equal(await page.locator('.bom-field').count(),0);
  await row.locator('.bom-part').click();
  const fields=await page.locator('.bom-details .bom-field').evaluateAll(all=>all.map(one=>[one.querySelector('dt')?.textContent,one.querySelector('dd')?.textContent]));
  assert.deepEqual(fields,[['kind','bus-coupler'],['width','44 mm'],['height','100 mm'],['depth','68 mm']]);
  assert.doesNotMatch(await page.locator('#report').innerText(),/[{}]|"unit"/,'no record is printed as JSON');
  assert.deepEqual(errors,[]);await page.close();
});

test('pointing at a module in the browser shows its sheet beside it, and the open sheet is the marked row',async()=>{
  const {page,errors}=await open('methalox');
  await browse(page);
  assert.equal(await page.locator('#instances [aria-current="location"]').getAttribute('data-instance'),'plant');
  await page.locator('#instances button[data-toggle="plant/STATION"]').click();
  await page.locator('#instances .tree-row[data-path="plant/STATION/SKID-1"]').hover();
  const card=page.locator('#tree-preview');
  await card.waitFor({state:'visible'});
  assert.equal(await card.locator('.tree-preview-head').textContent(),'SKID-1');
  await page.waitForFunction(()=>document.querySelectorAll('#tree-preview-canvas g[data-instance]').length>0);
  assert.equal(await card.locator('#tree-preview-canvas g[data-instance="plant/STATION/SKID-1/JB-1"]').count(),1,'its own parts');
  const [tree,shown]=await Promise.all([page.locator('#browser').boundingBox(),card.boundingBox()]);
  assert(shown.x>=tree.x+tree.width,'beside the browser, over nothing in it');
  // It shows; it does not select, enter or follow.
  assert.equal((await state(page)).scope,'plant');
  assert.equal(await selectedPath(page),'');
  await page.mouse.move(800,700);
  await card.waitFor({state:'hidden'});
  // An assembly says its kind at the row's end.
  assert.equal(await page.locator('#instances button[data-instance="plant/STATION/CAB-1"] .tree-kind').textContent(),'cabinet');
  assert.equal(await page.locator('#instances button[data-instance="plant/STATION/W-FLD-1"] .tree-kind').textContent(),'harness');
  await enter(page,'plant/STATION');
  assert.equal(await page.locator('#browser').isHidden(),true,'choosing a module puts the browser away');
  assert.equal(await page.locator('#instances [aria-current="location"]').getAttribute('data-instance'),'plant/STATION');
  assert.deepEqual(errors,[]);await page.close();
});

test('cabinet I/O example exposes every sourced library product and traces a terminal to the field',async()=>{
  const graph=JSON.parse(readFileSync(artifact('cabinet-io','design.json'),'utf8'));
  const expected=['EK1100','EL1008','EL2008','EL3054','EL3204','EL9187','EL9011',
    '2002-1201','2002-1204','2002-1207','2002-1401','2002-1611','2002-405'];
  const products=new Map(graph.instances.filter(instance=>['Beckhoff','WAGO'].includes(instance.aspects?.part?.manufacturer))
    .map(instance=>[instance.aspects.part.mpn,instance]));
  assert.deepEqual([...products.keys()].sort(),expected.sort(),'the example includes the whole added product catalogue');
  const {page,errors}=await open('cabinet-io');
  await enter(page,'plant/CAB-IO');
  for (const instance of graph.instances.filter(instance=>instance.aspects?.part?.manufacturer==='WAGO')) {
    const body=page.locator(`#canvas g[data-instance="${instance.path}"]`);
    assert.equal(await body.count(),1,`${instance.path}: terminal hardware keeps its own visible body`);
    // One place per port, but ports joined inside the block and on one net are one place.
    assert.equal(await body.locator('rect.socket').count(),PF.componentLeads(PF.index(graph),instance.path).length);
  }
  assert.equal(await page.locator('#canvas g[data-instance^="junction:"]').count(),0,'folded terminal blocks do not leave anonymous endpoints');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-cabinet-io.png')});
  for (const [mpn,instance] of products) {
    await browse(page);await page.locator('#search').fill(instance.path);
    await page.locator(`#results button[data-result-id="${instance.path}"]`).click();await ready(page);
    assert.equal(await selectedPath(page),instance.path);
    await page.locator('#tab-bar .tab[data-tab="About"]').click();
    assert.match(await page.locator('#tab-panel').innerText(),new RegExp(mpn));
    assert.equal(await page.locator('#tab-panel .datasheet-link').count(),1);
  }
  await browse(page);await page.locator('#search').fill('');
  const rtd=products.get('EL3204');
  await follow(page,`${rtd.path}:1`);
  const circuit=graph.derived.nodes.find(node=>node.ports.includes(`${rtd.path}:1`));
  assert(circuit.ports.includes('plant/TT-101:1'),'the port reaches the field probe through its wires and terminal block');
  assert.equal(Number(await page.locator('#canvas').getAttribute('data-highlighted')),circuit.ports.length);
  assert.equal(await page.locator('#picture .pin-region.highlight').count(),1,'the picture marks the followed port');
  await page.screenshot({path:join(root,'out/viewer-cabinet-io-port.png')});
  assert.deepEqual(errors,[]);await page.close();
});

test('continuity inside a component is drawn as the node it is, not as a fan of wires',async()=>{
  const {page,errors}=await open('cabinet-io');
  await enter(page,'plant/CAB-IO');
  // One entry per pin a part's net joins: the electrical lens paints a
  // casing and a colour over the same route, and both carry the join.
  const routes=id=>page.locator(`#canvas g[data-instance="${id}"] path.internal-connection[data-join]`)
    .evaluateAll(nodes=>Object.fromEntries(nodes.map(node=>[node.dataset.join,node.getAttribute('d')])));
  // A spine turns on eased corners; the control point of each turn is the
  // corner itself, so the two controls name the spine and the row it reaches.
  const spineOf=d=>{
    const corners=[...d.matchAll(/Q(-?[\d.]+),(-?[\d.]+)/g)].map(m=>({x:Number(m[1]),y:Number(m[2])}));
    const end=/(-?[\d.]+),(-?[\d.]+)$/.exec(d);
    const level=/^M(-?[\d.]+),(-?[\d.]+) L(-?[\d.]+),\2 L(-?[\d.]+),\2$/.exec(d);
    if (level) return {x:Number(level[3]),y:Number(level[2]),end:Number(level[4])};
    return corners.length===2 && corners[0].x===corners[1].x ? {x:corners[0].x,y:corners[1].y,end:Number(end[1])} : null;
  };
  // A jumper bar, every pin a leg on one net, is the node it makes: drawn as
  // its dot, with nothing inside it.
  const jumper=page.locator('#canvas g[data-instance="plant/CAB-IO/X1.J"]');
  assert.deepEqual(await routes('plant/CAB-IO/X1.J'),{},'a joint draws no join inside it');
  assert.equal(await jumper.locator('rect.box').count(),0,'and no box');
  assert.equal(await jumper.locator('.junction-dot').count(),1,'but the dot that selects it');
  // The supply points of an analog terminal are one net of five points: the
  // +24 V power contact and the four points it feeds. It is drawn as the one
  // node it is, the contact on one side reaching every point through one
  // spine, and not as a chain from point to point that the part does not have.
  const supply=Object.values(await routes('plant/CAB-IO/K3'));
  const start=d=>Number(/^M ?(-?[\d.]+)/.exec(d)[1]);
  assert.equal(supply.length,4,`one net of five points is four reaches from the first: ${supply}`);
  assert(supply.every(d=>spineOf(d)),`a node is drawn orthogonally: ${supply}`);
  assert.equal(new Set(supply.map(start)).size,1,'every reach starts at the power contact');
  assert.equal(new Set(supply.map(d=>spineOf(d).x)).size,1,'and they share one spine');
  assert.equal(new Set(supply.map(d=>spineOf(d).end)).size,1,'to the side the supply points are on');
  await page.close();
  // Ports of a connector are separate nodes across one housing: each
  // contact is a row of its own, and no line inside the housing joins two.
  const mated=await open('harness');
  await enter(mated.page,'plant/MATED-PAIR');
  const housing=mated.page.locator('#canvas g[data-instance="plant/MATED-PAIR/X1"]');
  assert.equal(await housing.locator('path.internal-connection').count(),0,'nothing inside the housing commons its contacts');
  const rows=await contacts(mated.page,'plant/MATED-PAIR/X1');
  assert.deepEqual(rows.map(one=>one.pin),['1','2','3','4'],'every cavity of the housing is its own row');
  assert.equal(new Set(rows.map(one=>one.ports[0].y)).size,4);
  assert.deepEqual(errors,[]);assert.deepEqual(mated.errors,[]);await mated.page.close();
});

test('a name Pathfinder composed reads back the way it was written',async()=>{
  const graph=JSON.parse(readFileSync(artifact('cabinet-io','design.json'),'utf8'));
  // X1.N5 has a dot in its own name, so the separator between the instance and
  // the port is escaped to keep the ID unique. That escaping is identity, not
  // language, and it must not reach anything anyone reads.
  const net=graph.nets.find(net=>net.id.endsWith('net:X1%2EN5.jumper'));
  assert(net,'the composed ID keeps the escaping that makes it unique');
  assert.equal(net.name,'X1.N5.jumper');
  assert(!graph.nets.some(net=>net.name?.includes('%2E')),'no name carries Pathfinder’s own escaping');
  const {page,errors}=await open('cabinet-io');
  await pick(page,'plant/CAB-IO/X1.N5');
  // Its net is named in the Net column, shown from 540 px.
  await widen(page,600);
  assert.match(await page.locator('#tab-panel').innerText(),/X1\.N5\.jumper/);
  assert.doesNotMatch(await page.locator('#inspector').innerText(),/%2E/);
  assert.deepEqual(errors,[]);await page.close();
});

test('explicit stand traces the named temperature circuit across assemblies',async()=>{
  const {page,errors}=await open('explicit');
  await follow(page,'plant/CAB-1/A_RTD:1');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),'10');
  await enter(page,'plant/JB-1');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),'10');
  assert.deepEqual(errors,[]);
  await page.close();
});

test('picking, tracing and marking reuse the sheet and restore the original wire order',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/STATION/CAB-1');
  const shape=page.locator('#canvas [data-instance="plant/STATION/CAB-1/K4"] > .box');
  const before=await shape.elementHandle();
  const wires=()=>page.locator('#canvas > [data-edge-id]').evaluateAll(lines=>lines.map(line=>line.dataset.edgeId));
  const order=await wires();
  await page.evaluate(()=>performance.clearMeasures('pf:arrange'));
  await shape.focus();
  await page.keyboard.press('Enter');await ready(page);
  assert(await before.evaluate(box=>document.activeElement===box && box.classList.contains('selected')));
  await page.evaluate(()=>document.querySelector('pf-drawing').api.mark(['plant/STATION/CAB-1/K4']));
  assert(await before.evaluate(box=>box.parentElement.hasAttribute('data-marked')));
  await page.locator('#tab-panel tr[data-net] td:first-child').first().click();await ready(page);
  assert(await page.locator('#canvas > [data-edge-id].on-trace').count()>0);
  await pick(page,'plant/STATION/CAB-1/K3');
  assert.equal(await page.locator('#canvas > .picked-part').count(),1);
  assert(await before.evaluate(box=>box.isConnected && !box.classList.contains('selected')));
  await page.keyboard.press('Escape');
  await page.evaluate(()=>document.querySelector('pf-drawing').api.clearMarks());
  await page.locator('#canvas').dispatchEvent('click');await ready(page);
  assert.equal(await page.locator('#canvas :is(.highlight,.selected,.picked-part,[data-marked])').count(),0);
  assert.deepEqual(await wires(),order);
  assert.equal(await page.evaluate(()=>performance.getEntriesByName('pf:arrange').length),0);
  assert.deepEqual(errors,[]);await page.close();
});

// Selecting and following are two mechanics, and only following lights the
// drawing: the subject stands forward with what it reaches, the rest back.
test('selecting hardware reads it, following a net traces it, and only the trace is highlighted',async()=>{
  const {page,errors}=await open('methalox');
  const canvas=()=>page.locator('#canvas');
  await enter(page,'plant/STATION/CAB-1');
  assert.equal(await canvas().getAttribute('data-following'),null);
  await pick(page,'plant/STATION/CAB-1/K4');
  assert.equal(await canvas().getAttribute('data-following'),null,
    'choosing a component highlights nothing: the highlight is spent on traces');
  assert.equal(await canvas().getAttribute('data-highlighted'),'0');
  assert.equal(await page.locator('#canvas g[data-instance="plant/STATION/CAB-1/K4"] rect.box.selected').count(),1,
    'it carries the selection ground, which says nothing about connection');
  assert.equal(await page.locator('#canvas rect.box.highlight').count(),0);
  // Following from the Pinout table traces the node everywhere.
  await page.locator('#tab-panel tr[data-net] td:first-child').first().click();await ready(page);
  assert.equal(await selectedPath(page),'plant/STATION/CAB-1/K4','a followed net leaves the part selected');
  assert.equal(await canvas().getAttribute('data-following'),'true');
  assert(Number(await canvas().getAttribute('data-highlighted'))>0);
  assert(await page.locator('#canvas rect.box.highlight').count()>0,'the hardware it runs through is marked');
  assert(await page.locator('#canvas > g:not(.on-trace)').count()>0,
    'and the rest of the sheet stands back rather than going away');
  // Reading the parts it passes through never loses the trace.
  const following=await canvas().getAttribute('data-highlighted');
  await pick(page,'plant/STATION/CAB-1/K6');
  assert.equal(await canvas().getAttribute('data-highlighted'),following,
    'reading a component never disturbs the node being followed');
  await page.locator('#stop').click();await ready(page);
  assert.equal(await canvas().getAttribute('data-following'),null,'Stop puts the whole sheet back');
  assert.equal(await selectedPath(page),'plant/STATION/CAB-1/K6');
  assert.deepEqual(errors,[]);await page.close();
});

test('the Pinout table names the conductor at each port, and the conductor its colour',async()=>{
  const {page,errors}=await open('harness');
  await pick(page,'plant/DATA-LINK/X1');
  // The conductor's name is beside its mark from 430 px.
  await widen(page,480);
  const built=page.locator('#tab-panel table.connections td[data-column="Via"] [data-connection]');
  assert(await built.count()>0,'a port with a conductor on it names it');
  const id=await built.first().getAttribute('data-connection');
  await built.first().click();await ready(page);
  assert.equal(await selectedPath(page),`connections:${id}`);
  await page.locator('#tab-bar .tab[data-tab="About"]').click();
  assert.match(await page.locator('#tab-panel dl.facts').first().innerText(),/^colour\s+[A-Z]{2}(\/[A-Z]{2})*$/m,'the conductor says its colour');
  assert.deepEqual(errors,[]);await page.close();
});

test('offline assembly navigation, highlighting, and search',async()=>{
  const {page,errors}=await open('one');
  const requests=[];page.on('request',r=>requests.push(r.url()));
  assert(await page.locator('#canvas g[data-instance="plant/CAB-1"]').count());
  await follow(page,'plant/CAB-1/A_RTD:1');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),'10',
    'Trace follows the whole node, across the drawings it reaches');
  assert.equal(await page.locator('#followed').isVisible(),true);
  const geometry=()=>page.evaluate(()=>Object.fromEntries([...document.querySelectorAll('#canvas g[data-instance]')]
    .map(g=>[g.dataset.instance,g.getAttribute('transform')+' '+g.querySelector('rect.box')?.getAttribute('height')])));
  const highlighted=await geometry();
  for(const id of ['plant/CAB-1','plant/W-FIELD-1'])
    assert.equal(await page.locator(`#canvas g[data-instance="${id}"] rect.box.highlight`).count(),1,
      `${id} carries part of the node`);
  assert.equal(await page.locator('#canvas .badge').count(),0,'a highlight adds no labels to a box');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-root.png'),fullPage:true});
  await page.locator('#stop').click();await ready(page);
  assert.equal(await page.locator('#canvas rect.box.highlight').count(),0,'Stop clears the highlight');
  assert.deepEqual(await geometry(),highlighted,'highlighting never moves or resizes a box');
  await enter(page,'plant/W-FIELD-1');
  await browse(page);await page.locator('#search').fill('TT-101');
  await page.locator('#results button[data-result-id="plant/TT-101"]').click();await ready(page);
  assert.equal(await selectedPath(page),'plant/TT-101');
  assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant/W-FIELD-1');
  await page.waitForTimeout(1200);
  assert.deepEqual(requests,[],'file previews must not fetch anything');assert.deepEqual(errors,[]);
  await page.screenshot({path:join(root,'out/viewer-acceptance.png'),fullPage:true});
  await page.close();
});

test('a module above the open one is a press away, and Back goes the way the reader came',async()=>{
  const {page,errors}=await open('complete-placements');
  const scopeIs=id=>page.waitForFunction(id=>{const c=document.getElementById('canvas');return c.dataset.render&&c.dataset.scope===id;},id);
  await pick(page,'plant/CAB-1');await page.keyboard.press('Escape');
  await enter(page,'plant/NESTED/BANK');await page.keyboard.press('Escape');
  assert.deepEqual(await crumbs(page),['plant','NESTED','BANK']);
  assert.match(page.url(),/#plant\/NESTED\/BANK$/,'the address names the module open');
  // The open module is no way up; the two above it are.
  assert.deepEqual(await page.locator('#crumbs [data-crumb]').evaluateAll(all=>all.map(one=>one.dataset.crumb)),['plant','plant/NESTED']);
  await page.locator('#crumbs [data-crumb="plant/NESTED"]').click();await scopeIs('plant/NESTED');
  assert.deepEqual(await crumbs(page),['plant','NESTED']);
  assert.equal(await page.locator('#browser').isHidden(),true,'going up opens no browser');
  // Back and Forward (the browser's, a mouse's side buttons) walk the modules
  // the reader went through, and Back returns what was selected there.
  await page.goBack();await scopeIs('plant/NESTED/BANK');
  await page.goBack();await scopeIs('plant');
  assert.equal(await selectedPath(page),'plant/CAB-1','the root is returned to with its selection');
  assert.equal(new URL(page.url()).hash,'','the root is the page alone');
  await page.goForward();await scopeIs('plant/NESTED/BANK');
  await page.goForward();await scopeIs('plant/NESTED');
  // A reload opens the module the address names.
  await page.reload();await scopeIs('plant/NESTED');
  await page.locator('#crumbs [data-crumb="plant"]').click();await scopeIs('plant');
  assert.deepEqual(errors,[]);await page.close();
});

test('the browser separates expansion and opening while preserving branches and keyboard focus',async()=>{
  const {page,errors}=await open('one');
  await browse(page);
  const toggle=path=>page.locator(`#instances button[data-toggle="${path}"]`);
  const choose=path=>page.locator(`#instances button[data-instance="${path}"]`);
  // A module with modules inside has a toggle; Space opens its branch and
  // keeps the focus there, opening no sheet.
  await toggle('plant/CAB-1').focus();
  await page.keyboard.press('Space');
  assert.equal(await toggle('plant/CAB-1').getAttribute('aria-expanded'),'true');
  assert(await toggle('plant/CAB-1').evaluate(el=>el===document.activeElement));
  assert.equal(await page.evaluate(()=>document.getElementById('canvas').dataset.scope),'plant');
  assert.equal(await selectedPath(page),'');
  // The browser lists modules: a part is in its sheet, not in the outline,
  // and a module with no modules inside has no toggle.
  assert.equal(await choose('plant/CAB-1/A_RTD').count(),0);
  assert.equal(await toggle('plant/W-FIELD-1').count(),0);
  // Enter on a module opens it, and clears the selection.
  await choose('plant/W-FIELD-1').focus();
  await page.keyboard.press('Enter');
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.scope==='plant/W-FIELD-1');await ready(page);
  assert.equal(await selectedPath(page),'');
  await browse(page);
  assert.equal(await toggle('plant/CAB-1').getAttribute('aria-expanded'),'true','opening keeps other branches as they were');
  await page.screenshot({path:join(root,'out/viewer-tree-dark.png')});
  await theme(page,'light');
  await page.screenshot({path:join(root,'out/viewer-tree-light.png')});
  assert.deepEqual(errors,[]);await page.close();
});

test('search shows parent context and selects a result without moving the drawing',async()=>{
  const {page,errors}=await open('one');
  await browse(page);await page.locator('#search').fill('W1');
  const result=page.locator('#results button[data-result-id="plant/W-FIELD-1/W1"]');
  assert.equal(await result.locator('.result-name').textContent(),'W1');
  assert.equal(await result.locator('.result-context').textContent(),'plant/W-FIELD-1');
  assert.equal(await page.locator('#results button[data-result-id*="net:"]').count(),0,'search lists things, not nets');
  await result.click();await ready(page);
  assert.equal(await page.evaluate(()=>document.getElementById('canvas').dataset.scope),'plant');
  assert.equal(await selectedPath(page),'plant/W-FIELD-1/W1');
  await page.setViewportSize({width:720,height:900});
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  assert.deepEqual(errors,[]);await page.close();
});

test('the viewer follows the system theme, and its two pane heads end on one rule',async()=>{
  const {page,errors}=await open('methalox');
  assert.equal(await page.evaluate(()=>document.documentElement.dataset.theme),'dark');
  await page.emulateMedia({colorScheme:'light'});
  await page.locator('#theme .theme-moon').waitFor();
  await page.emulateMedia({colorScheme:'dark'});
  await page.locator('#theme .theme-sun').waitFor();
  for (const path of ['plant/STATION/CAB-1/K4','plant/STATION/CAB-1','plant/VEHICLE/W-VEH-1/W1']) {
    await pick(page,path);
    const heads=await page.evaluate(()=>['.toolbar','#identity .identity-name'].map(selector=>{
      const box=document.querySelector(selector).getBoundingClientRect();
      return [selector,Math.round(box.top),Math.round(box.height)];
    }));
    for (const [selector,top,height] of heads) {
      assert.equal(top,0,`${selector} starts at the top`);
      assert.equal(height,44,`${selector} is a head high`);
    }
  }
  assert.deepEqual(errors,[]);await page.close();
});

// The domain is a pair of folder tabs on the sheet, hanging from the
// toolbar's rule at its left edge: out of the toolbar's row, so the row
// holds the same controls in the same places whether the tabs are there.
test('the views are on the left of the toolbar, the domain and the zoom on its right, the breadcrumb a card over the sheet',async()=>{
  const {page,errors}=await open('methalox');
  const place=()=>page.evaluate(()=>{
    const box=id=>document.getElementById(id).getBoundingClientRect();
    const bar=document.querySelector('.toolbar').getBoundingClientRect(), sheet=document.querySelector('.drawing').getBoundingClientRect();
    return {tabs:Math.round(box('view-choices').left-bar.left),zoom:Math.round(bar.right-box('zoom').right),
      domainInRow:box('domain-choices').top>=bar.top && box('domain-choices').bottom<=bar.bottom,
      order:box('view-choices').left<box('domain-choices').left && box('domain-choices').left<box('zoom').left,bar:Math.round(bar.height),
      crumb:[Math.round(box('breadcrumb').left-sheet.left),Math.round(box('breadcrumb').top-sheet.top)]};
  });
  const at=await place();
  assert.deepEqual(at,{tabs:0,zoom:0,domainInRow:true,order:true,bar:44,crumb:[12,12]});
  await page.locator('[data-domain-choice="fluidic"]').click();await ready(page);
  assert.deepEqual(await place(),at,'switching the domain moves nothing');
  // Going down the tree lengthens the breadcrumb, over the sheet: the toolbar stays put.
  await enter(page,'plant/VEHICLE');
  assert.deepEqual(await place(),at,'going down the tree moves nothing');
  // Pointing at the breadcrumb opens the browser, and leaving puts it away;
  // a press keeps it open.
  await page.mouse.move(600,600);
  await page.locator('#scope-button').hover();
  await page.locator('#browser').waitFor({state:'visible'});
  await page.mouse.move(600,600);
  await page.locator('#browser').waitFor({state:'hidden'});
  await page.locator('#scope-button').click();
  await page.mouse.move(600,600);await page.waitForTimeout(400);
  assert.equal(await page.locator('#browser').isVisible(),true,'a press keeps it open');
  await page.keyboard.press('Escape');
  // Fit, zoom, collapse and expand are icons that say what they do.
  for (const id of ['zoom-out','zoom-in','fit','collapse-all','expand-all']) {
    const control=page.locator(`#${id}`);
    assert.equal((await control.textContent()).trim(),'',id);
    assert.equal(await control.locator('svg').count(),1,id);
    assert(await control.getAttribute('aria-label'),id);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('comparison shows added and removed instances, ports and edges',async()=>{
  for(const [name,state] of [['two','added'],['removed','removed']]) {
    const {page,errors}=await open(name);
    assert(await page.locator(`#canvas g[data-instance="plant/TT-102"] rect.${state}`).count());
    assert(await page.locator(`#canvas path.edge.${state},#canvas .wire-paint.${state}`).count());
    assert.match(await hoverOf(page,`g[data-instance="plant/TT-102"] rect.${state}`),new RegExp(`${state[0].toUpperCase()+state.slice(1)} since the previous build`));
    assert(await page.locator('#canvas [data-frame-toggle="plant/CAB-1"][data-affected]').count());
    await enter(page,'plant/CAB-1');
    assert(await page.locator(`rect.socket[data-port-id="plant/CAB-1/A_RTD:3"].${state}`).count());
    // A removed port is followed through the build that still has it.
    await follow(page,'plant/CAB-1/A_RTD:3');
    assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),'10');
    if (state==='removed') assert.match(await page.locator('#followed-name').textContent(),/\(previous build\)$/);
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
    await browse(page);
    // CAB-1 is open in the tree from entering it; close it on purpose.
    if (await page.locator('#instances button[data-toggle="plant/CAB-1"]').getAttribute('aria-expanded')==='true')
      await page.locator('#instances button[data-toggle="plant/CAB-1"]').click();
    fail=true;await page.waitForFunction(()=>document.getElementById('freshness').textContent==='Not watching');
    assert.equal(await page.locator('#crumbs .crumb').first().textContent(),'plant');
    content=readFileSync(artifact('two','design.json'),'utf8');fail=false;
    await page.waitForFunction(()=>document.querySelector('rect.socket[data-port-id="plant/CAB-1/A_RTD:3"]'));await ready(page);
    assert.equal(await page.evaluate(()=>document.getElementById('canvas').dataset.scope),'plant/CAB-1');
    assert.equal(await page.locator('#instances button[data-toggle="plant"]').getAttribute('aria-expanded'),'true','live updates preserve unrelated expanded branches');
    assert.equal(await page.locator('#instances button[data-toggle="plant/CAB-1"]').getAttribute('aria-expanded'),'false','live updates preserve deliberately collapsed branches');
    const hostile=JSON.parse(content);const card=hostile.instances.find(i=>i.path==='plant/CAB-1/A_RTD');card.attributes={...card.attributes,tag:'<img src=x onerror="window.injected=1">'};content=JSON.stringify(hostile);
    await page.waitForTimeout(1300);
    await page.locator('#canvas g[data-instance="plant/CAB-1/A_RTD"] rect.box').click();await ready(page);
    // A tag is one of the instance's values, shown as text in About.
    await page.locator('#tab-bar .tab[data-tab="About"]').click();
    assert.match(await page.locator('#tab-panel dl.facts').first().textContent(),/<img src=x/);
    assert.equal(await page.evaluate(()=>window.injected),undefined);
    assert.equal(await page.locator('#inspector img').count(),0);assert(hits>=3);assert.deepEqual(errors,[]);
  } finally {await page.close();await new Promise(resolve=>server.close(resolve));}
});

test('Alt-click on a line of Source opens it in the reader\'s editor, where pf watch knows one',async()=>{
  const dir=commentedProject('edited'), opened=join(dir,'opened');
  writeFileSync(join(dir,'editor'),`#!/bin/sh\nprintf '%s\\n' "$@" > '${opened}'\n`);chmodSync(join(dir,'editor'),0o755);
  const served=await watching(dir,'--editor',`${join(dir,'editor')} {file} {line} {column}`);
  const page=await browser.newPage({viewport:{width:1600,height:1000}});const errors=[];page.on('pageerror',e=>errors.push(e.message));
  const editor=async()=>{
    await page.waitForFunction(()=>/^Opened /.test(document.querySelector('.source-status')?.textContent||''));
    const said=readFileSync(opened,'utf8').trim().split('\n');rmSync(opened);return said;
  };
  try {
    await page.goto(served.address+'/');await ready(page);
    await view(page,'source');
    await page.locator('.source-editor').waitFor();
    assert.equal(await page.locator('.source-editor').getAttribute('aria-label'),'Open plant.star at line 1 in editor (Alt-click a line)');
    // Alt-click opens the line at the character clicked.
    await page.locator('.source-line[data-line="2"] .tok-string').click({modifiers:['Alt']});
    const [file,line,column]=await editor();
    assert.equal(file,realpathSync(join(dir,'plant.star')));
    assert.equal(line,'2');
    assert(Number(column)>=11 && Number(column)<=15,`"K1" is at columns 11 to 14: ${column}`);
    assert.equal(await page.locator('.source-status').textContent(),'Opened plant.star:2 in editor');
    // A file a name led to opens as itself; the button opens the line picked.
    await page.locator('.source-line[data-line="1"] .source-name',{hasText:'"child.star"'}).click({modifiers:['Control']});await ready(page);
    await page.locator('.source-editor').click();
    assert.deepEqual(await editor(),[realpathSync(join(dir,'child.star')),'1','1']);
    assert.deepEqual(errors,[]);
  } finally { await page.close(); served.stop(); }
  // A page from a file has no server to open anything.
  const {page:saved,errors:none}=await open('junction');
  await view(saved,'source');
  assert.equal(await saved.locator('.source-editor').count(),0);
  assert.deepEqual(none,[]);await saved.close();
});

test('a page opened from a file keeps no comments and offers none',async()=>{
  const {page,errors}=await open('junction');
  await page.keyboard.press('c');
  assert(await page.locator('#comments-open').isHidden());
  assert.equal(await page.locator('.identity-comment').count(),0);
  assert(!await page.evaluate(()=>document.getElementById('comment-composer').open));
  assert.deepEqual(errors,[]);await page.close();
});
