// Views offered per scope, the loom, the bill of materials and Validation, and the tables of cables, plugs and terminals.
import test, {before, after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve, join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {execFileSync} from 'node:child_process';
import {createServer} from 'node:http';
import * as PF from '../src/model.ts';
import * as PFBom from '../src/bom.ts';
import {setUp, tearDown, root, pf, source, browser, build, artifact, theme, setTheme, ready, open, enter, view, domain, selectedPath, follow, pick, sidebar, pinout, aboutBlocks, state, identityLines, bom, bomRows, bomGroups, tableRows, faces, side, searchFor} from './browser.mjs';

before(setUp);
after(tearDown);
// The view is the reader's: it is offered wherever it has something to show,
// and asking it never moves the reader, the selection or what is followed.
test('a view is offered where it shows something, and switching keeps the reader in place',async()=>{
  const {page,errors}=await open('one');
  const state=async()=>page.locator('#canvas').evaluate(canvas=>({...canvas.dataset}));
  const pressed=name=>page.locator(`button[data-view-choice="${name}"]`).getAttribute('aria-pressed');
  assert.deepEqual([(await state()).view,(await state()).domains],['schematic','electrical']);
  for (const name of ['layout','schematic']) {
    await view(page,name);
    assert.equal(await pressed(name),'true');
    assert.equal((await state()).scope,'plant','asking a different question never moves the reader');
  }
  // A cabinet with no layout of its own is seen in the system's
  // interconnect drawing, where it stands; the reader stays in the cabinet.
  await enter(page,'plant/CAB-1');
  await view(page,'layout');
  assert.deepEqual([(await state()).scope,(await state()).borrowed,(await state()).provider],['plant/CAB-1','plant','interconnections']);
  assert.equal(await page.locator('#canvas g[data-equipment="plant/CAB-1"].selected,#canvas g[data-equipment="plant/CAB-1"] .selected').count()>0,true);
  await view(page,'schematic');
  // A followed node and the selection survive a domain switch.
  await enter(page,'plant');
  await follow(page,'plant/TT-101:1');
  const followed=await page.locator('#canvas').getAttribute('data-highlighted');
  assert(Number(followed)>0);
  for (const name of ['fluidic','electrical']) {
    await domain(page,name);
    assert.equal(await selectedPath(page),'plant/TT-101','a domain switch never changes what is selected');
    assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),followed,
      'nor how much of the design is on the followed node');
  }
  // The domain is the reader's choice, so navigation does not revise it.
  await domain(page,'fluidic');
  await enter(page,'plant/W-FIELD-1');await enter(page,'plant');
  assert.equal((await state()).domains,'fluidic');
  assert.deepEqual(errors,[]);await page.close();
});

test('a measured cabinet is drawn to scale, its parts side by side and never on top of each other',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/STATION/CAB-1');await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'panel');
  // A bridge or jumper bar sits in the blocks it commons; every other part
  // has the plate to itself.
  // A part whose page states no size stands in a dashed outline at a
  // nominal size, which says nothing about where it ends. The charger G2
  // states its size since its page answered.
  const placed=await page.locator('#canvas g[data-placed]:not(.fitted):not(:has(rect.box.unsized))').evaluateAll(nodes=>nodes.map(node=>{
    const rect=node.querySelector('rect.box');
    const [x,y,width,height]=['x','y','width','height'].map(name=>Number(rect.getAttribute(name)));
    return {id:node.dataset.placed, x, y, width, height};
  }));
  assert.equal(await page.locator('#canvas g[data-placed="plant/STATION/CAB-1/G2"] rect.box.unsized').count(),0);
  assert(placed.length>20,'the cabinet places a full terminal strip');
  for (const a of placed) for (const b of placed) {
    if (a.id===b.id) continue;
    const apart=a.x+a.width<=b.x+0.01 || b.x+b.width<=a.x+0.01 || a.y+a.height<=b.y+0.01 || b.y+b.height<=a.y+0.01;
    assert(apart,`${a.id} and ${b.id} cover each other`);
  }
  // The strip keeps the order the Panel lists it in, on one row, and each
  // block is drawn at its datasheet width.
  const rail=placed.filter(one=>/\/X[1234]\.\w+$/.test(one.id)).sort((a,b)=>a.x-b.x);
  assert.equal(rail.length,21);
  const middle=one=>one.y+one.height/2;
  assert(rail.every(one=>Math.abs(middle(one)-middle(rail[0]))<0.01),'one rail is one row');
  assert.deepEqual(rail.map(one=>one.id.split('/').pop()),
    ['X1.1','X1.2','X1.3','X1.4','X2.1','X2.2','X2.3','X2.4','X2.5','X2.6','X3.P1','X3.P2','X3.P3','X3.P4','X3.M1','X3.M2','X3.M3','X4.1','X4.2','X4.3','X4.4']);
  const width=id=>placed.find(one=>one.id===id).width;
  assert(Math.abs(width('plant/STATION/CAB-1/K2')/width('plant/STATION/CAB-1/X1.1')-12/5.2)<0.001,'drawn to one scale');
  assert.equal(await page.locator('#canvas g[data-placed="plant/STATION/CAB-1/X3.BP1"].fitted').count(),1);
  // Mounting hardware is drawn and selects its part, not an instance.
  await page.locator('#canvas [data-rail="R1"] rect.panel-rail').dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),'mounting:rail:R1');
  assert.equal(await page.locator('#identity .identity-name').textContent(),'Rail R1');
  assert.match(await page.locator('#identity').innerText(),/NS 35\/ 7,5 PERF/);
  assert.deepEqual(errors,[]);await page.close();
});

// Follow one pin through a split harness, keep the selection when the drawing
// changes, and read a section and a wire's route from the build.
test('a loom is another drawing of the same harness, not a second set of objects',async()=>{
  const {page,errors}=await open('harness');
  await enter(page,'plant/SPLIT-HARNESS');
  await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'loom');
  assert.equal(await page.locator('#canvas g[data-section]').count(),4,'four runs of harness');
  assert.equal(await page.locator('#canvas g[data-branch="B1"]').count(),1,'one breakout');
  assert.equal(await page.locator('#canvas g[data-placed="plant/SPLIT-HARNESS/SP1"]').count(),1,
    'a splice is placed hardware, not a point in the route');
  // One pin, followed from its part, is the same conductor in the loom.
  await view(page,'schematic');
  await follow(page,'plant/SPLIT-HARNESS/X1:2');
  await view(page,'layout');
  assert.equal(await selectedPath(page),'plant/SPLIT-HARNESS/X1','switching drawings never changes what is selected');
  const exposed=section=>page.locator(`#canvas g[data-section="${section}"] path.route-conductor[data-conductor="plant/SPLIT-HARNESS/connection:W4"]`).count();
  assert.equal(await exposed('S1'),1,'the followed wire is exposed through the trunk');
  assert.equal(await exposed('S2'),1,'and through the leg it actually takes');
  assert.equal(await exposed('S3'),0,'and nowhere it does not go');
  for (const placed of ['X1','X2'])
    assert.equal(await page.locator(`#canvas g[data-placed="plant/SPLIT-HARNESS/${placed}"] rect.highlight`).count(),1,
      `${placed} is on the followed node`);
  assert.equal(await page.locator('#canvas g[data-placed="plant/SPLIT-HARNESS/X3"] rect.highlight').count(),0);
  // A breakout is a place in the harness, not a thing to select.
  await page.locator('#canvas g[data-branch="B1"] .route-branch').dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),'plant/SPLIT-HARNESS/X1');
  // A section states its own length, and carries what the build says.
  await page.locator('#canvas g[data-section="S1"] path.route-hit').dispatchEvent('click');await ready(page);
  assert.deepEqual(await identityLines(page),['S1','Harness section','plant / SPLIT-HARNESS','Trunk']);
  await page.locator('#tab-bar .tab[data-tab="About"]').click();
  const about=await aboutBlocks(page);
  assert.deepEqual([about[0].values,about[1].values],[[['from','Controller end'],['to','Breakout']],[['length','600 mm'],['unknown diameter','W1, W4, W6']]]);
  await page.locator('#tab-bar .tab[data-tab="Carries"]').click();
  const members=await page.locator('#tab-panel table.carries tr[data-member]').evaluateAll(rows=>rows.map(row=>row.cells[0].querySelector('.connection-link').textContent));
  assert.deepEqual(members,['W1','W4','W5','W6'],'loose conductors, in natural order');
  await page.locator('#tab-bar .tab[data-tab="Findings"]').click();
  assert.match(await page.locator('#tab-panel').innerText(),/W5 is cut 900 mm and routed 1100 mm: 200 mm short/);
  // A conductor states its cut; its route is the sections it runs through.
  await searchFor(page,'W5','connections','plant/SPLIT-HARNESS/connection:W5');
  await page.locator('#tab-bar .tab[data-tab="About"]').click();
  assert.match((await aboutBlocks(page))[1].words,/900 mm/,'its cut is one of its values');
  await page.locator('#tab-bar .tab[data-tab="Ends"]').click();
  assert.match(await page.locator('#tab-panel .connection-facts').innerText(),/Short by\s+200 mm/i);
  assert.deepEqual(await page.locator('#tab-panel .connection-facts [data-section]').evaluateAll(links=>links.map(one=>one.dataset.section)),
    ['S1','S3']);
  await view(page,'validation');
  assert.match(await page.locator('#report').innerText(),/W5 is cut 900 mm and routed 1100 mm: 200 mm short/);
  await view(page,'layout');
  await page.screenshot({path:join(root,'out/viewer-loom.png'),fullPage:true});
  // A harness with no formboard is seen where the system's drawing runs
  // it, its run lit.
  await enter(page,'plant/DATA-LINK');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'schematic');
  await view(page,'layout');
  assert.deepEqual(await page.locator('#canvas').evaluate(c=>[c.dataset.view,c.dataset.scope,c.dataset.borrowed]),['layout','plant/DATA-LINK','plant']);
  assert(await page.locator('#canvas .run.selected,#canvas [data-run="plant/DATA-LINK"].selected').count()>0,'its run is lit');
  assert.deepEqual(errors,[]);await page.close();
});

// The CLI's `pf bom` and the viewer's table are two readings of one inventory.
// If they ever disagree about a quantity or a length, one of them is lying
// about the hardware, so the same graph is put through both.
test('the viewer BOM and `pf bom` count the same hardware on the same graph',async()=>{
  for (const name of ['bom','harness','placements','branched']) {
    const file=artifact(name,'design.json'), graph=JSON.parse(readFileSync(file,'utf8'));
    const cli=JSON.parse(execFileSync(pf,['bom',file],{encoding:'utf8'}));
    const rows=PFBom.snapshot(PF.index(graph),graph.root).rows;
    // The CLI lists every assembly, including ones holding no recorded part.
    // A termination's parts are listed by the ends they finish, since they
    // are no instance; both sides name a termination the same way.
    const expected=cli.flatMap(group=>group.items.map(item=>
      [group.assembly,PF.stable(item.part),item.quantity,(item.instances||[]).join(','),(item.terminations||[]).join(';'),
        PF.stable(item.total_length??null)]));
    const actual=rows.map(row=>
      [row.assembly,PF.stable(row.part),row.quantity,row.instances.join(','),row.terminations.join(';'),PF.stable(row.total_length)]);
    assert.deepEqual(actual.map(String).sort(),expected.map(String).sort(),`${name} parity`);
    // Nothing but a real Part instance is counted: no endpoint proxy, no
    // logical bundle, and no extra copy of a cable per core it carries. A
    // termination's parts are counted once each, beside them.
    // A conductor or a pipe on its own is bought by its part as well; one of a
    // cable's is the cable's.
    const parts=[...graph.instances.filter(one=>one.aspects?.part),
      ...(graph.connections||[]).filter(one=>!one.cable&&one.aspects?.part)];
    const fitted=(graph.derived.terminations||[]).reduce((sum,one)=>sum+(one.parts||[]).length,0);
    assert.equal(rows.reduce((sum,row)=>sum+row.quantity,0),parts.length+fitted,`${name} counts each part once`);
    assert.equal(new Set(rows.flatMap(row=>row.instances)).size,parts.length);
    assert.equal(rows.filter(row=>row.termination).reduce((sum,row)=>sum+row.quantity,0),fitted);
  }
  // The branched harness's spare leg is crimped into ferrules, one per
  // conductor end, on the harness's own bill.
  const branched=PFBom.snapshot(PF.index(JSON.parse(readFileSync(artifact('branched','design.json'),'utf8'))),'plant')
    .rows.find(row=>row.termination);
  assert.deepEqual([branched.assembly,branched.part.kind,branched.quantity,branched.instances],['plant/W-TRUNK-1','ferrule',2,[]]);
  assert.deepEqual(branched.terminations,['plant/W-TRUNK-1/connection:W-S.1#b','plant/W-TRUNK-1/connection:W-S.2#b']);
  // A twelve-core cable is one length of cable, not twelve.
  const cable=PFBom.snapshot(PF.index(JSON.parse(readFileSync(artifact('harness','design.json'),'utf8'))),
    'plant/SCHEME-CABLE').rows.find(row=>row.part.kind==='cable');
  assert.equal(cable.quantity,1);
  assert.deepEqual(cable.total_length,{value:1500,unit:'mm'});
});

test('the BOM is a peer destination that reports the whole scope and keeps its drawing waiting',async()=>{
  const {page,errors}=await open('bom');
  await bom(page);
  assert.equal(await page.locator('button[data-view-choice="bom"]').getAttribute('aria-pressed'),'true');
  assert.equal(await page.locator('#view-choices button[data-view-choice="schematic"]').getAttribute('aria-pressed'),'false');
  assert.equal(await page.locator('#components').isHidden(),true);
  assert.equal(await page.locator('#zoom').isHidden(),true);
  assert.equal(await page.locator('#report h2,#report .hint,#report .report-summary').count(),0,'no heading, no sentence');
  assert.deepEqual(await bomGroups(page),['plant','CAB-1','CAB-1/W-1'],'the root rolls up its nested cabinet and the harness inside it');
  const wire=page.locator('.bom-table tbody tr').filter({hasText:'conductor'});
  assert.match(await wire.innerText(),/200 mm known\s+1 unrecorded/,
    'a partly measured stock reports what is known instead of a short total');
  // The view switch returns to the drawing.
  await view(page,'schematic');
  assert.equal(await page.locator('#components').isHidden(),false);
  // Entering a scope keeps the question being asked; only the object changes.
  await bom(page);
  await enter(page,'plant/CAB-1');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'bom','entering a cabinet does not change the question');
  await enter(page,'plant/CAB-1/W-1');
  assert.deepEqual(await bomGroups(page),['W-1']);
  assert.deepEqual(errors,[]);
  await page.close();
});

test('an instance in a BOM row selects it, without tracing, navigating, or disturbing the drawing',async()=>{
  const {page,errors}=await open('bom');
  await enter(page,'plant/CAB-1');
  const port=await page.locator('#canvas rect.socket[data-port-id]').first().getAttribute('data-port-id');
  await follow(page,port);
  const followed=await page.locator('#canvas').getAttribute('data-highlighted');
  assert.notEqual(followed,'0');
  await bom(page);
  const row=page.locator('.bom-table tbody tr').filter({hasText:'connector'});
  assert.deepEqual(await row.locator('[data-bom-instance]').allTextContents(),['X1','X2']);
  await row.locator('[data-bom-instance="plant/CAB-1/X2"]').click();await ready(page);
  assert.equal(await selectedPath(page),'plant/CAB-1/X2');
  assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant/CAB-1','selecting never changes scope');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'bom');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),followed,'and traces nothing');
  assert.deepEqual(errors,[]);
  await page.close();
});

test('report sorting and scroll are the report"s own state, kept apart from a drawing"s viewport',async()=>{
  const page=(await browser.newPage({viewport:{width:1000,height:420},acceptDownloads:true}));
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.goto(pathToFileURL(artifact('bom','index.html')).href);await ready(page);
  await bom(page);
  // A column header sorts; a second click on it reverses.
  await page.locator('#report button[data-sort="quantity"]').click();await ready(page);
  assert.equal(await page.evaluate(()=>document.activeElement.dataset.reportFocus),'sort-quantity',
    're-rendering the table puts the keyboard back where it was');
  await page.locator('#report button[data-sort="quantity"]').click();await ready(page);
  assert.match(await page.locator('#report button[data-sort="quantity"]').textContent(),/↓$/);
  assert.deepEqual((await bomRows(page)).slice(0,3),['enclosure','connector','solenoid-valve'],
    'sorting orders rows within each assembly rather than across the whole scope');
  await page.locator('#report').evaluate(node=>node.scrollTop=80);
  await page.waitForFunction(()=>document.getElementById('report').scrollTop===80);
  await view(page,'schematic');
  for (let i=0;i<4;i++) await page.locator('#zoom-in').click();
  await page.locator('#components').evaluate(node=>node.scrollTop=40);
  await bom(page);
  assert.equal(await page.locator('#report').evaluate(node=>node.scrollTop),80,'the table returns to the row being read');
  assert.match(await page.locator('#report button[data-sort="quantity"]').textContent(),/↓$/);
  await view(page,'schematic');
  assert.equal(await page.locator('#components').evaluate(node=>node.scrollTop),40,'the drawing keeps its own corner of the paper');
  // The export is the rows on screen, in the order they are on screen.
  await bom(page);
  const [file]=await Promise.all([page.waitForEvent('download'),
    page.locator('button[data-report-focus="export"]').click()]);
  assert.equal(file.suggestedFilename(),'plant-bom.csv');
  const stream=await file.createReadStream();let csv='';for await (const chunk of stream) csv+=chunk;
  const lines=csv.split('\r\n').filter(Boolean);
  assert.equal(lines.length,8,'a header and one line for each of the seven rows');
  assert.match(lines[1],/^"plant","enclosure"/);
  // A bulk wire bought by the metre has no ports, so no domain says it is
  // relevant: it stays on the bill under any filter.
  assert.match(lines.find(line=>line.includes('conductor')),/"2","","200","1","unclassified"/);
  assert.deepEqual(errors,[]);
  await page.close();
});

test('a BOM comparison keeps changes next to their current values and distinguishes partial lengths',async()=>{
  const {page,errors}=await open('bom-removed');
  await bom(page);
  const connectors=page.locator('tr[data-bom-row]').filter({hasText:'connector'});
  assert.match(await connectors.locator('.bom-qty').innerText(),/1\s+was 2 \(-1\)/);
  assert.equal(await connectors.locator('.bom-missing').getAttribute('title'),'Not recorded');
  const wire=page.locator('tr[data-bom-row]').filter({hasText:'conductor'});
  assert.equal(await wire.locator('.bom-qty').innerText(),'2','no repeated quantity when unchanged');
  assert.match(await wire.locator('.bom-length').innerText(),/^100 mm known\s+1 unrecorded\s+was 200 mm known; 1 unrecorded$/,
    'a shorter cut is reported without inventing a delta against an unknown total');
  await page.screenshot({path:join(root,'out/viewer-bom.png')});
  const added=(await open('bom-added')).page;
  await bom(added);
  assert.match(await added.locator('tr[data-bom-row]').filter({hasText:'connector'}).locator('.bom-qty').innerText(),
    /3\s+was 2 \(\+1\)/);
  assert.match(await added.locator('tr[data-bom-row]').filter({hasText:'conductor'}).innerText(),
    /300 mm known\s+1 unrecorded/);
  assert.deepEqual(errors,[]);
  await added.close();await page.close();
});

test('the BOM filters references without changing quantities and exports the matching rows',async()=>{
  const {page,errors}=await open('bom-added');
  await bom(page);
  const filter=page.getByRole('searchbox',{name:'Filter parts'});
  const row=page.locator('tr[data-bom-row]');
  await filter.fill('CAb-1 X3');await ready(page);
  assert.equal(await row.count(),1);
  assert.match(await row.locator('.bom-qty').innerText(),/^3/);
  assert.equal(await row.locator('[data-bom-instance="plant/CAB-1/X3"]').isVisible(),true);
  assert.equal(await page.locator('.bom-details').count(),0);
  await row.locator('.bom-more').click();
  assert.equal(await page.locator('[data-bom-instance]').count(),3);
  assert.equal(await page.locator('.bom-details .bom-fields').isVisible(),true);
  await view(page,'schematic');await bom(page);
  assert.equal(await filter.inputValue(),'CAb-1 X3');
  assert.equal(await row.locator('.bom-part').getAttribute('aria-expanded'),'true');
  const download=page.locator('button[data-report-focus="export"]');
  const [file]=await Promise.all([page.waitForEvent('download'),download.click()]);
  const stream=await file.createReadStream();let csv='';for await (const chunk of stream) csv+=chunk;
  const lines=csv.trim().split('\r\n');
  assert.equal(lines.length,2);
  assert.match(lines[1],/plant\/CAB-1\/X1; plant\/CAB-1\/X2; plant\/CAB-1\/X3/);
  await filter.fill('no-such-part');
  assert.equal(await row.count(),0);
  assert.equal(await download.isDisabled(),true);
  await filter.fill('0.5 mm2 copper');
  assert.deepEqual(await bomRows(page),['conductor']);
  await filter.fill('');
  assert.equal(await row.count(),7);
  for(const width of [750,1000,1600]){
    await page.setViewportSize({width,height:600});
    assert(await page.locator('#report').evaluate(node=>node.scrollWidth===node.clientWidth),'columns fit');
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('a rebuilt design updates the BOM in place and keeps the report"s state',async()=>{
  let content=readFileSync(artifact('bom','design.json'),'utf8');
  const server=createServer((req,res)=>{
    if(req.url==='/design.json') {res.setHeader('Content-Type','application/json');res.end(content);}
    else {res.setHeader('Content-Type','text/html');res.end(readFileSync(artifact('bom','index.html')));}
  });
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
  const page=await browser.newPage({viewport:{width:1000,height:420}});
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  try {
    await page.goto(`http://127.0.0.1:${server.address().port}/`);await ready(page);
    await bom(page);
    await page.locator('#report button[data-sort="quantity"]').click();await ready(page);
    const connectors=page.locator('.bom-table tbody tr').filter({hasText:'connector'});
    assert.equal(await connectors.locator('.bom-qty').textContent(),'2');
    content=readFileSync(artifact('bom-removed','design.json'),'utf8');
    await page.waitForFunction(()=>[...document.querySelectorAll('.bom-table tbody tr')]
      .some(row=>row.textContent.includes('connector') && row.querySelector('.bom-qty')?.textContent==='1'));
    assert.equal(await page.locator('#canvas').getAttribute('data-view'),'bom');
    assert.match(await page.locator('#report button[data-sort="quantity"]').textContent(),/↑$/,'the sort survives a rebuild');
    const revised=JSON.parse(content);
    for (const one of revised.instances) if (one.aspects?.part?.kind==='connector') one.aspects.part.specification='revised';
    content=JSON.stringify(revised);
    await page.waitForFunction(()=>[...document.querySelectorAll('.bom-table tbody tr')].some(row=>row.textContent.includes('revised')));
    assert.deepEqual(errors,[]);
  } finally {await page.close();await new Promise(resolve=>server.close(resolve));}
});

test('switching to the BOM cannot be overwritten by the drawing that was still being laid out',async()=>{
  const {page,errors}=await open('one');
  await bom(page);
  await page.locator('#view-choices button[data-view-choice="schematic"]').click();
  await page.locator('#view-choices button[data-view-choice="bom"]').click();
  await page.waitForTimeout(1500);
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'bom');
  assert.equal(await page.locator('#report').isVisible(),true);
  assert.equal(await page.locator('#components').isHidden(),true);
  assert(await page.locator('.bom-table tbody tr').count()>0);
  await view(page,'schematic');
  assert.equal(await page.locator('#components').isHidden(),false,'the drawing still lays out after the detour');
  assert.deepEqual(errors,[]);
  await page.close();
});

test('re-specifying a part moves it to another group and neither group speaks for the other',async()=>{
  const {page,errors}=await open('bom-respec');
  await bom(page);
  const spec=text=>page.locator('.bom-table tbody tr').filter({hasText:text});
  assert.match(await spec('0.5 mm2').locator('.bom-qty').innerText(),/0\s+was 2 \(-2\)/);
  assert.match(await spec('0.5 mm2').locator('.bom-length').innerText(),/^—\s+was 200 mm known; 1 unrecorded/);
  assert.match(await spec('0.75 mm2').locator('.bom-qty').innerText(),/2\s+was 0 \(\+2\)/);
  assert.match(await spec('0.75 mm2').locator('.bom-length').innerText(),/^200 mm known\s+1 unrecorded/);
  // The cuts that moved are named by the group they are in now.
  assert.deepEqual(await spec('0.5 mm2').locator('[data-bom-instance]').allTextContents(),['W1','W2']);
  await spec('0.5 mm2').locator('[data-bom-instance="plant/CAB-1/W-1/W1"]').click();await ready(page);
  assert.equal(await selectedPath(page),'plant/CAB-1/W-1/W1');
  assert.deepEqual(errors,[]);
  await page.close();
});

test('Validation filters by outcome, exports displayed rows, and scopes cross-boundary checks once',async()=>{
  const {page,errors}=await open('validation');
  await view(page,'validation');
  const cross=()=>page.locator('[data-finding-row]').filter({hasText:'mating-interface'});
  assert.equal(await cross().count(),1);
  assert.equal(await page.locator('#count-fail').getAttribute('aria-label'),'1 failed');
  await page.getByLabel('Outcome',{exact:true}).selectOption('pass');await ready(page);
  assert.equal(await page.locator('[data-finding-row]').count(),0);
  assert.equal(await page.locator('#count-fail').getAttribute('aria-label'),'1 failed','the bottom bar counts the scope, not the filter');
  await page.getByLabel('Outcome',{exact:true}).selectOption('all');await ready(page);
  const download=page.waitForEvent('download');
  await page.getByRole('button',{name:'Export JSON'}).click();
  const file=await download, data=JSON.parse(readFileSync(await file.path(),'utf8'));
  assert.equal(data.current.state,'fail');
  assert.equal(data.findings.length,await page.locator('[data-finding-row]').count());
  assert.equal(data.freshness.state,'offline');
  await enter(page,'plant/A');
  assert.equal(await cross().count(),1);
  await enter(page,'plant');await enter(page,'plant/B');
  assert.equal(await cross().count(),1);
  await enter(page,'plant');await enter(page,'plant/UNUSED');
  await page.getByLabel('Outcome',{exact:true}).selectOption('all');await ready(page);
  assert.deepEqual([...new Set(await page.locator('[data-finding-row]').evaluateAll(rows=>rows.map(row=>row.dataset.outcome)))],['not-applicable']);
  assert.deepEqual(errors,[]);await page.close();
});

test('Validation keeps the node and the scope, and its state is independent from the BOM',async()=>{
  const {page,errors}=await open('validation');
  await enter(page,'plant/A');
  await follow(page,await page.locator('#canvas rect.socket[data-port-id]').first().getAttribute('data-port-id'));
  const highlight=await page.locator('#canvas').getAttribute('data-highlighted');
  assert(Number(highlight)>0);
  await view(page,'validation');
  await page.locator('[data-finding-row]').filter({hasText:'mating-interface'}).locator('button').click();await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),highlight);
  assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant/A');
  // A subject selects its part, and moves nothing.
  await page.locator('#report [data-finding-subject="plant/B/X"]').first().click();await ready(page);
  assert.equal(await selectedPath(page),'plant/B/X');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'validation');
  assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant/A');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),highlight);
  await page.getByLabel('Outcome',{exact:true}).selectOption('not-applicable');await ready(page);
  await page.locator('#report button[data-sort="check"]').click();await ready(page);
  await view(page,'bom');
  await page.locator('#report button[data-sort="quantity"]').click();await ready(page);
  await view(page,'validation');
  assert.match(await page.locator('#report button[data-sort="check"]').textContent(),/↑$/);
  assert.equal(await page.getByLabel('Outcome',{exact:true}).inputValue(),'not-applicable');
  await view(page,'bom');
  assert.match(await page.locator('#report button[data-sort="quantity"]').textContent(),/↑$/);
  assert.deepEqual(errors,[]);await page.close();
});

test('Validation comparisons distinguish resolved checks from removed coverage and retain old subjects',async()=>{
  const {page,errors}=await open('validation-fixed');await view(page,'validation');
  const cross=page.locator('[data-finding-row]').filter({hasText:'mating-interface'});
  assert.match(await cross.textContent(),/Resolved/);
  await cross.locator('button').click();await ready(page);
  assert.match(await page.locator('#report').textContent(),/does not state/);
  assert.match(await page.locator('#report').textContent(),/previous build/);
  await page.locator('#report [data-finding-subject="plant/A/X"]').last().click();await ready(page);
  assert.equal(await selectedPath(page),'plant/A/X');
  assert.deepEqual(errors,[]);await page.close();
  const removed=await open('validation-removed');await view(removed.page,'validation');
  const oldCross=removed.page.locator('[data-finding-row]').filter({hasText:'mating-interface'});
  assert.match(await oldCross.textContent(),/No longer recorded/);
  await oldCross.locator('button').click();await ready(removed.page);
  await removed.page.locator('#report [data-finding-subject="plant/A/X"]').click();await ready(removed.page);
  assert.equal(await selectedPath(removed.page),'plant/A/X');
  assert.deepEqual(removed.errors,[]);await removed.page.close();
});

test('a failed build is named in the bottom bar, and recovery refreshes Validation without losing its state',async()=>{
  let content=readFileSync(artifact('validation','design.json'),'utf8');
  let state={version:1,state:'ready',revision:'1',error:null};
  const server=createServer((req,res)=>{
    res.setHeader('Cache-Control','no-store');
    if(req.url==='/build-status.json'){res.setHeader('Content-Type','application/json');res.end(JSON.stringify(state));}
    else if(req.url==='/design.json'){res.setHeader('Content-Type','application/json');res.end(content);}
    else {res.setHeader('Content-Type','text/html');res.end(readFileSync(artifact('validation','index.html')));}
  });
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
  const page=await browser.newPage({viewport:{width:1600,height:1000}}),errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  try {
    await page.goto(`http://127.0.0.1:${server.address().port}/`);await ready(page);await view(page,'validation');
    await page.waitForFunction(()=>document.getElementById('freshness').dataset.state==='ready');
    await page.getByLabel('Outcome',{exact:true}).selectOption('all');await ready(page);
    await page.locator('#report button[data-sort="check"]').click();await ready(page);
    state={version:1,state:'failed',revision:'2',error:'plant.star:12: invalid source <img src=x>'};
    await page.waitForFunction(()=>document.getElementById('freshness').dataset.state==='failed');
    assert.equal(await page.locator('#freshness').textContent(),'Build failed');
    assert.equal(await page.locator('img').count(),0);
    assert.equal(await page.locator('#count-fail').getAttribute('aria-label'),'1 failed','the last good build is still shown');
    await page.screenshot({path:join(root,'out/viewer-validation-stale.png')});
    content=readFileSync(artifact('validation-fixed','design.json'),'utf8');
    state={version:1,state:'ready',revision:'3',error:null};
    await page.waitForFunction(()=>document.getElementById('count-fail').getAttribute('aria-label')==='0 failed');
    assert.equal(await page.locator('#freshness').getAttribute('aria-label'),'Up to date');
    assert.equal(await page.locator('#freshness').textContent(),'');
    assert.match(await page.locator('#report button[data-sort="check"]').textContent(),/↑$/);
    await page.locator('[data-finding-row]').filter({hasText:'mating-interface'}).locator('button').click();await ready(page);
    content=readFileSync(artifact('validation-removed','design.json'),'utf8');
    state={version:1,state:'ready',revision:'4',error:null};
    await page.waitForFunction(()=>![...document.querySelectorAll('[data-finding-row]')].some(row=>row.textContent.includes('mating-interface')));
    assert.equal(await page.locator('[data-region="sidebar"]').isVisible(),true);
    assert.deepEqual(errors,[]);
  } finally {await page.close();await new Promise(resolve=>server.close(resolve));}
});

test('Validation is usable in light, dark and narrow layouts and cannot be overwritten by a pending drawing',async()=>{
  const {page,errors}=await open('validation');
  await view(page,'validation');
  for(const theme of ['light','dark']) {
    await setTheme(page,theme);
    await page.screenshot({path:join(root,`out/viewer-validation-${theme}.png`)});
    assert.equal(await page.locator('#zoom').isHidden(),true);
    assert.equal(await page.locator('[data-region="sidebar"]').isVisible(),true);
  }
  await page.setViewportSize({width:720,height:1000});
  await page.screenshot({path:join(root,'out/viewer-validation-narrow.png'),fullPage:true});
  const choice=page.locator('button[data-view-choice="validation"]');
  assert.equal(await choice.isVisible(),true);
  await page.locator('[data-view-choice="schematic"]').click();
  await choice.click();await ready(page);
  await page.waitForTimeout(300);
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'validation');
  assert.equal(await page.locator('#report').isVisible(),true);
  assert.deepEqual(errors,[]);await page.close();
});

test('the vehicle harness shows its connectors on the loom and their pinouts in the sidebar',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/VEHICLE/W-VEH-1');await view(page,'layout');
  // On the loom a connector is its side view; its pinout is its picture.
  assert.equal(await page.locator('#canvas .pin-region').count(),0);
  for (const connector of ['P1','P4','J-UMB'])
    assert.equal(await page.locator(`#canvas [data-placed="plant/VEHICLE/W-VEH-1/${connector}"][data-glyph="connector"]`).count(),1);
  await page.locator('#canvas [data-placed="plant/VEHICLE/W-VEH-1/P4"] rect.route-placement').click();await ready(page);
  assert.equal(await selectedPath(page),'plant/VEHICLE/W-VEH-1/P4');
  // A 9-35 insert: six cavities.
  assert.equal(await page.locator('#picture .pin-region').count(),6);
  await page.locator('#tab-panel tr[data-port-id="plant/VEHICLE/W-VEH-1/P4:face.1"] td:first-child').click();await ready(page);
  assert.equal(await selectedPath(page),'plant/VEHICLE/W-VEH-1/P4');
  await page.locator('#trace-open').click();
  await page.locator('#trace-close').click();await ready(page);
  assert(await page.locator('#canvas .route-conductor').count()>0,'the traced conductor is exposed along the loom');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-methalox-harness.png')});
  assert.deepEqual(errors,[]);await page.close();
});

// A cable is a module of its cores, and the sections route the cores: a
// core names the runs it takes; the cable states its cut.
test('a cable states its cut, and its conductors the runs they take',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/VEHICLE/W-VEH-1/W1');
  assert.deepEqual(await identityLines(page),
    ['W1','Cable · M27500-22SB2T23','plant / VEHICLE / W-VEH-1','2 conductors, screened, XL-ETFE jacket']);
  await page.locator('#tab-bar .tab[data-tab="About"]').click();
  assert.deepEqual((await aboutBlocks(page))[1].values,[['length','2600 mm']],'its cut is its value');
  await page.locator('#tab-bar .tab[data-tab="Conductors"]').click();
  await searchFor(page,'W1/1','connections','plant/VEHICLE/W-VEH-1/connection:W1.1');
  assert.deepEqual(await page.locator('#tab-panel .connection-facts [data-section]').evaluateAll(links=>links.map(one=>one.dataset.section)),
    ['S5','S4','S1'],'the runs a conductor takes, from its end a');
  // A cable by the meter says what it is made of in The part, once.
  await pick(page,'plant/STATION/W-FLD-1/W1');
  await page.locator('#tab-bar .tab[data-tab="About"]').click();
  const blocks=await aboutBlocks(page), part=blocks[2].words;
  assert.equal(blocks[2].title,'The part');
  for (const fact of [/part number\s*1457461/,/diameter\s*5\.9 mm/,/conductors\s*4/,/gauge\s*0\.75 mm2/,/jacket\s*PUR/]) assert.match(part,fact);
  assert.doesNotMatch(part,/pairs|screens/,'a cable with none says nothing of them');
  assert(!blocks[2].values.some(([key])=>key==='length'),'the length is its value, in Attributes, once');
  assert(blocks[1].values.some(([key])=>key==='length'));
  assert.deepEqual(errors,[]);await page.close();
});

test('a double click on a placed part selects it and opens nothing',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/VEHICLE/W-VEH-1');await view(page,'layout');
  const glyph=await page.locator('#canvas [data-placed="plant/VEHICLE/W-VEH-1/P4"] rect.route-placement').boundingBox();
  await page.mouse.dblclick(glyph.x+glyph.width/2,glyph.y+glyph.height/2);await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant/VEHICLE/W-VEH-1');
  assert.equal(await selectedPath(page),'plant/VEHICLE/W-VEH-1/P4');
  await enter(page,'plant/STATION/CAB-1');await view(page,'layout');
  await page.locator('#fit').click();
  const card=await page.locator('#canvas [data-placed="plant/STATION/CAB-1/K2"] rect.box').boundingBox();
  await page.mouse.dblclick(card.x+card.width/2,card.y+card.height/2);await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant/STATION/CAB-1');
  assert.equal(await selectedPath(page),'plant/STATION/CAB-1/K2');
  assert.deepEqual(errors,[]);await page.close();
});

test('the overview groups a mated interface and keeps the individual conductors to the skid',async()=>{
  const {page,errors}=await open('methalox');
  // The station's sheet: the cabinet, the skid, and the field harness.
  await enter(page,'plant/STATION');
  const labels=await page.locator('#canvas .edge-label').allTextContents();
  // The field harness's plug is mated to the cabinet's X10, and the cabinet's
  // X11 to the umbilical; the harness's conductors leave it as lines named
  // by what they are on hover, and its cable is drawn inside it.
  assert(!labels.includes('mated'),'a mate is said by its dashes');
  assert.equal(await page.locator('#canvas g[data-instance="cable:plant/STATION/W-FLD-1/W1"]').count(),0);
  const titles=await page.locator('#canvas g[data-edge-id] > title').allTextContents();
  assert(titles.some(t=>t.startsWith('W1/1'))&&titles.some(t=>t.startsWith('W1/4')),'a harness conductor is named on its line');
  assert(!labels.some(label=>/W1\/|connections|Loop420|Umbilical/.test(label)));
  const harness=await page.locator('[data-instance="plant/STATION/W-FLD-1"] .socket-label').allTextContents();
  const skid=await page.locator('[data-instance="plant/STATION/SKID-1"] .socket-label').allTextContents();
  assert(harness.includes('X1 · field ×4')&&skid.includes('JB-1/X1.1:1'),'the mate names the plug and the individual pin names its part');
  assert(![...harness,...skid].some(label=>['jb','jb2','field','field2'].includes(label)),'individual conductors keep their physical labels');
  assert.deepEqual(errors,[]);await page.close();
});

test('a plug shows what is built at each port: a conductor at its wire entry, a mate at its face',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/STATION/W-FLD-1/X1');
  const mark=port=>page.locator(`#tab-panel tr[data-port-id="${port}"] .via-mark`).getAttribute('data-via');
  // Contact 1 is a row on each side, named by the contact alone.
  // Mating face: mated to the cabinet's receptacle, named from where the
  // two meet, the STATION; what it carries, and the net it is on.
  const face=(await tableRows(page)).find(row=>row.port==='plant/STATION/W-FLD-1/X1:face.1');
  assert.deepEqual(face.cells,['1','PT-301p+1','','CAB-1/X10.1','skid.wall.pin1','']);
  assert.deepEqual(face.links,['plant/STATION/CAB-1/X10:face.1']);
  assert.equal(await mark(face.port),'mate');
  // Wire entry: the conductor by its designator and colour, and the junction
  // box terminal it lands on; what it carries, as the face does.
  await side(page,'wire-entry');
  const entry=(await tableRows(page)).find(row=>row.port==='plant/STATION/W-FLD-1/X1:back.1');
  assert.deepEqual(entry.cells,['1','PT-301p+1','W1/1 BN','SKID-1/JB-1/X1.1.1','PT-301.jb.p','']);
  assert.deepEqual(entry.links,['plant/STATION/SKID-1/JB-1/X1.1:1']);
  assert.equal(await mark(entry.port),'wire');
  assert.deepEqual(errors,[]);await page.close();
});

test('a cabinet terminal names the conductor the wiring policy derived on it, and the net it builds',async()=>{
  const {page,errors}=await open('panel');
  await pick(page,'plant/CAB-EX/X2.1');
  const rows=await tableRows(page);
  const mark=port=>page.locator(`#tab-panel tr[data-port-id="${port}"] .via-mark`).getAttribute('data-via');
  // The derived conductor, by designator and colour, the terminal it runs
  // to, and the net it builds, which is a link.
  const derived=rows.find(row=>row.port==='plant/CAB-EX/X2.1:2');
  // X1.P1's first clamp takes the wire the layout sheet states from F1.
  assert.deepEqual(derived.cells,['2','ZS-1feed+1','W5 RD','X1.P1.2','+24V-F','']);
  assert.equal(derived.connection,'plant/CAB-EX/connection:W5');
  assert.deepEqual(derived.nets,['plant/CAB-EX/net:+24V-F']);
  assert.equal(await mark(derived.port),'wire');
  // The field side of the same terminal: nothing is built there in the
  // cabinet, so the row is open, and its To the one other port on the net.
  const field=rows.find(row=>row.port==='plant/CAB-EX/X2.1:1');
  assert.deepEqual(field.cells,['1','ZS-1feed+1','','ZS-1.1','switch1.feed','']);
  assert(field.unbuilt);
  assert.equal(await mark(field.port),'open');
  assert.deepEqual(errors,[]);await page.close();
});

test('a rail that holds more than its length is marked, and so is what runs past its end',async()=>{
  const {page,errors}=await open('panel-overfull');
  await enter(page,'plant/CAB-EX');await view(page,'layout');
  const rail=id=>page.locator(`#canvas g[data-rail="${id}"]`);
  assert.equal(await rail('R1').getAttribute('data-outcome'),'fail');
  assert.equal(await rail('R2').getAttribute('data-outcome'),null,'a rail that fits is not marked');
  // The overrun is drawn from the rail's end to where what it holds ends:
  // the finding says 220.7 mm on a 200 mm rail.
  const [overrun,length]=await rail('R1').evaluate(group=>[
    group.querySelector('.panel-rail-overflow').getBBox().width,group.querySelector('rect.panel-rail').getBBox().width]);
  assert(Math.abs(overrun/length-20.7/200)<0.001,`${overrun} of ${length}`);
  assert.match(await rail('R1').locator('title').textContent(),/holds 20\.7 mm more than its length/);
  assert.equal(await rail('R2').locator('.panel-rail-overflow').count(),0);
  assert.deepEqual(errors,[]);await page.close();
});

test('a port whose net is not built shows the net by name, and its To is the net\'s other ports',async()=>{
  const {page,errors}=await open('panel-unwired');
  // With no wiring policy the mains strip is not wired in the cabinet: the
  // open check says so, and the strip's rows say which net each clamp is on.
  await pick(page,'plant/CAB-EX/X0.L');
  const rows=await tableRows(page);
  const clamp=rows.find(row=>row.port==='plant/CAB-EX/X0.L:1');
  assert.equal(clamp.cells[4],'mains.L');
  assert.deepEqual([...new Set(clamp.nets)],['plant/net:mains.L'],'the net is a link');
  assert.match(clamp.cells[3],/^\d+ pins$|\./,'and To is the other port, or how many ports the net has');
  assert(clamp.unbuilt);
  assert.equal(await page.locator('#tab-panel tr[data-port-id="plant/CAB-EX/X0.L:1"] .via-mark').getAttribute('data-via'),'open');
  assert(!rows.some(row=>row.connection),'nothing is built on the strip');
  // Rows follow the type's port order, one per port.
  assert.deepEqual(rows.map(row=>row.port),['plant/CAB-EX/X0.L:1','plant/CAB-EX/X0.L:2','plant/CAB-EX/X0.L:bridge']);
  assert.deepEqual(errors,[]);await page.close();
});

test('Power follows upstream feeds and Validation groups missing cartridge data',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/STATION/CAB-1/K1');
  await page.locator('#tab-bar [data-tab="Power"]').click();
  const panel=page.locator('#tab-panel');
  const bus=panel.locator('[data-power-kind="bus"]');
  assert.match(await bus.innerText(),/500 mA \/ 2 A/);
  assert.match(await bus.innerText(),/25%/);
  assert.match(await bus.innerText(),/Estimated/);
  assert.match(await panel.locator('[data-power-kind="contact"]').first().innerText(),/82 mA \/ 10 A/);
  await view(page,'validation');
  await page.screenshot({path:join(root,'out/viewer-validation-power.png')});
  assert.equal(await page.getByLabel('Outcome',{exact:true}).inputValue(),'attention');
  const missing=page.locator('.review-batch button').filter({hasText:'Select a fuse cartridge'});
  assert.match(await missing.textContent(),/2 checks/);
  const contacts=page.locator('[data-finding-row]').filter({hasText:'power-contact'});
  assert.match(await contacts.first().locator('.finding-objects').textContent(),/K1:\+24 V/);
  await missing.click();await ready(page);
  assert.equal(await missing.getAttribute('aria-expanded'),'true');
  await page.getByLabel('Search checks').fill('cartridge');await ready(page);
  assert.equal(await missing.count(),1);
  assert.equal(await page.locator('[data-finding-row][data-outcome="pass"]').count(),0);
  await panel.locator('[data-power-subject="plant/STATION/CAB-1/F1:2"]').first().click();await ready(page);
  assert.equal(await selectedPath(page),'plant/STATION/CAB-1/F1');
  assert.deepEqual(errors,[]);await page.close();
});
