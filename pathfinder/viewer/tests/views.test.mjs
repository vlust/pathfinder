// The views and domains: entering modules, the schematic per domain, legends, the sidebar's and picture's edges, the identity, and the toolbar.
import test, {before, after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import * as PF from '../src/model.ts';
import {setUp, tearDown, root, pf, browser, build, artifact, ready, open, browse, enter, view, clickRoute, domain, selectedPath, pick, sidebar, aboutBlocks, state, sidebarText, doubleClick, crumbs, hoverOf, drag, identityLines, sidebarWhole, searchFor, near} from './browser.mjs';

before(setUp);
after(tearDown);
test('a pin in the picture of a terminal highlights its node and marks its row',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/STATION/CAB-1/K5');
  const before=await state(page);
  assert.equal(before.followed,'');
  const region=page.locator('#picture .pin-region[data-port-id]').nth(2);
  const port=await region.getAttribute('data-port-id');
  const row=page.locator(`#tab-panel tr[data-port-id="${port}"]`);
  await region.click();await ready(page);
  assert.deepEqual(await state(page),{...before,followed:await row.getAttribute('data-net')});
  assert.equal(await row.evaluate(one=>one.classList.contains('highlight')),true,'its row is marked');
  assert.equal(await region.evaluate(one=>one.classList.contains('highlight')),true,'and the pin');
  await page.keyboard.press('Escape');await ready(page);
  assert.equal(await row.evaluate(one=>one.classList.contains('highlight')),false);
  assert.deepEqual(errors,[]);await page.close();
});

test('no string the viewer shows says wire, core or tube: it says conductor or pipe',async()=>{
  const {page,errors}=await open('methalox');
  const said=new Set();
  const read=async()=>{
    for (const one of await page.evaluate(()=>[document.body.innerText,
      ...[...document.querySelectorAll('[title],[aria-label]')].flatMap(node=>[node.getAttribute('title'),node.getAttribute('aria-label')]),
      ...[...document.querySelectorAll('title')].map(node=>node.textContent)].filter(Boolean)))
      said.add(one);
  };
  await read();
  for (const path of ['plant/VEHICLE/W-VEH-1/W1','plant/VEHICLE/W-VEH-1/P1','plant/STATION/CAB-1/K1','plant/STATION/CAB-1',
    'plant/VEHICLE/FV-201']) {
    await pick(page,path);await read();
  }
  await searchFor(page,'W1/1','connections','plant/VEHICLE/W-VEH-1/connection:W1.1');await read();
  await searchFor(page,'L-101','connections','plant/VEHICLE/connection:L-101');await read();
  await enter(page,'plant/VEHICLE/W-VEH-1');await read();
  await view(page,'layout');await read();
  await page.locator('#canvas [data-section="S4"] .route-hit').dispatchEvent('click');await ready(page);await read();
  await enter(page,'plant/STATION/CAB-1');await read();
  await enter(page,'plant');await view(page,'layout');await read();
  // A design's own words (a part's kind, a type's name, a net's name) are
  // the design's, not the viewer's: they are taken out before reading.
  const design=JSON.parse(readFileSync(artifact('methalox','design.json'),'utf8'));
  const own=new Set([...design.instances.flatMap(one=>[one.path.split('/').at(-1),one.aspects?.part?.kind,one.type,
      one.aspects?.presentation?.kind,one.aspects?.presentation?.purpose,one.aspects?.presentation?.doc]),
    ...Object.values(design.types||{}).flatMap(type=>[type.doc,...Object.values(type.representations||{}).map(view=>view.label)]),
    ...design.nets.map(one=>one.name)].filter(Boolean).flatMap(text=>String(text).split(/\n/)));
  const left=[...said].flatMap(text=>text.split(/\n/)).filter(line=>/\b(wires?|cores?|tubes?)\b/i.test(line))
    .filter(line=>![...own].some(word=>/\b(wires?|cores?|tubes?)\b/i.test(word)&&line.toLowerCase().includes(word.toLowerCase().replace(/[-_]+/g,' '))));
  assert.deepEqual(left,[]);
  assert.deepEqual(errors,[]);await page.close();
});

test('a module is entered from the browser, and by a double click in Schematic and Layout',async()=>{
  const {page,errors}=await open('methalox');
  const entered=async(scope,crumb)=>{
    await page.waitForFunction(id=>{const c=document.getElementById('canvas');return c.dataset.render&&c.dataset.scope===id;},scope);
    assert.deepEqual(await crumbs(page),crumb);
    assert.equal(await page.locator('#breadcrumb [aria-current="location"]').textContent(),crumb.at(-1));
    // Entering opens the drawing with nothing selected.
    assert.equal(await selectedPath(page),'');
  };
  // A module in the browser.
  await browse(page);await page.locator('#instances button[data-instance="plant/STATION"]').click();
  await entered('plant/STATION',['plant','STATION']);
  // An assembly in Schematic.
  await enter(page,'plant');
  await doubleClick(page,'#canvas g[data-instance="plant/VEHICLE"] rect.box');
  await entered('plant/VEHICLE',['plant','VEHICLE']);
  assert.equal((await state(page)).view,'schematic');
  // A system in Layout.
  await enter(page,'plant');
  await view(page,'layout');
  await doubleClick(page,'#canvas g[data-equipment="plant/VEHICLE"] rect.box');
  await entered('plant/VEHICLE',['plant','VEHICLE']);
  assert.equal((await state(page)).view,'layout');
  // The harness in Layout.
  await enter(page,'plant');
  await doubleClick(page,'#canvas g[data-run="plant/W-UMB-1"] .carrier-hit');
  await entered('plant/W-UMB-1',['plant','W-UMB-1']);
  // A component is not in the browser: it is a part of a sheet, not one.
  await browse(page);
  assert.equal(await page.locator('#instances button[data-instance="plant/MAINS"]').count(),0);
  await page.keyboard.press('Escape');
  // Nothing in the tree or the drawing is an open control any more.
  assert.equal(await page.locator('[data-open-instance],.open-control,.tree-open').count(),0);
  assert.deepEqual(errors,[]);await page.close();
});

test('the trunk of the vehicle harness carries four cables, each with its conductors under it, in order',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/VEHICLE/W-VEH-1');await view(page,'layout');
  await page.locator('#canvas [data-section="S4"] .route-hit').dispatchEvent('click');await ready(page);
  const rows=await page.locator('#tab-panel table.carries tbody tr').evaluateAll(rows=>rows.map(row=>
    `${row.classList.contains('core') ? '  ' : ''}${row.cells[0].textContent.split(' · ')[0]}`));
  // Cables by designator; under each its conductors in the cable's own
  // order, its screen last; then the loose conductors, by designator. A
  // conductor's colour code follows its designator.
  assert.deepEqual(rows,['W1','  W1/1 WHRD','  W1/2 WHBU','  W1/S','W2','  W2/1 WHRD','  W2/2 WHBU','  W2/S',
    'W11','  W11/1 WHRD','  W11/2 WHBU','  W11/S','W12','  W12/1 WHRD','  W12/2 WHBU','  W12/S',
    'W3 OG','W5 OG','W7 BU','W13 OG','W15 OG','W17 BU']);
  assert.equal(await page.locator('#tab-panel .carries-count').textContent(),'4 cables · 18 conductors');
  assert.deepEqual(await page.locator('.carries .connection-link').evaluateAll(links=>
    links.filter(link=>link.scrollWidth>link.clientWidth+1).map(link=>link.textContent)),[],'core designators fit the default sidebar');
  // The section's sidebar holds no sentence: a name, the count line and
  // the table; its ends and its length are in About.
  assert.deepEqual(await identityLines(page),['S4','Harness section','plant / VEHICLE / W-VEH-1','']);
  assert.equal(await page.locator('#inspector p').count(),0);
  await page.locator('#tab-bar .tab[data-tab="About"]').click();
  const about=await aboutBlocks(page);
  assert.deepEqual([about[0].values,about[1].values],[[['from','B1'],['to','B2']],[['length','1800 mm'],['estimated diameter','8.7 mm'],['cover','PTN0.50'],['cover range','6.35 mm – 19.05 mm']]]);
  assert.equal(await page.locator('#inspector p').count(),0);
  // The members are the build's, derived in pf-harness, not rebuilt here,
  // and its bundle's diameter is derived from what each member states.
  const built=JSON.parse(readFileSync(artifact('methalox','design.json'),'utf8'));
  const trunk=built.derived.harnesses.find(one=>one.assembly==='plant/VEHICLE/W-VEH-1').segments.S4;
  assert.deepEqual(trunk.members.map(one=>one.path.replace('plant/VEHICLE/W-VEH-1/','')),
    ['W1','W2','W11','W12','connection:W3','connection:W5','connection:W7','connection:W13','connection:W15','connection:W17']);
  assert.equal(trunk.without_diameter,undefined);
  assert.equal(trunk.diameter,8.7);
  const cut=page.locator('#picture [data-face="cross-section"]');
  assert.equal(await cut.locator('[data-cross-member]').count(),22,'four jackets and eighteen conductors');
  assert.equal(await cut.locator('.cross-screen').count(),4);
  assert.ok(await cut.locator('text').evaluateAll(nodes=>nodes.length>0 && nodes.every(n=>getComputedStyle(n).stroke==='none')));
  assert.match(await cut.textContent(),/8\.7 mm.*PTN0\.50/);
  const path='plant/VEHICLE/W-VEH-1';
  await cut.locator(`[data-cross-member="${path}/W1"]`).press('Enter');await ready(page);
  assert.equal(await selectedPath(page),path+'/W1');
  assert.equal(await cut.locator('[data-cross-member]').count(),4);
  await cut.locator(`[data-cross-member="${path}/connection:W1.1"]`).click();await ready(page);
  assert.equal(await selectedPath(page),'connections:'+path+'/connection:W1.1');
  assert.equal(await page.locator('#canvas path.route-conductor[data-conductor]').count(),3);
  assert.deepEqual(errors,[]);await page.close();
});

test('the schematic shows one domain, each arranged on its own, and switching keeps the selection',async()=>{
  const {page,errors}=await open('methalox');
  // The vehicle's sheet: its tanks, valves and instruments, and its harness.
  await enter(page,'plant/VEHICLE');
  const parts=()=>page.locator('#canvas g[data-instance]').evaluateAll(groups=>groups.map(one=>one.dataset.instance));
  const switcher=page.locator('#domain-choices');
  assert.equal(await switcher.isVisible(),true);
  assert.deepEqual(await switcher.locator('button').allTextContents(),['Electrical','Fluidic','Network']);
  assert.equal(await page.locator('#canvas').getAttribute('data-domains'),'electrical');
  const electrical=await parts();
  // Only electrical connections are drawn.
  assert.deepEqual(await page.locator('#canvas g[data-edge-id] path.edge,#canvas g[data-edge-id] .wire-paint')
    .evaluateAll(paths=>[...new Set(paths.map(one=>one.classList.contains('fluidic') ? 'fluidic' : 'electrical'))]),['electrical']);
  const before=await state(page);
  await switcher.locator('[data-domain-choice="fluidic"]').click();await ready(page);
  // Switching changes the domain and nothing else.
  assert.deepEqual(await state(page),{...before,domains:'fluidic'});
  const fluidic=await parts();
  const both=electrical.filter(path=>fluidic.includes(path));
  assert(both.length>=3,`parts drawn in both domains: ${both.join(', ')}`);
  assert(!fluidic.includes('plant/VEHICLE/W-VEH-1'),'a part in one domain is not drawn in the other');
  assert.equal(await page.locator('#canvas g[data-edge-id] path.edge.electrical').count(),0);
  // The inspector keeps its lens in a physical view and in reports.
  await pick(page,'plant/VEHICLE/FV-101');
  for (const name of ['layout','bom','validation']) {
    await view(page,name);
    assert.equal(await switcher.isVisible(),true,name);
    for(const lens of ['electrical','fluidic']) {
      await switcher.locator(`[data-domain-choice="${lens}"]`).click();
      await page.locator(`#tab-panel table[data-domain="${lens}"]`).waitFor();
      assert.equal(await page.locator('#canvas').getAttribute('data-view'),name);
    }
  }
  // A scope without the domain chosen shows the first it has, and says so;
  // one it has nothing of cannot be chosen.
  await view(page,'schematic');await enter(page,'plant/STATION/CAB-1');
  assert.equal(await switcher.isVisible(),true);
  assert.equal(await switcher.locator('[data-domain-choice="electrical"]').getAttribute('aria-pressed'),'true');
  assert.equal(await switcher.locator('[data-domain-choice="fluidic"]').isDisabled(),true);
  assert.equal(await page.locator('#canvas').getAttribute('data-domains'),'electrical');
  // A part with fluidic ports only and no drawing keeps its view, an empty
  // frame; its table names them as its domain does.
  await pick(page,'plant/VEHICLE/TK-101');
  assert.equal(await page.locator('#picture').isVisible(),true);
  assert.equal(await page.locator('#picture-frame svg').count(),0);
  assert.equal(await page.locator('#tab-panel table:first-of-type thead th').first().textContent(),'Port');
  assert.deepEqual(errors,[]);await page.close();
});

// What the arranger is given for one domain's Schematic: the projection the
// sheet is laid out from, and nothing else.
test('each domain\'s Schematic arranges only the parts and lines of that domain',()=>{
  const idx=PF.index(JSON.parse(readFileSync(artifact('methalox','design.json'),'utf8')));
  for (const [domain,other] of [['fluidic','electrical'],['electrical','fluidic']]) {
    const sheet=PF.projectSchematic(idx,'plant/VEHICLE',domain);
    const without=sheet.boxes.filter(box=>box.instance && !box.boundary && !box.cable && !box.junction &&
      !idx.design.ports.some(port=>PF.within(port.instance,box.instance.path) && port.domain===domain) &&
      !Object.values(box.instance.io || {}).some(net=>idx.nets.get(net)?.domain===domain));
    assert.deepEqual(without.map(box=>box.id),[],`no part without a ${domain} port is arranged`);
    assert.deepEqual(sheet.edges.filter(edge=>edge.domain!==domain).map(edge=>edge.id),[],`no ${other} line is arranged`);
    assert(sheet.boxes.every(box=>box.sockets.every(socket=>socket.domain===domain)));
  }
  const fluidic=PF.projectSchematic(idx,'plant/VEHICLE','fluidic').boxes.map(box=>box.id);
  for (const path of ['plant/VEHICLE/AV-1','plant/VEHICLE/BAT-1','plant/VEHICLE/W-VEH-1','plant/VEHICLE/GND-1'])
    assert(!fluidic.includes(path),`${path} is not on the P&ID`);
});

test('the P&ID is as large as what it draws',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/VEHICLE');
  await domain(page,'fluidic');
  const {size,drawn}=await page.locator('#canvas').evaluate(canvas=>{
    const [,, width, height]=canvas.getAttribute('viewBox').split(' ').map(Number);
    const boxes=[...canvas.children].filter(one=>one.getBBox).map(one=>{
      const b=one.getBBox(), m=one.transform?.baseVal?.consolidate()?.matrix;
      return {x:b.x+(m?.e||0),y:b.y+(m?.f||0),right:b.x+(m?.e||0)+b.width,bottom:b.y+(m?.f||0)+b.height};
    }).filter(one=>one.right>one.x);
    return {size:{width,height},drawn:{x:Math.min(...boxes.map(b=>b.x)),y:Math.min(...boxes.map(b=>b.y)),
      right:Math.max(...boxes.map(b=>b.right)),bottom:Math.max(...boxes.map(b=>b.bottom))}};
  });
  // The arranger's margin is 35 on each side; anything more is room kept for
  // what another domain draws.
  for (const margin of [drawn.x,drawn.y,size.width-drawn.right,size.height-drawn.bottom])
    assert(margin<=60,`the sheet ends where its drawing ends: ${JSON.stringify({size,drawn})}`);
  assert.deepEqual(errors,[]);await page.close();
});

test('a part in both domains stays selected across the switch, and where it was on the screen',async()=>{
  const {page,errors}=await open('methalox');
  const at=path=>page.evaluate(path=>{
    const box=document.querySelector(`#canvas g[data-instance="${path}"]`)?.getBoundingClientRect();
    const stage=document.getElementById('components').getBoundingClientRect();
    return box && box.width>0 && box.left>=stage.left && box.right<=stage.right && box.top>=stage.top && box.bottom<=stage.bottom
      ? [box.left+box.width/2,box.top+box.height/2] : null;
  },path);
  await enter(page,'plant/VEHICLE');
  await domain(page,'electrical');
  await pick(page,'plant/VEHICLE/FV-201');
  await page.locator('#canvas g[data-instance="plant/VEHICLE/FV-201"]').scrollIntoViewIfNeeded();
  for (const name of ['fluidic','electrical','fluidic']) {
    const before=await at('plant/VEHICLE/FV-201');
    assert(before,'FV-201 is in view before the switch');
    await domain(page,name);
    assert.equal(await selectedPath(page),'plant/VEHICLE/FV-201',`FV-201 is still selected on the ${name} sheet`);
    assert(await page.locator('#canvas g[data-instance="plant/VEHICLE/FV-201"] rect.box.selected').count(),`and marked in ${name}`);
    const after=await at('plant/VEHICLE/FV-201');
    assert(after && near(before,after,2),`and stands where it stood on the screen: ${before} then ${after}`);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('a terminal selected on the electrical sheet stays selected on the P&ID, where nothing is highlighted',async()=>{
  const {page,errors}=await open('methalox');
  // The station's sheet, which has both domains: the skid's fill lines.
  await enter(page,'plant/STATION');
  await domain(page,'electrical');
  // A terminal of CAB-1, from the tree: it is on one node, which the
  // electrical sheet highlights on CAB-1's box.
  await pick(page,'plant/STATION/CAB-1/X1.1');
  assert(await page.locator('#canvas .highlight').count(),'the electrical sheet highlights its node');
  await domain(page,'fluidic');
  assert.equal(await selectedPath(page),'plant/STATION/CAB-1/X1.1');
  assert.match(await sidebarText(page),/X1\.1/,'the sidebar still shows it');
  assert.equal(await page.locator('#canvas .selected,#canvas .highlight').count(),0,'the P&ID highlights nothing');
  await domain(page,'electrical');
  assert.equal(await selectedPath(page),'plant/STATION/CAB-1/X1.1');
  assert.deepEqual(errors,[]);await page.close();
});

test('the electrical schematic draws wires in their insulation colour and never in the domain blue',async()=>{
  const {page,errors}=await open('methalox');
  const blue=await page.evaluate(()=>{const probe=document.createElement('span');probe.style.color='var(--electrical)';
    document.body.appendChild(probe);const colour=getComputedStyle(probe).color;probe.remove();return colour;});
  const strokes=()=>page.locator('#canvas :is(path.edge,path.wire-paint,.junction-dot)').evaluateAll(nodes=>
    nodes.map(one=>{const style=getComputedStyle(one);return one.tagName==='circle' ? style.fill : style.stroke;}));
  for (const scope of ['plant','plant/STATION/CAB-1','plant/VEHICLE/LOX monitoring/Pressure']) {
    if (scope!=='plant') await enter(page,scope);
    assert.equal(await page.locator('#canvas').getAttribute('data-domains'),'electrical');
    const drawn=await strokes();
    assert(drawn.length>0,scope);
    assert(!drawn.includes(blue),`${scope}: nothing is blue because it is electrical`);
  }
  // In CAB-1 the policy's wires are red, blue and white, and drawn so.
  await enter(page,'plant/STATION/CAB-1');
  const wire=await page.locator('#canvas g.wire-paint-group[data-wire-colour="RD"] path.wire-paint').first().evaluate(one=>
    [getComputedStyle(one).stroke,getComputedStyle(document.documentElement).getPropertyValue('--wire-RD').trim()]);
  const red=await page.evaluate(code=>{const probe=document.createElement('span');probe.style.color=code;
    document.body.appendChild(probe);const colour=getComputedStyle(probe).color;probe.remove();return colour;},wire[1] || '#d52b28');
  assert.equal(wire[0],red);
  // In the fluidic schematic the lines are neutral ink, not orange.
  await enter(page,'plant');
  await page.locator('[data-domain-choice="fluidic"]').click();await ready(page);
  const orange=await page.evaluate(()=>{const probe=document.createElement('span');probe.style.color='var(--fluidic)';
    document.body.appendChild(probe);const colour=getComputedStyle(probe).color;probe.remove();return colour;});
  assert(!(await strokes()).includes(orange),'the fluidic schematic is not orange');
  assert.deepEqual(errors,[]);await page.close();
});

test('no view draws a legend: each mark the legend explained says what it is where it is drawn',async()=>{
  const {page,errors}=await open('methalox');
  const none=async where=>assert.equal(await page.locator('#drawing-legend,.legend,.legend-entry').count(),0,`${where}: a legend`);
  // The root's electrical schematic: a net with nothing built on it.
  await none('plant electrical');
  assert.match(await hoverOf(page,'.logical-link'),/Nothing built: drawn as its net/);
  // Layout draws both domains, and a carrier says which it holds.
  await view(page,'layout');await none('plant layout');
  assert.match(await hoverOf(page,'.carrier.pipe .carrier-hit'),/Fluidic/);
  assert.match(await hoverOf(page,'.carrier.harness .carrier-hit'),/Harness/);
  // The harness's loom: a bundle says it is one.
  await enter(page,'plant/VEHICLE/W-VEH-1');await none('W-VEH-1 layout');
  assert.match(await hoverOf(page,'.route-casing'),/Harness bundle/);
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'layout');
  assert.deepEqual(errors,[]);await page.close();
  // A cable on its own, which stand-1's top level has between its bodies.
  const cabled=await open('explicit');
  await view(cabled.page,'layout');
  assert.match(await hoverOf(cabled.page,'.carrier.wiring:not(.harness) .carrier-hit'),/Electrical/);
  assert.deepEqual(cabled.errors,[]);await cabled.page.close();
  // A comparison: a thing added says so, in words.
  const compared=await open('two');
  assert.equal(await compared.page.locator('#drawing-legend,.legend-entry').count(),0);
  assert.match(await hoverOf(compared.page,'.added'),/Added since the previous build/);
  assert.deepEqual(compared.errors,[]);await compared.page.close();
});

test('the sidebar is as wide as its edge is dragged, keeps that width, and at its narrowest cuts no name off',async()=>{
  const {page,errors}=await open('methalox');
  const width=()=>page.locator('#inspector').evaluate(node=>Math.round(node.getBoundingClientRect().width));
  const before=await width();
  await drag(page,'#sidebar-edge',-140,0);
  assert.equal(await width(),before+140,'dragging the left edge widens the sidebar');
  await page.reload();await ready(page);
  assert.equal(await width(),before+140,'a reload keeps the width');
  // At its narrowest a row is still one line and stays inside the tab. The
  // first column, which names the row, is as wide as the table's longest
  // name, so no name is cut; any other value too long for its column ends
  // in an ellipsis and is whole in its hover text.
  await drag(page,'#sidebar-edge',2000,0);
  const narrowest=await width();
  assert.equal(narrowest,280);
  for (const path of ['plant/STATION/CAB-1/K1','plant/STATION/CAB-1/K5','plant/STATION/CAB-1/X1.1','plant/STATION/CAB-1',
    'plant/VEHICLE/W-VEH-1/W1','plant/VEHICLE/W-VEH-1/P1','plant/STATION/SKID-1/JB-1/X1.1']) {
    await pick(page,path);
    const cut=await page.evaluate(()=>{
      const panel=document.getElementById('tab-panel'), edge=panel.getBoundingClientRect().right, found=[];
      if (panel.scrollWidth>panel.clientWidth+1) found.push('the tab scrolls sideways');
      for (const cell of panel.querySelectorAll('td,th')) {
        const cuts=cell.scrollWidth>cell.clientWidth+1;
        if (cuts && cell.matches('.pin-table.ports td:first-child')) found.push(`a name is cut: ${cell.textContent}`);
        if (cuts && cell.matches('td') && cell.title!==cell.textContent) found.push(`cut and not whole on hover: ${cell.textContent}`);
        if (cell.getBoundingClientRect().right>edge+1) found.push(`outside: ${cell.textContent}`);
      }
      const heights=new Set([...panel.querySelectorAll('.pin-table tbody tr:not(.group-bar)')].map(row=>Math.round(row.getBoundingClientRect().height)));
      if (heights.size>1) found.push(`rows of ${[...heights].join(' and ')} px: one wraps`);
      return found;
    });
    assert.deepEqual(cut,[],path);
  }
  // The flight computer's longest field fits the first column.
  await pick(page,'plant/VEHICLE/AV-1/A1');
  const longest=page.locator('#tab-panel .pin-table.ports td:first-child',{hasText:'data_screen'}).first();
  assert.equal(await longest.evaluate(cell=>cell.scrollWidth<=cell.clientWidth),true);
  assert.deepEqual(errors,[]);await page.close();
});

test('the picture is as tall as its edge is dragged, and zooms, pans and fits',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/STATION/CAB-1/K2');
  const height=()=>page.locator('#picture').evaluate(node=>Math.round(node.getBoundingClientRect().height));
  const before=await height();
  await drag(page,'#picture-edge',0,-120);
  assert.equal(await height(),before+120,'dragging the upper edge up makes the picture taller');
  const tabs=await page.locator('#tabs').evaluate(node=>Math.round(node.getBoundingClientRect().top));
  await pick(page,'plant/STATION/CAB-1/X1.1');
  assert.equal(await height(),before+120,'the next selection keeps the height');
  assert.equal(await page.locator('#tabs').evaluate(node=>Math.round(node.getBoundingClientRect().top)),tabs);
  await pick(page,'plant/STATION/CAB-1/K2');
  const framing=()=>page.locator('#picture-frame svg').evaluate(node=>{
    const box=node.viewBox.baseVal;return {x:box.x,y:box.y,width:box.width,height:box.height};});
  const whole=await framing();
  assert.deepEqual(whole,{x:0,y:0,width:12,height:100},'a face opens whole');
  // With a margin: the drawing's box keeps clear of the frame's edges.
  const margins=await page.evaluate(()=>{
    const frame=document.getElementById('picture-frame').getBoundingClientRect(), box=document.querySelector('#picture-frame svg').getBoundingClientRect();
    return [box.left-frame.left,box.top-frame.top,frame.right-box.right,frame.bottom-box.bottom].map(Math.round);
  });
  assert(margins.every(one=>one>=16),`margins ${margins}`);
  // The wheel zooms about the pointer.
  const frame=await page.locator('#picture-frame').boundingBox();
  await page.mouse.move(frame.x+frame.width/2,frame.y+frame.height/2);
  for (let n=0;n<3;n++) await page.mouse.wheel(0,-300);
  const zoomed=await framing();
  assert(zoomed.width<whole.width/2,`zoomed to ${zoomed.width} of ${whole.width}`);
  // Every pin name on the EL1008's face can be read: none is drawn smaller
  // than body text, and no two overlap.
  const labels=await page.locator('#picture-frame .region-label').evaluateAll(texts=>texts.map(text=>{
    const box=text.getBoundingClientRect();return {name:text.textContent,top:box.top,bottom:box.bottom,left:box.left,right:box.right};}));
  assert.equal(labels.length,8);
  for (const one of labels) assert(one.bottom-one.top>=11,`${one.name} is ${one.bottom-one.top}px tall`);
  for (const [n,a] of labels.entries()) for (const b of labels.slice(n+1))
    assert(a.bottom<=b.top||b.bottom<=a.top||a.right<=b.left||b.right<=a.left,`${a.name} and ${b.name} overlap`);
  // A drag pans.
  await page.mouse.down();await page.mouse.move(frame.x+frame.width/2,frame.y+frame.height/2+80,{steps:5});await page.mouse.up();
  const panned=await framing();
  assert(panned.y<zoomed.y,'dragging down shows what is above');
  assert.equal(panned.width,zoomed.width,'a pan does not zoom');
  // Fit shows the whole face again.
  await page.locator('#picture-fit').click();
  assert.deepEqual(await framing(),whole);
  assert.deepEqual(errors,[]);await page.close();
});

test('a wire, a core, a terminal on one node and a net in a table highlight it in Schematic and Layout',async()=>{
  const {page,errors}=await open('methalox');
  const highlighted=async(what,layoutHas)=>{
    const shown=await state(page);
    assert.notEqual(shown.followed,'',`${what} highlights its node`);
    assert.equal(await page.locator('#canvas').getAttribute('data-following'),'true');
    assert(Number(await page.locator('#canvas').getAttribute('data-highlighted'))>0);
    assert.equal(await page.locator('#followed').isVisible(),true,'the bottom bar names it');
    await view(page,'layout');
    assert.equal((await state(page)).followed,shown.followed,`${what}: the highlight stays in Layout`);
    assert.equal(await page.locator('#canvas').getAttribute('data-following'),'true');
    assert(await page.locator(`#canvas ${layoutHas}`).count()>0,`${what}: Layout marks ${layoutHas}`);
    await page.keyboard.press('Escape');await ready(page);
    assert.equal((await state(page)).followed,'','Esc stops the highlighting');
    assert.equal(await page.locator('#canvas').getAttribute('data-following'),null);
    assert.equal((await state(page)).selected,shown.selected,'and changes nothing else');
    await view(page,'schematic');
  };
  await enter(page,'plant/STATION/CAB-1');
  // A conductor.
  await clickRoute(page,'#canvas g[data-connections="plant/STATION/CAB-1/connection:W1"] .edge-hit');await ready(page);
  assert.equal(await selectedPath(page),'connections:plant/STATION/CAB-1/connection:W1');
  await highlighted('a conductor','.panel-part.highlight');
  // A terminal on one node.
  await page.locator('#canvas g[data-instance="plant/STATION/CAB-1/X1.1"] rect.box').first().dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),'plant/STATION/CAB-1/X1.1');
  await highlighted('a terminal on one node','.panel-part.highlight');
  // A component on several nodes highlights nothing.
  await page.locator('#canvas g[data-instance="plant/STATION/CAB-1/K1"] rect.box').first().dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),'plant/STATION/CAB-1/K1');
  assert.equal((await state(page)).followed,'','a component on several nodes highlights nothing');
  // A net clicked in a table.
  await page.locator('#tab-panel tr[data-net] td:first-child').first().click();await ready(page);
  await highlighted('a net in a table','.panel-part.highlight');
  // A conductor of a cable, in the harness's drawing; the harness's Layout
  // exposes it.
  await enter(page,'plant/VEHICLE/LOX monitoring/Pressure');
  await clickRoute(page,'#canvas g[data-connections="plant/VEHICLE/W-VEH-1/connection:W1.1"] .edge-hit');await ready(page);
  assert.equal(await selectedPath(page),'connections:plant/VEHICLE/W-VEH-1/connection:W1.1');
  const core=await state(page);
  assert.equal(core.followed,'plant/VEHICLE/W-VEH-1/connection:W1.1','a conductor is followed on its own');
  await enter(page,'plant/VEHICLE/W-VEH-1');
  assert.equal((await state(page)).followed,core.followed,'the highlight stays in Layout');
  assert(await page.locator('#canvas .route-conductor').count()>0,'the loom exposes the conductor');
  await page.keyboard.press('Escape');await ready(page);
  assert.equal((await state(page)).followed,'');
  // A line where nothing is built is the net: it selects the net and
  // highlights its node.
  await enter(page,'plant');await view(page,'schematic');
  const at=await state(page);
  await clickRoute(page,'#canvas g[data-edge-id]:has(.edge-hit[aria-label="mains.L"]) .edge-hit');await ready(page);
  const line=await state(page);
  assert.notEqual(line.followed,'');
  assert.deepEqual(line,{...at,followed:line.followed,selected:'nets:plant/net:mains.L'});
  assert.deepEqual(errors,[]);await page.close();
});
test('a module looks the same opened as selected from its parent, its findings included',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/STATION/CAB-1');
  const outside=await sidebarWhole(page);
  assert.match(outside.tabs.find(([tab])=>tab==='Findings')[1],/^[1-9]\d*$/,'its findings counted');
  await enter(page,'plant/STATION/CAB-1');
  assert.equal(await selectedPath(page),'');
  assert.deepEqual(await sidebarWhole(page),outside);
  await page.locator('#tab-bar .tab[data-tab="Findings"]').click();
  assert.match(await page.locator('#tab-panel').textContent(),/panel-fit/,'the cabinet\'s own finding is seen from inside');
  assert.deepEqual(errors,[]);await page.close();
});

// Identity details stay in the same order, with no gaps for absent fields.
test('the inspector shows only the populated identity lines, in order',async()=>{
  const {page,errors}=await open('methalox');
  const lines=()=>page.locator('#identity > *').evaluateAll(nodes=>nodes.map(one=>{
    const box=one.getBoundingClientRect();
    const copy=one.cloneNode(true);copy.querySelectorAll('button').forEach(control=>control.remove());
    return [one.dataset.line,Math.round(box.top),Math.round(box.height),copy.textContent];
  }));
  const seen=[];
  const record=async what=>{
    const now=await lines();
    assert.deepEqual(now.map(([line])=>line),['name','type','where','purpose'],what);
    seen.push([what,now]);
  };
  for (const path of ['plant/VEHICLE/AV-1/J1','plant/VEHICLE/PT-101','plant/STATION/CAB-1/K4','plant/VEHICLE/FV-101',
    'plant/VEHICLE/TK-101','plant/VEHICLE/AV-1','plant/STATION/CAB-1','plant/VEHICLE/W-VEH-1/W1']) {
    await pick(page,path);await record(path);
  }
  await searchFor(page,'W5','connections','plant/STATION/CAB-1/connection:W5');await record('W5');
  await searchFor(page,'W1/1','connections','plant/VEHICLE/W-VEH-1/connection:W1.1');await record('W1/1');
  await searchFor(page,'+24V-F','nets','plant/STATION/CAB-1/net:+24V-F');await record('+24V-F');
  await enter(page,'plant/VEHICLE/W-VEH-1');await view(page,'layout');
  await page.locator('#canvas [data-section="S1"] .route-hit').dispatchEvent('click');await ready(page);
  await record('section S1');
  await enter(page,'plant/STATION/CAB-1');
  await page.locator('#canvas [data-rail] rect.panel-rail').first().dispatchEvent('click');await ready(page);
  await record('a rail');
  for (const [what,now] of seen) {
    let bottom=0;
    for (const [line,top,height,value] of now) {
      if (!value) {
        assert.equal(height,0,what+' reserves space for an empty '+line);
        continue;
      }
      assert(height>0&&top>=bottom&&top-bottom<=4,what+' '+line);
      bottom=top+height;
    }
  }
  for (const [what,now] of seen) for (const [,,,text] of now)
    assert(!/^(Name|Type|Where|Parent|Purpose|Attributes|Tag)\b/.test(text),`${what}: a labelled line, ${text}`);
  const text=what=>seen.find(([one])=>one===what)[1].map(one=>one[3]);
  // A part's type is its kind and the product it is; an assembly's, its
  // kind and its sheet.
  assert.deepEqual(text('plant/VEHICLE/AV-1/J1'),['J1','Connector · D38999/20FC98PN','plant / VEHICLE / AV-1','LOX tank']);
  assert.deepEqual(text('plant/VEHICLE/PT-101'),['PT-101','Sensor · Druck UNIK5000F','plant / VEHICLE','LOX tank pressure']);
  assert.deepEqual(text('plant/STATION/CAB-1/K4'),['K4','Io module · Beckhoff EL3054','plant / STATION / CAB-1','PT-301 and PT-302 loops']);
  assert.deepEqual(text('plant/VEHICLE/FV-101'),['FV-101','Solenoid valve · Moog 54X135','plant / VEHICLE','LOX fill valve']);
  assert.deepEqual(text('plant/VEHICLE/TK-101'),['TK-101','Vessel','plant / VEHICLE','LOX tank']);
  assert.deepEqual(text('plant/VEHICLE/AV-1'),['AV-1','Avionics box · vehicle/avionics/avionics.star','plant / VEHICLE','']);
  assert.equal(text('plant/STATION/CAB-1')[1],'Control cabinet · station/cabinet.star');
  assert.equal(await page.locator('#identity .identity-kind').count(),0,'an assembly\'s kind is its type, not a tag');
  assert.deepEqual(text('section S1').slice(0,3),['S1','Harness section','plant / VEHICLE / W-VEH-1']);
  assert.deepEqual(text('W1/1'),['W1/1','Conductor','plant / VEHICLE / W-VEH-1 / W1','']);
  assert.deepEqual(text('+24V-F'),['+24V-F','Electrical net','plant / STATION / CAB-1','class dc24v']);
  assert.deepEqual(text('a rail').slice(0,1),['Rail R1']);
  // A conductor's values are its attributes, in About.
  await searchFor(page,'W5','connections','plant/STATION/CAB-1/connection:W5');
  await page.locator('#tab-bar .tab[data-tab="About"]').click();
  const values=(await aboutBlocks(page))[1].values.map(([,value])=>value).join(' · ');
  assert.match(values,/mm2 · .*mm/);
  assert.deepEqual(errors,[]);await page.close();
});

// Whatever runs between two ends is called what its part is: a wire, a
// core, a tube. A tube in the P&ID is never a wire.
test('a pipe and a conductor each say what they are',async()=>{
  const {page,errors}=await open('methalox');
  for (const [text,id,type] of [['L-101','plant/VEHICLE/connection:L-101','Pipe'],['W5','plant/STATION/CAB-1/connection:W5','Conductor'],
    ['W1/1','plant/VEHICLE/W-VEH-1/connection:W1.1','Conductor']]) {
    await searchFor(page,text,'connections',id);
    assert.equal(await page.locator('#identity [data-line="type"]').textContent(),type,id);
  }
  await page.locator('[data-domain-choice="fluidic"]').click();await ready(page);
  await page.locator('#canvas g[data-connections="plant/connection:H-1"] .edge-hit').first().dispatchEvent('click');await ready(page);
  assert.equal(await page.locator('#identity [data-line="type"]').textContent(),'Pipe');
  assert.doesNotMatch(await page.locator('#inspector').innerText(),/\bwire\b/i,'nothing calls the pipe a wire');
  assert.deepEqual(errors,[]);await page.close();
});

test('cabinet pin rims scale down with their cavities and markings return when there is room',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/STATION/CAB-1');await view(page,'layout');
  await page.locator('#fit').click();
  const pin=page.locator('#canvas [data-placed="plant/STATION/CAB-1/K3"] .pin-region.wired').first();
  const measure=()=>pin.evaluate(one=>({
    size:one.getBoundingClientRect().width, rim:parseFloat(getComputedStyle(one).strokeWidth),
    label:Number(getComputedStyle(one.nextElementSibling).opacity),
  }));
  const small=await measure();
  assert.ok(small.rim>0 && small.rim<=small.size/4,'the centre stays open at fit');
  assert.equal(small.label,0);
  for(let n=0;n<9;n++) await page.locator('#zoom-in').click();
  const large=await measure();
  assert.ok(large.rim>small.rim && large.rim<=2.5);
  assert.equal(large.label,1);
  await page.locator('#fit').click();
  assert.deepEqual(await measure(),small);
  assert.deepEqual(errors,[]);await page.close();
});

// A pin is a way in wherever a part is drawn with its pins: on its face on
// the cabinet's plate, and on its card in Schematic.
test('a port on a part in the cabinet Layout and its pin in Schematic select the part and highlight the port',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/STATION/CAB-1');await view(page,'layout');
  // Output 1, the door lamp's: alone on its node in K3.
  const region=page.locator('#canvas g[data-placed="plant/STATION/CAB-1/K3"] .pin-region[role="button"][data-port-id="plant/STATION/CAB-1/K3:1"]');
  const port=await region.getAttribute('data-port-id');
  await region.dispatchEvent('click');await ready(page);
  const there=await state(page);
  assert.equal(there.selected,'plant/STATION/CAB-1/K3');
  assert.notEqual(there.followed,'');
  assert.equal(await page.locator(`#tab-panel tr.highlight[data-port-id="${port}"]`).count(),1,'its row is marked');
  assert.equal(await page.locator('#tab-panel tr.highlight').count(),1,'and no other');
  await page.keyboard.press('Escape');await ready(page);
  await pick(page,'plant/STATION/CAB-1/K1');
  await view(page,'schematic');
  await page.locator(`#canvas [data-instance="plant/STATION/CAB-1/K3"] rect.socket[data-port-id="${port}"]`).dispatchEvent('click');await ready(page);
  const here=await state(page);
  assert.equal(here.selected,'plant/STATION/CAB-1/K3');
  assert.equal(here.followed,there.followed,'the same port, the same node');
  assert.equal(await page.locator(`#tab-panel tr.highlight[data-port-id="${port}"]`).count(),1);
  assert.deepEqual(errors,[]);await page.close();
});

test('the label of every view and domain button is centred in it',async()=>{
  const {page,errors}=await open('methalox');
  const offsets=await page.locator('[data-region="toolbar"] :is(.view-tab,.toolbar-choice)').evaluateAll(buttons=>buttons.map(one=>{
    const box=one.getBoundingClientRect(), range=document.createRange();
    range.selectNodeContents(one);
    const text=range.getBoundingClientRect();
    return [one.textContent,Math.abs((text.top+text.height/2)-(box.top+box.height/2))];
  }));
  assert(offsets.length>=5,offsets.join());
  for (const [label,off] of offsets) assert(off<=1,`${label} is ${off} px off centre`);
  assert.deepEqual(errors,[]);await page.close();
});

test('no control in the toolbar moves when the view changes',async()=>{
  const {page,errors}=await open('methalox');
  // Each control on screen, by its name, and where its left edge is.
  const edges=()=>page.locator('[data-region="toolbar"] button').evaluateAll(buttons=>Object.fromEntries(buttons
    .filter(one=>one.getClientRects().length && getComputedStyle(one).visibility!=='hidden')
    .map(one=>[one.id || one.getAttribute('aria-label') || one.textContent,Math.round(one.getBoundingClientRect().left)])));
  const schematic=await edges();
  assert('Electrical' in schematic,'the domain switch is there in Schematic');
  assert('collapse-all' in schematic && 'expand-all' in schematic,'and so are collapse and expand all');
  for (const name of ['layout','bom','source','validation']) {
    await view(page,name);
    const here=await edges();
    // The shared lens stays put. Only the frame controls leave.
    assert('Electrical' in here && !('collapse-all' in here),name);
    for (const [control,left] of Object.entries(here)) if (control in schematic)
      assert.equal(left,schematic[control],`${control} in ${name}`);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('a harness connector stands at the end of its branch, and a ground lead runs from its splice to a ring lug',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/VEHICLE/W-VEH-1');await view(page,'layout');
  const placed=await page.evaluate(()=>{
    const ends=[...document.querySelectorAll('#canvas g[data-section] path.route-casing')].map(path=>{
      const n=path.getAttribute('d').match(/-?[\d.]+/g).map(Number);return [[n[0],n[1]],[n[2],n[3]]];});
    return Object.fromEntries([...document.querySelectorAll('#canvas g[data-placed]')].map(group=>{
      const [x,y]=group.getAttribute('transform').match(/translate\(([-\d.]+),([-\d.]+)\)/).slice(1).map(Number);
      const runs=ends.filter(end=>end.some(([px,py])=>Math.hypot(px-x,py-y)<.5)).length;
      return [group.dataset.placed.split('/').at(-1).replace(/^connection:/,''),{glyph:group.dataset.glyph,runs}];
    }));
  });
  // One run reaches each plug: no conductor runs on through it.
  for (const name of ['P1','P2','P3','P4','P5','P6','P7','P8','P9','P10','P11','P12'])
    assert.deepEqual(placed[name],{glyph:'connector',runs:1},name);
  // The umbilical plate's receptacle has the run from the harness and the
  // run on to SP3, where the RS-485 screen meets its ground lead.
  assert.deepEqual(placed['J-UMB'],{glyph:'connector',runs:2},'J-UMB');
  // Each valve-return splice takes its trunk and leaves to its two valves.
  for (const name of ['SP1','SP2']) assert.equal(placed[name]?.runs,3,name);
  // W29 ends as a conductor's end, at the end of its own run from SP3:
  // there it leaves the harness for the structure's ground stud.
  assert.equal(placed['SP3']?.runs,2,'SP3');
  assert.deepEqual(placed['W29'],{glyph:'ring',runs:1},'W29');
  assert.equal(await page.locator('[data-section-caption="S19"] .route-name').textContent(),'S19 · W27 screen');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-methalox-harness.png')});
  assert.deepEqual(errors,[]);await page.close();
});

test('a measured cabinet keeps its hardware in place and places nothing it was not told where',async()=>{
  const graph=JSON.parse(readFileSync(artifact('placements','design.json'),'utf8'));
  assert(!(graph.derived.findings || []).some(one=>one.check.startsWith('route-')),
    'a placement-only cabinet never triggers harness route checks');
  const {page,errors}=await open('placements');
  await enter(page,'plant/CAB-1');await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'panel');
  assert.equal(await page.locator('#canvas').getAttribute('data-availability'),'partial');
  // UNPLACED is real hardware with no recorded position: never placed.
  assert.equal(await page.locator('#canvas [data-placed="plant/CAB-1/UNPLACED"]').count(),0);
  assert.equal(await page.locator('#canvas [data-placed]').count(),4);
  await page.locator('#canvas [data-placed="plant/CAB-1/V1"] rect.box').click();await ready(page);
  assert.equal(await selectedPath(page),'plant/CAB-1/V1');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-placements.png')});
  // Enter an unplaced board on its schematic. Explicitly choosing Layout
  // still exposes the missing board information.
  await enter(page,'plant/CAB-1/PCB-1');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'schematic');
  await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'board');
  assert.equal(await page.locator('#canvas').getAttribute('data-availability'),'unavailable');
  assert.equal(await page.locator('#canvas .board-sheet').count(),0);
  assert.match(await page.locator('#view-note').textContent(),/plant\/CAB-1\/PCB-1 has no layout yet/);
  await enter(page,'plant/EMPTY');await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'panel');
  assert.equal(await page.locator('#canvas').getAttribute('data-availability'),'ready');
  assert.equal(await page.locator('#canvas [data-placed]').count(),0);
  assert.deepEqual(errors,[]);await page.close();
});
