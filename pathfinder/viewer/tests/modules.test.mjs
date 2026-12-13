// Frames and Source, library modules, harness drawings, pins traced through the Layout, connectors read across, enclosures and printing.
import test, {before, after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {execFileSync} from 'node:child_process';
import * as PF from '../src/model.ts';
import {setUp, tearDown, root, pf, source, browser, temp, build, artifact, theme, ready, open, browse, enter, view, domain, selectedPath, follow, pick, sidebar, widen, state, doubleClick, headings, faces, layoutOf, contacts} from './browser.mjs';

before(setUp);
after(tearDown);
test('clicking a frame selects its module, which the sidebar and the tree show as any module',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/VEHICLE');
  const frame=page.locator('#canvas g[data-frame="plant/VEHICLE/BAT-1"] rect.frame');
  await frame.scrollIntoViewIfNeeded();
  const head=await frame.boundingBox();
  await page.mouse.click(head.x+head.width-6,head.y+6);await ready(page);
  assert.equal(await selectedPath(page),'plant/VEHICLE/BAT-1');
  assert.deepEqual(await page.locator('#tab-panel table:first-of-type thead th').allTextContents(),['Io','Signal','Via','To','Net','Description']);
  // The browser lists the module whether it is drawn open or not.
  const tree=async()=>{
    await browse(page);
    const toggle=page.locator('#instances button[data-toggle="plant/VEHICLE"]');
    if (await toggle.getAttribute('aria-expanded')==='false') await toggle.click();
    const listed=await page.locator('#instances button[data-instance^="plant/VEHICLE/BAT-1"]').evaluateAll(bs=>bs.map(b=>b.dataset.instance));
    await page.keyboard.press('Escape');
    return listed;
  };
  const open_=await tree();
  await page.locator('#canvas [data-frame-toggle="plant/VEHICLE/BAT-1"]').click();await ready(page);
  assert.deepEqual(await tree(),open_);
  assert.deepEqual(open_,['plant/VEHICLE/BAT-1'],'the module, its parts are on its sheet');
  assert.deepEqual(errors,[]);await page.close();
});

test('Layout and the bill of materials are the same with the frame open or closed',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/VEHICLE');
  const seen=async()=>{
    const out={};
    for (const name of ['layout','bom']) {
      await view(page,name);
      out[name]=await page.locator(name==='bom'?'#report':'#canvas').evaluate(node=>node.innerText+'|'+node.querySelectorAll('*').length);
    }
    await view(page,'schematic');
    return out;
  };
  const open_=await seen();
  await page.locator('#canvas [data-frame-toggle="plant/VEHICLE/BAT-1"]').click();await ready(page);
  assert.deepEqual(await seen(),open_);
  assert.deepEqual(errors,[]);await page.close();
});

// The sheet a module was written in is beside its drawing, as written.
test('Source shows the open module\'s sheet as written, numbered, and follows the scope',async()=>{
  const {page,errors}=await open('methalox');
  await view(page,'source');
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'source');
  assert.equal(await page.locator('#canvas').getAttribute('data-file'),'plant.star');
  const written=readFileSync(join(root,'examples/methalox/plant.star'),'utf8').replace(/\n$/,'').split('\n');
  assert.equal(await page.locator('#report .source-line').count(),written.length);
  assert.deepEqual(await page.locator('#report .source-line code').evaluateAll(lines=>lines.slice(0,5).map(line=>line.textContent)),
    written.slice(0,5),'each line exactly as written');
  assert.equal(await page.locator('#report .source-line').first().locator('.source-number').textContent(),'1');
  // Entering a module shows its own sheet, in the view the reader is in.
  await enter(page,'plant/STATION/CAB-1');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'source');
  assert.equal(await page.locator('#canvas').getAttribute('data-file'),'station/cabinet.star');
  // Words, strings and comments are told apart.
  for (const kind of ['keyword','string','comment']) assert(await page.locator(`#report .tok-${kind}`).count()>0,kind);
  assert.deepEqual(errors,[]);await page.close();
});

// A part and the lines that make it are one click apart, both ways.
test('a part opens its sheet at the lines that make it, and those lines name it',async()=>{
  const {page,errors}=await open('methalox');
  const at=()=>page.evaluate(()=>{const c=document.getElementById('canvas');return [c.dataset.view,c.dataset.scope,c.dataset.selected];});
  const picked=()=>page.locator('.source-line.picked').evaluateAll(rows=>rows.map(row=>row.dataset.line));
  const written=readFileSync(join(root,'examples/methalox/station/cabinet.star'),'utf8').split('\n');
  const first=written.findIndex(line=>line.includes('("G1"'))+1;
  await pick(page,'plant/STATION/CAB-1/G1');
  assert.equal(await page.locator('.identity-source').getAttribute('title'),`Where it is written: station/cabinet.star:${first} (Ctrl-click it in a drawing)`);
  await page.locator('.identity-source').click();
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.view==='source');
  assert.deepEqual(await at(),['source','plant/STATION/CAB-1','plant/STATION/CAB-1/G1'],'its module\'s sheet, the part still selected');
  assert.equal((await picked())[0],String(first));
  const box=await page.locator('.source-line.picked').first().boundingBox(), host=await page.locator('#report').boundingBox();
  assert(box.y>=host.y && box.y+box.height<=host.y+host.height,'the lines are in view');
  // The line ends in the name of what it makes, which shows it in the drawing.
  assert.equal(await page.locator(`.source-line[data-line="${first}"] .source-instance`).textContent(),'G1');
  await page.locator('.source-instance[data-instance="plant/STATION/CAB-1/F1"]').click();
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.view==='schematic');
  assert.deepEqual(await at(),['schematic','plant/STATION/CAB-1','plant/STATION/CAB-1/F1']);
  // Ctrl-click on a part where it is drawn is the same as its Source button.
  await page.locator('#canvas g[data-instance="plant/STATION/CAB-1/G1"] rect').first().click({modifiers:['Control'],force:true});
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.view==='source');
  assert.deepEqual(await at(),['source','plant/STATION/CAB-1','plant/STATION/CAB-1/G1']);
  assert.equal((await picked())[0],String(first));
  // Without Ctrl, a click on a part selects it, as it always has.
  await view(page,'schematic');
  await page.locator('#canvas g[data-instance="plant/STATION/CAB-1/F1"] rect').first().click();await ready(page);
  assert.deepEqual(await at(),['schematic','plant/STATION/CAB-1','plant/STATION/CAB-1/F1'],'a plain click still selects');
  assert.deepEqual(errors,[]);await page.close();
});

// A sheet is a schematic and a layout sheet: a part reaches its lines in
// both, and each line the part.
test('a part opens the lines of its layout sheet that name it, and those lines lead back',async()=>{
  const {page,errors}=await open('methalox');
  const at=()=>page.evaluate(()=>{const c=document.getElementById('canvas');return [c.dataset.view,c.dataset.file,c.dataset.selected];});
  const picked=()=>page.locator('.source-line.picked').evaluateAll(rows=>rows.map(row=>row.dataset.line));
  const about=()=>page.locator('.source-line.about').evaluateAll(rows=>rows.map(row=>row.dataset.line));
  const lines=file=>readFileSync(join(root,`examples/methalox/station/${file}`),'utf8').split('\n');
  const code=line=>line.split('#')[0];
  const made=lines('cabinet.star').findIndex(line=>line.includes('("G1"'))+1;
  const named=lines('cabinet.layout.star').findIndex(line=>/\bg1\b/.test(code(line)))+1;
  const fuse=lines('cabinet.layout.star').findIndex(line=>/\bf1\b/.test(code(line)))+1;
  await pick(page,'plant/STATION/CAB-1/G1');
  assert.equal(await page.locator('.identity-layout').getAttribute('title'),`Where it is built: station/cabinet.layout.star:${named}`);
  await page.locator('.identity-layout').click();
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.view==='source');
  assert.deepEqual(await at(),['source','station/cabinet.layout.star','plant/STATION/CAB-1/G1']);
  assert.deepEqual(await picked(),[String(named)]);
  // The head names both sheets, the one shown pressed.
  assert.deepEqual(await page.locator('.source-head [aria-pressed]').evaluateAll(tabs=>tabs.map(tab=>[tab.textContent,tab.getAttribute('aria-pressed')])),
    [['station/cabinet.star','false'],['station/cabinet.layout.star','true']]);
  const activeFile=page.locator('.source-head .source-file');
  for (const mode of ['dark','light']) {
    await theme(page,mode);
    await activeFile.hover();
    assert.notEqual(await activeFile.evaluate(el=>getComputedStyle(el).color),
      await page.locator('.source-head').evaluate(el=>getComputedStyle(el).backgroundColor),
      `the active filename stays visible on hover in ${mode} mode`);
  }
  // Each line that names the part is marked, and ends in its name.
  assert((await about()).includes(String(named)));
  assert.equal(await page.locator(`.source-line[data-line="${named}"] .source-instance`).textContent(),'G1');
  // A name read from the schematic leads to the line that makes it there,
  // where the part is marked too.
  await page.locator(`.source-line[data-line="${named}"] .source-name`,{hasText:'g1'}).click({modifiers:['Control']});await ready(page);
  assert.equal(await page.locator('.source-file').textContent(),'station/cabinet.star');
  assert.deepEqual(await picked(),[String(made)]);
  assert.equal((await about())[0],String(made));
  // The other sheet is a click away, and a line of it leads to its part.
  await page.locator('.source-tab',{hasText:'station/cabinet.layout.star'}).click();await ready(page);
  assert.equal(await page.locator('.source-file').textContent(),'station/cabinet.layout.star');
  await page.locator(`.source-line[data-line="${fuse}"] .source-instance[data-instance="plant/STATION/CAB-1/F1"]`).click();
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.view==='schematic');
  assert.equal(await page.evaluate(()=>document.getElementById('canvas').dataset.selected),'plant/STATION/CAB-1/F1');
  assert.deepEqual(errors,[]);await page.close();
});

test('a name Ctrl-clicked in Source opens where it is defined, and Back returns',async()=>{
  const {page,errors}=await open('methalox');
  await view(page,'source');
  const file=()=>page.locator('.source-file').textContent();
  const picked=()=>page.locator('.source-line.picked').evaluateAll(rows=>rows.map(row=>row.dataset.line));
  const name=(line,text)=>page.locator(`.source-line[data-line="${line}"] .source-name`,{hasText:text}).first();
  const inView=async()=>{
    const box=await page.locator('.source-line.picked').first().boundingBox(), host=await page.locator('#report').boundingBox();
    return box.y>=host.y && box.y+box.height<=host.y+host.height;
  };
  const written=readFileSync(join(root,'examples/methalox/plant.star'),'utf8').split('\n');
  const used=written.findIndex(line=>line.startsWith('mains = Ac230('))+1;
  const defined=readFileSync(join(root,'examples/methalox/lib/interfaces.star'),'utf8').split('\n').findIndex(line=>line.startsWith('Ac230 ='))+1;
  assert.equal(await name(used,'Ac230').getAttribute('title'),`lib/interfaces.star:${defined} (Ctrl-click)`);
  // A plain click on a name is reading, not following.
  await name(used,'Ac230').click();await ready(page);
  assert.equal(await file(),'plant.star');
  // Ctrl-click follows the load to the line that defines it.
  await name(used,'Ac230').click({modifiers:['Control']});await ready(page);
  assert.equal(await file(),'lib/interfaces.star');
  assert.deepEqual(await picked(),[String(defined)]);
  assert(await inView(),'the definition is in view');
  // Read far down a file, its head is still over it.
  await page.locator('#report').evaluate(host=>host.scrollTo(0,host.scrollHeight));
  const head=await page.locator('.source-head').boundingBox(), report=await page.locator('#report').boundingBox();
  assert(Math.abs(head.y-report.y)<1,`the head stays at the top: ${head.y} ${report.y}`);
  assert.equal(await page.locator('.source-back').getAttribute('title'),'Back to plant.star (Alt+Left)');
  assert.equal(await page.locator('.source-instance').count(),0,'a file a name led to makes nothing here');
  // Alt+Left returns to where it was read, Back goes no further than that.
  await page.keyboard.press('Alt+ArrowLeft');await ready(page);
  assert.equal(await file(),'plant.star');
  assert.equal(await page.locator('.source-back').count(),0);
  // A load's path leads to its file, a library's too, and so does a module's sheet.
  const loaded=written.findIndex(line=>line.includes('"MainsFeed"'))+1;
  await name(loaded,'MainsFeed').click({modifiers:['Control']});await ready(page);
  assert.equal(await file(),'@hardware/electrical.star');
  assert.match(await page.locator('.source-line.picked').innerText(),/MainsFeed/);
  await page.locator('.source-back').click();await ready(page);
  const module=written.findIndex(line=>line.startsWith('Vehicle = Module('))+1;
  await name(module,'"vehicle/vehicle.star"').click({modifiers:['Meta']});await ready(page);
  assert.equal(await file(),'vehicle/vehicle.star');
  assert.deepEqual(await picked(),['1']);
  assert.equal(await page.evaluate(()=>document.getElementById('canvas').dataset.scope),'plant','reading a file opens no module');
  assert.deepEqual(errors,[]);await page.close();
});

test('every file kept is named as it is loaded, a library\'s only read, and a saved build offers no Source',async()=>{
  const {page,errors}=await open('methalox');
  const sources=JSON.parse(await page.locator('#sources').textContent());
  assert(Object.entries(sources).every(([label,one])=>label===one.file),'named as a load names it');
  assert(Object.values(sources).every(one=>!one.file.startsWith('/')),'named from the project, not the disk');
  // A library's file is kept for a name to lead to; it makes nothing here.
  const library=Object.entries(sources).filter(([label])=>label.startsWith('@'));
  assert(library.length>0 && library.every(([,one])=>!one.writes),library.map(([label])=>label).join(' '));
  await page.close();
  // Rebuilt from its design.json, a build has no sheets beside it.
  execFileSync(pf,['build',artifact('methalox','design.json'),'-o',join(temp,'methalox-saved')]);
  const saved=await browser.newPage({viewport:{width:1600,height:1000}});
  await saved.goto(pathToFileURL(artifact('methalox-saved','index.html')).href);await ready(saved);
  assert.equal(await saved.locator('button[data-view-choice="source"]').isDisabled(),true);
  assert.deepEqual(errors,[]);await saved.close();
});

test('a module from a library opens like any other: in place, from a drawing and from the browser, and is on the bill',async()=>{
  const {page,errors}=await open('library');
  // It starts as a box, as every module does that does not ask for a frame, and its toggle draws it open in place.
  assert.equal(await page.locator('#canvas g[data-instance="plant/B1/U1"]').count(),0);
  await page.locator('#canvas [data-frame-toggle="plant/B1"]').click();await ready(page);
  assert.equal(await page.locator('#canvas g[data-instance="plant/B1/U1"]').count(),1);
  await page.locator('#canvas [data-frame-toggle="plant/B1"]').click();await ready(page);
  // A double click on its box enters its own sheet.
  await doubleClick(page,'#canvas g[data-instance="plant/B1"] rect.box');
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.scope==='plant/B1');
  assert.equal(await page.locator('#canvas g[data-instance="plant/B1/J1"]').count(),1);
  // The browser's row for it enters it too, and what is bought inside it is on the bill of materials.
  await enter(page,'plant');
  await enter(page,'plant/B1');
  await enter(page,'plant');
  await view(page,'bom');
  const bill=await page.locator('#report').innerText();
  assert.match(bill,/H-2/);assert.match(bill,/S-1/);assert.match(bill,/C-1/);
  assert.deepEqual(errors,[]);await page.close();
});

test('a harness\'s own cables are drawn inside it, and not on the sheet above',async()=>{
  const {page,errors}=await open('methalox');
  const H='plant/VEHICLE/W-VEH-1';
  await enter(page,'plant/VEHICLE');
  await domain(page,'electrical');
  const cables=()=>page.locator('#canvas g[data-instance^="cable:"]').evaluateAll(gs=>gs.map(g=>g.dataset.instance).sort());
  const top=await cables();
  assert(!top.some(id=>id.startsWith(`cable:${H}/`)),`no harness cable on the vehicle's sheet: ${top}`);
  // The harness's conductors still leave it as lines: the ground lead.
  assert(await page.locator(`#canvas g[data-connections="${H}/connection:W29"]`).count()>0);
  await enter(page,H);
  assert.deepEqual(await cables(),['W1','W11','W12','W2','W27'].map(one=>`cable:${H}/${one}`));
  // The cordsets of the skid's own sheet are drawn on it.
  await enter(page,'plant/STATION/SKID-1');
  assert((await cables()).includes('cable:plant/STATION/SKID-1/W301'));
  assert.deepEqual(errors,[]);await page.close();
});

test('a harness on the interconnect drawing stays visible under the pointer, in both themes',async()=>{
  const {page,errors}=await layoutOf('methalox');
  const hit=page.locator('#canvas g[data-run="plant/W-UMB-1"] .carrier-hit').first();
  for (const name of ['light','dark']) {
    await theme(page,name);
    await hit.scrollIntoViewIfNeeded();
    await hit.hover({force:true});
    const [jacket,edge,sheet]=await page.evaluate(()=>{
      const group=document.querySelector('#canvas g[data-run="plant/W-UMB-1"]');
      const probe=document.createElement('span');probe.style.color='var(--sheet)';document.body.appendChild(probe);
      const sheet=getComputedStyle(probe).color;probe.remove();
      return [getComputedStyle(group.querySelector('.carrier-fill')).stroke,
        getComputedStyle(group.querySelector('.carrier-casing')).stroke,sheet];
    });
    // The bundle is seen where its jacket or its edge stands apart from the
    // sheet in luminance.
    const lum=colour=>{const [r,g,b]=colour.match(/\d+/g).map(Number);return (0.2126*r+0.7152*g+0.0722*b)/255;};
    const apart=Math.max(Math.abs(lum(jacket)-lum(sheet)),Math.abs(lum(edge)-lum(sheet)));
    assert(apart>0.3,`${name}: jacket ${jacket}, edge ${edge}, on ${sheet}`);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('a part\'s pins say what they do, as its type states, and nowhere else',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/STATION/CAB-1/K2');
  assert.deepEqual(await headings(page),[['Pin','Signal','Via','To','Net','Description']]);
  // The description is shown from 640 px.
  await widen(page,700);
  const describe=port=>page.locator(`#tab-panel tr[data-port-id="${port}"]`).first().evaluate(row=>{
    const note=row.querySelector('[data-col=note]');
    return [note.textContent,getComputedStyle(note).display!=='none'];
  });
  assert.deepEqual(await describe('plant/STATION/CAB-1/K2:1'),['input 1, 24 V DC',true]);
  assert.deepEqual(await describe('plant/STATION/CAB-1/K2:5'),['input 2, 24 V DC',true]);
  // It is the type's word and nothing else: a part whose type says nothing
  // has it empty.
  await pick(page,'plant/STATION/CAB-1/X1.1');
  assert.deepEqual(await page.locator('#tab-panel td[data-col=note]').evaluateAll(cells=>[...new Set(cells.map(cell=>cell.textContent))]),['']);
  assert.deepEqual(errors,[]);await page.close();
});

test('a pin followed anywhere is traced through the system Layout: along the legs its conductor takes, and at each connector it passes',async()=>{
  const {page,errors}=await open('methalox');
  // RS-485 A leaves CAB-1's EL6021 at point 1, through X2.3 and X11, into
  // the umbilical's W3 and on into the vehicle.
  await enter(page,'plant');await view(page,'layout');
  await follow(page,'plant/STATION/CAB-1/K5:1');
  await view(page,'layout');
  const traced=()=>page.locator('#canvas .route-conductor:not(.route-stripe)').evaluateAll(lines=>lines.map(line=>line.dataset.conductor));
  assert.deepEqual([...new Set(await traced())],['plant/W-UMB-1/connection:W3'],'the umbilical carries it, in its own colour');
  for (const plug of ['plant/W-UMB-1/X1','plant/W-UMB-1/P1'])
    assert.equal(await page.locator(`#canvas [data-plug="${plug}"].carrying`).count()>0,true,plug);
  // In the vehicle the harness splits: the conductor takes the umbilical's
  // leg and the avionics' leg, and no other.
  await enter(page,'plant/VEHICLE');await view(page,'layout');
  const legs=await page.locator('#canvas [data-run="plant/VEHICLE/W-VEH-1"] path.carrier-casing').evaluateAll(paths=>
    paths.map(path=>({leg:path.dataset.leg+'>'+path.dataset.legTo,carrying:path.classList.contains('carrying')})));
  const carrying=legs.filter(one=>one.carrying);
  assert(carrying.length>=1&&carrying.length<=2,JSON.stringify(legs));
  assert((await traced()).length>0);
  // A stretch the trace does not take stands back, as on the harness's own view.
  assert.equal(await page.locator('#canvas [data-run="plant/VEHICLE/W-VEH-1"] path.carrier-casing.off-trace').count(),legs.length-carrying.length);
  // A plug on a device is the harness view's side view of it, its mating
  // end on the device where the cable comes in.
  const p8=page.locator('#canvas g[data-plug="plant/VEHICLE/W-VEH-1/P8"]');
  assert.equal(await p8.locator('.loom-glyph').count(),1);
  const anchor=JSON.parse(await page.locator('#canvas g[data-part="plant/VEHICLE/PT-201"]').getAttribute('data-cable-anchor'));
  assert.deepEqual((await p8.getAttribute('data-at')).split(',').map(Number),anchor);
  assert.deepEqual(errors,[]);await page.close();
});

test('a harness\'s box groups its ports by connector, each group facing what it plugs into',async()=>{
  const {page,errors}=await open('methalox');
  const sides=async harness=>page.locator(`#canvas g[data-instance="${harness}"] rect.socket`).evaluateAll((rects,id)=>{
    const box=document.querySelector(`#canvas g[data-instance="${id}"] rect.box`).getBBox();
    return rects.map(rect=>({name:rect.dataset.portId.split(':').slice(-1)[0]||rect.dataset.portId,
      side:+rect.getAttribute('x')-box.x<box.width/2?'WEST':'EAST',y:+rect.getAttribute('y')}));
  },harness);
  const centre=async path=>page.locator(`#canvas g[data-instance="${path}"] rect.box`).first().evaluate(r=>{const b=r.getBoundingClientRect();return b.x+b.width/2;});
  // The umbilical: the station's end on one side, the vehicle's on the other,
  // each facing its neighbour.
  await enter(page,'plant');await domain(page,'electrical');
  const umbilical=await sides('plant/W-UMB-1');
  const [station,vehicle,harness]=[await centre('plant/STATION'),await centre('plant/VEHICLE'),await centre('plant/W-UMB-1')];
  assert(station<harness&&harness<vehicle,'the umbilical stands between what it joins');
  assert.deepEqual(umbilical.map(one=>one.side).sort(),['EAST','WEST']);
  for (const end of ['station','vehicle']) {
    await page.locator(`#canvas [data-instance="plant/W-UMB-1"] [data-interface="${end}"]`).click();
    await ready(page);
  }
  const expanded=await sides('plant/W-UMB-1');
  assert.equal(expanded.length,12);
  assert.equal(expanded.filter(one=>one.side==='WEST').length,6,JSON.stringify(expanded));
  // The field harness: its plug's mating side toward the cabinet, its wires
  // toward the skid.
  await enter(page,'plant/STATION');
  const field=await page.locator('#canvas g[data-instance="plant/STATION/W-FLD-1"] .socket-label').evaluateAll(labels=>labels.map(label=>({
    text:label.textContent,anchor:label.getAttribute('text-anchor')})));
  const faceSide=new Set(field.filter(one=>one.text==='X1 · field ×4').map(one=>one.anchor));
  const backSide=new Set(field.filter(one=>one.text.includes('back')).map(one=>one.anchor));
  assert.equal(faceSide.size,1);assert.equal(backSide.size,1);
  assert.notDeepEqual([...faceSide],[...backSide],JSON.stringify(field));
  // A harness that splits: a row is left free between two connectors.
  await enter(page,'plant/VEHICLE');
  const split=await sides('plant/VEHICLE/W-VEH-1');
  const busiest=split.sort((a,b)=>b.y-a.y)[0].side;
  const rows=split.filter(one=>one.side===busiest).map(one=>one.y).sort((a,b)=>a-b);
  const steps=new Set(rows.slice(1).map((y,i)=>Math.round(y-rows[i])));
  assert.deepEqual([...steps].sort(),[24,48],'rows a step apart, and two steps between groups');
  assert.deepEqual(errors,[]);await page.close();
});

test('a connector is read across: its mate toward what it meets, its wires on the other side',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/W-UMB-1');await domain(page,'electrical');
  const centre=path=>page.locator(`#canvas g[data-instance="${path}"] rect.box`).first().evaluate(r=>{const b=r.getBoundingClientRect();return b.x+b.width/2;});
  // The station's insert X1, then the wires, then the vehicle's plug P1:
  // each connector's wires come in on the side the other one stands.
  const [x1,p1]=[await contacts(page,'plant/W-UMB-1/X1'),await contacts(page,'plant/W-UMB-1/P1')];
  assert(await centre('plant/W-UMB-1/X1')<await centre('plant/W-UMB-1/P1'));
  assert.deepEqual([...new Set(x1.map(one=>one.wire))],['EAST'],JSON.stringify(x1));
  assert.deepEqual([...new Set(p1.map(one=>one.wire))],['WEST'],JSON.stringify(p1));
  // A contact is one row: the port its wire lands on and its mating port
  // stand on it together, the wire's half of the row first. The plug's
  // shell is on its face with nothing behind it: a row of one port.
  for (const [path,rows] of [['plant/W-UMB-1/X1',x1],['plant/W-UMB-1/P1',p1]]) {
    const across=rows.filter(row=>row.ports.length===2);
    assert(across.length>=rows.length-1,JSON.stringify(rows));
    for (const row of across) {
      assert.deepEqual(row.ports.map(one=>one.port),[`${path}:back.${row.pin}`,`${path}:face.${row.pin}`],JSON.stringify(row));
      assert.equal(row.ports[0].y,row.ports[1].y,row.pin);
    }
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('a cabinet\'s layout shows each face of its enclosure beside the plate, with what is on it',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/STATION/CAB-1');
  await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-faces'),'bottom door');
  // The door holds the start button and the lamp; the bottom the two wall
  // connectors, the EtherCAT feedthrough and two cable glands.
  const on=face=>page.locator(`#canvas g[data-face="${face}"] [data-on-face]`).evaluateAll(rects=>rects.map(r=>r.dataset.onFace));
  assert.deepEqual(await on('door'),['plant/STATION/CAB-1/S1','plant/STATION/CAB-1/H1']);
  assert.deepEqual(await on('bottom'),['plant/STATION/CAB-1/X10','plant/STATION/CAB-1/X11','plant/STATION/CAB-1/X12','bottom:1.4','bottom:1.5']);
  await page.locator('#canvas [data-on-face="plant/STATION/CAB-1/S1"]').click();await ready(page);
  assert.equal(await page.locator('#inspector').getAttribute('data-selection'),'component');
  assert.deepEqual(errors,[]);await page.close();
});

test('a splice on the board shows the ends entering each side, and each part says how many labels it carries',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/VEHICLE/W-VEH-1');
  await view(page,'layout');
  // SP1 takes two returns on side B and leaves on one on side A.
  const sides=await page.locator('#canvas g[data-placed="plant/VEHICLE/W-VEH-1/SP1"] [data-side]').evaluateAll(leads=>leads.map(l=>l.dataset.side));
  assert.deepEqual(sides.sort(),['A','B','B']);
  // P4 carries two conductor labels and the cable's.
  const count=await page.locator('#canvas g[data-placed="plant/VEHICLE/W-VEH-1/P4"] [data-labels]').getAttribute('data-labels');
  assert.equal(count,'4');
  assert.deepEqual(errors,[]);await page.close();
});

test('printing an assembly gives whole A3 pages with a title block: the pilot harness and cabinet',async()=>{
  // Each is printed from its own tab: a browser fires beforeprint once a tab.
  for (const [id,count,sheet,first] of [['plant/VEHICLE/W-VEH-1',8,'vehicle/harness.star','Harness layout'],
    ['plant/STATION/CAB-1',8,'station/cabinet.star','Mounting plate']]) {
    const {page,errors}=await open('methalox');
    await enter(page,id);
    const pdf=(await page.pdf({preferCSSPageSize:true})).toString('latin1');
    assert.equal((pdf.match(/\/Type\s*\/Page[^s]/g)||[]).length,count,id);
    // The same document, laid out as print lays it out.
    await page.evaluate(()=>window.dispatchEvent(new Event('beforeprint')));
    assert.equal(await page.locator('#print').getAttribute('data-pages'),String(count));
    assert.equal(await page.evaluate(()=>document.documentElement.dataset.theme),'light');
    const block=await page.locator('#print .print-page[data-page="1"] .print-title').innerText();
    for (const said of ['METHALOX',sheet,`${first} · 1 of ${count}`]) assert.ok(block.includes(said),`${said} in ${block}`);
    assert.match(block,/commit\s*[0-9a-f]{12}/i);
    // The first page is the drawing, the last the bill.
    assert.equal(await page.locator('#print .print-page[data-page="1"] svg.print-drawing').count(),1);
    if (first==='Harness layout') {
      await page.emulateMedia({media:'print'});
      assert.ok(await page.locator('#print svg.print-drawing').first().evaluate(svg=>{
        const b=svg.getBBox(), v=svg.viewBox.baseVal;
        return b.width>0 && b.x>=v.x && b.y>=v.y && b.x+b.width<=v.x+v.width && b.y+b.height<=v.y+v.height;
      }),'the printed diagram includes the outermost labels');
      await page.emulateMedia({media:'screen'});
    }
    assert.match(await page.locator(`#print .print-page[data-page="${count}"] h1`).innerText(),/bill of materials/i);
    // After printing, the screen is as it was.
    await page.evaluate(()=>window.dispatchEvent(new Event('afterprint')));
    assert.equal(await page.locator('#print').count(),0);
    assert.equal(await page.evaluate(()=>document.documentElement.dataset.theme),'dark');
    assert.equal(await page.locator('#canvas').getAttribute('data-scope'),id);
    assert.deepEqual(errors,[]);await page.close();
  }
});

// The owner's review of the pilot, 20 Nov 2026.
test('a mate is a dashed line, unlike a net\'s dotted one, and a coloured conductor shows its colour in the table',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/VEHICLE/BAT-1');
  const mated=page.locator('#canvas path.mated-link');
  assert(await mated.count()>0,'the box\'s receptacle mates the harness');
  const [dash,dots]=await page.evaluate(()=>{
    const one=document.querySelector('#canvas path.mated-link');
    const probe=document.createElementNS('http://www.w3.org/2000/svg','path');probe.setAttribute('class','edge logical-link');
    one.parentNode.appendChild(probe);const out=[getComputedStyle(one).strokeDasharray,getComputedStyle(probe).strokeDasharray];probe.remove();return out;
  });
  assert.notEqual(dash,'none');assert.notEqual(dash,dots);
  // The battery's positive is red and its return blue, on the sheet and in the table.
  await pick(page,'plant/VEHICLE/BAT-1/BT2');
  const codes=await page.locator('#tab-panel .via-code').allTextContents();
  assert.deepEqual(codes.sort(),['BU','WH']);
  const inks=await page.locator('#tab-panel .via-mark[data-via="wire"] path').evaluateAll(lines=>lines.map(line=>line.getAttribute('stroke')));
  assert(inks.length===2&&inks.every(ink=>/^var\(--wire-/.test(ink)),`each mark in its conductor's colour: ${inks}`);
  assert.deepEqual(errors,[]);await page.close();
});

test('a tee is drawn as its lines meeting, with no box and no name, and its dot selects it',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/STATION/SKID-1');await domain(page,'fluidic');
  const tee=page.locator('#canvas g[data-instance="plant/STATION/SKID-1/T-301"]');
  assert.equal(await tee.locator('rect.box').count(),0);
  assert.equal(await tee.locator('text').count(),0,'no name');
  await tee.locator('circle.junction-dot').click();await ready(page);
  assert.equal(await selectedPath(page),'plant/STATION/SKID-1/T-301');
  assert.deepEqual(errors,[]);await page.close();
});

test('the harness board is drawn out of scale, each section labelled with its length',async()=>{
  const {page,errors}=await open('methalox');
  await view(page,'layout');await enter(page,'plant/VEHICLE/W-VEH-1');
  const loom=PF.loom(PF.index(JSON.parse(readFileSync(artifact('methalox','design.json'),'utf8'))),'plant/VEHICLE/W-VEH-1');
  const drawn=section=>Math.hypot(section.to.at[0]-section.from.at[0],section.to.at[1]-section.from.at[1]);
  const long=loom.sections.reduce((a,b)=>a.length.value>b.length.value?a:b), short_=loom.sections.reduce((a,b)=>a.length.value<b.length.value?a:b);
  assert(long.length.value/short_.length.value>10,'the board has a long trunk and short breakouts');
  assert(drawn(long)/drawn(short_)<5,'drawn, they are within a few times of each other');
  assert.equal(new Set(loom.points.map(p=>String(p.at))).size,loom.points.length,'separate places for every node');
  assert.match(await page.locator('#canvas').getAttribute('aria-label'),/not to scale/);
  assert.ok(await page.locator('#canvas text, #canvas tspan').evaluateAll(nodes=>
    nodes.length>0 && nodes.every(n=>getComputedStyle(n).stroke==='none')),'labels have no stroke');
  const boxes=await page.locator('#canvas :is(.route-label,.loom-glyph,.route-part-name,.route-part-type,.route-branch,.branch-name)').evaluateAll(rects=>
    rects.map(rect=>rect.getBoundingClientRect().toJSON()));
  assert(boxes.length>=2*loom.points.length+loom.sections.length);
  for (const [i,a] of boxes.entries()) for (const b of boxes.slice(i+1))
    assert(a.right<=b.left || b.right<=a.left || a.bottom<=b.top || b.bottom<=a.top,'no dimension or node overlaps another');
  assert.deepEqual(errors,[]);await page.close();
});

test('arranging a breakout saves only its position and leaves the cut dimensions alone',async()=>{
  const {page,errors}=await open('methalox');
  await view(page,'layout');await enter(page,'plant/VEHICLE/W-VEH-1');
  const controls=page.locator('.loom-tools');
  await controls.getByText('Arrange',{exact:true}).click();
  const branch=page.locator('#canvas [data-branch="B1"]');
  const start=await branch.getAttribute('transform');
  const dot=await branch.locator('circle').boundingBox();
  await page.mouse.move(dot.x+dot.width/2,dot.y+dot.height/2);
  await page.mouse.down();
  await page.mouse.move(dot.x+45,dot.y+34,{steps:5});
  await page.mouse.up();
  await controls.getByText('Undo').waitFor();
  assert.notEqual(await branch.getAttribute('transform'),start);
  assert.equal(await page.locator('[data-section-caption="S4"] .route-length').textContent(),'1800 mm');
  const promise=page.waitForEvent('download');
  await controls.getByText('Download positions').click();
  const download=await promise;
  assert.equal(download.suggestedFilename(),'harness.formboard.json');
  const pins=JSON.parse(readFileSync(await download.path(),'utf8'));
  assert.equal(pins.units,'mm');
  assert.deepEqual(Object.keys(pins.nodes),['B1']);
  assert.ok(pins.nodes.B1.at.every(Number.isFinite));
  assert.equal(pins.segments,undefined);
  await controls.getByText('Undo').click();
  assert.equal(await branch.getAttribute('transform'),start);
  await controls.getByText('Done').click();
  assert.deepEqual(errors,[]);await page.close();
});

test('moving an existing layout preserves its section data, labels and local part references',async()=>{
  const {page,errors}=await open('harness');
  await enter(page,'plant/SPLIT-HARNESS');await view(page,'layout');
  const controls=page.locator('.loom-tools');
  await controls.getByText('Arrange',{exact:true}).click();
  const plug=page.locator('#canvas [data-placed="plant/SPLIT-HARNESS/X1"] .loom-target');
  const start=await plug.boundingBox();
  await page.mouse.move(start.x+start.width/2,start.y+start.height/2);
  await page.mouse.down();
  await page.mouse.move(start.x+60,start.y-20,{steps:4});
  await page.mouse.up();
  const promise=page.waitForEvent('download');
  await controls.getByText('Download positions').click();
  const download=await promise;
  const layout=JSON.parse(readFileSync(await download.path(),'utf8'));
  const original=JSON.parse(readFileSync(artifact('harness','design.json'),'utf8')).layouts.formboards['split-harness.star'];
  assert.notDeepEqual(layout.nodes.X1.at,original.nodes.X1.at);
  layout.nodes.X1.at=original.nodes.X1.at;
  assert.deepEqual(layout,original);
  assert.deepEqual(errors,[]);await page.close();
});

test('the vehicle\'s Layout shows each device\'s plug and the harness\'s umbilical receptacle',async()=>{
  const {page,errors}=await open('methalox');
  await view(page,'layout');await enter(page,'plant/VEHICLE');
  for (const plug of ['P4','P5','P6','P7','P8','P9','P10','P11'])
    assert.equal(await page.locator(`#canvas [data-plug="plant/VEHICLE/W-VEH-1/${plug}"]`).count(),1,plug);
  const umbilical=page.locator('#canvas [data-plug="plant/VEHICLE/W-VEH-1/J-UMB"]');
  assert.equal(await umbilical.count(),1);
  assert.match(await umbilical.textContent(),/J-UMB/);
  await umbilical.locator('.loom-glyph').dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),'plant/VEHICLE/W-VEH-1/J-UMB');
  assert.deepEqual(errors,[]);await page.close();
});

test('CAB-1 stands on its enclosure\'s plate with a duct down each side, and its door\'s button and lamp are round',async()=>{
  const {page,errors}=await open('methalox');
  await view(page,'layout');await enter(page,'plant/STATION/CAB-1');
  assert.match(await page.locator('#canvas').innerHTML(),/544 mm × 544 mm/);
  for (const part of ['S1','H1']) {
    const front=page.locator(`#canvas [data-on-face="plant/STATION/CAB-1/${part}"]`);
    const [w,h,rx]=await front.evaluate(node=>['width','height','rx'].map(name=>Number(node.getAttribute(name))));
    assert.equal(w,h,part);assert.equal(rx,w/2,`${part} is round`);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('the source button opens the corresponding sheet and returns to the same drawing',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/STATION/CAB-1');
  for (const [drawing,file] of [['layout','station/cabinet.layout.star'],['schematic','station/cabinet.star']]) {
    await view(page,drawing);
    await view(page,'source');
    assert.equal(await page.locator('#canvas').getAttribute('data-file'),file);
    await page.locator('#source-tool button').click();
    await page.waitForFunction(name=>document.getElementById('canvas').dataset.view===name,drawing);
    assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant/STATION/CAB-1');
  }
  assert.deepEqual(errors,[]);await page.close();
});
