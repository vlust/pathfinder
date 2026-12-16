// The sidebar: its regions and zones, the tabs, pinouts and channels of a selection, and selecting from the drawing and the tables.
import test, {before, after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import {setUp, tearDown, browser, build, artifact, theme, ready, open, browse, enter, view, domain, selectedPath, follow, pick, sidebar, PART_TABS, widen, pinout, pinRow, aboutBlocks, state, sidebarText, crumbs, tableRows, headings, faces, side, searchFor} from './browser.mjs';

before(setUp);
after(tearDown);
// The screen is five regions, and each holds only what its row of the brief
// allows: the tree search and instances; the toolbar the view
// switch, the domain switch and zoom; the drawing the drawing and no legend;
// the bottom bar what is followed, the findings, the comments, freshness
// and the theme.
test('each of the four regions holds only what its row allows',async()=>{
  const {page,errors}=await open('methalox');
  const regions=await page.evaluate(()=>[...document.querySelectorAll('[data-region]')].map(one=>one.dataset.region));
  assert.deepEqual(regions,['toolbar','drawing','sidebar','bottom']);
  // Nothing is drawn outside them.
  const outside=await page.evaluate(()=>[...document.body.children].filter(one=>
    !['SCRIPT','DIALOG','PF-DIALOG'].includes(one.tagName) && !one.matches('.workspace,[data-region],#browser,#tree-preview')).map(one=>one.outerHTML.slice(0,80)));
  assert.deepEqual(outside,[]);
  assert.equal(await page.locator('body > header, .workspace > header, main > header').count(),0);
  const children=region=>page.locator(`[data-region="${region}"]`).evaluate(node=>
    [...node.children].filter(one=>!one.hidden).map(one=>one.id));
  assert.deepEqual(await children('toolbar'),['view-choices','source-tool','domain-choices','frames','zoom']);
  assert.deepEqual(await children('drawing'),['breadcrumb','components']);
  assert.deepEqual(await page.locator('[data-region="bottom"]').evaluate(node=>[...node.children].map(one=>one.id)),
    ['followed','finding-counts','comments-open','freshness','theme']);
  // No label names a control whose options name themselves, and nothing says
  // where you are: the breadcrumb and the pressed choice already do.
  const words=await page.locator('body').evaluate(node=>node.innerText);
  for (const label of ['View','Domains','Appearance','Viewing','Instances','Help'])
    assert(!new RegExp(`(^|\\n)${label}(\\n|$)`).test(words),`no "${label}" label`);
  assert.equal(await page.locator('#crumbs .crumb').first().textContent(),'plant');
  // The browser holds nothing about the selection.
  await pick(page,'plant/MAINS');await browse(page);
  assert.equal(await page.locator('#browser .selected,#browser .on-trace,#browser [aria-pressed="true"]').count(),0);
  await page.keyboard.press('Escape');
  assert.equal(await page.locator('#browser').isHidden(),true,'Esc puts it away');
  // The toolbar holds controls only; the drawing holds no sentence.
  assert.deepEqual(await page.locator('[data-region="toolbar"] :is(p,label,span:not([id]))').allTextContents(),[]);
  assert.equal(await page.locator('[data-region="drawing"] p').count(),0);
  // The bottom bar: findings in this scope as counts that open Validation,
  // build freshness, and the theme at the right end without a label.
  // Each count is a mark and a number, as an editor counts its problems.
  assert.match(await page.locator('#count-fail').getAttribute('aria-label'),/^\d+ failed$/);
  assert.match(await page.locator('#count-insufficient').getAttribute('aria-label'),/^\d+ insufficient$/);
  assert.match(await page.locator('#count-insufficient').textContent(),/^\d+$/);
  assert.equal(await page.locator('#finding-counts svg.outcome-mark').count(),2);
  assert.equal(await page.locator('#freshness').textContent(),'Saved build');
  assert.match(await page.locator('#freshness').getAttribute('title'),/Opened from a file/,'the word says what it means on hover');
  await page.locator('#count-insufficient').click();await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'validation');
  assert.equal(await page.locator('[data-region="sidebar"]').isVisible(),true);
  await theme(page,'dark');
  assert.equal(await page.evaluate(()=>document.documentElement.dataset.theme),'dark');
  const bar=await page.locator('[data-region="bottom"]').boundingBox(), toggle=await page.locator('#theme').boundingBox();
  assert(Math.abs(bar.x+bar.width-(toggle.x+toggle.width))<20,'the theme switch is at the right end');
  assert.deepEqual(errors,[]);await page.close();
});

// The drawing and the sidebar meet on one hairline: the sidebar's edge,
// drawn in the line colour, not the paper behind it.
test('a hairline divides the drawing from the sidebar',async()=>{
  const {page,errors}=await open('methalox');
  const seam=await page.locator('#sidebar-edge').evaluate(edge=>({
    width:edge.getBoundingClientRect().width,
    colour:getComputedStyle(edge).backgroundColor,
    paper:getComputedStyle(document.getElementById('drawing-pane')).backgroundColor}));
  assert.equal(seam.width,1);
  assert.notEqual(seam.colour,seam.paper,'the seam is not painted as paper');
  assert.deepEqual(errors,[]);
});
// A page first opened narrow stacks the sidebar under the drawing: its
// identity, its tabs at their own height and the picture follow one another,
// each whole, under a seam, and the page past them is paper.
test('a narrow page stacks the sidebar under the drawing, every zone whole',async()=>{
  const page=await browser.newPage({viewport:{width:780,height:1000}});
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.goto(pathToFileURL(artifact('methalox','index.html')).href);await ready(page);
  // A part, so the view is one of the zones.
  await pick(page,'plant/STATION/CAB-1/K2');
  const zones=await page.evaluate(()=>{
    const box=id=>{const r=document.getElementById(id).getBoundingClientRect();return {top:r.top,bottom:r.bottom,height:r.height};};
    const pane=document.getElementById('sidebar-pane');
    return {drawing:box('drawing-pane'),identity:box('identity'),tabs:box('tabs'),picture:box('picture'),
      seam:getComputedStyle(pane).borderTopColor,paper:getComputedStyle(document.getElementById('drawing-pane')).backgroundColor,
      body:getComputedStyle(document.body).backgroundColor};
  });
  assert(zones.identity.height>0,'the identity is drawn');
  assert(zones.identity.top>=zones.drawing.bottom,'the sidebar is under the drawing');
  assert(zones.tabs.top>=zones.identity.bottom-1&&zones.picture.top>=zones.tabs.bottom-1,'no zone covers the next');
  assert(zones.tabs.height>300,'the tabs keep their own height');
  assert.notEqual(zones.seam,zones.paper,'a seam divides the drawing from the sidebar');
  assert.equal(zones.body,zones.paper,'past the page is paper');
  assert.deepEqual(errors,[]);
  await page.close();
});
test('every selection shows its zones, a module no view, and its tabs always in their order',async()=>{
  const {page,errors}=await open('methalox');
  const ZONES=['identity','tabs','picture'], MODULE=['identity','tabs'];
  // Opening a sheet selects nothing: the sidebar is the opened module, its
  // ports its io, so its first tab says IO.
  let shown=await sidebar(page);
  assert.equal(shown.selection,'none');
  assert.deepEqual(shown.zones,MODULE);
  assert.equal(shown.name,'plant');
  assert.deepEqual(shown.tabs,PART_TABS);
  assert.deepEqual(shown.labels,['IO','Channels','About','Findings']);
  for (const [path,kind,columns,label,channels] of [
    ['plant/STATION/CAB-1/K1','component',['Pin','Signal','Via','To','Net','Description'],'Pinout',false],
    ['plant/STATION/CAB-1/K2','component',['Pin','Signal','Via','To','Net','Description'],'Pinout',true],
    ['plant/VEHICLE/TK-101','component',['Port','Via','To','Line','Description'],'Pinout',false],
    ['plant/STATION/CAB-1','module',['Io','Signal','Via','To','Net','Description'],'IO',true],
  ]) {
    await pick(page,path);
    shown=await sidebar(page);
    assert.equal(shown.selection,kind,path);
    assert.deepEqual(shown.zones,kind==='module'?MODULE:ZONES,path);
    const powered=['plant/STATION/CAB-1/K1','plant/STATION/CAB-1/K2'].includes(path);
    assert.deepEqual(shown.tabs,powered?['Pinout','Channels','Power','About','Findings']:PART_TABS,path);
    assert.equal(shown.labels[0],label,path);
    // Channels is dimmed, in its place, where there are none.
    assert.equal(shown.dimmed.includes('Channels'),!channels,path);
    assert(!shown.dimmed.includes('Pinout'),path);
    assert.deepEqual(shown.columns,columns,path);
  }
  // A part with no findings has its Findings tab dimmed and uncounted; one
  // with findings counts them beside its name.
  await pick(page,'plant/VEHICLE/QD-101');
  const count=()=>page.locator('#tab-bar .tab[data-tab="Findings"] .tab-count').allTextContents();
  assert.deepEqual(await count(),[]);
  assert((await sidebar(page)).dimmed.includes('Findings'));
  await pick(page,'plant/VEHICLE/AV-1/J1');
  assert.match((await count()).join(),/^[1-9]\d*$/);
  assert(!(await sidebar(page)).dimmed.includes('Findings'));
  // A cable: its conductors.
  await pick(page,'plant/VEHICLE/W-VEH-1/W1');
  shown=await sidebar(page);
  assert.equal(shown.selection,'cable');
  assert.deepEqual(shown.zones,ZONES);
  assert.deepEqual(shown.tabs,['Conductors','About','Findings']);
  assert.deepEqual(shown.columns,['Connection','Signal','From','To']);
  // A conductor: what it builds and where it runs, and its one row.
  await searchFor(page,'W1/1','connections','plant/VEHICLE/W-VEH-1/connection:W1.1');
  shown=await sidebar(page);
  assert.equal(shown.selection,'connection');
  assert.deepEqual(shown.zones,ZONES);
  assert.deepEqual(shown.tabs,['Ends','About','Findings']);
  assert.deepEqual(shown.columns,['Connection','Signal','From','To']);
  // It names the sections it runs through, from end a.
  assert.deepEqual(await page.locator('#tab-panel .connection-facts [data-section]').evaluateAll(links=>links.map(one=>one.dataset.section)),
    ['S5','S4','S1']);
  // A net: the connections that build it.
  await searchFor(page,'+24V-F','nets','plant/STATION/CAB-1/net:+24V-F');
  shown=await sidebar(page);
  assert.deepEqual([shown.selection,shown.zones,shown.tabs],['net',ZONES,['Connections','About','Findings']]);
  // A harness section: what it carries, under a tab named Carries.
  await enter(page,'plant/VEHICLE/W-VEH-1');await view(page,'layout');
  await page.locator('#canvas [data-section="S4"] .route-hit').dispatchEvent('click');await ready(page);
  shown=await sidebar(page);
  assert.equal(shown.selection,'section');
  assert.deepEqual(shown.zones,ZONES);
  assert.deepEqual(shown.tabs,['Carries','About','Findings']);
  assert.deepEqual(shown.dimmed,['Findings']);
  assert.deepEqual(shown.columns,['Connection','Signal','From','To']);
  // Mounting hardware is a part with no pins: a part's four tabs, Pinout,
  // Channels and Findings dimmed, and About shown.
  await enter(page,'plant/STATION/CAB-1');await view(page,'layout');
  await page.locator('#canvas [data-rail] rect.panel-rail').first().dispatchEvent('click');await ready(page);
  shown=await sidebar(page);
  assert.equal(shown.selection,'mounting');
  assert.deepEqual(shown.zones,ZONES);
  assert.deepEqual(shown.tabs,PART_TABS);
  assert.deepEqual(shown.dimmed,['Pinout','Channels','Findings']);
  assert.equal(shown.shown,'About');
  assert.deepEqual(await page.locator('#tab-panel .doc-block h3').allTextContents(),['In this project','Attributes','The part']);
  // No disclosure, no collapsible section and no free heading anywhere.
  for (const path of ['plant/STATION/CAB-1/K1','plant/STATION/CAB-1','plant/VEHICLE/W-VEH-1/W1']) {
    await pick(page,path);
    for (const tab of await page.locator('#tab-bar .tab').all()) {
      await tab.click();
      assert.equal(await page.locator('#inspector details,#inspector summary').count(),0);
      const headings=await page.locator('#inspector :is(h1,h2,h3,h4)').allTextContents();
      assert(headings.every(one=>['In this project','Attributes','The part','The sheet'].includes(one)),`free heading: ${headings}`);
    }
  }
  assert.deepEqual(errors,[]);await page.close();
});

// A dimmed tab says it has nothing by being dimmed: pressed, it shows an
// empty panel, with no sentence in it. The tab chosen is the reader's and
// carries over to the next selection where it has something to show.
test('a dimmed tab is pressed to an empty panel, and the chosen tab carries over to the next selection',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/VEHICLE/AV-1/J1');
  const channels=page.locator('#tab-bar .tab[data-tab="Channels"]');
  await channels.click();
  assert.equal(await channels.getAttribute('aria-selected'),'true');
  assert.equal(await page.locator('#tab-panel').evaluate(node=>node.innerText.trim()),'','nothing explains the empty tab');
  assert.equal(await page.locator('#tab-panel *').count(),0);
  // About, chosen on a part, stays chosen on the next.
  await page.locator('#tab-bar .tab[data-tab="About"]').click();
  for (const path of ['plant/VEHICLE/PT-101','plant/STATION/CAB-1','plant/VEHICLE/TK-101']) {
    await pick(page,path);
    assert.equal((await sidebar(page)).shown,'About',path);
  }
  // Findings, chosen where there are some, gives way to the first tab with
  // something where there are none, and is chosen again where there are.
  await pick(page,'plant/VEHICLE/AV-1/J1');
  await page.locator('#tab-bar .tab[data-tab="Findings"]').click();
  await pick(page,'plant/VEHICLE/QD-101');
  assert.equal((await sidebar(page)).shown,'Pinout');
  await pick(page,'plant/VEHICLE/PT-101');
  assert.equal((await sidebar(page)).shown,'Findings');
  // A part's first tab and any other selection's are one choice: Pinout
  // chosen on a part shows a cable its conductors.
  await page.locator('#tab-bar .tab[data-tab="Pinout"]').click();
  await pick(page,'plant/VEHICLE/W-VEH-1/W1');
  assert.equal((await sidebar(page)).shown,'Conductors');
  assert.deepEqual(errors,[]);await page.close();
});

test('a module lists its io and no pin of anything inside it',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/STATION/CAB-1');
  const rows=await page.locator('#tab-panel table.connections tbody tr[data-io]').evaluateAll(rows=>rows.map(row=>row.dataset.io));
  // One row per io field, in the order the sheet declares them.
  assert.deepEqual(rows.slice(0,5),['mains.L','mains.N','mains.PE','field.pin1','field.pin2']);
  assert.deepEqual(rows.slice(-7),['umbilical.pin5','umbilical.pin6','power.gndp','power.gnds','power.fe','power.us','power.up']);
  assert.equal(rows.length,18);
  await domain(page,'network');
  assert.deepEqual(await page.locator('#tab-panel [data-io]').evaluateAll(rows=>rows.map(row=>row.dataset.io)),['ethercat']);
  await domain(page,'electrical');
  assert.equal(await page.locator('#tab-panel [data-port-id]').count(),0);
  // What each io reaches is outside the module.
  const reached=await page.locator('#tab-panel table.connections [data-select]').evaluateAll(links=>links.map(one=>one.dataset.select));
  assert(reached.length && reached.every(path=>!path.startsWith('plant/STATION/CAB-1/')),reached.join());
  assert.deepEqual(errors,[]);await page.close();
});

test('one domain lens chooses the pinout and preview, with a labelled fallback for a part outside it',async()=>{
  const {page,errors}=await open('methalox');
  await widen(page,700);
  await pick(page,'plant/VEHICLE/FV-101');
  let shown=await pinout(page);
  assert.deepEqual(shown.map(one=>one.domain),['electrical']);
  assert.deepEqual(shown[0].headings,['Pin','Signal','Via','To','Net','Description']);
  assert.deepEqual(shown[0].loose.concat(...shown[0].groups.map(one=>one.rows)).sort(),
    ['plant/VEHICLE/FV-101:face.A','plant/VEHICLE/FV-101:face.B','plant/VEHICLE/FV-101:face.C','plant/VEHICLE/FV-101:shell']);
  await domain(page,'fluidic');
  shown=await pinout(page);
  assert.deepEqual(shown.map(one=>one.domain),['fluidic']);
  assert.deepEqual(shown[0].headings,['Port','Via','To','Line','Description']);
  assert.deepEqual(shown[0].loose,['plant/VEHICLE/FV-101:a','plant/VEHICLE/FV-101:b']);
  assert.equal(await page.locator('#tab-panel .domain-band,#picture-faces').count(),0);
  await pick(page,'plant/STATION/CAB-1/K4');
  assert.deepEqual((await pinout(page)).map(one=>one.domain),['electrical']);
  assert.equal(await page.locator('#tab-panel .domain-band').textContent(),'Electrical');
  assert.equal(await page.locator('#canvas').getAttribute('data-domains'),'fluidic');
  await pick(page,'plant/VEHICLE/TK-101');
  assert.equal(await page.locator('#tab-panel .domain-band').count(),0);
  assert.deepEqual((await pinout(page))[0].loose,['plant/VEHICLE/TK-101:N1','plant/VEHICLE/TK-101:N2','plant/VEHICLE/TK-101:N4','plant/VEHICLE/TK-101:well1']);
  await domain(page,'electrical');
  // The domains' tables hold no word that explains a state or a control.
  for (const path of ['plant/VEHICLE/AV-1/J1','plant/VEHICLE/PT-101','plant/STATION/CAB-1/K4','plant/VEHICLE/FV-101','plant/VEHICLE/AV-1']) {
    await pick(page,path);
    for (const tab of ['Pinout','Channels']) {
      await page.locator(`#tab-bar .tab[data-tab="${tab}"]`).click();
      const words=await page.locator('#tab-panel').evaluate(node=>node.innerText);
      for (const word of ['not connected','other pins','mated','lines up','carries','shared','read by'])
        assert(!new RegExp(`\\b${word}\\b`,'i').test(words),`${path} ${tab}: "${word}"`);
    }
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('a row is one line at any width, and the width says which columns show',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/STATION/CAB-1/K4');
  for (const [width,columns,named] of [[360,['pin','signal','via','to'],false],[480,['pin','signal','via','to'],true],
    [600,['pin','signal','via','to','net'],true],[700,['pin','signal','via','to','net','note'],true]]) {
    await widen(page,width);
    const [electrical]=await pinout(page);
    assert.deepEqual(electrical.columns,columns,`${width} px`);
    // The wire's name stands beside its mark from 430 px; below, the mark alone.
    assert.equal(await page.locator('#tab-panel tr[data-port-id="plant/STATION/CAB-1/K4:2"] .via-name').isVisible(),named,`${width} px`);
    // Every row is one line: as high as every other, a long description too.
    const heights=await page.locator('#tab-panel tr[data-port-id]').evaluateAll(rows=>[...new Set(rows.map(row=>Math.round(row.getBoundingClientRect().height)))]);
    assert.deepEqual(heights,[30],`${width} px`);
    const cells=await page.locator('#tab-panel tr[data-port-id] td').evaluateAll(cells=>cells.map(cell=>getComputedStyle(cell).whiteSpace));
    assert(cells.every(one=>one==='nowrap'));
  }
  // At its widest a long description is cut short, and whole on hover.
  const note=page.locator('#tab-panel tr[data-port-id="plant/STATION/CAB-1/K4:2"] td[data-col=note]');
  assert.equal(await note.getAttribute('title'),'+24 V supply beside input 1, at most 1 A');
  await widen(page,640);
  assert(await note.evaluate(cell=>cell.scrollWidth>cell.clientWidth),'the description is cut short, not wrapped');
  assert.equal(await page.locator('#tab-panel tr[data-port-id="plant/STATION/CAB-1/K4:2"]').evaluate(row=>Math.round(row.getBoundingClientRect().height)),30);
  // Channels: Channel and Signal, then Pins from 430 px and Interface from 540.
  await page.locator('#tab-bar .tab[data-tab="Channels"]').click();
  const channelColumns=()=>page.locator('#tab-panel table thead th').evaluateAll(cells=>cells.filter(one=>getComputedStyle(one).display!=='none').map(one=>one.dataset.col));
  for (const [width,columns] of [[360,['channel','signal']],[480,['channel','signal','pins']],[600,['channel','signal','pins','iface']]]) {
    await widen(page,width);
    assert.deepEqual(await channelColumns(),columns,`${width} px`);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('rows are grouped by the interfaces the selection states, each under a bar with its interface and its signal',async()=>{
  const {page,errors}=await open('methalox');
  await widen(page,480);
  // A transmitter's loop is its signal: the bar names it, and its pins are
  // tied under it by a rail. The pins in no interface follow, with no bar.
  await pick(page,'plant/VEHICLE/PT-101');
  let [electrical]=await pinout(page);
  assert.deepEqual(electrical.groups,[{key:'loop',title:'loop',iface:'Loop420',signal:'PT-101',off:false,
    rows:['plant/VEHICLE/PT-101:face.1','plant/VEHICLE/PT-101:face.2']}]);
  assert.deepEqual(electrical.loose,['3','4','5','6','shell'].map(one=>`plant/VEHICLE/PT-101:${one==='shell'?one:'face.'+one}`));
  // A pin is named as its part marks it, and in a group, the field it is.
  assert.equal((await pinRow(page,'plant/VEHICLE/PT-101:face.1')).pin,'1p');
  assert.equal((await pinRow(page,'plant/VEHICLE/PT-101:face.3')).pin,'3');
  const rails=await page.locator('#tab-panel tr[data-port-id]').evaluateAll(rows=>rows.map(row=>
    [row.dataset.portId.split(':')[1],getComputedStyle(row,'::before').content!=='none']));
  assert.deepEqual(rails.filter(([,rail])=>rail).map(([port])=>port),['face.1','face.2']);
  // An analog input terminal: four channels, the free ones dimmed and with
  // no signal.
  await pick(page,'plant/STATION/CAB-1/K4');
  [electrical]=await pinout(page);
  assert.deepEqual(electrical.groups.map(one=>[one.title,one.iface,one.signal,one.off]),
    [['ch1','Loop420','PT-301',false],['ch2','Loop420','PT-302',false],['ch3','Loop420',null,true],['ch4','Loop420',null,true]]);
  assert.deepEqual(electrical.groups[0].rows,['plant/STATION/CAB-1/K4:2','plant/STATION/CAB-1/K4:1'],'in the interface\'s order: p, n');
  assert.deepEqual(electrical.loose,['+24 V','0 V'].map(one=>`plant/STATION/CAB-1/K4:${one}`));
  // A group closes and opens from its bar.
  const bar=page.locator('#tab-panel tbody.group[data-group="ch1"] tr.group-bar');
  await bar.click();
  [electrical]=await pinout(page);
  assert.deepEqual(electrical.groups[0].rows,[]);
  assert.equal(await bar.locator('.caret').textContent(),'▸');
  await bar.click();
  assert.equal((await pinout(page))[0].groups[0].rows.length,2);
  // A pin that is a field of several groups is a row in each: every
  // EL1008 input is fed from its +24 V power contact.
  await pick(page,'plant/STATION/CAB-1/K2');
  [electrical]=await pinout(page);
  assert.equal(electrical.groups.length,8);
  for (const group of electrical.groups) assert(group.rows.includes('plant/STATION/CAB-1/K2:+24 V'),group.key);
  assert(!electrical.loose.includes('plant/STATION/CAB-1/K2:+24 V'));
  // A module's groups are its io that are interfaces, its rows their fields.
  await pick(page,'plant/VEHICLE/AV-1');
  [electrical]=await pinout(page);
  assert.equal(electrical.headings[0],'Io');
  assert.deepEqual(electrical.groups.map(one=>[one.title,one.iface,one.signal]),
    [['lox','TankAtBox',null],['ch4','TankAtBox',null],['power','PowerAtBox',null]]);
  assert.deepEqual(electrical.groups[0].rows,['A','B','C','D','E','F','G'].map(one=>`lox.${one}`));
  assert.equal(await page.locator('#tab-panel tr[data-io="lox.A"] [data-col=pin]').textContent(),'A');
  // A module whose io is a channel shows the signal it shows on its bar.
  await pick(page,'plant/VEHICLE/AV-1/A1/LOX-P');
  [electrical]=await pinout(page);
  assert.deepEqual(electrical.groups.map(one=>[one.title,one.iface,one.signal,one.off]),[['loop','Loop420','PT-101',false]]);
  assert.deepEqual(errors,[]);await page.close();
});

test('a contact is a row on the side its part is shown from, by its name alone, with what it carries there',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/VEHICLE/AV-1/J1');
  let [electrical]=await pinout(page);
  assert.deepEqual(electrical.loose.slice(0,3),['plant/VEHICLE/AV-1/J1:face.A','plant/VEHICLE/AV-1/J1:face.B','plant/VEHICLE/AV-1/J1:face.C']);
  const face=await pinRow(page,'plant/VEHICLE/AV-1/J1:face.A');
  assert.equal(face.pin,'A');
  assert(!face.className.includes('joined')&&!face.className.includes('sub'));
  assert.deepEqual(face.signal,['PT-101p']);
  // The wire entry: the same contacts, each by its name, each with what
  // it carries; the drawing turns with the table.
  await side(page,'wire-entry');
  [electrical]=await pinout(page);
  assert.deepEqual(electrical.loose.slice(0,3),['plant/VEHICLE/AV-1/J1:back.A','plant/VEHICLE/AV-1/J1:back.B','plant/VEHICLE/AV-1/J1:back.C']);
  const back=await pinRow(page,'plant/VEHICLE/AV-1/J1:back.A');
  assert.equal(back.pin,'A');
  assert.deepEqual(back.signal,['PT-101p']);
  assert.equal(await page.locator('#picture-frame svg').count(),1);
  assert.match(await page.locator('#picture-frame svg').getAttribute('data-face'),/\.wire-entry$/);
  assert.deepEqual(errors,[]);await page.close();
});

test('what is at a pin is a mark: a wire, a mate, a pipe, a net with nothing built, NotConnected(), or nothing',async()=>{
  const {page,errors}=await open('methalox');
  await widen(page,600);
  const marks=page=>page.locator('#tab-panel .via-mark').evaluateAll(marks=>marks.map(mark=>mark.dataset.via));
  // A conductor: a line in its colour, its designator and colour code, and
  // the terminal it lands on.
  await pick(page,'plant/STATION/CAB-1/K4');
  let row=await pinRow(page,'plant/STATION/CAB-1/K4:2');
  assert.deepEqual([row.via,row.name,row.to,row.net,row.off],['wire','W20 RD','X1.1.1','PT-301.p',false]);
  assert.equal(await page.locator('#tab-panel tr[data-port-id="plant/STATION/CAB-1/K4:2"] .via-mark path').getAttribute('stroke'),'var(--wire-RD,#d52b28)');
  // A net that says the pin goes somewhere, and nothing built on it: a
  // dashed line in the warning colour, to the net's other pins.
  row=await pinRow(page,'plant/STATION/CAB-1/K4:+24 V');
  assert.deepEqual([row.via,row.name,row.to,row.off],['open',null,'3 pins',false]);
  assert.equal(await page.locator('#tab-panel tr[data-port-id="plant/STATION/CAB-1/K4:+24 V"] .via-mark path').getAttribute('stroke'),'var(--warn)');
  // Nothing stated: no mark, no net, and the row dimmed.
  row=await pinRow(page,'plant/STATION/CAB-1/K4:3');
  assert.deepEqual([row.via,row.to,row.net,row.off],[null,'','',true]);
  // A mate: the two bars, and the contact it meets.
  await pick(page,'plant/VEHICLE/AV-1/J1');
  row=await pinRow(page,'plant/VEHICLE/AV-1/J1:face.A');
  assert.deepEqual([row.via,row.name,row.to,row.net],['mate',null,'W-VEH-1/P1.A','LOX.A']);
  // NotConnected(): a cross, and the row dimmed.
  await side(page,'wire-entry');
  row=await pinRow(page,'plant/VEHICLE/AV-1/J1:back.H');
  assert.deepEqual([row.via,row.to,row.net,row.off],['nc','','',true]);
  await side(page,'mating-face');
  // A pipe: the thick fluidic line, its designator, the port it runs to.
  await pick(page,'plant/VEHICLE/FV-101');
  assert.deepEqual(await marks(page),['mate','mate','mate','mate']);
  await domain(page,'fluidic');
  row=await pinRow(page,'plant/VEHICLE/FV-101:a');
  assert.deepEqual([row.via,row.name,row.to,row.net],['pipe','L-101','QD-101.vehicle','L-101']);
  assert.deepEqual(await marks(page),['pipe','pipe']);
  await domain(page,'electrical');
  // Description is the type's word on the pin, and only that.
  await pick(page,'plant/STATION/CAB-1/K4');
  assert.equal((await pinRow(page,'plant/STATION/CAB-1/K4:1')).note,'input 1, 4 to 20 mA, at most 40 mA');
  await pick(page,'plant/VEHICLE/TK-101');
  assert.deepEqual(await page.locator('#tab-panel td[data-col=note]').allTextContents(),['','','','']);
  // The marks tell apart in the light theme too.
  await theme(page,'light');
  await pick(page,'plant/STATION/CAB-1/K4');
  const inks=await page.locator('#tab-panel tr[data-port-id="plant/STATION/CAB-1/K4:+24 V"] .via-mark path').evaluate(path=>getComputedStyle(path).stroke);
  assert.equal(inks,'rgb(138, 82, 0)','the warning ink of the light theme');
  assert.deepEqual(errors,[]);await page.close();
});

test('a pin\'s signal is a chip with its field, and its node\'s other signals a count that opens into their chips',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/STATION/CAB-1/K4');
  // K4.2 carries PT-301's p; its node, the terminal's supply, has PT-302 too.
  let row=await pinRow(page,'plant/STATION/CAB-1/K4:2');
  assert.deepEqual([row.signal,row.more],[['PT-301p'],'+1']);
  row=await pinRow(page,'plant/STATION/CAB-1/K4:1');
  assert.deepEqual([row.signal,row.more],[['PT-301n'],null]);
  // A free channel's supply point carries nothing, on a node with two.
  row=await pinRow(page,'plant/STATION/CAB-1/K4:6');
  assert.deepEqual([row.signal,row.more],[[],'+2']);
  // The shared return reaches both skid supply returns.
  row=await pinRow(page,'plant/STATION/CAB-1/K4:0 V');
  assert.deepEqual([row.signal,row.more],[[],'+2']);
  // A pin on a node with no signal shows nothing.
  row=await pinRow(page,'plant/STATION/CAB-1/K4:3');
  assert.deepEqual([row.signal,row.more],[[],null]);
  // The count opens in place into chips, under the row, and nothing else.
  await page.locator('#tab-panel tr[data-port-id="plant/STATION/CAB-1/K4:2"] .more').click();
  const also=page.locator('#tab-panel tr[data-port-id="plant/STATION/CAB-1/K4:2"] + tr.also');
  assert.deepEqual(await also.locator('.sig').allTextContents(),['PT-301p','PT-302p']);
  assert.equal(await also.evaluate(row=>row.textContent),'PT-301pPT-302p','no caption');
  assert.equal((await pinRow(page,'plant/STATION/CAB-1/K4:2')).more,'−');
  await page.locator('#tab-panel tr[data-port-id="plant/STATION/CAB-1/K4:2"] .more').click();
  assert.equal(await page.locator('#tab-panel tr.also').count(),0);
  // A rail: J1's G carries none of the five returns on it.
  await pick(page,'plant/VEHICLE/AV-1/J1');
  row=await pinRow(page,'plant/VEHICLE/AV-1/J1:face.G');
  assert.deepEqual([row.signal,row.more],[[],'+5']);
  await page.locator('#tab-panel tr[data-port-id="plant/VEHICLE/AV-1/J1:face.G"] .more').click();
  assert.deepEqual((await page.locator('#tab-panel tr.also .sig').allTextContents()).sort(),
    ['FV-101ret','FV-201ret','K1ret','VV-102ret','VV-202ret']);
  assert.deepEqual(errors,[]);await page.close();
});

test('pressing a signal follows it in every view and selects the part that states it, and Stop clears it',async()=>{
  const {page,errors}=await open('methalox');
  const design=JSON.parse(readFileSync(artifact('methalox','design.json'),'utf8'));
  const SIGNAL='plant/STATION/SKID-1/PT-301#loop';
  const carriers=Object.entries(design.derived.carried).filter(([,one])=>one.signal===SIGNAL).map(([id])=>id);
  const ports=carriers.filter(id=>design.ports.some(port=>port.id===id));
  await pick(page,'plant/STATION/CAB-1/K4');
  await page.locator('#tab-panel tr[data-port-id="plant/STATION/CAB-1/K4:2"] .sig').click();await ready(page);
  // The part that states it is selected, and the signal is followed.
  assert.deepEqual(await state(page),{...await state(page),selected:'plant/STATION/SKID-1/PT-301',followed:SIGNAL});
  assert.equal((await sidebar(page)).name,'PT-301');
  // Its trace opens as a drawing: the signal from the transmitter that
  // states it to the terminal whose channel shows it, with only the pins
  // that carry it. The main view stays on the sheet it showed.
  assert.equal((await state(page)).scope,'plant');
  assert(await page.locator('#trace').evaluate(dialog=>dialog.open),'the trace opens');
  assert.equal(await page.locator('#trace-name').textContent(),'PT-301');
  assert.equal(await page.locator('#trace-drawing').isVisible(),true);
  assert.equal(await page.locator('#trace-table').isVisible(),false);
  await page.waitForFunction(()=>document.getElementById('trace-canvas').dataset.render &&
    document.querySelector('#trace-canvas g[data-instance="plant/STATION/SKID-1/PT-301"]') &&
    document.querySelector('#trace-canvas g[data-instance="plant/STATION/CAB-1/K4"]'));
  assert.deepEqual((await page.locator('#trace-canvas .socket[data-port-id]').evaluateAll(pins=>pins.map(one=>one.dataset.portId))).sort(),
    [...ports].sort());
  await page.locator('#trace-close').click();
  // The bottom bar names the signal, beside its controls, and nothing else.
  assert.equal(await page.locator('#followed-name').textContent(),'PT-301');
  assert.deepEqual(await page.locator('#followed button').allTextContents(),['Trace','Stop']);
  // Its rows are highlighted: both fields of it, and nothing else.
  const lit=()=>page.locator('#tab-panel tr.highlight').evaluateAll(rows=>rows.map(row=>row.dataset.portId||row.dataset.io||row.dataset.channel));
  assert.deepEqual(await lit(),['plant/STATION/SKID-1/PT-301:face.1','plant/STATION/SKID-1/PT-301:face.3']);
  assert.equal(await page.locator('#tab-panel .sig.on').count(),3,'the bar\'s chip and each field\'s');
  // The view zone lights the cavities it is carried on.
  assert.deepEqual((await page.locator('#picture .pin-region.highlight').evaluateAll(regions=>regions.map(one=>one.dataset.portId))).sort(),
    ['plant/STATION/SKID-1/PT-301:face.1','plant/STATION/SKID-1/PT-301:face.3']);
  // The drawing lights every pin that carries it, and stands the rest back.
  assert.equal(await page.locator('#canvas').getAttribute('data-following'),'true');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),String(ports.length));
  assert(await page.locator('#canvas .on-trace').count()>0);
  // Back at the terminal, its rows on the signal are lit, the other
  // channel's not.
  await pick(page,'plant/STATION/CAB-1/K4');
  assert.deepEqual(await lit(),['plant/STATION/CAB-1/K4:2','plant/STATION/CAB-1/K4:1']);
  await page.locator('#tab-bar .tab[data-tab="Channels"]').click();
  assert.deepEqual(await lit(),['plant/STATION/CAB-1/K4#ch1']);
  // So is a wire that carries it, in the cabinet's Layout.
  await enter(page,'plant/STATION/CAB-1');await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-followed'),SIGNAL);
  // Stop ends it, and changes nothing else.
  const before=await state(page);
  await page.locator('#stop').click();await ready(page);
  assert.deepEqual(await state(page),{...before,followed:''});
  assert.equal(await page.locator('#followed').isVisible(),false);
  assert.equal(await page.locator('#tab-panel tr.highlight, #tab-panel .sig.on').count(),0);
  // A node is followed as before, from a row.
  await pick(page,'plant/STATION/CAB-1/K4');
  await page.locator('#tab-bar .tab[data-tab="Pinout"]').click();
  await page.locator('#tab-panel tr[data-port-id="plant/STATION/CAB-1/K4:2"] td[data-col=pin]').click();await ready(page);
  assert.equal((await state(page)).followed,'plant/STATION/CAB-1/net:PT-301.p');
  assert.equal(await page.locator('#followed-name').textContent(),'PT-301.p');
  assert.deepEqual(errors,[]);await page.close();
});

test('the Channels tab lists a device\'s channels, and a module\'s from it down, each with the signal it shows',async()=>{
  const {page,errors}=await open('methalox');
  await widen(page,600);
  const channels=()=>page.locator('#tab-panel table tbody tr').evaluateAll(rows=>rows.map(row=>[
    ...['channel','signal','pins','iface'].map(col=>row.querySelector(`[data-col=${col}]`).textContent),row.classList.contains('off')]));
  const count=()=>page.locator('#tab-bar .tab[data-tab="Channels"] .tab-count').allTextContents();
  await pick(page,'plant/STATION/CAB-1/K4');
  assert.deepEqual(await count(),['4']);
  await page.locator('#tab-bar .tab[data-tab="Channels"]').click();
  assert.deepEqual(await page.locator('#tab-panel table thead th').allTextContents(),['Channel','Signal','Pins','Interface']);
  assert.deepEqual(await channels(),[['ch1','PT-301','2 · 1','Loop420',false],['ch2','PT-302','4 · 5','Loop420',false],
    ['ch3','','6 · 3','Loop420',true],['ch4','','8 · 7','Loop420',true]]);
  // A module lists the channels of everything inside it, named from it down.
  await pick(page,'plant/VEHICLE/AV-1');
  assert.deepEqual(await count(),['10']);
  await domain(page,'fluidic');
  assert.deepEqual(await count(),[]);
  assert.equal((await sidebar(page)).shown,'Pinout');
  await domain(page,'electrical');
  assert.equal((await sidebar(page)).shown,'Channels');
  const rows=await channels();
  assert.deepEqual(rows.find(row=>row[0]==='A1/LOX-P · loop'),['A1/LOX-P · loop','PT-101','lox.A · B','Loop420',false]);
  assert.deepEqual(rows.find(row=>row[0]==='A1/LOX-V · out1'),['A1/LOX-V · out1','FV-101','lox.E','DigitalOut24V',false]);
  assert.deepEqual(rows.filter(row=>row[4]).map(row=>row[0]),['A1/K · out2'],'the spare output is dimmed');
  // A channel's name selects its module; its signal follows.
  await page.locator('#tab-panel tr[data-channel="plant/VEHICLE/AV-1/A1/LOX-P#loop"] [data-col=channel] [data-select]').click();await ready(page);
  assert.equal(await selectedPath(page),'plant/VEHICLE/AV-1/A1/LOX-P');
  assert.equal((await sidebar(page)).shown,'Channels');
  await page.locator('#tab-panel tr[data-channel="plant/VEHICLE/AV-1/A1/LOX-P#loop"] .sig').click();await ready(page);
  assert.deepEqual([await selectedPath(page),(await state(page)).followed],['plant/VEHICLE/PT-101','plant/VEHICLE/PT-101#loop']);
  // A part with none keeps the tab dimmed, and empty.
  assert.deepEqual(await count(),[]);
  assert((await sidebar(page)).dimmed.includes('Channels'));
  await page.locator('#tab-bar .tab[data-tab="Channels"]').click();
  assert.equal(await page.locator('#tab-panel *').count(),0);
  assert.deepEqual(errors,[]);await page.close();
});

test('a harness says what each of its wires is for, without leaving it',async()=>{
  const {page,errors}=await open('methalox');
  const signalsOf=()=>page.locator('#tab-panel table tbody tr[data-connection]').evaluateAll(rows=>rows.map(row=>
    [row.querySelector('[data-col=via] .via-name')?.textContent,row.querySelector('[data-col=signal]').textContent]));
  // A cable's conductors, each with its mark, its signal and its ends.
  await pick(page,'plant/VEHICLE/W-VEH-1/W1');
  assert.deepEqual(await page.locator('#tab-panel table thead th').allTextContents(),['Connection','Signal','From','To']);
  assert.deepEqual(await signalsOf(),[['W1/1 WHRD','PT-101p'],['W1/2 WHBU','PT-101n'],['W1/S','']]);
  assert.deepEqual(await page.locator('#tab-panel tr[data-connection] .via-mark').evaluateAll(marks=>marks.map(one=>one.dataset.via)),['wire','wire','wire']);
  // A plug of it: what each wire behind its contacts is for.
  await pick(page,'plant/VEHICLE/W-VEH-1/P6');
  await widen(page,480);
  let row=await pinRow(page,'plant/VEHICLE/W-VEH-1/P6:face.A');
  assert.deepEqual(row.signal,['FV-101out']);
  assert.deepEqual((await pinRow(page,'plant/VEHICLE/W-VEH-1/P6:face.B')).signal,['FV-101ret']);
  // Its wire entry: the wire behind each contact.
  await side(page,'wire-entry');
  row=await pinRow(page,'plant/VEHICLE/W-VEH-1/P6:back.A');
  assert.deepEqual([row.via,row.name,row.signal],['wire','W3 OG',['FV-101out']]);
  assert.deepEqual((await pinRow(page,'plant/VEHICLE/W-VEH-1/P6:back.B')).name,'W4 BU');
  // The harness's io: each tap grouped, its signal on each field.
  await pick(page,'plant/VEHICLE/W-VEH-1');
  const [electrical]=await pinout(page);
  assert.deepEqual(electrical.groups.find(one=>one.title==='fv101').rows,['fv101.out','fv101.ret']);
  assert.deepEqual(await page.locator('#tab-panel tr[data-io="fv101.out"] [data-col=signal] .sig').allTextContents(),['FV-101out']);
  // A section of it: the wires it carries, each with its signal; the
  // return's node is shared with the four other DigitalOut24V returns.
  await enter(page,'plant/VEHICLE/W-VEH-1');await view(page,'layout');
  await page.locator('#canvas [data-section="S8"] .route-hit').dispatchEvent('click');await ready(page);
  assert.deepEqual(await signalsOf(),[['W3 OG','FV-101out'],['W4 BU','FV-101ret+4']]);
  assert.deepEqual(errors,[]);await page.close();
});

// Empty identity lines return their space to the tabs. The picture stays
// anchored when moving between selections with different amounts of detail.
test('the tabs follow the populated details and the picture stays at the same height',async()=>{
  const {page,errors}=await open('methalox');
  const zones=()=>page.evaluate(()=>Object.fromEntries(['identity','tab-bar','tab-panel','picture','picture-frame'].map(id=>{
    const box=document.getElementById(id).getBoundingClientRect();
    return [id,[Math.round(box.top),Math.round(box.height)]];
  })));
  const viewless=()=>page.evaluate(()=>document.getElementById('picture').hidden);
  await pick(page,'plant/STATION/CAB-1/K1');
  const first=await zones();
  const heights=new Set();
  const things=[['plant/STATION/CAB-1/K1'],['plant/STATION/CAB-1/K2'],['plant/STATION/CAB-1/X1.1'],['plant/STATION/CAB-1/F1'],
    ['plant/STATION/CAB-1/X10'],['plant/MAINS'],['plant/VEHICLE/FV-201'],['plant/VEHICLE/TT-101'],['plant/VEHICLE/W-VEH-1/P1'],
    ['plant/STATION/SKID-1/JB-1/X1.1'],['plant/VEHICLE/TK-101'],['plant/VEHICLE/AV-1'],['plant/STATION/CAB-1'],['plant/VEHICLE/W-VEH-1/W1'],
    ['W1/1','connections','plant/VEHICLE/W-VEH-1/connection:W1.1'],['+24V-F','nets','plant/STATION/CAB-1/net:+24V-F']];
  const drawn=new Set();
  for (const [path,kind,id] of things) {
    if (kind) await searchFor(page,path,kind,id); else await pick(page,path);
    const now=await zones();
    heights.add(now.identity[1]);
    assert.equal(await page.locator('#identity .identity-line:empty:visible').count(),0,path);
    assert.equal(now['tab-bar'][0],now.identity[0]+now.identity[1],path);
    assert.equal(now['tab-bar'][1],first['tab-bar'][1],path);
    assert.equal(now['tab-panel'][0],now['tab-bar'][0]+now['tab-bar'][1],path);
    if (await viewless()) {
      assert.equal(await page.evaluate(()=>Math.round(document.getElementById('inspector').getBoundingClientRect().bottom-
        document.getElementById('tabs').getBoundingClientRect().bottom)),0,path);
      continue;
    }
    assert.deepEqual(now.picture,first.picture,path);
    assert.deepEqual(now['picture-frame'],first['picture-frame'],path);
    // The view stands at the foot of the sidebar.
    assert.equal(await page.evaluate(()=>Math.round(document.getElementById('inspector').getBoundingClientRect().bottom-
      document.getElementById('picture').getBoundingClientRect().bottom)),0,path);
    if (await page.locator('#picture-frame svg').count()) drawn.add(path);
  }
  assert(heights.size>1,'the identity shrinks when there are fewer details');
  // Both kinds were seen: parts with a layout and things without one.
  assert(drawn.has('plant/STATION/CAB-1/K2')&&!drawn.has('plant/VEHICLE/TK-101'),[...drawn].join());
  assert.deepEqual(errors,[]);await page.close();
});

// A view with nothing to draw is an empty frame: no drawing, no sentence,
// and its tab dimmed. 3D is empty for a part in no scene, a skid's; a
// cabinet and every part in it stand in the cabinet's.
test('a view with nothing to show is an empty frame, and its tab is dimmed',async()=>{
  const {page,errors}=await open('methalox');
  const viewTabs=()=>page.locator('#picture-tabs .picture-tab').evaluateAll(tabs=>tabs.map(tab=>
    [tab.dataset.view,tab.textContent,tab.classList.contains('nil'),tab.getAttribute('aria-selected')]));
  const frame=()=>page.locator('#picture-frame').evaluate(node=>({svg:node.querySelectorAll('svg').length,text:node.innerText.trim()}));
  await pick(page,'plant/STATION/CAB-1/K2');
  assert.deepEqual(await viewTabs(),[['layout','Layout',false,'true'],['3d','3D',false,'false']]);
  // A module is the main view's to draw, a cabinet or a harness.
  for (const path of ['plant/STATION/CAB-1','plant/VEHICLE/W-VEH-1']) {
    await pick(page,path);
    assert.equal(await page.locator('#picture').isHidden(),true,path);
  }
  await pick(page,'plant/STATION/SKID-1/A1');
  assert.deepEqual(await viewTabs(),[['layout','Layout',false,'true'],['3d','3D',true,'false']]);
  assert.equal((await frame()).svg,1);
  assert.equal(await page.locator('#picture-fit').isDisabled(),false);
  for (const [path,kind,id] of [['plant/VEHICLE/TK-101'],
    ['W1/1','connections','plant/VEHICLE/W-VEH-1/connection:W1.1']]) {
    if (kind) await searchFor(page,path,kind,id); else await pick(page,path);
    assert.deepEqual(await viewTabs(),[['layout','Layout',true,'true'],['3d','3D',true,'false']],path);
    assert.deepEqual(await frame(),{svg:0,text:''},path);
    assert.equal(await page.locator('#picture-fit').isDisabled(),true,path);
  }
  // 3D, pressed, is the empty frame; the choice carries over, and Layout
  // brings the drawing back.
  await page.locator('#picture-tabs [data-view="3d"]').click();
  assert.deepEqual(await frame(),{svg:0,text:''});
  await pick(page,'plant/STATION/SKID-1/A1');
  assert.deepEqual(await frame(),{svg:0,text:''});
  assert.equal(await page.locator('#picture-tabs [data-view="3d"]').getAttribute('aria-selected'),'true');
  await page.locator('#picture-tabs [data-view="layout"]').click();
  assert.equal((await frame()).svg,1);
  assert.deepEqual(errors,[]);await page.close();
});
test('About puts the sheet\'s words, the values and the part in three blocks, the datasheet last',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/STATION/CAB-1/F1');
  assert.equal(await page.locator('#identity [data-line="purpose"]').textContent(),'24 V DC control circuit fuse');
  await page.locator('#tab-bar .tab[data-tab="About"]').click();
  let blocks=await aboutBlocks(page);
  assert.deepEqual(blocks.map(one=>one.title),['In this project','Attributes','The part']);
  assert.deepEqual(blocks[0].text,['24 V DC control circuit fuse']);
  assert.equal(blocks[2].last,'A.datasheet-link');
  assert.match(await page.locator('#tab-panel a.datasheet-link').getAttribute('href'),/phoenixcontact\.com/);
  assert.equal(await page.locator('#tab-panel a.datasheet-link').textContent(),'Datasheet');
  // A connector: the values that make it are its part's, and no face
  // drawing names them.
  await pick(page,'plant/VEHICLE/AV-1/J1');
  blocks=await aboutBlocks(page);
  assert.deepEqual(blocks[0].text,['LOX tank']);
  assert.deepEqual(blocks[1],{...blocks[1],values:[],empty:true},'nothing the sheet gives J1 itself: the block keeps its place, empty');
  const part=Object.fromEntries(blocks[2].values);
  assert.deepEqual([part['part number'],part.shell_size,part.arrangement,part.key],['D38999/20FC98PN','13','13-98','N']);
  assert.deepEqual(await page.locator('#side-choices .side-choice').allTextContents(),['Mating face','Wire entry']);
  // A tank's values are the sheet's; it has no datasheet.
  await pick(page,'plant/VEHICLE/TK-101');
  blocks=await aboutBlocks(page);
  assert.deepEqual(blocks[1].values,[['pn','40 bar'],['volume_l','60']]);
  assert.equal(await page.locator('#tab-panel a.datasheet-link').count(),0);
  // A module's third block is its sheet, and its first counts what it holds.
  await pick(page,'plant/STATION/CAB-1');
  blocks=await aboutBlocks(page);
  assert.deepEqual(blocks.map(one=>one.title),['In this project','Attributes','The sheet']);
  assert.deepEqual(blocks[0].values.map(([key])=>key),['parts','cables','conductors']);
  // No block explains itself in a sentence: an empty one is a dash.
  for (const one of blocks.filter(block=>block.empty)) assert.equal(one.words.replace(one.title,'').trim(),'',one.title);
  assert.deepEqual(errors,[]);await page.close();
});

test('a click on a thing in the drawing or the tree selects it, and highlights its one node',async()=>{
  const {page,errors}=await open('methalox');
  // The skid's sheet: its parts, and the cordsets between them.
  await enter(page,'plant/STATION/SKID-1');
  const before=await state(page);
  assert.equal(before.selected,'');
  // A part on several nodes is selected, and nothing is highlighted.
  // Its header: the card's middle carries the lines it joins inside.
  await page.locator('#canvas [data-instance="plant/STATION/SKID-1/A1"] rect.box').first().click({position:{x:40,y:20}});await ready(page);
  assert.deepEqual(await state(page),{...before,selected:'plant/STATION/SKID-1/A1'});
  assert.equal((await sidebar(page)).name,'A1');
  // A pin on a part's card selects the part and highlights that pin's node.
  const pin=page.locator('#canvas [data-instance="plant/STATION/SKID-1/H1"] .socket').first();
  const port=await pin.getAttribute('data-port-id');
  await pin.click();await ready(page);
  assert.deepEqual(await state(page),{...before,selected:'plant/STATION/SKID-1/H1',followed:(await state(page)).followed});
  assert.notEqual((await state(page)).followed,'');
  assert.equal(await page.locator(`#tab-panel tr.highlight[data-port-id="${port}"]`).count(),1,'the pin marks its row');
  // A line selects the connection it is, and highlights the node it is on.
  const wire=page.locator('#canvas g[data-edge-id][data-connections*="plant/STATION/SKID-1/connection:W301."] .edge-hit').first();
  await wire.dispatchEvent('click');await ready(page);
  const picked=await state(page);
  assert.match(picked.selected,/^connections:plant\/STATION\/SKID-1\/connection:W301\./);
  assert.notEqual(picked.followed,'');
  assert.deepEqual(picked,{...before,selected:picked.selected,followed:picked.followed});
  // A tree row selects, and opens nothing.
  await pick(page,'plant/STATION/CAB-1/K1');
  assert.deepEqual(await state(page),{...picked,selected:'plant/STATION/CAB-1/K1'});
  assert.deepEqual(errors,[]);await page.close();
});

test('a click on empty drawing clears the selection, and nothing else',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/MAINS');
  await page.locator('#tab-panel tr[data-net] td:first-child').first().click();await ready(page);
  const before=await state(page);
  assert.notEqual(before.followed,'');
  await page.locator('#canvas').dispatchEvent('click');await ready(page);
  assert.deepEqual(await state(page),{...before,selected:''});
  assert.equal((await sidebar(page)).selection,'none');
  assert.deepEqual(errors,[]);await page.close();
});

test('a click anywhere in a row of a table highlights its node and marks the row, and changes nothing else',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/STATION/CAB-1/K2');
  const before=await state(page), text=await sidebarText(page);
  assert.equal(before.followed,'','a part on several nodes highlights none when selected');
  const row=page.locator('#tab-panel table.connections tr[data-net]:has(td[data-column="To"] [data-select])').first();
  const net=await row.getAttribute('data-net');
  const marked=()=>page.locator('#tab-panel tr.highlight').evaluateAll(rows=>rows.map(one=>one.dataset.net));
  for (const column of ['Pin','Via','To']) {
    await page.keyboard.press('Escape');await ready(page);
    assert.equal((await state(page)).followed,'');
    // Anywhere in the row but on a link, which navigates.
    await row.locator(`td[data-column="${column}"]`).dispatchEvent('click');await ready(page);
    assert.deepEqual(await state(page),{...before,followed:net},`the ${column} cell highlights the row's node`);
    assert.equal(await row.evaluate(one=>one.classList.contains('highlight')),true,`${column}: the row is marked`);
    assert((await marked()).includes(net));
  }
  // Highlighting never changes what the sidebar shows.
  assert.equal(await sidebarText(page),text);
  // What is highlighted is in the bottom bar, with the trace table and Stop.
  assert.equal(await page.locator('#followed').isVisible(),true);
  assert.equal(await page.locator('#followed-name').textContent(),
    await page.evaluate(net=>JSON.parse(document.getElementById('design').textContent).nets.find(one=>one.id===net).name,net));
  assert.equal(await page.locator('#trace').isVisible(),false);
  await page.locator('#trace-open').click();
  assert.equal(await page.locator('#trace').isVisible(),true);
  await page.locator('#trace-shows [data-shows="table"]').click();
  const rows=await page.locator('#trace tbody tr').count();
  assert(rows>=2,`the trace table lists the node, got ${rows} rows`);
  // It is a port table like a part's: Pin · Signal · Via · To · Net · Description.
  assert.deepEqual(await page.locator('#trace thead th').allTextContents(),['Pin','Signal','Via','To','Net','Description']);
  // The trace is listed nowhere but in the trace table.
  assert.equal(await page.locator('#instances .on-trace,#inspector .on-trace').count(),0);
  assert.equal(await page.locator('body').evaluate(node=>/ports across|Following /.test(node.innerText)),false);
  // A row of the trace table names a part and its port, which selects the part.
  const traced=page.locator('#trace tbody tr td[data-column="Pin"] [data-select]').first(), part=await traced.getAttribute('data-select');
  await traced.click();await ready(page);
  assert.deepEqual(await state(page),{...before,followed:net,selected:part});
  // Stop ends the highlighting and changes nothing else.
  await page.locator('#stop').click();await ready(page);
  assert.deepEqual(await state(page),{...before,selected:part});
  assert.equal(await page.locator('#followed').isVisible(),false);
  // The To cell is a link: it selects the far part, keeps the node
  // highlighted, and the far part's row on it is marked.
  await pick(page,'plant/STATION/CAB-1/K2');
  await row.locator('td:first-child').click();await ready(page);
  const to=row.locator('td[data-column="To"] [data-select]').first();
  const [far,port]=[await to.getAttribute('data-select'),await to.getAttribute('data-port')];
  assert.equal(await to.evaluate(one=>getComputedStyle(one).textDecorationLine),'underline','a link looks like one');
  await to.click();await ready(page);
  assert.deepEqual(await state(page),{...before,selected:far,followed:net});
  assert.equal(await page.locator(`#tab-panel tr[data-port-id="${port}"]`).evaluate(one=>one.classList.contains('highlight')),true,
    'the matching row is marked in the far part\'s table');
  assert.deepEqual(errors,[]);await page.close();
});

test('the trace is also a drawing: only what is on it, in the modules it crosses, clicked as a sheet is',async()=>{
  const {page,errors}=await open('methalox');
  // The battery's charge feed: from the station's charger, through the
  // umbilical and the vehicle's harness, to the battery box.
  await follow(page,'plant/VEHICLE/BAT-1/K1:2');
  const before=await state(page);
  assert.notEqual(before.followed,'');
  await page.locator('#trace-open').click();
  assert.equal(await page.locator('#trace-drawing').isVisible(),true,'the drawing is shown first');
  assert.deepEqual(await page.locator('#trace-shows [role=tab]').allTextContents(),['Drawing','Table']);
  await page.locator('#trace-shows [data-shows="table"]').click();
  assert.equal(await page.locator('#trace-table').isVisible(),true);
  assert.equal(await page.locator('#trace-fit').isVisible(),false);
  const listed=await page.locator('#trace tbody td[data-column="Pin"] [data-select]').evaluateAll(links=>
    links.map(one=>({part:one.dataset.select,port:one.dataset.port})));
  const drawing=async count=>{
    await page.waitForFunction(count=>document.getElementById('trace-canvas').dataset.render &&
      document.querySelectorAll('#trace-canvas g[data-instance]').length===count,count);
  };
  await page.locator('#trace-shows [data-shows="drawing"]').click();
  const parts=[...new Set(listed.map(one=>one.part))].sort();
  await drawing(parts.length);
  assert.equal(await page.locator('#trace-table').isVisible(),false);
  assert.equal(await page.locator('#trace-fit').isVisible(),true);
  // The parts the table lists, and no other; of each, only its pins on the trace.
  assert.deepEqual((await page.locator('#trace-canvas g[data-instance]').evaluateAll(groups=>
    groups.map(one=>one.dataset.instance))).sort(),parts);
  const pins=await page.locator('#trace-canvas .socket[data-port-id]').evaluateAll(rows=>rows.map(one=>one.dataset.portId));
  const ports=new Set(listed.map(one=>one.port));
  assert(pins.length && pins.every(port=>ports.has(port)),'every pin drawn is on the trace');
  // Each part stands in a frame for every module it is in, so the trace is
  // seen crossing the station's cabinet, the umbilical and the vehicle.
  const frames=await page.locator('#trace-canvas g[data-frame]').evaluateAll(groups=>groups.map(one=>one.dataset.frame));
  for (const part of parts) {
    const steps=part.split('/');
    for (let n=2;n<steps.length;n++) assert(frames.includes(steps.slice(0,n).join('/')),`${part} in ${steps.slice(0,n).join('/')}`);
  }
  for (const one of ['plant/STATION/CAB-1','plant/W-UMB-1','plant/VEHICLE/BAT-1','plant/VEHICLE/W-VEH-1'])
    assert(frames.includes(one),one);
  // The trace draws what is on it: none of its frames can be closed.
  assert.equal(await page.locator('#trace-canvas [data-frame-toggle]').count(),0);
  // A part clicked in the drawing is selected as on a sheet, and the trace is kept.
  await page.locator('#trace-canvas g[data-instance="plant/STATION/CAB-1/X11"] rect.box').dispatchEvent('click');await ready(page);
  assert.deepEqual(await state(page),{...before,selected:'plant/STATION/CAB-1/X11'});
  await page.waitForSelector('#trace-canvas g[data-instance="plant/STATION/CAB-1/X11"] rect.box.selected');
  // What is selected on the trace opens in the main view: a part as the
  // module it stands in, still selected, and the trace kept open.
  const opens=page.locator('#trace-enter');
  assert.equal(await opens.getAttribute('aria-label'),'Open plant/STATION/CAB-1 in the drawing');
  await opens.click();await ready(page);
  assert.deepEqual(await state(page),{...before,scope:'plant/STATION/CAB-1',selected:'plant/STATION/CAB-1/X11'});
  assert(await page.locator('#trace').evaluate(dialog=>dialog.open),'the trace stays open');
  assert.equal(await opens.isDisabled(),true,'its module is the one open');
  // A module selected on the trace opens as itself.
  await page.locator('#trace-canvas g[data-frame="plant/W-UMB-1"] rect.frame').first().dispatchEvent('click');await ready(page);
  assert.equal((await state(page)).selected,'plant/W-UMB-1');
  await opens.click();await ready(page);
  assert.equal((await state(page)).scope,'plant/W-UMB-1');
  await enter(page,'plant');
  // A wire clicked is followed alone, as its link in the table follows it.
  const wire='plant/STATION/CAB-1/connection:WC3';
  await page.locator(`#trace-canvas g[data-connections="${wire}"] .edge-hit`).first().dispatchEvent('click');await ready(page);
  assert.deepEqual(await state(page),{...before,selected:`connections:${wire}`,followed:wire});
  await drawing(2);
  // The reader's choice is kept: once the table is chosen, the trace opens
  // again as the table, and the drawing is one tab away.
  await page.locator('#trace-shows [data-shows="table"]').click();
  await page.locator('#trace-close').click();
  await page.locator('#trace-open').click();
  assert.equal(await page.locator('#trace-table').isVisible(),true);
  assert.equal(await page.locator('#trace-drawing').isVisible(),false);
  await page.locator('#trace-shows [data-shows="drawing"]').click();
  assert.equal(await page.locator('#trace-drawing').isVisible(),true);
  assert.deepEqual(errors,[]);await page.close();
});

test('a link in a Carries row selects what it names, and a conductor\'s link follows that conductor',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/VEHICLE/W-VEH-1');await view(page,'layout');
  await page.locator('#canvas [data-section="S4"] .route-hit').dispatchEvent('click');await ready(page);
  const at=await state(page);
  // A cable's own row is on several nodes and highlights nothing.
  const cable=page.locator('#tab-panel table.carries tr[data-member]').first();
  assert.equal(await cable.getAttribute('data-net'),null);
  await cable.locator('td[data-column="From"]').dispatchEvent('click');await ready(page);
  assert.deepEqual(await state(page),at);
  // A conductor's row highlights its node and is marked.
  const row=page.locator('#tab-panel table.carries tr[data-member]').nth(1);
  const [member,net]=[await row.getAttribute('data-member'),await row.getAttribute('data-net')];
  await row.locator('td[data-column="From"]').dispatchEvent('click');await ready(page);
  assert.deepEqual(await state(page),{...at,followed:net});
  assert.equal(await row.evaluate(one=>one.classList.contains('highlight')),true);
  // What is built there is a link: it selects that conductor and follows
  // it alone, its row still marked.
  await row.locator('td[data-column="Connection"] [data-connection]').click();await ready(page);
  assert.deepEqual(await state(page),{...at,followed:member,selected:`connections:${member}`});
  assert.equal(await page.locator(`#tab-panel table.connections tr.highlight[data-connection="${member}"]`).count(),1,'its row is marked');
  assert.equal(await page.locator('#tab-panel table.connections tr.highlight:not([data-connection="'+member+'"])').count(),0,'and no other');
  // No table row holds a Follow button, anywhere.
  for (const path of ['plant/STATION/CAB-1/K1','plant/VEHICLE/W-VEH-1/W1','plant/STATION/CAB-1']) {
    await pick(page,path);
    assert.equal(await page.locator('#tab-panel button').evaluateAll(buttons=>buttons.filter(one=>/^Follow$/.test(one.textContent)).length),0);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('a node highlighted in the drawing marks the selected component\'s rows on it',async()=>{
  const {page,errors}=await open('methalox');
  // The station's sheet, where the field harness's plug meets X10.
  await enter(page,'plant/STATION');
  await pick(page,'plant/STATION/CAB-1/X10');
  assert.equal((await state(page)).followed,'');
  const row=page.locator('#tab-panel tr[data-port-id="plant/STATION/CAB-1/X10:face.1"]');
  const net=await row.getAttribute('data-net');
  assert.equal(await row.evaluate(one=>one.classList.contains('highlight')),false);
  // Open the field interface, then select the mate on the first pin.
  const link=page.locator(`#canvas g[data-edge-id][data-nets~="${net}"] .edge-hit`);
  await link.dispatchEvent('click');await ready(page);
  assert.equal((await state(page)).selected,'plant/STATION/CAB-1/X10');
  await link.dispatchEvent('click');await ready(page);
  let shown=await state(page);
  assert.match(shown.selected,/^connections:/);
  assert.notEqual(shown.followed,'');
  // A mate stays local until the reader asks for the whole node.
  await pick(page,'plant/STATION/CAB-1/X10');
  shown=await state(page);
  assert.equal(shown.selected,'plant/STATION/CAB-1/X10');
  assert.notEqual(shown.followed,'');
  const marked=()=>page.locator('#tab-panel tr.highlight').evaluateAll(rows=>rows.map(one=>one.dataset.portId).sort());
  assert.deepEqual(await marked(),['plant/STATION/CAB-1/X10:face.1'],'only the selected contact');
  await page.locator('#trace-open').click();
  await page.locator('#trace-close').click();await ready(page);
  assert.deepEqual(await marked(),['plant/STATION/CAB-1/X10:face.1','plant/STATION/CAB-1/X10:face.3'],
    'its rows on the node, and only those, are marked: both loop supplies, which the EL3054 feeds from one +24 V');
  // From its wire entry, the backs of the same contacts.
  await side(page,'wire-entry');
  assert.deepEqual(await marked(),['plant/STATION/CAB-1/X10:back.1','plant/STATION/CAB-1/X10:back.3']);
  assert.deepEqual(errors,[]);await page.close();
});

test('a view is drawn on the face of the ports it reaches: a transmitter\'s connector is not its fluidic face',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/VEHICLE/PT-201');
  assert.equal(await page.locator('#picture-faces').count(),0);
  assert.equal(await page.locator('#preview-canvas .pin-region').count(),6);
  await domain(page,'fluidic');
  assert.equal(await page.locator('#preview-canvas').count(),0,'no drawing of its process side yet');
  assert.equal(await page.locator('#picture').isVisible(),false,'no empty preview');
  assert.equal(await page.locator('#tab-panel [data-port-id="plant/VEHICLE/PT-201:process"]').count(),1);
  await domain(page,'electrical');
  assert.equal(await page.locator('#preview-canvas .pin-region').count(),6);
  assert.deepEqual(errors,[]);await page.close();
});

test('a part\'s layout outlines wired pins in conductor colours and leaves the markings clear',async()=>{
  const {page,errors}=await open('methalox');
  // The vehicle harness's plug P3: cavities A to F wired, E and F with a
  // tracer, G with nothing on it, and H, J and K NotConnected().
  await pick(page,'plant/VEHICLE/W-VEH-1/P3');
  const pins=()=>page.locator('#preview-canvas .pin-region').evaluateAll(regions=>{
    // The ink a colour code is drawn in, in this theme: its shade where
    // the theme gives one, else its swatch.
    const SWATCH={RD:'#d52b28',WH:'#ffffff'};
    const ink=code=>{
      const probe=document.createElement('i');probe.style.color=`var(--wire-${code},${SWATCH[code]})`;document.body.appendChild(probe);
      const colour=getComputedStyle(probe).color;probe.remove();return colour;
    };
    return Object.fromEntries(regions.map(one=>{
      const style=getComputedStyle(one), gradient=style.stroke.match(/url\("?#([^")]+)/)?.[1];
      return [one.dataset.port,{pin:one.dataset.pin,colours:one.dataset.colours,title:one.querySelector('title')?.textContent,
        red:style.stroke===ink('RD'),stroke:gradient?'gradient':style.stroke,fill:style.fill,
        width:parseFloat(style.strokeWidth),textStroke:getComputedStyle(one.nextElementSibling).stroke,
        bands:gradient?[...document.getElementById(gradient).querySelectorAll('stop')].map(stop=>
          [Number(stop.getAttribute('offset')).toFixed(2),getComputedStyle(stop).stopColor===ink('WH')?'WH':getComputedStyle(stop).stopColor===ink('RD')?'RD':'?']):null,
        label:Number(getComputedStyle(one.nextElementSibling).opacity)}];
    }));
  });
  for (const name of ['dark','light']) {
    await theme(page,name);
    await side(page,'mating-face');
    let shown=await pins();
    assert.equal(await page.locator('#preview-canvas .landmark').count(),0,'no crosshair through cavity A');
    // The mating face shows the conductor landed at the back of each cavity.
    assert.equal(shown['face.A'].pin,'wired');
    assert.equal(shown['face.A'].colours,'RD');
    assert.equal(shown['face.A'].red,true,`${name}: outlined with the ink its conductor is drawn in`);
    assert.match(shown['face.A'].title,/ RD$/,'its conductor and colour on hover');
    // A conductor with a tracer is its colour with the tracer down its middle.
    assert.equal(shown['face.E'].stroke,'gradient');
    for (const pin of Object.values(shown)) {
      assert.equal(pin.textStroke,'none');
      assert.equal(pin.fill,'rgba(0, 0, 0, 0)');
      if(pin.pin==='wired') assert.ok(pin.width>=2*shown['face.G'].width);
    }
    assert.deepEqual(shown['face.E'].bands,[['0.00','WH'],['0.33','WH'],['0.33','RD'],['0.67','RD'],['0.67','WH'],['1.00','WH']]);
    assert.equal(shown['face.G'].pin,'neutral');
    assert.equal(shown['face.G'].fill,'rgba(0, 0, 0, 0)','a pin with nothing on it stays an outline');
    assert.equal(shown['face.G'].title,undefined);
    assert.equal(shown['face.H'].pin,'not-connected');
    assert.notEqual(shown['face.H'].stroke,shown['face.G'].stroke,'a NotConnected() pin is greyed out');
    assert.equal(shown['face.H'].title,'NotConnected()');
    assert.equal(shown['face.H'].label,0.38,'its number faded as its row is');
    assert.equal(shown['face.G'].label,1);
    // The wire entry shows the same, each conductor where it lands.
    await side(page,'wire-entry');
    shown=await pins();
    assert.equal(shown['back.A'].red,true);
    assert.equal(shown['back.H'].pin,'not-connected');
    assert.equal(shown['back.G'].pin,'neutral');
  }
  // Following a pin's node outranks its colour, as it lights any port.
  await page.locator('#preview-canvas .pin-region[data-port="back.A"]').dispatchEvent('click');await ready(page);
  const followed=await pins();
  assert.equal(followed['back.A'].red,false,'a followed pin is lit, not coloured');
  assert.equal(followed['back.A'].fill,'rgba(0, 0, 0, 0)');
  assert.equal(followed['back.A'].textStroke,'none');
  assert.equal(followed['back.B'].pin,'wired');
  assert.deepEqual(errors,[]);await page.close();
});

test('the component layout and 3D preview share fullscreen and retain their tools',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/STATION/CAB-1/K2');
  assert.equal(await page.locator('#zoom .fullscreen').count(),0);
  assert.equal(await page.locator('#picture-fit path').getAttribute('d'),await page.locator('#fit path').getAttribute('d'));
  const fullscreen=page.locator('#picture-bar .fullscreen');
  for(const name of ['layout','3d']) {
    await page.locator(`#picture-tabs [data-view="${name}"]`).click();
    await fullscreen.click();
    await page.waitForFunction(()=>document.fullscreenElement?.id==='picture');
    await page.locator('#picture-fit').click();
    await fullscreen.click();
    await page.waitForFunction(()=>!document.fullscreenElement);
    assert.equal(await selectedPath(page),'plant/STATION/CAB-1/K2');
  }
  assert.deepEqual(errors,[]);await page.close();
});
