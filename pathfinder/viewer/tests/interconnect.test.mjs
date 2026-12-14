// Tables per selection, faces, the overview and harness schematics, the system Layout's interconnect drawing, and modules drawn open.
// The Layout drawings read where hardware sits, which under
// kernel v2 is a formboard or layout file beside a sheet, and where a module
// is reached, which is derived. The tests of those drawings here are the
// ones written for kernel v1, changed only where the answer is now derived
// and no longer authored.
import test, {before, after} from 'node:test';
import assert from 'node:assert/strict';
import {cpSync, readFileSync, rmSync} from 'node:fs';
import {join} from 'node:path';
import {execFileSync} from 'node:child_process';
import * as PF from '../src/model.ts';
import {setUp, tearDown, root, pf, temp, build, artifact, ready, designOf, open, enter, view, clickRoute, domain, selectedPath, pick, sidebar, aboutBlocks, state, identityLines, tableRows, headings, faces, side, FACE_CHOICES, searchFor, cableOf, layoutOf, centres, near, legsOf} from './browser.mjs';

before(setUp);
after(tearDown);
test('every table has the columns of what is selected, and no other',async()=>{
  const {page,errors}=await open('methalox');
  const PIN=['Pin','Signal','Via','To','Net','Description'], PORT=['Port','Via','To','Line','Description'],
    IO=['Io','Signal','Via','To','Net','Description'], CONNECTION=['Connection','Signal','From','To'];
  // Electrical things with ports: a terminal, a connector, an I/O terminal.
  // A table's first heading is its domain's word for a port, whichever
  // face or side the part is shown from.
  for (const path of ['plant/STATION/CAB-1/X1.1','plant/STATION/W-FLD-1/X1','plant/STATION/CAB-1/K2']) {
    await pick(page,path);
    for (const face of await page.locator(FACE_CHOICES).all()) {
      await face.click();await ready(page);
      assert.deepEqual(await headings(page),[PIN],path);
    }
    assert.deepEqual(await headings(page),[PIN],path);
  }
  // A valve: its coil is electrical, its process face fluidic, one domain at a time,
  // the fluidic one with no Signal.
  await pick(page,'plant/VEHICLE/FV-201');
  assert.deepEqual(await headings(page),[PIN],'coil');
  await domain(page,'fluidic');
  assert.deepEqual(await headings(page),[PORT],'process');
  await domain(page,'electrical');
  // A module's ports are its io fields, a table per domain: the cabinet's
  // EtherCAT to the skid is a link, with no Signal.
  await pick(page,'plant/STATION/CAB-1');
  assert.deepEqual(await headings(page),[IO],'module');
  await domain(page,'network');
  assert.deepEqual(await headings(page),[['Io','Via','To','Link','Description']],'EtherCAT');
  await domain(page,'electrical');
  // Things made of connections: a cable, a net, a harness section.
  await pick(page,'plant/VEHICLE/W-VEH-1/W1');
  assert.deepEqual(await headings(page),[CONNECTION],'cable');
  await searchFor(page,'+24V-F','nets','plant/STATION/CAB-1/net:+24V-F');
  assert.deepEqual(await headings(page),[CONNECTION],'net');
  await enter(page,'plant/VEHICLE/W-VEH-1');await view(page,'layout');
  await page.locator('#canvas [data-section="S4"] .route-hit').dispatchEvent('click');await ready(page);
  assert.deepEqual(await headings(page),[CONNECTION],'harness section');
  // No heading says Contact, Cavity or Core.
  assert.equal(await page.locator('#inspector th').filter({hasText:/^(Contact|Cavity|Core)$/}).count(),0);
  assert.deepEqual(errors,[]);await page.close();
});

test('a part with sides is shown from one, its drawing and its table together, chosen once for every part',async()=>{
  const {page,errors}=await open('methalox');
  const MATING='phoenix.HEAVYCON.plug.HC-B_10-I-UT-M.mating-face', ENTRY='phoenix.HEAVYCON.plug.HC-B_10-I-UT-M.wire-entry';
  const ports=()=>page.locator('#tab-panel table').evaluateAll(tables=>tables.map(table=>
    [...table.querySelectorAll('tr[data-port-id]')].map(row=>row.dataset.portId)));
  const named=rows=>rows.map(row=>row.port.slice(row.port.lastIndexOf(':')+1));
  // A connector: its two sides are one choice in the bar between its table
  // and its drawing, the mating face first and shown first; no chips.
  await pick(page,'plant/STATION/W-FLD-1/X1');
  let shown=await faces(page);
  assert.deepEqual(shown.tabs,[MATING,ENTRY],'mating face first');
  assert.equal(await page.locator('#picture-faces').count(),0,'the sides are not chosen in the frame');
  assert.deepEqual(await page.locator('#side-choices .side-choice').allTextContents(),['Mating face','Wire entry']);
  assert.deepEqual([shown.chosen,shown.picture,shown.table],[MATING,MATING,MATING]);
  assert.deepEqual([shown.pictures,shown.tables],[1,1]);
  // The table lists the mating face's contacts, each by its name alone,
  // with the mate at each; no wire entry in it.
  let rows=await tableRows(page);
  assert(named(rows).every(name=>name.startsWith('face.')||name==='PE'),named(rows).join(' '));
  const face=rows.find(row=>row.port.endsWith(':face.1'));
  assert.equal(face.cells[0],'1');
  assert.deepEqual(face.links,['plant/STATION/CAB-1/X10:face.1']);
  const at=async id=>Number(await page.locator(`#picture .pin-region[data-port="${id}"]`).getAttribute('cx'));
  const mating=await at('face.1');
  // The wire entry, chosen once: the drawing is the other side, mirrored,
  // and the table lists its contacts with the wire at each.
  await side(page,'wire-entry');
  shown=await faces(page);
  assert.deepEqual([shown.chosen,shown.picture,shown.table],[ENTRY,ENTRY,ENTRY]);
  assert.deepEqual([shown.pictures,shown.tables],[1,1]);
  rows=await tableRows(page);
  assert(named(rows).every(name=>name.startsWith('back.')||name==='PE'),named(rows).join(' '));
  const entry=rows.find(row=>row.port.endsWith(':back.1'));
  assert.equal(entry.cells[0],'1');
  assert.deepEqual(entry.links,['plant/STATION/SKID-1/JB-1/X1.1:1']);
  assert.notEqual(await at('back.1'),mating,'the wire entry is the mating face mirrored');
  // The side is the reader's: the next connector is shown from it, in 3D
  // the choice stays in the bar and the table still follows it, and a
  // reload keeps it.
  await pick(page,'plant/VEHICLE/AV-1/J1');
  shown=await faces(page);
  assert.match(shown.chosen,/\.wire-entry$/);
  assert.deepEqual([shown.picture,shown.table],[shown.chosen,shown.chosen]);
  assert((await ports()).flat().every(id=>!id.includes(':face.')));
  await page.locator('#picture-tabs [data-view="3d"]').click();
  assert.match((await faces(page)).chosen,/\.wire-entry$/);
  await side(page,'mating-face');
  assert((await ports()).flat().every(id=>!id.includes(':back.')));
  await page.locator('#picture-tabs [data-view="layout"]').click();
  await side(page,'wire-entry');
  await page.reload();await ready(page);
  await pick(page,'plant/STATION/W-FLD-1/X1');
  assert.equal((await faces(page)).chosen,ENTRY);
  // The domain toolbar replaces the separate face choices on a valve.
  await pick(page,'plant/VEHICLE/FV-201');
  shown=await faces(page);
  assert.deepEqual(shown.tabs,[]);
  assert.equal(shown.tables,1);
  assert.deepEqual(await ports(),[['plant/VEHICLE/FV-201:face.A','plant/VEHICLE/FV-201:face.B','plant/VEHICLE/FV-201:face.C','plant/VEHICLE/FV-201:shell']]);
  await domain(page,'fluidic');
  assert.deepEqual(await ports(),[['plant/VEHICLE/FV-201:a','plant/VEHICLE/FV-201:b']]);
  await domain(page,'electrical');
  // A part with one face has nothing to choose: no chips, no sides, its one
  // drawing and its one table.
  await pick(page,'plant/STATION/CAB-1/X1.1');
  shown=await faces(page);
  assert.deepEqual([shown.tabs,shown.pictures,shown.tables],[[],1,1]);
  assert.equal(await page.locator('#picture-faces,#side-choices').count(),0);
  // Following a To link opens the side of the port it names, in the
  // drawing and the table.
  await pick(page,'plant/STATION/W-FLD-1/X1');
  await side(page,'mating-face');
  await pick(page,'plant/STATION/SKID-1/JB-1/X1.1');
  await page.locator('#tab-panel [data-port="plant/STATION/W-FLD-1/X1:back.1"]').click();await ready(page);
  assert.equal(await selectedPath(page),'plant/STATION/W-FLD-1/X1');
  shown=await faces(page);
  assert.deepEqual([shown.chosen,shown.picture,shown.table],[ENTRY,ENTRY,ENTRY]);
  assert(await page.locator('#tab-panel tr[data-port-id="plant/STATION/W-FLD-1/X1:back.1"]').count());
  assert.deepEqual(errors,[]);await page.close();
});

test('the expanded overview draws one line per connection, named by its designator on hover, and its colour is the line\'s',async()=>{
  const {page,errors}=await open('methalox');
  // The station's sheet, where the field harness's conductors are lines.
  await enter(page,'plant/STATION');
  await domain(page,'electrical');
  // The cabinet meets the field harness and the parent umbilical at
  // two whole mates. Opening them restores every original contact.
  assert.equal(await page.locator('#canvas .interface-link.mated-link').count(),2);
  for (const name of ['field','umbilical']) {
    await page.locator(`#canvas [data-instance="plant/STATION/CAB-1"] [data-interface="${name}"]`).click();
    await ready(page);
  }
  assert.equal(await page.locator('#canvas .interface-link.mated-link').count(),0);
  const drawn=await page.locator('#canvas g[data-edge-id]').evaluateAll(groups=>groups.map(group=>({
    connections:group.dataset.connections?group.dataset.connections.split(' '):[],
    title:group.querySelector('title')?.textContent.split('\n')[0]||'',
    labels:[...group.querySelectorAll('.edge-label')].map(one=>one.textContent)})));
  const expected=await designOf(page).then(design=>{
    const idx=PF.index(design);
    const ids=[...idx.conductors.values()].filter(one=>{
      if(idx.nets.get(PF.netOf(idx,one))?.domain!=='electrical') return false;
      return PF.project(idx,'plant/STATION').edges.some(edge=>edge.connections.includes(one.id));
    }).map(one=>one.id).sort();
    return {ids,labels:Object.fromEntries(ids.map(id=>[id,PF.lineLabel(idx,id)])),
      names:Object.fromEntries(ids.map(id=>[id,PF.connectionName(idx,id)]))};
  });
  const lines=drawn.filter(one=>one.connections.length);
  assert(lines.every(one=>one.connections.length===1),'a line is one connection');
  assert.deepEqual([...new Set(lines.map(one=>one.connections[0]))].sort(),expected.ids,
    'every connection is drawn, one line each, or one in and one out of its cable');
  for (const line of lines) {
    const label=expected.labels[line.connections[0]];
    assert.equal(line.title,label);
    // The designator alone: the line is already drawn in the conductor's colour.
    if (label!=='mated') assert.equal(label,expected.names[line.connections[0]]);
    assert.doesNotMatch(label,/ · /,`${label} says no colour`);
    for (const shown of line.labels) assert(label.startsWith(shown.replace(/…$/,'')),`${shown} is the line's label`);
  }
  assert(lines.every(line=>!line.labels.length),'no words on a line of a conductor or a mate');
  // A conductor of a cable is clicked where it is drawn, and selected.
  await page.locator('#canvas g[data-connections="plant/STATION/W-FLD-1/connection:W1.1"] .edge-hit').first().dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),'connections:plant/STATION/W-FLD-1/connection:W1.1');
  assert.equal((await sidebar(page)).selection,'connection');
  assert.deepEqual(errors,[]);await page.close();
});

test('the two clamps of a through block, a wire on each, are a place each side in the Schematic, and two rows in its table',async()=>{
  const check=async name=>{
    const {page,errors}=await open(name);
    await enter(page,'plant/CAB-EX');
    await pick(page,'plant/CAB-EX/X1.P3');
    // The table: one row per clamp, each with its own conductor.
    const rows=await tableRows(page);
    assert.deepEqual(rows.map(row=>[row.port,row.cells[2]]),[
      ['plant/CAB-EX/X1.P3:1','W3 RD'],['plant/CAB-EX/X1.P3:2','W4 RD'],['plant/CAB-EX/X1.P3:bridge','']]);
    // The drawing: the block's symbol draws its clamps on opposite sides,
    // and a wire lands on each, so each is its own place with its own line:
    // not one place the two lines meet in a junction outside the block.
    const drawn=await page.evaluate(()=>{
      const sockets=[...document.querySelectorAll('#canvas rect.socket[data-port-id^="plant/CAB-EX/X1.P3:"]')];
      return {sockets:sockets.map(one=>[one.dataset.portId,one.querySelector('title')?.textContent.split('\n')[0]]),
        edges:[...document.querySelectorAll('#canvas g[data-edge-id]')].map(one=>one.dataset.edgeId).sort()};
    });
    assert.deepEqual(drawn.sockets,[['plant/CAB-EX/X1.P3:1','1'],['plant/CAB-EX/X1.P3:2','2'],['plant/CAB-EX/X1.P3:bridge','bridge']]);
    const projected=await designOf(page).then(design=>{
      const idx=PF.index(design);
      const view=PF.project(idx,'plant/CAB-EX');
      return ['1','2'].map(clamp=>{
        const place=view.sockets.get(`socket:plant/CAB-EX/X1.P3:${clamp}`);
        return view.edges.filter(edge=>edge.a===place.id||edge.b===place.id).map(edge=>edge.label);
      });
    });
    assert.deepEqual(projected.map(one=>one.length),[1,1]);
    assert.deepEqual(projected.flat().sort(),['W3','W4']);
    assert.deepEqual(errors,[]);await page.close();
    return drawn;
  };
  // A block given one argument over both clamps, and the same block given
  // each clamp, are the same design and draw the same.
  assert.deepEqual(await check('panel'),await check('panel-clamps'));
});

test('a net is found by name, shows its class, ports and connections, and is linked from a conductor and a finding',async()=>{
  const {page,errors}=await open('methalox');
  await searchFor(page,'+24V-F','nets','plant/STATION/CAB-1/net:+24V-F');
  assert.equal(await page.locator('#inspector').getAttribute('data-selection'),'net');
  assert.equal(await page.locator('#identity [data-line="name"]').textContent(),'+24V-F');
  assert.equal(await page.locator('#identity [data-line="purpose"]').textContent(),'class dc24v');
  await page.locator('#tab-bar .tab[data-tab="About"]').click();
  assert.deepEqual((await aboutBlocks(page))[0].values.map(([key])=>key),['ports','connections']);
  await page.locator('#tab-bar .tab[data-tab="Connections"]').click();
  const rows=await tableRows(page);
  assert(rows.some(row=>row.connection==='plant/STATION/CAB-1/connection:W2'),'the connections that build it');
  assert(rows.flatMap(row=>row.links).every(link=>link.startsWith('plant/STATION/CAB-1/')),'and its ports');
  // A conductor names the net it builds, as a link to it.
  await searchFor(page,'W2','connections','plant/STATION/CAB-1/connection:W2');
  assert.equal(await page.locator('#inspector').getAttribute('data-selection'),'connection');
  await page.locator('#tab-panel .connection-facts [data-net="plant/STATION/CAB-1/net:+24V-F"]').click();await ready(page);
  assert.equal(await page.locator('#inspector').getAttribute('data-selection'),'net');
  assert.equal(await page.locator('#canvas').getAttribute('data-selected'),'nets:plant/STATION/CAB-1/net:+24V-F');
  await page.close();
  // A finding of the open check links to its net.
  const panel=await open('panel-unwired');
  await view(panel.page,'validation');
  const violations=panel.page.locator('.review-batch button').filter({hasText:'Net continuity'});
  assert.equal(await violations.getAttribute('aria-expanded'),'true','confirmed violations start open');
  const row=panel.page.locator('#report tr').filter({hasText:'mains.L is not built in CAB-EX'});
  await row.locator('button.link').first().click();await ready(panel.page);
  const subject=panel.page.locator('#report [data-finding-kind="nets"][data-finding-subject="plant/net:mains.L"]');
  assert.equal(await subject.textContent(),'mains.L');
  await subject.click();await ready(panel.page);
  assert.equal(await panel.page.locator('#inspector').getAttribute('data-selection'),'net');
  // That it is open is its finding's to say, under Findings.
  await panel.page.locator('#tab-bar .tab[data-tab="Findings"]').click();
  assert.match(await panel.page.locator('#tab-panel').textContent(),/mains\.L is not built in CAB-EX/);
  assert.deepEqual([...errors,...panel.errors],[]);await panel.page.close();
});

test('a card draws each place once, joins straight across one grid of rows, and lays a plate under a label',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/STATION/CAB-1');
  await domain(page,'electrical');
  const sockets=card=>page.locator(`#canvas g[data-instance="${card}"] rect.socket`).evaluateAll(rows=>rows.map(row=>({
    port:row.dataset.portId,y:Math.round(row.y.baseVal.value+row.height.baseVal.value/2),
    name:row.querySelector('title')?.textContent.split('\n')[0]})));
  // X0.L's two clamps are one node, the mains cable landed on one and the
  // cabinet's wire on the other: a place each, on the symbol's two sides.
  const block=await sockets('plant/STATION/CAB-1/X0.L');
  assert.deepEqual(block.map(one=>one.name).sort(),['1','2']);
  // A bridge slot no bridge is in exists only for mounting, and is not drawn;
  // a block whose slot holds a bridge draws it, and the sidebar lists both.
  assert(!block.some(one=>one.port.endsWith(':bridge')),'an empty bridge slot is not drawn');
  assert((await sockets('plant/STATION/CAB-1/X3.P1')).some(one=>one.port==='plant/STATION/CAB-1/X3.P1:bridge'),'a used one is');
  await pick(page,'plant/STATION/CAB-1/X0.L');
  assert(await page.locator('#tab-panel tr[data-port-id="plant/STATION/CAB-1/X0.L:bridge"]').count(),'the table keeps every port');
  // K1's power contacts are joined inside to its Up supply: each sits on the
  // row of the pin it is joined to, and the join is one straight line.
  const coupler=await sockets('plant/STATION/CAB-1/K1');
  const row=port=>coupler.find(one=>one.port===`plant/STATION/CAB-1/K1:${port}`).y;
  assert.equal(row('+24 V'),row('Up +24 V'));
  assert.equal(row('0 V'),row('Up 0 V'));
  const joins=await page.locator('#canvas g[data-instance="plant/STATION/CAB-1/K1"] path.internal-connection').evaluateAll(paths=>paths.map(path=>{
    const a=path.getPointAtLength(0), b=path.getPointAtLength(path.getTotalLength());
    return Math.abs(a.y-b.y)<.01 && Math.abs(path.getTotalLength()-Math.abs(a.x-b.x))<.01;
  }));
  assert(joins.length && joins.every(Boolean),'joins inside the coupler run straight across');
  // A followed pin's plate lies under its label, from the card's edge, on
  // every card alike: the EtherCAT block's power contacts, on four cards. A
  // connector has no card: its plates are the halves of a contact's row.
  await page.locator('#canvas rect.socket[data-port-id="plant/STATION/CAB-1/K2:+24 V"]').dispatchEvent('click');await ready(page);
  const plates=await page.locator('#canvas g[data-instance] rect.socket-band.highlight').evaluateAll(bands=>bands.filter(band=>!band.closest('g.contact')).map(band=>{
    const card=band.closest('g[data-instance]').querySelector('rect.box');
    const [x,w,width]=[band.x.baseVal.value,band.width.baseVal.value,card.width.baseVal.value];
    return {edge:x===0||Math.abs(x+w-width)<.5,narrower:w<width/2+.5};
  }));
  assert(plates.length>=2);
  assert(plates.every(one=>one.edge&&one.narrower),JSON.stringify(plates));
  assert.deepEqual(errors,[]);await page.close();
});

test('in the harness Schematic each cable is one box its conductors pass through, in the cable\'s order',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/VEHICLE/W-VEH-1');
  const H='plant/VEHICLE/W-VEH-1';
  const id=(cable,n)=>`${H}/connection:${cable}.${n}`;
  for (const cable of ['W1','W2','W11','W12','W27']) {
    const box=await cableOf(page,`${H}/${cable}`);
    assert(box,`${cable} is a box`);
    assert.deepEqual(box.rows.map(row=>row.name),['1','2','S'],`${cable}: one row per conductor, the screen last`);
    assert.deepEqual(box.rows.map(row=>row.id),['1','2','S'].map(n=>id(cable,n)));
    // The box has no head: what the cable is, the inspector says.
    assert.deepEqual(box.head,[],`${cable}: no head`);
    // Every conductor runs in on one side and out on the other; the screen
    // is dashed, the pair marked.
    for (const row of box.rows.filter(row=>row.name!=='S')) assert.deepEqual(row.lines,['#a','#b'],`${cable}/${row.name}`);
    assert(box.dashed.length>0);
    assert.deepEqual(box.twists,['P1']);
  }
  // The lines outside keep their colour and carry no label: the box names
  // the cable, the row the conductor.
  const labels=await page.locator(`#canvas g[data-connections^="${H}/connection:W1."] .edge-label`).count();
  assert.equal(labels,0);
  // W1's screen leaves its box at the device's side, to the plug's
  // backshell, and nothing leaves its row at the avionics side.
  const w1=await cableOf(page,`${H}/W1`);
  assert.deepEqual(w1.rows.at(-1).lines,['#a']);
  // W27's screen leaves its box on both sides: at the umbilical plate to
  // SP3, from which W29 runs on to structure, and at the avionics to P3.
  const w27=await cableOf(page,`${H}/W27`);
  assert.deepEqual(w27.rows.at(-1).lines,['#a','#b']);
  const ends=await designOf(page).then(design=>{
    const idx=PF.index(design);
    const view=PF.project(idx,H);
    const box=id=>view.sockets.get(id).box;
    const far=edge=>[box(edge.a),box(edge.b)].find(one=>!one.startsWith('cable:'));
    const edge=id=>view.edges.find(one=>one.id===id);
    const lead=view.edges.find(one=>one.connections.includes(`${H}/connection:W29`));
    return [far(edge(`edge:${H}/connection:W1.S#a`)),far(edge(`edge:${H}/connection:W27.S#a`)),
      far(edge(`edge:${H}/connection:W27.S#b`)),[box(lead.a),box(lead.b)].sort()];
  });
  assert.deepEqual(ends,[`${H}/P4`,`${H}/SP3`,`${H}/P3`,['@boundary:structure',`${H}/SP3`]]);
  // On the vehicle's sheet the lead arrives at the structure's ground stud,
  // a conductor like every other lead from the harness.
  const stud=await designOf(page).then(design=>{
    const idx=PF.index(design);
    const view=PF.project(idx,'plant/VEHICLE');
    const line=view.edges.find(edge=>edge.connections.includes(`${H}/connection:W29`));
    return line && [view.sockets.get(line.a).box,view.sockets.get(line.b).box].sort();
  });
  assert.deepEqual(stud,['plant/VEHICLE/GND-1',H]);
  // A click on the box selects the cable; on a row, or on a line, the conductor.
  await page.locator(`#canvas g[data-instance="cable:${H}/W1"] rect.box`).dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),`${H}/W1`);
  assert.equal((await sidebar(page)).selection,'cable');
  const identity=(await identityLines(page)).join('\n');
  assert.match(identity,/^W1\nCable · M27500-22SB2T23\n/);
  // The margin above its rows is the cable's own, to click.
  const margin=await page.evaluate(H=>{
    const box=document.querySelector(`#canvas g[data-instance="cable:${H}/W1"]`);
    const frame=box.querySelector('rect.box').getBoundingClientRect();
    const first=Math.min(...[...box.querySelectorAll('rect.cable-row-hit')].map(row=>row.getBoundingClientRect().top));
    return first-frame.top;
  },H);
  assert(margin>4,`a margin of ${margin}px above the rows`);
  const row=page.locator(`#canvas rect.cable-row-hit[data-conductor="${id('W1','2')}"]`);
  await row.hover();
  assert(await row.evaluate(hit=>{
    const cable=hit.closest('[data-instance]');
    const ink=cable.querySelectorAll('.cable-row-label,.cable-row,.cable-twist');
    return hit.matches(':hover') && ink.length>0 && [...ink].every(node=>
      (hit.compareDocumentPosition(node)&Node.DOCUMENT_POSITION_FOLLOWING) && getComputedStyle(node).pointerEvents==='none');
  }),'the wire and number stay visible above the hovered row and clicks pass through');
  await row.click();await ready(page);
  assert.equal(await selectedPath(page),`connections:${id('W1','2')}`);
  assert.notEqual((await state(page)).followed,'','the row highlights its node');
  await page.locator(`#canvas g[data-edge-id="edge:${id('W1','1')}#b"] .edge-hit`).dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),`connections:${id('W1','1')}`);
  assert.deepEqual(errors,[]);await page.close();
});

// A module's Io table shows what is built at each field, the screen's
// ground lead too: W29 runs from SP3 to the io it leaves at, and lands on
// the structure's stud, which names it from the other side.
test('a module\'s Io table names the conductor built at each screen field, from both sides',async()=>{
  const {page,errors}=await open('methalox');
  const rows=async(path,select)=>{
    await pick(page,path);
    // Pin, Via and To: the name, what is built there, and where it runs.
    return page.evaluate(select=>[...document.querySelectorAll(`#tab-panel tbody tr${select}`)]
      .map(row=>['pin','via','to'].map(col=>row.querySelector(`[data-col=${col}]`).textContent.trim())
        .concat(row.querySelector('.via-mark')?.dataset.via||null)),select);
  };
  assert.deepEqual(await rows('plant/VEHICLE/W-VEH-1','[data-io="structure"]'),[['structure','W29 GN','GND-1.PE','wire']]);
  assert.deepEqual(await rows('plant/VEHICLE/GND-1','[data-port-id]'),[['PE','W29 GN','W-VEH-1/SP3.B','wire']]);
  // A screen terminated in a backshell is mated through the device's shell.
  assert.deepEqual(await rows('plant/VEHICLE/W-VEH-1','[data-io="pt101_shell"]'),[['pt101_shell','','PT-101.shell','mate']]);
  assert.deepEqual(errors,[]);await page.close();
});

test('no line runs through the name of a parent net',async()=>{
  const {page,errors}=await open('methalox');
  for (const scope of ['plant/VEHICLE/W-VEH-1','plant/STATION/CAB-1','plant/STATION/SKID-1/JB-1','plant']) {
    await enter(page,scope);
    const through=await page.evaluate(()=>{
      const canvas=document.getElementById('canvas');
      const names=[...canvas.querySelectorAll('g.parent-net text.net-tag-label')].map(text=>({name:text.textContent,box:text.getBBox()}));
      const found=[];
      for (const group of canvas.querySelectorAll('g[data-edge-id]')) {
        const hit=group.querySelector('.edge-hit');
        if (!hit) continue;
        const length=hit.getTotalLength();
        for (let at=0; at<=length; at+=2) {
          const p=hit.getPointAtLength(at);
          const inside=names.find(({box})=>p.x>box.x+1 && p.x<box.x+box.width-1 && p.y>box.y+1 && p.y<box.y+box.height-1);
          if (inside) { found.push(`${group.dataset.edgeId} through ${inside.name}`); break; }
        }
      }
      return found;
    });
    assert.deepEqual(through,[],scope);
  }
  // W27's screen and W29 meet on SP3's pin, and W29 runs on to its tag.
  await enter(page,'plant/VEHICLE/W-VEH-1');
  const tag=page.locator('#canvas g.parent-net').filter({hasText:'structure'});
  assert.equal(await tag.count(),1);
  assert.deepEqual(errors,[]);await page.close();
});

test('on the skid\'s Schematic a cordset is one box its conductors pass through',async()=>{
  const {page,errors}=await open('methalox');
  const K='plant/STATION/SKID-1';
  await enter(page,K);
  const box=await cableOf(page,`${K}/W301`);
  assert(box,'W301 is a box');
  // Its brown core, the box's +24 V, is cut back at the valve.
  assert.deepEqual(box.rows.map(row=>[row.name,row.lines]),[['1',['#a']],['3',['#a','#b']],['4',['#a','#b']]]);
  // Each line runs between the cable's box and a place, never past it.
  const ends=await designOf(page).then(design=>{
    const idx=PF.index(design);
    const view=PF.project(idx,K);
    return view.edges.filter(edge=>edge.cable===`${K}/W301`).map(edge=>[edge.id.slice(-2),...[edge.a,edge.b].map(id=>view.sockets.get(id).box)]);
  });
  assert.equal(ends.length,5);
  for (const [side,a,b] of ends)
    assert(side==='#a' ? b===`cable:${K}/W301` && a===`${K}/W301.P` : a===`cable:${K}/W301` && b===`${K}/FV-301`,`${side}: ${a} → ${b}`);
  await page.locator(`#canvas g[data-instance="cable:${K}/W301"] rect.box`).dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),`${K}/W301`);
  await page.locator(`#canvas rect.cable-row-hit[data-conductor="${K}/connection:W301.4"]`).dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),`connections:${K}/connection:W301.4`);
  await page.locator(`#canvas g[data-edge-id="edge:${K}/connection:W301.3#a"] .edge-hit`).dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),`connections:${K}/connection:W301.3`);
  assert.deepEqual(errors,[]);await page.close();
});

test('on the harness Layout a terminated lead names its destination and keeps its type on hover',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/VEHICLE/W-VEH-1');await view(page,'layout');
  const end=page.locator('#canvas g[data-placed="plant/VEHICLE/W-VEH-1/connection:W29"]');
  assert.equal(await end.locator('.route-part-name').textContent(),'W29');
  assert.equal(await end.locator('.route-part-type').textContent(),'M5 ring · GND-1');
  assert.match(await end.locator('title').textContent(),/M22759_16_22_5/);
  const text=await page.locator('#canvas').evaluate(node=>[node.textContent,...[...node.querySelectorAll('[aria-label]')].map(one=>one.getAttribute('aria-label'))].join('\n'));
  assert.doesNotMatch(text,/connection:/,'no label shows an internal id');
  assert.deepEqual(errors,[]);await page.close();
});

test('every process part with a P&ID symbol is drawn with it in the system Layout, and none as a box',async()=>{
  const {page,errors,system}=await layoutOf('methalox','plant/VEHICLE');
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'interconnections');
  const idx=PF.index(JSON.parse(readFileSync(artifact('methalox','design.json'),'utf8')));
  const pid=PF.projectSchematic(idx,'plant/VEHICLE','fluidic').boxes.filter(box=>box.symbol?.drawn);
  assert(pid.length>=12);
  for (const box of pid) {
    const part=page.locator(`#canvas g[data-part="${box.id}"]`);
    assert.equal(await part.getAttribute('data-symbol'),box.symbol.name,`${box.id} is drawn with its P&ID symbol`);
    assert.equal(await part.locator('g.symbol').count(),1,'painted as the Schematic paints it');
    assert.equal(await page.locator(`#canvas g[data-equipment="${box.id}"]`).count(),0,`${box.id} is no box`);
  }
  // A part with no symbol, and every body, is a card.
  for (const path of ['plant/VEHICLE/QD-101','plant/VEHICLE/AV-1','plant/VEHICLE/BAT-1'])
    assert.equal(await page.locator(`#canvas g[data-equipment="${path}"] > rect.box`).count(),1,path);
  assert.equal(system.parts.length+system.bodies.length,
    await page.locator('#canvas g[data-part],#canvas g[data-equipment]').count(),'every part and body is drawn once');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-interconnections.png')});
  assert.deepEqual(errors,[]);await page.close();
});

test('the process parts stand in the order and direction of the P&ID',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/VEHICLE');
  await domain(page,'fluidic');
  const pid=await centres(page,'#canvas g[data-instance]','instance');
  await view(page,'layout');
  const layout=await centres(page,'#canvas g[data-part]','part');
  // A part attached to another stands on it, not where the P&ID puts it.
  const on=['PT-101','TT-101','PT-201','TT-201'].map(name=>`plant/VEHICLE/${name}`);
  const standing=Object.keys(pid).filter(path=>path in layout && !on.includes(path));
  assert(standing.length>=8,standing.join(', '));
  for (const a of standing) for (const b of standing) {
    if (pid[a][0]+40<pid[b][0]) assert(layout[a][0]<layout[b][0],`${a} stands before ${b} as on the P&ID`);
  }
  for (const chain of [['FV-101','TK-101','VV-102','LOX-VENT'],['FV-201','TK-201','VV-202','LCH4-VENT']]) {
    const order=chain.map(n=>layout[`plant/VEHICLE/${n}`][0]);
    assert.deepEqual(order,[...order].sort((x,y)=>x-y),'the flow reads from left to right');
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('a part joined to another without a pipe is drawn on that port, touching it',async()=>{
  const {page,errors,system}=await layoutOf('methalox','plant/VEHICLE');
  const anchors=async path=>JSON.parse(await page.locator(`#canvas g[data-part="${path}"]`).getAttribute('data-anchors'));
  const tank=await anchors('plant/VEHICLE/TK-101');
  assert(near((await anchors('plant/VEHICLE/PT-101'))['plant/VEHICLE/PT-101:process'],tank['plant/VEHICLE/TK-101:N2']),'PT-101 sits on nozzle N2');
  assert(near((await anchors('plant/VEHICLE/TT-101'))['plant/VEHICLE/TT-101:well'],tank['plant/VEHICLE/TK-101:well1']),'TT-101 sits in well 1');
  // No line runs between them: no run lands on both.
  for (const run of system.runs) {
    const on=new Set(run.legs.map(leg=>leg.on));
    assert(!(on.has('plant/VEHICLE/TK-101') && (on.has('plant/VEHICLE/PT-101') || on.has('plant/VEHICLE/TT-101'))),run.id);
  }
  assert.deepEqual(errors,[]);await page.close();
});

// A cable between parts at a system's top level: stand-1's, where each
// instrument has its own.
test('a cable lands on the cable anchor its symbol states, and on the outline where it states none',async()=>{
  const {page,errors}=await layoutOf('explicit');
  const part=path=>page.locator(`#canvas g[data-part="${path}"]`);
  const ends=async run=>page.locator(`#canvas g[data-run="${run}"] path.run-line`).evaluateAll(paths=>
    paths.flatMap(p=>[p.dataset.from,p.dataset.to].map(one=>one.split(',').map(Number))));
  for (const [run,path,stated] of [['plant/W103','plant/FV-201','true'],['plant/W102','plant/PT-101','true'],['plant/W101','plant/TT-101','false']]) {
    assert.equal(await part(path).getAttribute('data-cable-stated'),stated,path);
    const anchor=JSON.parse(await part(path).getAttribute('data-cable-anchor'));
    assert((await ends(run)).some(end=>near(end,anchor)),`${run} ends on ${path}'s cable anchor`);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('the boxes are bodies, and the vehicle harness is one bundle ending on each box, device and the ground stud',async()=>{
  const {page,errors}=await layoutOf('methalox','plant/VEHICLE');
  const H='plant/VEHICLE/W-VEH-1';
  const legs=await legsOf(page,H);
  // It leaves the vehicle at its umbilical io, open on this sheet.
  assert.deepEqual([...new Set(legs.map(([leg])=>leg))].sort(),['AV-1/J1','AV-1/J2','AV-1/J3','BAT-1/J1','FV-101','FV-201','GND-1',
    'PT-101','PT-201','TT-101','TT-201','VV-102','VV-202'].map(one=>`plant/VEHICLE/${one}`).concat(['open:umbilical']).sort());
  // It has no point of its own it starts from: every line of it starts at
  // one of its ends, the same one, and its name is written on it once.
  assert.equal(await page.locator('#canvas [data-split]').count(),0);
  const starts=await page.locator(`#canvas g[data-run="${H}"] path.carrier-casing`).evaluateAll(paths=>
    paths.map(p=>[p.dataset.leg,p.dataset.from]));
  assert.equal(new Set(starts.map(([leg])=>leg)).size,1,'every line starts at one leg');
  assert.equal(new Set(starts.map(([,at])=>at)).size,1,'and at one point');
  assert.deepEqual(await page.locator(`#canvas g[data-run="${H}"] .carrier-label`).allTextContents(),['W-VEH-1']);
  // Each leg to a box ends where its connector is marked on the box.
  for (const [leg,at] of legs.filter(([leg])=>/\/J\d$/.test(leg))) {
    const mark=(await page.locator(`#canvas [data-place="${leg}"]`).filter({has:page.locator('*')}).first().getAttribute('data-at')).split(',').map(Number);
    assert(near(at.split(',').map(Number),mark,2),`${leg} ends at its mark`);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('a body shows every connector it is reached at, with the harness plug mated where one lands, each half its own',async()=>{
  const {page,errors}=await layoutOf('methalox','plant/VEHICLE');
  const H='plant/VEHICLE/W-VEH-1';
  const card=page.locator('#canvas g[data-equipment="plant/VEHICLE/AV-1"]');
  for (const connector of ['J1','J2','J3']) {
    const place=card.locator(`[data-place="plant/VEHICLE/AV-1/${connector}"]`);
    assert.equal(await place.locator('.boundary-label').textContent(),connector);
    assert.equal(await place.getAttribute('data-run'),H);
  }
  // Each half selects its own housing: the box's receptacle, and the
  // harness's plug mated to it.
  for (const [connector,plug] of [['J1','P1'],['J2','P2'],['J3','P3']]) {
    const mated=card.locator(`[data-plug="${H}/${plug}"]`);
    assert.equal(await mated.locator('.loom-glyph').count(),1,`W-VEH-1's ${plug} is mated to ${connector}`);
    // Clicked with the mouse where each is drawn, as a reader does.
    const centre=async locator=>{const b=await locator.boundingBox();return [b.x+b.width/2,b.y+b.height/2];};
    await mated.locator('.loom-glyph').scrollIntoViewIfNeeded();
    await page.mouse.click(...await centre(mated.locator('.loom-glyph')));await ready(page);
    assert.equal(await selectedPath(page),`${H}/${plug}`);
    assert.equal(await card.locator(`[data-plug="${H}/${plug}"].selected`).count(),1,'and the plug is marked');
    await page.mouse.click(...await centre(card.locator(`[data-place="plant/VEHICLE/AV-1/${connector}"] .boundary-mark`)));await ready(page);
    assert.equal(await selectedPath(page),`plant/VEHICLE/AV-1/${connector}`);
    assert.equal(await card.locator(`[data-place="plant/VEHICLE/AV-1/${connector}"].selected`).count(),1,'and the receptacle is');
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('the interconnect drawing colours a line by its domain: electrical blue, fluidic orange',async()=>{
  const {page,errors}=await layoutOf('explicit');
  const ink=run=>page.locator(`#canvas g[data-run="${run}"] path.run-line`).first().evaluate(n=>getComputedStyle(n).stroke);
  const token=name=>page.evaluate(name=>{
    const probe=document.createElement('span');probe.style.color=`var(${name})`;document.body.appendChild(probe);
    const colour=getComputedStyle(probe).color;probe.remove();return colour;
  },name);
  assert.equal(await ink('plant/connection:L-001'),await token('--fluidic'));
  assert.equal(await ink('plant/W101'),await token('--electrical'));
  assert.notEqual(await ink('plant/W101'),await ink('plant/connection:L-001'));
  assert.deepEqual(errors,[]);await page.close();
});

test('each cable and pipe is one labelled line, and there is one line or bundle per run derived',async()=>{
  // The vehicle's pipes and harness, and stand-1's cables.
  for (const [name,scope] of [['methalox','plant/VEHICLE'],['explicit','plant']]) {
    const {page,errors,system}=await layoutOf(name,scope);
    assert.deepEqual(await page.locator('#canvas g.run[data-run]').evaluateAll(gs=>gs.map(g=>g.dataset.run)),system.runs.map(run=>run.id));
    for (const run of system.runs.filter(run=>run.kind!=='harness')) {
      const group=page.locator(`#canvas g[data-run="${run.id}"]`);
      assert.equal(await group.locator('path.run-line').count(),1,`${run.id} is one line`);
      const label=await group.locator('.carrier-label').textContent();
      if (run.kind==='pipe') assert.match(label,new RegExp(`^${run.designator} · DN \\d+`),`${run.id}: ${label}`);
      else assert.equal(label,run.designator);
    }
    assert.deepEqual(errors,[]);await page.close();
  }
});

test('one click on a line selects the cable, the pipe or the harness, as anywhere else',async()=>{
  const {page,errors}=await layoutOf('explicit');
  const columns=()=>page.locator('#tab-panel table:first-of-type thead th').allTextContents();
  for (const [run,kind,selected] of [['plant/W101','cable','plant/W101'],['plant/connection:L-001','pipe','connections:plant/connection:L-001']]) {
    await clickRoute(page,`#canvas g[data-run="${run}"] .carrier-hit`);await ready(page);
    assert.equal(await selectedPath(page),selected,kind);
    assert.deepEqual(await columns(),['Connection','Signal','From','To'],kind);
    assert.equal((await state(page)).scope,'plant','and nothing else changes');
  }
  await clickRoute(page,'#canvas g[data-run="plant/W-FIELD-1"] .carrier-hit');await ready(page);
  assert.equal(await selectedPath(page),'plant/W-FIELD-1');
  const fromLayout=await columns();
  await pick(page,'plant/W-FIELD-1');
  assert.deepEqual(await columns(),fromLayout,'the harness shows what it shows when picked in the tree');
  assert.deepEqual(errors,[]);await page.close();
});

test('a branched harness is one bundle with a leg per branch, one of them open',async()=>{
  const {page,errors,system}=await layoutOf('branched');
  const legs=(await legsOf(page,'plant/W-TRUNK-1')).map(([leg])=>leg);
  assert.deepEqual([...new Set(legs)].sort(),['open:spare','plant/CTRL-1/X1','plant/NODE-A/X1','plant/NODE-B/X1']);
  // One bundle, from one of its connectors to each other leg.
  const from=await page.locator('#canvas g[data-run="plant/W-TRUNK-1"] path.carrier-casing').evaluateAll(paths=>paths.map(p=>p.dataset.leg));
  assert.equal(from.length,3);
  assert.equal(new Set(from).size,1);
  assert.equal(system.runs.length,1);
  assert.equal(await page.locator('#canvas [data-open-end]').count(),1);
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-branched-harness.png')});
  assert.deepEqual(errors,[]);await page.close();
});

// Placement hints: the vehicle's sheet states its P&ID's flow.
test('the vehicle P&ID reads from left to right in the order its sheet gives',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/VEHICLE');
  await domain(page,'fluidic');
  const at=await centres(page,'#canvas g[data-instance]','instance');
  for (const chain of [['QD-101','FV-101','TK-101','VV-102','LOX-VENT'],['QD-201','FV-201','TK-201','VV-202','LCH4-VENT']]) {
    const order=chain.map(name=>at[`plant/VEHICLE/${name}`][0]);
    for (let n=1;n<order.length;n++) assert(order[n-1]<order[n],`part ${n} stands after part ${n-1}: ${order}`);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('a sheet, or a domain, with no hints is drawn as it was without the file',async()=>{
  // The pilot again, without the vehicle's hint file, inside the project so
  // its libraries are found.
  const copy=join(root,'out',`unhinted-${process.pid}`);
  cpSync(join(root,'examples/methalox'),copy,{recursive:true});
  rmSync(join(copy,'vehicle/vehicle.flow.json'));
  try { execFileSync(pf,['build',join(copy,'plant.star'),'-o',join(temp,'unhinted')]); }
  finally { rmSync(copy,{recursive:true,force:true}); }
  const placed=async(name,scope,shown)=>{
    const {page,errors}=await open(name);
    if (scope!=='plant') await enter(page,scope);
    await domain(page,shown).catch(()=>{});
    const at=await page.locator('#canvas g[data-instance]').evaluateAll(gs=>Object.fromEntries(gs.map(g=>[g.dataset.instance,g.getAttribute('transform')])));
    assert.deepEqual(errors,[]);await page.close();
    return at;
  };
  // The file states fluidic hints for the vehicle only: its electrical
  // sheet, and every other sheet, are drawn as before.
  for (const [scope,shown] of [['plant/VEHICLE','electrical'],['plant','fluidic'],['plant/STATION/SKID-1','fluidic'],
    ['plant/STATION/CAB-1','electrical']])
    assert.deepEqual(await placed('methalox',scope,shown),await placed('unhinted',scope,shown),`${scope} ${shown}`);
});

// Open frames: the battery box is a module its sheet draws open on the
// vehicle's sheet.
test('a module drawn open is a frame on its parent sheet, and its toggle opens or closes that one box',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/VEHICLE');
  const frame=page.locator('#canvas g[data-frame="plant/VEHICLE/BAT-1"]');
  assert.equal(await frame.count(),1,'BAT-1 is drawn open, as its sheet states');
  assert.equal(await page.locator('#canvas g[data-instance="plant/VEHICLE/BAT-1/K1"]').count(),1,'its contactor stands inside');
  // The bus's line ends on the receptacle's pin inside, not on the frame.
  const ends=await page.locator('#canvas g[data-edge-id]').evaluateAll(gs=>gs.map(g=>g.dataset.nets));
  assert(ends.includes('plant/VEHICLE/net:battery.D'),'the bus at cavity D has its own line');
  const pin=page.locator('#canvas g[data-instance="plant/VEHICLE/BAT-1/J1"] [data-port-id="plant/VEHICLE/BAT-1/J1:face.D"]');
  assert.equal(await pin.count(),1);
  const before=await state(page), designBefore=readFileSync(artifact('methalox','design.json'),'utf8');
  // One click on the toggle closes it: a box with its io, and nothing else changes.
  await page.locator('#canvas [data-frame-toggle="plant/VEHICLE/BAT-1"]').click();await ready(page);
  assert.equal(await frame.count(),0);
  assert.equal(await page.locator('#canvas g[data-instance="plant/VEHICLE/BAT-1"] rect.box').count(),1,'closed, it is a box');
  assert.equal(await page.locator('#canvas g[data-instance="plant/VEHICLE/BAT-1/K1"]').count(),0);
  assert.equal(await page.locator('#canvas [data-instance="plant/VEHICLE/BAT-1"] [data-interface="battery"]').count(),1);
  assert.deepEqual(await state(page),before,'no selection, no scope, no view changed');
  assert.equal(readFileSync(artifact('methalox','design.json'),'utf8'),designBefore,'and no file');
  // And one click opens it again.
  await page.locator('#canvas [data-frame-toggle="plant/VEHICLE/BAT-1"]').click();await ready(page);
  assert.equal(await frame.count(),1);
  // A reload shows the authored default.
  await page.locator('#canvas [data-frame-toggle="plant/VEHICLE/BAT-1"]').click();await ready(page);
  await page.reload();await ready(page);await enter(page,'plant/VEHICLE');
  assert.equal(await frame.count(),1,'the sheet says open');
  assert.deepEqual(errors,[]);await page.close();
});

test('any module opens in place, an assembly too, from its box or from its sidebar',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant');await domain(page,'fluidic');
  // The station and the vehicle are assemblies, drawn closed, and open in place on the fluidic sheet.
  for (const path of ['plant/STATION','plant/VEHICLE']) {
    await page.locator(`#canvas [data-frame-toggle="${path}"]`).click();await ready(page);
    assert.equal(await page.locator(`#canvas g[data-frame="${path}"]`).count(),1,path);
  }
  assert.equal(await page.locator('#canvas g[data-instance="plant/VEHICLE/TK-101"]').count(),1,'the vehicle\'s tank on the plant\'s sheet');
  // A pipe's line carries no words: its designator and size are on hover.
  const piped=await page.locator('#canvas g[data-edge-id]').evaluateAll(gs=>gs.filter(g=>g.dataset.connections)
    .map(g=>({labels:g.querySelectorAll('.edge-label').length,title:g.querySelector('title')?.textContent||''})));
  assert(piped.length>0&&piped.every(one=>!one.labels&&one.title),'every pipe is drawn unlabelled, named on hover');
  // The module's sidebar closes it again.
  await pick(page,'plant/VEHICLE');
  const side=page.locator('#identity [data-frame-toggle="plant/VEHICLE"]');
  assert.equal(await side.getAttribute('data-frame-open'),'true');
  await side.click();await ready(page);
  assert.equal(await page.locator('#canvas g[data-frame="plant/VEHICLE"]').count(),0);
  assert.equal(await page.locator('#identity [data-frame-toggle="plant/VEHICLE"]').getAttribute('data-frame-open'),'false');
  assert.equal(await selectedPath(page),'plant/VEHICLE','the module stays selected');
  // The sheet in scope is not opened in place on itself.
  await pick(page,'plant');
  assert.equal(await page.locator('#identity [data-frame-toggle]').count(),0);
  // Collapse all closes every module on the sheet, and is idle when none
  // is open; expand opens a level at a time, and is idle when all are.
  const collapse=page.locator('#collapse-all'), expand=page.locator('#expand-all');
  assert.equal(await collapse.isDisabled(),false,'the station is still open');
  await page.locator('#canvas [data-frame-toggle="plant/VEHICLE"]').click();await ready(page);
  await collapse.click();await ready(page);
  assert.equal(await page.locator('#canvas g[data-frame]').count(),0,'nothing is drawn open');
  assert.equal(await collapse.isDisabled(),true);
  // Only the sheet's own modules: one inside the vehicle keeps what its
  // sheet says, open, and shows so when the vehicle is opened again on the
  // electrical sheet, where the battery has something to draw.
  await page.locator('#canvas [data-frame-toggle="plant/VEHICLE"]').click();await ready(page);
  await domain(page,'electrical');
  const framed=await page.locator('#canvas g[data-frame]').evaluateAll(gs=>gs.map(g=>g.dataset.frame));
  assert(framed.includes('plant/VEHICLE') && framed.includes('plant/VEHICLE/BAT-1'),framed.join(' '));
  const frames=()=>page.locator('#canvas g[data-frame]:not([data-frame^="function:"])').evaluateAll(gs=>gs.map(g=>g.dataset.frame));
  await expand.click();await ready(page);
  const first=await frames();
  for (const path of ['plant/STATION','plant/VEHICLE']) assert(first.includes(path),path);
  assert(!first.includes('plant/STATION/CAB-1'),'a module one level down is still closed');
  // Pressed again, it opens the modules inside those just opened, one level
  // deeper each time, until every module on the sheet is drawn open.
  let shown=first, presses=0;
  while (!await expand.isDisabled() && presses++<8) {
    await expand.click();await ready(page);
    const now=await frames(), added=now.filter(path=>!shown.includes(path));
    const depths=new Set(added.map(path=>path.split('/').length));
    assert.equal(depths.size<=1,true,`one level at a time: ${added.join(' ')}`);
    assert(added.every(path=>shown.includes(path.split('/').slice(0,-1).join('/'))),`inside what was open: ${added.join(' ')}`);
    shown=now;
  }
  assert(presses>0 && shown.includes('plant/STATION/CAB-1'),shown.join(' '));
  assert.equal(await expand.isDisabled(),true,'every module on the sheet is open');
  assert.deepEqual(errors,[]);await page.close();
});
