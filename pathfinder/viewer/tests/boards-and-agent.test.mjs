// Boards in Layout, the view and 3D, and an agent working the viewer through its bridge.
import test, {before, after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {setUp, tearDown, pf, build, artifact, theme, ready, open, enter, view, domain, selectedPath, follow, pick, sidebar, state, hoverOf, drag, boardPoint, FC, zoneTabs, zoneDrawing, relay, act} from './browser.mjs';

before(setUp);
after(tearDown);
test('a board is drawn as it is laid out, its parts named as the sheet names them',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,FC);await view(page,'layout');
  const canvas=page.locator('#canvas');
  assert.equal(await canvas.getAttribute('data-provider'),'board');
  assert.equal(await canvas.getAttribute('data-availability'),'ready');
  const board=JSON.parse(readFileSync(artifact('methalox','design.json'),'utf8')).derived.boards.find(one=>one.assembly===FC);
  // Every footprint that is a part is named by its path below the board,
  // never by the reference KiCad renumbered.
  const names=await page.locator('#canvas .board-part').evaluateAll(gs=>gs.map(g=>[g.dataset.instance,g.textContent]));
  assert.equal(names.length,board.footprints.filter(one=>one.instance).length);
  for (const [path,name] of names) assert.equal(name,path.slice(FC.length+1));
  const u2=board.footprints.find(one=>one.instance===`${FC}/U2`);
  assert.notEqual(u2.reference,'U2','pcb renumbered it, so the name cannot be the reference');
  assert.equal(await page.locator(`#canvas .board-part[data-instance="${FC}/U2"]`).textContent(),'U2');
  // The outer copper is shown; the inner planes wait to be asked for, and
  // KiCad's silkscreen is off until it is.
  assert.deepEqual((await canvas.getAttribute('data-layers')).split(' ').sort(),['B.Cu','F.Cu','fabrication','names','ratsnest']);
  assert.equal(await page.locator('[data-board-control="layer:ratsnest"]').count(),0,'a board fully routed has no ratsnest to switch');
  assert.equal(await page.locator('#canvas .board-cu[data-layer="In1.Cu"]').count(),0);
  await page.locator('[data-board-control="layer:In1.Cu"]').click();await ready(page);
  assert.equal(await page.locator('#canvas .board-cu[data-layer="In1.Cu"] .fill').count()>0,true,'its plane is poured');
  assert.equal(await page.locator('[data-board-control="layer:In1.Cu"]').getAttribute('aria-pressed'),'true');
  await page.locator('[data-board-control="layer:silkscreen"]').click();await ready(page);
  assert.equal(await page.locator(`#canvas .board-silk .board-text:text-is("${u2.reference}")`).count(),1,'silkscreen prints what KiCad prints');
  // From the back the board is turned over: mirrored, and the back's
  // copper drawn over the front's.
  await page.locator('[data-board-control="side:back"]').click();await ready(page);
  assert.equal(await canvas.getAttribute('data-side'),'back');
  assert.equal(await page.locator('#canvas .board-cu').evaluateAll(gs=>gs.at(-1).dataset.layer),'B.Cu');
  assert.match(await page.locator('#board-mm').getAttribute('transform'),/^matrix\(-/);
  assert.equal(await page.locator('#canvas .board-silk').getAttribute('data-layer'),'B.SilkS');
  // Hovering says what is under the pointer: the node, then the part and
  // its port.
  const pad=`#canvas path.pad[data-port="${FC}/U2:1"]`;
  await page.locator('[data-board-control="side:front"]').click();await ready(page);
  const at=await boardPoint(page,pad);
  await page.mouse.move(at.x,at.y);
  await page.waitForFunction(()=>!document.getElementById('view-tip').hidden);
  assert.equal(await page.locator('#view-tip .view-tip-title').textContent(),'CH4-T-DRDY');
  await page.keyboard.press('t');
  assert.equal(await page.locator('#followed-name').textContent(),'CH4-T-DRDY');
  assert.equal(await page.locator('#trace').isVisible(),false);
  assert.match(await page.locator('#view-tip').textContent(),/U2 · 1/);
  assert.deepEqual(errors,[]);await page.close();
});

test('a pad on the board follows its node into the schematic and the 3D view, and a part picked in 3D is selected everywhere',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,FC);await view(page,'layout');
  const canvas=page.locator('#canvas');
  const boardLayer=await page.locator('#board-mm').elementHandle();
  const at=await boardPoint(page,`#canvas path.pad[data-port="${FC}/U2:1"]`);
  await page.mouse.click(at.x,at.y);await ready(page);
  assert(await boardLayer.evaluate(layer=>layer.isConnected),'lighting copper keeps the board in place');
  const net=`${FC}/net:CH4-T-DRDY`;
  assert.equal(await canvas.getAttribute('data-followed'),net);
  assert.equal(await page.locator('#followed-name').textContent(),'CH4-T-DRDY');
  // Its copper is lit on the board: the pads at both ends and the track
  // between them, and nothing on another node.
  const lit=await page.locator('#canvas .on-trace[data-node]').evaluateAll(all=>[...new Set(all.map(one=>one.dataset.node))]);
  assert.deepEqual(lit,[`node:${net}`]);
  assert.deepEqual(await page.locator('#canvas .pad.on-trace').evaluateAll(all=>all.map(one=>one.dataset.port).sort()),
    [`${FC}/CH4-T/U1:1`,`${FC}/U2:1`]);
  assert.equal(await page.locator('#canvas .track.on-trace').count()>0,true);
  // The schematic follows the same node.
  await view(page,'schematic');
  assert.equal(await canvas.getAttribute('data-followed'),net);
  // So does the 3D view, offered here because the build made this board a
  // scene.
  assert.equal(await page.locator('button[data-view-choice="scene"]').isDisabled(),false);
  await view(page,'scene');
  assert.equal(await canvas.getAttribute('data-provider'),'scene');
  assert.equal(await page.locator('#scene').isVisible(),true);
  assert.equal(await page.locator('#components').isHidden(),true);
  assert.equal(await canvas.getAttribute('data-followed'),net);
  // Its notes are folded into a corner.
  assert.match(await page.locator('#view-notes summary').textContent(),/^8 notes on this scene$/);
  // A part clicked in 3D is selected, and the Layout and the schematic
  // show the same selection.
  const part=`${FC}/LOX-P/R1`;
  const drawn=await page.locator('#scene').evaluate(c=>Number(c.dataset.drawn));
  await page.locator('[data-scene-control="top"]').click();
  await page.waitForFunction(n=>Number(document.getElementById('scene').dataset.drawn)>n,drawn);
  const seen=await page.evaluate(path=>document.getElementById('scene').locate({instance:path}),part);
  await page.mouse.click(seen.x,seen.y);await ready(page);
  assert.equal(await canvas.getAttribute('data-selected'),part);
  assert.equal(await canvas.getAttribute('data-followed'),net,'selecting a part on several nodes keeps the trace');
  await view(page,'layout');
  assert.equal(await page.locator(`#canvas .board-part.selected`).evaluateAll(gs=>gs.map(g=>g.dataset.instance)).then(all=>all.join()),part);
  assert.equal(await page.locator('#canvas .board-mark').count()>0,true);
  await view(page,'schematic');
  assert.equal(await canvas.getAttribute('data-selected'),part);
  // Copper clicked in 3D follows its node.
  await view(page,'scene');
  const gnd=`node:${FC}/net:+3V3`;
  const copper=await page.evaluate(node=>document.getElementById('scene').locate({node}),gnd);
  assert.ok(copper,'the +3V3 copper is in the scene');
  assert.deepEqual(errors,[]);await page.close();
});

test('3D is offered only where the build made a scene, and the toolbar moves its camera',async()=>{
  const {page,errors}=await open('board');
  // The plant has no scene of its own.
  assert.equal(await page.locator('button[data-view-choice="scene"]').isDisabled(),true);
  await enter(page,'plant/N1');
  assert.equal(await page.locator('button[data-view-choice="scene"]').isDisabled(),false);
  await view(page,'scene');
  const drawn=()=>page.locator('#scene').evaluate(c=>Number(c.dataset.drawn||0));
  const before=await drawn();
  await page.locator('#zoom-in').click();
  await page.waitForFunction(n=>Number(document.getElementById('scene').dataset.drawn)>n,before);
  // Nothing is drawn while nothing changes.
  const still=await drawn();
  await page.waitForTimeout(400);
  assert.equal(await drawn(),still);
  // Entering a part with no scene goes back to the schematic.
  await enter(page,'plant/N1/S1');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'schematic');
  assert.deepEqual(errors,[]);await page.close();
});

test('a part on a board is drawn in the view as its footprint alone: each pad the pin it is, numbered, with its drawings, fitted',async()=>{
  const {page,errors}=await open('methalox');
  const board=JSON.parse(readFileSync(artifact('methalox','design.json'),'utf8')).derived.boards.find(one=>one.assembly===FC);
  const footprint=path=>board.footprints.find(one=>one.instance===path);
  await pick(page,`${FC}/U2`);
  assert.deepEqual(await zoneTabs(page),[['layout',false,'true'],['3d',false,'false']]);
  const u2=await zoneDrawing(page);
  assert.equal(u2.face,'footprint');
  assert.equal(await page.locator('#preview-canvas').getAttribute('aria-label'),`Footprint of ${FC}/U2`);
  // Each of its 32 pads is drawn on the front copper, carries the port it
  // is, and is pressed as a cavity is; each is numbered, the number on the
  // pad of its port.
  const pads=footprint(`${FC}/U2`).pads;
  assert.equal(pads.length,32);
  assert.deepEqual(u2.pads.map(one=>one.port).sort(),pads.map(one=>one.port).sort());
  assert(u2.pads.every(one=>one.control&&one.layer==='F.Cu'&&!one.lit));
  assert.equal(u2.hidden,0,'at 360 px every number of a 0.8 mm pitch is read');
  assert.deepEqual(u2.numbers.map(one=>[one.number,one.port]).sort((a,b)=>a[0]-b[0]),
    pads.map(one=>[one.number,one.port]).sort((a,b)=>a[0]-b[0]));
  for (const label of u2.numbers) {
    const pad=u2.pads.find(one=>one.port===label.port);
    const [x,y]=[(label.left+label.right)/2,(label.top+label.bottom)/2];
    assert(x>pad.left&&x<pad.right&&y>pad.top&&y<pad.bottom,`${label.number} is on its pad`);
    assert(label.px>=8,`${label.number} is ${label.px} px`);
    // Its digits fit inside its pad, along the pad's longer side, and pads
    // never overlap, so neither do numbers. (A text's box is its line's,
    // taller than its digits, so boxes are no measure of that.)
    const across=Math.min(pad.width,pad.height), along=Math.max(pad.width,pad.height);
    assert(.73*label.px<=across+1&&.6*label.number.length*label.px<=along+1,`${label.number} fits its pad`);
  }
  // Its silkscreen, fabrication drawing and courtyard, on its side; the
  // silkscreen's text is KiCad's reference, which is not its name, and is
  // left out.
  assert.deepEqual(Object.keys(u2.drawings).map(kind=>u2.drawings[kind].split(':')[0]),['F.SilkS','F.Fab','F.CrtYd']);
  assert(Object.values(u2.drawings).every(one=>Number(one.split(':')[1])>0),JSON.stringify(u2.drawings));
  assert.deepEqual(u2.text,[]);
  // Fitted with the zone's margin: the drawing fills the frame's height
  // less its margins, and keeps 16 px clear of every edge.
  const margins=[u2.sheet.left-u2.frame.left,u2.sheet.top-u2.frame.top,u2.frame.right-u2.sheet.right,u2.frame.bottom-u2.sheet.bottom];
  assert(margins.every(one=>one>=15.5),`margins ${margins}`);
  assert(Math.abs(u2.sheet.height-(u2.frame.height-32))<2||Math.abs(u2.sheet.width-(u2.frame.width-32))<2,'it fills the frame');
  // The view is the part's own: C7 stands turned a quarter on the board,
  // and alone its pads lie side by side, as its footprint is drawn.
  assert.equal(footprint(`${FC}/C7`).rotation,90);
  await pick(page,`${FC}/C7`);
  const [a,b]=(await zoneDrawing(page)).pads.map(one=>[(one.left+one.right)/2,(one.top+one.bottom)/2]);
  assert(Math.abs(a[1]-b[1])<1&&Math.abs(a[0]-b[0])>20,`pads at ${a} and ${b}`);
  // A large pad's number is held to a heading's size, and a drilled pad's
  // is in its hole: a connector's.
  await pick(page,`${FC}/LOX-P/U1`);
  const u1=await zoneDrawing(page);
  assert.deepEqual(u1.numbers.map(one=>one.number),['1','2','2','3']);
  assert(u1.numbers.every(one=>Math.abs(one.px-13)<.01),u1.numbers.map(one=>one.px).join());
  await pick(page,`${FC}/J1`);
  assert.deepEqual((await zoneDrawing(page)).numbers.map(one=>one.number),['1','2','3','4','5','6','7']);
  assert.equal(await page.locator('#preview-canvas .pad-number.in-hole').count(),7);
  // A mounting hole is one pad on each side and one through: it is
  // numbered once.
  await pick(page,`${FC}/H2`);
  assert.deepEqual((await zoneDrawing(page)).numbers.map(one=>one.number),['1']);
  // The light theme: pads keep the copper's ink and their numbers read on it.
  await theme(page,'light');
  await pick(page,`${FC}/U2`);
  const inks=await page.locator('#preview-canvas .pad').first().evaluate(pad=>[getComputedStyle(pad).fill,
    getComputedStyle(document.querySelector('#preview-canvas .pad-number')).fill,getComputedStyle(document.getElementById('picture-frame')).backgroundColor]);
  assert.notEqual(inks[0],inks[1]);assert.equal(inks[1],inks[2],'a number is in the paper\'s ink');
  await theme(page,'dark');
  assert.deepEqual(errors,[]);await page.close();
});

test('a part on the back of a board is drawn alone as seen from its own side',async()=>{
  const {page,errors}=await open('board');
  await pick(page,'plant/N1/S1/C1');
  const c1=await zoneDrawing(page);
  assert.equal(c1.face,'footprint');
  assert(c1.pads.every(one=>one.layer==='B.Cu'));
  assert.deepEqual(Object.values(c1.drawings).map(one=>one.split(':')[0]),['B.SilkS','B.Fab','B.CrtYd']);
  // Seen from the back it is mirrored, as the board turned over is: pad 1
  // is on the right.
  const at=port=>c1.pads.find(one=>one.port===port);
  assert(at('plant/N1/S1/C1:1').left>at('plant/N1/S1/C1:2').right);
  // On the front, an 0603 reads the other way.
  await pick(page,'plant/N1/R1');
  const r1=await zoneDrawing(page), on=port=>r1.pads.find(one=>one.port===port);
  assert(on('plant/N1/R1:1').right<on('plant/N1/R1:2').left);
  assert.deepEqual(errors,[]);await page.close();
});

test('pressing a pad in the view follows its node and marks its row, and a followed signal lights the pads that carry it',async()=>{
  const {page,errors}=await open('methalox');
  const design=JSON.parse(readFileSync(artifact('methalox','design.json'),'utf8'));
  const port=`${FC}/LOX-P/U1:3`, net=design.ports.find(one=>one.id===port).net;
  await pick(page,`${FC}/LOX-P/U1`);
  await page.locator(`#picture .pad[data-port-id="${port}"]`).click();await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-followed'),net);
  // The pad is marked, and so is its row in the Pinout, and nothing else.
  assert.deepEqual((await zoneDrawing(page)).pads.filter(one=>one.lit).map(one=>one.port),[port]);
  assert.deepEqual(await page.locator('#tab-panel tr.highlight').evaluateAll(rows=>rows.map(row=>row.dataset.portId)),[port]);
  // The sidebar still shows the part.
  assert.equal((await sidebar(page)).name,'U1');
  // From the keyboard too.
  await page.locator(`#picture .pad[data-port-id="${FC}/LOX-P/U1:2"]`).first().focus();await page.keyboard.press('Enter');await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-followed'),design.ports.find(one=>one.id===`${FC}/LOX-P/U1:2`).net);
  assert.deepEqual([...new Set((await zoneDrawing(page)).pads.filter(one=>one.lit).map(one=>one.port))],[`${FC}/LOX-P/U1:2`]);
  // A signal followed lights, on each part it reaches, the pads that carry
  // it: PT-101's loop is carried through LOX-P.
  const SIGNAL='plant/VEHICLE/PT-101#loop';
  const carries=part=>Object.entries(design.derived.carried).filter(([id,one])=>one.signal===SIGNAL&&id.startsWith(part+':')).map(([id])=>id).sort();
  await pick(page,`${FC}/LOX-P/R1`);
  await page.locator(`#tab-panel tr[data-port-id="${FC}/LOX-P/R1:2"] .sig`).first().click();await ready(page);
  await page.locator('#trace-close').click();
  assert.equal(await page.locator('#canvas').getAttribute('data-followed'),SIGNAL);
  for (const part of [`${FC}/LOX-P/U1`,`${FC}/LOX-P/R1`,`${FC}/LOX-P/R2`]) {
    await pick(page,part);
    assert(carries(part).length>0,part);
    assert.deepEqual((await zoneDrawing(page)).pads.filter(one=>one.lit).map(one=>one.port).sort(),carries(part),part);
  }
  // Stop clears them.
  await page.locator('#stop').click();await ready(page);
  assert.equal(await page.locator('#picture .pad.highlight').count(),0);
  assert.deepEqual(errors,[]);await page.close();
});

test('the view draws a part\'s own model in 3D, turned and zoomed as the 3D view is, and the choice of 3D carries from part to part',async()=>{
  const {page,errors}=await open('methalox');
  const scene=JSON.parse(readFileSync(artifact('methalox','design.json'),'utf8')).derived.scenes.find(one=>one.assembly===FC);
  const zone=()=>page.evaluate(()=>Object.fromEntries(['picture','picture-frame'].map(id=>{
    const box=document.getElementById(id).getBoundingClientRect();return [id,[Math.round(box.top),Math.round(box.height)]];})));
  const drawn=()=>page.locator('#picture-solid').evaluate(c=>Number(c.dataset.drawn||0));
  const seen=path=>page.evaluate(path=>document.getElementById('picture-solid')?.locate({instance:path})??null,path);
  await pick(page,`${FC}/U2`);
  const height=await zone();
  await page.locator('#picture-tabs [data-view="3d"]').click();
  assert.deepEqual(await zoneTabs(page),[['layout',false,'false'],['3d',false,'true']]);
  // Its canvas fills the frame, and nothing else is in it.
  const frame=await zoneDrawing(page);
  // Over it, its size: width, depth and height.
  assert.deepEqual([frame.solid,frame.svg,frame.pads.length,frame.text],[1,null,0,['9 mm','9 mm','1.5 mm']]);
  assert.deepEqual(await page.locator('#picture-solid').boundingBox(),await page.locator('#picture-frame').boundingBox());
  assert(await drawn()>0,'a frame is drawn');
  assert.equal(await page.locator('#picture').evaluate(zone=>zone.classList.contains('empty')),false);
  assert.equal(await page.locator('#picture-fit').isDisabled(),false);
  // It is the part's model alone, standing as it does on its own
  // footprint, and in the middle of the frame.
  const items=scene.items.filter(one=>one.instance===`${FC}/U2`);
  const middle=await seen(`${FC}/U2`), box=await page.locator('#picture-frame').boundingBox();
  assert.ok(middle,'its model is drawn');
  assert(Math.abs(middle.x-(box.x+box.width/2))<3&&Math.abs(middle.y-(box.y+box.height/2))<box.height*.2,`at ${middle.x},${middle.y}`);
  assert.equal(await seen(`${FC}/U3`),null,'nothing else on the board is');
  assert.equal(items.length,1);
  // The wheel zooms about the pointer, a drag turns it, and Fit frames it
  // whole again, in the middle.
  let before=await drawn();
  await page.mouse.move(box.x+box.width*.8,box.y+box.height*.3);
  for (let n=0;n<3;n++) await page.mouse.wheel(0,-200);
  await page.waitForFunction(n=>Number(document.getElementById('picture-solid').dataset.drawn)>n,before);
  const zoomed=await seen(`${FC}/U2`);
  assert(Math.hypot(zoomed.x-middle.x,zoomed.y-middle.y)>10,'zoomed towards the pointer');
  before=await drawn();
  await page.mouse.move(box.x+box.width/2,box.y+box.height/2);
  await page.mouse.down();await page.mouse.move(box.x+box.width/2+60,box.y+box.height/2+20,{steps:5});await page.mouse.up();
  await page.waitForFunction(n=>Number(document.getElementById('picture-solid').dataset.drawn)>n,before);
  before=await drawn();
  await page.locator('#picture-fit').click();
  await page.waitForFunction(n=>Number(document.getElementById('picture-solid').dataset.drawn)>n,before);
  const fitted=await seen(`${FC}/U2`);
  assert(Math.abs(fitted.x-(box.x+box.width/2))<3,`fitted at ${fitted.x}`);
  // A click on it changes nothing: the view only shows it.
  const still=await state(page);
  await page.mouse.click(box.x+box.width/2,box.y+box.height/2);
  assert.deepEqual(await state(page),still);
  // The next part opens in 3D, at the same height.
  await pick(page,`${FC}/LOX-P/U1`);
  assert.deepEqual(await zoneTabs(page),[['layout',false,'false'],['3d',false,'true']]);
  assert.ok(await seen(`${FC}/LOX-P/U1`));
  assert.deepEqual(await zone(),height);
  // A part the board has no model of keeps 3D dimmed, chosen, and its frame
  // empty: no canvas and no words.
  await pick(page,`${FC}/H2`);
  assert.deepEqual(await zoneTabs(page),[['layout',false,'false'],['3d',true,'true']]);
  assert.deepEqual(await page.locator('#picture-frame').evaluate(node=>({children:node.children.length,text:node.innerText.trim()})),{children:0,text:''});
  assert.equal(await page.locator('#picture-fit').isDisabled(),true);
  assert.deepEqual(await zone(),height);
  // A module on the board has neither.
  await pick(page,`${FC}/LOX-P`);
  assert.deepEqual(await zoneTabs(page),[['layout',true,'false'],['3d',true,'true']]);
  // Back on a part, 3D again; and the light theme draws it on the light
  // paper.
  await pick(page,`${FC}/U2`);
  assert.ok(await seen(`${FC}/U2`));
  before=await drawn();
  await theme(page,'light');
  await page.waitForFunction(n=>Number(document.getElementById('picture-solid').dataset.drawn)>n,before);
  await theme(page,'dark');
  // The main 3D view draws the board as before, beside it.
  await enter(page,FC);await view(page,'scene');
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'scene');
  assert.ok(await page.evaluate(path=>document.getElementById('scene').locate({instance:path}),`${FC}/U2`));
  assert.ok(await seen(`${FC}/U2`),'and the view keeps its own');
  // Layout brings the footprint back.
  await pick(page,`${FC}/U2`);
  await page.locator('#picture-tabs [data-view="layout"]').click();
  assert.equal((await zoneDrawing(page)).face,'footprint');
  assert.deepEqual(errors,[]);await page.close();
});

test('the board itself is drawn in the view as the Layout draws it, and its scene in 3D',async()=>{
  const {page,errors}=await open('methalox');
  const design=JSON.parse(readFileSync(artifact('methalox','design.json'),'utf8'));
  const board=design.derived.boards.find(one=>one.assembly===FC), scene=design.derived.scenes.find(one=>one.assembly===FC);
  await pick(page,FC);
  assert.deepEqual(await zoneTabs(page),[['layout',false,'true'],['3d',false,'false']]);
  const drawing=await zoneDrawing(page);
  assert.equal(drawing.face,'board');
  // Every pad of the board, on the layers the Layout shows.
  const copper=pad=>pad.layers.some(layer=>['F.Cu','B.Cu'].includes(layer));
  assert.equal(drawing.pads.length,board.footprints.reduce((sum,one)=>sum+one.pads.filter(copper).length,0));
  assert.equal(await page.locator('#preview-canvas .board-body').count(),1);
  assert.equal(await page.locator('#preview-canvas .board-cu[data-layer="In1.Cu"]').count(),0,'its planes wait to be asked for, as in the Layout');
  assert(await page.locator('#preview-canvas .track').count()>0);
  // Fitted whole: too small to read a pad's number, so none is drawn.
  assert.equal(drawing.numbers.length,0);
  const margins=[drawing.sheet.left-drawing.frame.left,drawing.sheet.top-drawing.frame.top,
    drawing.frame.right-drawing.sheet.right,drawing.frame.bottom-drawing.sheet.bottom];
  assert(margins.every(one=>one>=15.5),`margins ${margins}`);
  // Its pads are pins as a part's are.
  const port=`${FC}/U2:1`;
  await page.locator(`#picture .pad[data-port-id="${port}"]`).dispatchEvent('click');await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-followed'),design.ports.find(one=>one.id===port).net);
  await page.locator('#picture-tabs [data-view="3d"]').click();
  assert.equal(await page.evaluate(()=>document.querySelectorAll('#picture-frame canvas').length),1);
  for (const path of [`${FC}/U2`,`${FC}/J1`]) assert.ok(await page.evaluate(path=>document.getElementById('picture-solid')?.locate({instance:path})??null,path),path);
  assert.equal(scene.items.filter(one=>one.kind==='part').length>40,true);
  assert.deepEqual(errors,[]);await page.close();
});

test('a board reads as a circuit diagram: its parts in their KiCad symbols, named and valued, wired in copper',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/VEHICLE/AV-1/A1');
  await domain(page,'electrical');
  // Each part is its symbol, with its designator, its value and its
  // purpose beside it, as a schematic writes them.
  const caption=path=>page.locator(`#canvas [data-instance="${path}"] text.caption`).allTextContents();
  assert.deepEqual(await caption('plant/VEHICLE/AV-1/A1/R1'),['R1','33.2 kΩ 1%','sets 3.30 V']);
  assert.deepEqual(await caption('plant/VEHICLE/AV-1/A1/U3'),['U3','THVD1450DR','RS-485 to the station']);
  for (const part of ['R1','C1','D4','U2','U3','J3','TP1','H1','NT1'])
    assert.equal(await page.locator(`#canvas [data-instance="plant/VEHICLE/AV-1/A1/${part}"] .symbol`).count(),1,`${part} is drawn as its symbol`);
  // A part's pins are named and numbered where KiCad puts them, an active
  // low pin with a bar over its name; a two-pin part writes neither.
  const u3=page.locator('#canvas [data-instance="plant/VEHICLE/AV-1/A1/U3"] .symbol');
  assert.deepEqual((await u3.locator('.symbol-number').allTextContents()).sort((a,b)=>a-b),['1','2','3','4','5','6','7','8']);
  assert.equal(await u3.locator('.symbol-name .symbol-bar').textContent(),'RE');
  assert.equal(await page.locator('#canvas [data-instance="plant/VEHICLE/AV-1/A1/R1"] .symbol-text').count(),0);
  // The status LED's light is its own colour, in both themes.
  const light=page.locator('#canvas [data-instance="plant/VEHICLE/AV-1/A1/D4"] path.fill-colour').first();
  const lit=async()=>light.evaluate(p=>getComputedStyle(p).fill);
  const dark=await lit();await theme(page,'light');
  assert.equal(await lit(),dark);assert.notEqual(dark,'none');
  await theme(page,'dark');
  // The board's nets are its copper: solid lines, none of them dotted, and
  // a followed net still lights.
  assert.equal(await page.locator('#canvas path.edge.logical-link').count(),0);
  assert(await page.locator('#canvas path.edge.copper-link').count()>20);
  assert.equal(await page.locator('#canvas path.edge.copper-link').first().evaluate(p=>getComputedStyle(p).strokeDasharray),'none');
  assert.match(await hoverOf(page,'path.edge.copper-link'),/Copper on the board/);
  await follow(page,'plant/VEHICLE/AV-1/A1/R1:2');
  assert(await page.locator('#canvas path.edge.copper-link.highlight').count()>0);
  assert.deepEqual(errors,[]);await page.close();
});

test('a node followed in the schematic is lit on the board, and a connection left to route is a dashed line',async()=>{
  const {page,errors}=await open('board');
  await enter(page,'plant/N1');
  await follow(page,'plant/N1/R1:2');
  await view(page,'layout');
  const canvas=page.locator('#canvas');
  assert.equal(await canvas.getAttribute('data-availability'),'partial');
  assert.deepEqual(await page.locator('#canvas .pad.on-trace').evaluateAll(all=>all.map(one=>one.dataset.port).sort()),
    ['plant/N1/D1:2','plant/N1/R1:2']);
  // LED_A is not routed: copper does not join its two pads, so the ratsnest
  // draws the connection, and the card says how many are left.
  assert.equal(await page.locator('#canvas .board-ratsnest').count(),1);
  assert.match(await page.locator('#view-controls').textContent(),/1 connection to route/);
  // A part selected in the schematic is marked on the board, a part on
  // the back too, and its name is its path below the board.
  await view(page,'schematic');
  await pick(page,'plant/N1/S1/C1');
  await view(page,'layout');
  assert.equal(await page.locator('#canvas .board-part.selected').getAttribute('data-instance'),'plant/N1/S1/C1');
  assert.equal(await page.locator('#canvas .board-part.selected').textContent(),'S1/C1');
  assert.equal(await page.locator('#canvas .board-part.selected').evaluate(g=>g.classList.contains('far')),true,'it is on the back');
  // A click on the board where nothing is clears the selection.
  const sheet=await page.locator('#canvas .board-body').boundingBox();
  await page.mouse.click(sheet.x+sheet.width*.9,sheet.y+sheet.height*.85);await ready(page);
  assert.equal(await canvas.getAttribute('data-selected'),'');
  // Light theme: the copper and the trace keep their inks.
  await theme(page,'light');
  assert.notEqual(await page.locator('#canvas .pad.on-trace').first().evaluate(p=>getComputedStyle(p).fill),
    await page.locator('#canvas .pad:not(.on-trace)').first().evaluate(p=>getComputedStyle(p).fill));
  await theme(page,'dark');
  assert.deepEqual(errors,[]);await page.close();
});

test('an agent reads the view, the domain, the scope and the drawing as the build names them',async()=>{
  const agent=await relay('one');
  try {
    for (let n=0;n<50 && !agent.tools();n++) await agent.page.waitForTimeout(100);
    assert.deepEqual(agent.tools().map(tool=>tool.name).sort(),['act','query','snapshot']);
    const snapshot=await agent.call('snapshot');
    const of=label=>snapshot.find(one=>one.label===label);
    // The view and the domain are toggle groups, each toggle named by its
    // label; a view not offered here is a disabled toggle.
    assert.deepEqual(of('View').value,['schematic']);
    assert.deepEqual(of('Domain').value,['electrical']);
    const toggles=snapshot.filter(one=>one.component==='toggle' && 'pressed' in one);
    assert.deepEqual(toggles.map(one=>one.label),['Schematic','Layout','3D','BOM','Validation','Electrical','Fluidic','Network']);
    assert.equal(of('3D').disabled,true,'stand-1 made no 3D of the plant');
    assert.equal(of('Scope').value,'plant');
    assert(of('Scope').items.some(item=>item.value==='plant/CAB-1'),'a module is named by its path');
    assert.deepEqual({selected:of('Drawing').selected,followed:of('Drawing').followed,marked:of('Drawing').marked},
      {selected:'',followed:'',marked:[]});
    assert.deepEqual(of('Drawing').actions,
      ['select','clearSelection','follow','stopFollowing','openTrace','closeTrace','fit','mark','clearMarks']);
    assert.deepEqual(agent.errors,[]);
  } finally {await agent.close();}
});

test('an agent works the viewer as the reader does: a view, a domain, a scope, a selection, a trace, a fit',async()=>{
  const agent=await relay('one');
  const {page}=agent;
  try {
    let done=await act(agent,{ref:'Domain',action:'setValue',args:['fluidic']});
    assert.equal(done.ok,true);
    assert.equal(await page.locator('#canvas').getAttribute('data-domains'),'fluidic');
    done=await act(agent,{ref:'Domain',action:'setValue',args:['electrical']},
      {ref:'Scope',action:'setValue',args:['plant/CAB-1']},
      {ref:'Drawing',action:'select',args:['plant/CAB-1/A_AI']});
    assert.equal(done.ok,true,JSON.stringify(done.error));
    await ready(page);
    assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant/CAB-1');
    assert.equal(await selectedPath(page),'plant/CAB-1/A_AI');
    // A net is followed in every view, and its trace opens on the agent's word.
    done=await act(agent,{ref:'Drawing',action:'follow',args:['plant/CAB-1/X1/1/net:a']},{ref:'Drawing',action:'openTrace'});
    assert.equal(done.ok,true,JSON.stringify(done.error));
    await ready(page);
    assert.equal(await page.locator('#canvas').getAttribute('data-followed'),'plant/CAB-1/X1/1/net:a');
    assert.equal(await page.locator('#trace').evaluate(dialog=>dialog.open),true);
    assert.equal(await page.locator('#followed').isVisible(),true);
    done=await act(agent,{ref:'Drawing',action:'closeTrace'},{ref:'Drawing',action:'stopFollowing'});
    assert.equal(done.ok,true,JSON.stringify(done.error));
    assert.equal(await page.locator('#trace').evaluate(dialog=>dialog.open),false);
    assert.equal(await page.locator('#canvas').getAttribute('data-followed'),'');
    // A view is chosen by its name, or pressed by its label; the fit is the
    // reader's Fit.
    done=await act(agent,{ref:'BOM',action:'setPressed',args:[true]});
    assert.equal(done.ok,true,JSON.stringify(done.error));
    assert.equal(await page.locator('#canvas').getAttribute('data-view'),'bom');
    done=await act(agent,{ref:'View',action:'setValue',args:['schematic']},{ref:'Drawing',action:'fit'});
    assert.equal(done.ok,true,JSON.stringify(done.error));
    // What is not in the build, or not offered here, is refused with why.
    done=await act(agent,{ref:'Drawing',action:'select',args:['plant/NOPE']});
    assert.equal(done.ok,false);
    assert.match(done.error.message,/Nothing in this build is "plant\/NOPE"/);
    done=await act(agent,{ref:'Drawing',action:'openTrace'});
    assert.equal(done.ok,false);
    assert.equal(await selectedPath(page),'plant/CAB-1/A_AI','a refused step changes nothing');
    assert.deepEqual(agent.errors,[]);
  } finally {await agent.close();}
});

test('an agent marks a set of things with a mark of its own, which the reader or the agent clears',async()=>{
  const agent=await relay('one');
  const {page}=agent;
  try {
    const marked=['plant/CAB-1','plant/JB-1','plant/W-FIELD-1/connection:W1.1'];
    let done=await act(agent,{ref:'Drawing',action:'mark',args:[marked]});
    assert.equal(done.ok,true,JSON.stringify(done.error));
    await ready(page);
    const ids=await page.locator('#canvas [data-marked]').evaluateAll(all=>all.map(one=>one.dataset.instance||one.dataset.connections||''));
    assert(ids.includes('plant/CAB-1') && ids.includes('plant/JB-1'),ids.join());
    // The mark is its own: not the selection's, nor what is followed.
    assert.equal(await page.locator('#canvas [data-marked].selected, #canvas [data-marked].highlight').count(),0);
    assert.equal(await page.locator('#canvas').getAttribute('data-selected'),'');
    assert.equal(await page.locator('#marks').isVisible(),true);
    assert.equal(await page.locator('#marks span').first().textContent(),'3');
    // It lasts across a view and back, and a scope.
    await view(page,'bom');await view(page,'schematic');
    assert(await page.locator('#canvas [data-marked]').count()>0);
    // The reader clears it, and the agent hears of it, gathered into one.
    await page.waitForTimeout(600);agent.changes.length=0;
    await page.locator('#marks button').click();
    assert.equal(await page.locator('#marks').isHidden(),true);
    assert.equal(await page.locator('#canvas [data-marked]').count(),0);
    await page.waitForTimeout(600);
    assert.equal(agent.changes.length,1,JSON.stringify(agent.changes));
    assert.deepEqual(agent.changes[0].map(({component,key,value})=>({component,key,value})),
      [{component:'drawing',key:'marked',value:[]}]);
    // The agent's own changes are never sent back to it.
    agent.changes.length=0;
    done=await act(agent,{ref:'Drawing',action:'mark',args:[['plant/CAB-1']]},{ref:'Drawing',action:'clearMarks'});
    assert.equal(done.ok,true,JSON.stringify(done.error));
    assert.equal(await page.locator('#marks').isHidden(),true);
    await page.waitForTimeout(600);
    assert.deepEqual(agent.changes,[]);
    assert.deepEqual(agent.errors,[]);
  } finally {await agent.close();}
});

test('a write the agent asks for waits for the reader: a comment is saved only when the reader allows it',async()=>{
  const comments=[],agent=await relay('one',{comments});
  const {page}=agent;
  try {
    await pick(page,'plant/CAB-1/A_AI');
    await page.locator('.identity-comment').click();
    assert.equal(await page.locator('#comment-composer').evaluate(dialog=>dialog.open),true);
    // Writing is free; saving asks, in words that say what it does.
    const refused=act(agent,{ref:'Comment',action:'setValue',args:['Is A_AI rated for 24 V?']},
      {ref:'dialog',action:'press',args:['Save']});
    await page.locator('#agent-ask').waitFor({state:'visible'});
    assert.equal(await page.locator('#agent-ask .agent-ask-text').textContent(),'Saves this comment where pf watch keeps the design\'s comments');
    await page.locator('#agent-ask-no').click();
    let done=await refused;
    assert.equal(done.ok,false);
    assert.deepEqual(comments,[],'nothing is saved');
    assert.equal(await page.locator('#composer-text').inputValue(),'Is A_AI rated for 24 V?');
    const allowed=act(agent,{ref:'dialog',action:'press',args:['Save']});
    await page.locator('#agent-ask').waitFor({state:'visible'});
    await page.locator('#agent-ask-yes').click();
    done=await allowed;
    assert.equal(done.ok,true,JSON.stringify(done.error));
    assert.deepEqual(comments.map(({text,on})=>[text,on.kind,on.path]),[['Is A_AI rated for 24 V?','instance','plant/CAB-1/A_AI']]);
    await page.waitForFunction(()=>!document.getElementById('comment-composer').open);
    // The reader's answer is out of the agent's sight.
    const snapshot=await agent.call('snapshot');
    assert(!JSON.stringify(snapshot).includes('Allow'));
    assert.deepEqual(agent.errors,[]);
  } finally {await agent.close();}
});

test('the reader\'s changes reach the agent gathered: three quick ones are one message',async()=>{
  const agent=await relay('one');
  const {page}=agent;
  try {
    for (let n=0;n<50 && !agent.tools();n++) await page.waitForTimeout(100);
    await page.locator('#view-choices button[data-view-choice="bom"]').click();
    await page.locator('#view-choices button[data-view-choice="schematic"]').click();
    await page.locator('#domain-choices button[data-domain-choice="fluidic"]').click();
    await page.waitForTimeout(800);
    assert.equal(agent.changes.length,1,JSON.stringify(agent.changes));
    assert.deepEqual(agent.changes[0].filter(one=>one.key==='value').map(({label,value,previous})=>[label,value,previous]),
      [['View',['bom'],['schematic']],['View',['schematic'],['bom']],['Domain',['fluidic'],['electrical']]]);
    assert.deepEqual(agent.errors,[]);
  } finally {await agent.close();}
});

test('a server without the relay is offered the tools once and never asked again',async()=>{
  for (const answer of ['404','page']) {
    const agent=await relay('one',{answer});
    try {
      await agent.page.waitForTimeout(2500);
      assert.deepEqual(agent.seen.filter(one=>one.includes('/agent/')),['POST /agent/tools'],answer);
      assert.deepEqual(agent.errors,[]);
    } finally {await agent.close();}
  }
  // Opened from a file, nothing is offered at all.
  const {page,errors}=await open('one');
  const asked=[];page.on('request',request=>asked.push(request.url()));
  await page.waitForTimeout(500);
  assert.deepEqual(asked.filter(url=>url.includes('agent')),[]);
  assert.deepEqual(errors,[]);await page.close();
});
