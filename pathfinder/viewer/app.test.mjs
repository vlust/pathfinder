import test, {before, after} from 'node:test';
import assert from 'node:assert/strict';
import {chromium} from 'playwright';
import {chmodSync, cpSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {resolve, join} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {execFileSync, spawn} from 'node:child_process';
import {createServer} from 'node:http';

import * as PF from './src/model.ts';
import * as PFBom from './src/bom.ts';
const root=fileURLToPath(new URL('../../',import.meta.url));
const pf=process.env.PF_BIN || join(root,'pathfinder/target/debug/pf');
const source=join(root,'examples/stand-1-configurable/plant.star');
let browser, temp;
const build=(out,...args)=>execFileSync(pf,['build',source,'-o',join(temp,out),...args],{encoding:'utf8'});
const artifact=(dir,file)=>join(temp,dir,file);
// No check engine ships with the kernel: a build carries the requirements
// nobody verified and nothing else. Most Validation tests
// are about the view and not about any one check, so they hand the view
// findings in the shape an engine writes them. The records in the build stay
// exactly what `pf build` wrote; only `derived.findings` is replaced, in the
// saved design and in both snapshots inlined into the page.
const inline=value=>JSON.stringify(value).replace(/&/g,'\\u0026').replace(/</g,'\\u003c').replace(/>/g,'\\u003e')
  .replace(/\u2028/g,'\\u2028').replace(/\u2029/g,'\\u2029');
function withFindings(name,findings,previous) {
  const file=artifact(name,'design.json'), design=JSON.parse(readFileSync(file,'utf8'));
  design.derived.findings=findings;
  writeFileSync(file,JSON.stringify(design));
  let html=readFileSync(artifact(name,'index.html'),'utf8');
  const slot=id=>{
    const open=`id="${id}">`, start=html.indexOf(open)+open.length;
    return [start,html.indexOf('</script>',start)];
  };
  const put=(id,value)=>{const [start,end]=slot(id);html=html.slice(0,start)+inline(value)+html.slice(end);};
  put('design',design);
  if (previous) {
    const [start,end]=slot('previous'), before=JSON.parse(html.slice(start,end));
    before.derived.findings=previous;
    put('previous',before);
  }
  writeFileSync(artifact(name,'index.html'),html);
}
const WRONG_KEY='demo-4/plug/B does not state that it mates with demo-4/receptacle/A';
const matingFinding=(outcome,message)=>({id:'mating-interface:plant/A/X+plant/B/X',check:'mating-interface',outcome,
  subjects:['plant/A/X','plant/B/X'],message,coverage:['plant/A/X','plant/B/X'],domains:['electrical']});
const unusedFinding={id:'conductor-fit:plant/UNUSED/X',check:'conductor-fit',outcome:'not-applicable',
  subjects:['plant/UNUSED/X'],message:'no conductor is terminated in this housing',
  coverage:['plant/UNUSED/X'],domains:['electrical']};
// The theme is one button that switches to the other theme.
async function theme(page,name) {
  if (await page.evaluate(()=>document.documentElement.dataset.theme)!==name) await page.locator('#theme').click();
  assert.equal(await page.evaluate(()=>document.documentElement.dataset.theme),name);
}
const setTheme=theme;
async function ready(page) {
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.render);
}
// The design a page was built with, as the page holds it.
const designOf=async page=>JSON.parse(await page.locator('#design').textContent());
async function open(name) {
  const page=await browser.newPage({viewport:{width:1600,height:1000}});
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.goto(pathToFileURL(artifact(name,'index.html')).href);await ready(page);
  return {page,errors};
}
// The browser drops from the breadcrumb; it is opened before anything in it
// is used, its search cleared.
async function browse(page) {
  if (await page.locator('#browser').isHidden()) await page.locator('#scope-button').click();
}
async function enter(page,id) {
  await browse(page);
  const parts=id.split('/');
  for (let n=2;n<parts.length;n++) {
    const toggle=page.locator(`#instances button[data-toggle="${parts.slice(0,n).join('/')}"]`);
    if (await toggle.count() && await toggle.getAttribute('aria-expanded')==='false') await toggle.click();
  }
  await page.locator(`#instances button[data-instance="${id}"]`).click();
  await page.waitForFunction(id=>{const c=document.getElementById('canvas');return c.dataset.render&&c.dataset.scope===id;},id);
}
// The view and the domains are two independent controls, and both are always
// on screen: a test asks for a state rather than for a control to appear.
async function view(page,name) {
  await page.locator(`button[data-view-choice="${name}"]`).click();
  await page.waitForFunction(n=>{const c=document.getElementById('canvas');return c.dataset.render&&c.dataset.view===n;},name);
}
// An orthogonal route bends, so the centre of its bounding box is usually off
// the line. Aim at a point on the path itself, the way a reader does.
async function clickRoute(page,selector,{count=1}={}) {
  const target=page.locator(selector).first();
  await target.evaluate(node=>node.scrollIntoView({block:'center',inline:'center'}));
  // Where another line crosses this one the click is the other line's, and
  // where that happens depends on the fonts the page was laid out with: aim
  // at the point nearest the middle where this line is the one on top.
  const at=await target.evaluate(node=>{
    const length=node.getTotalLength(), onScreen=node.getScreenCTM();
    const point=part=>{const p=node.getPointAtLength(length*part).matrixTransform(onScreen);return {x:p.x,y:p.y};};
    const parts=[0.5,...Array.from({length:8},(_,n)=>[0.5-(n+1)*0.05,0.5+(n+1)*0.05]).flat()];
    return parts.map(point).find(p=>document.elementFromPoint(p.x,p.y)===node) || point(0.5);
  });
  await page.mouse.click(at.x,at.y,{clickCount:count});
}
// The schematic's one domain, chosen where the scope has both.
async function domain(page,name) {
  const choice=page.locator(`button[data-domain-choice="${name}"]`);
  if (await choice.isVisible() && await choice.getAttribute('aria-pressed')!=='true') {await choice.click();await ready(page);}
  assert.equal(await page.locator('#canvas').getAttribute('data-domains'),name);
}
// What is selected, as the drawing records it: a path, or nothing.
const selectedPath=page=>page.locator('#canvas').getAttribute('data-selected');
// Follow the node on one pin: select its part and click its row in the
// part's Pinout table.
async function follow(page,port) {
  const part=port.slice(0,port.lastIndexOf(':'));
  await pick(page,part);
  await page.locator('#tab-bar .tab[data-tab="Pinout"]').click();
  // A part shows one face at a time: the port's row is on the face it is on.
  const row=page.locator(`#tab-panel tr[data-port-id="${port}"]`).first();
  if (!await row.isVisible()) {
    for (const face of await page.locator('#picture-faces [data-face]').all()) {
      await face.click();await ready(page);
      if (await row.isVisible()) break;
    }
  }
  await row.locator('td:first-child').click();await ready(page);
}
// The Layout drawings read where hardware sits, which under
// kernel v2 is a formboard or layout file beside a sheet, and where a module
// is reached, which is derived. The tests of those drawings below are the
// ones written for kernel v1, changed only where the answer is now derived
// and no longer authored.
before(async()=>{
  temp=mkdtempSync(join(tmpdir(),'pf-browser-'));
  build('one');build('two','--config','n_probes=2','--against',artifact('one','design.json'));
  build('removed','--against',artifact('two','design.json'));
  execFileSync(pf,['build',join(root,'examples/harnessing/plant.star'),'-o',join(temp,'harness')]);
  execFileSync(pf,['build',join(root,'examples/stand-1/plant.star'),'-o',join(temp,'explicit')]);
  execFileSync(pf,['build',join(root,'examples/cabinet-io/plant.star'),'-o',join(temp,'cabinet-io')]);
  execFileSync(pf,['build',join(root,'examples/branched-harness/plant.star'),'-o',join(temp,'branched')]);
  execFileSync(pf,['build',join(root,'pathfinder/tests/fixtures/library-module/plant.star'),'-o',join(temp,'library')]);
  execFileSync(pf,['build',join(root,'examples/layout-placements/plant.star'),'-o',join(temp,'placements')]);
  execFileSync(pf,['build',join(root,'examples/layout-placements/plant.star'),'-o',join(temp,'removed-placements'),
    '--config','include_cabinet=false',
    '--against',artifact('placements','design.json')]);
  // The completed review places the one part the example leaves out. Where
  // hardware sits is a file beside the sheet, so the variant is a copy of the
  // example with that file completed.
  const completed=join(temp,'complete-source');
  cpSync(join(root,'examples/layout-placements'),completed,{recursive:true});
  const cabinetLayout=JSON.parse(readFileSync(join(completed,'cabinet.layout.json'),'utf8'));
  cabinetLayout.placements.UNPLACED={at:[225,200]};
  writeFileSync(join(completed,'cabinet.layout.json'),JSON.stringify(cabinetLayout));
  const manifest=JSON.parse(readFileSync(join(root,'pathfinder.json'),'utf8'));
  for (const name of Object.keys(manifest.libraries||{})) manifest.libraries[name]=resolve(root,manifest.libraries[name]);
  writeFileSync(join(completed,'pathfinder.json'),JSON.stringify(manifest));
  execFileSync(pf,['build',join(completed,'plant.star'),'-o',join(temp,'complete-placements'),
    '--against',artifact('placements','design.json')]);
  const validation=join(root,'examples/validation-review/plant.star');
  execFileSync(pf,['build',validation,'-o',join(temp,'validation')]);
  execFileSync(pf,['build',validation,'-o',join(temp,'validation-fixed'),'--config','wrong_key=false','--against',artifact('validation','design.json')]);
  execFileSync(pf,['build',validation,'-o',join(temp,'validation-removed'),'--config','include_pair=false','--against',artifact('validation','design.json')]);
  // A pair in the wrong key, the same pair after the key is fixed, and the
  // design with the pair taken out: what a mating check would report for each.
  const wrong=[matingFinding('fail',WRONG_KEY),unusedFinding];
  withFindings('validation',wrong);
  withFindings('validation-fixed',[matingFinding('pass','demo-4/plug/A and demo-4/receptacle/A state that they mate'),unusedFinding],wrong);
  withFindings('validation-removed',[unusedFinding],wrong);
  const bom=join(root,'examples/bom-review/plant.star');
  execFileSync(pf,['build',bom,'-o',join(temp,'bom')]);
  execFileSync(pf,['build',bom,'-o',join(temp,'bom-added'),'--config','count=3','--against',artifact('bom','design.json')]);
  execFileSync(pf,['build',bom,'-o',join(temp,'bom-removed'),'--config','count=1','--against',artifact('bom','design.json')]);
  execFileSync(pf,['build',bom,'-o',join(temp,'bom-respec'),'--config','CAB-1/W-1.spec="0.75 mm2 copper"',
    '--against',artifact('bom','design.json')]);
  // The reference cabinet, and the same cabinet with one distribution block
  // given clamp by clamp rather than by one argument over both.
  execFileSync(pf,['build',join(root,'examples/explicit-panel/plant.star'),'-o',join(temp,'panel')]);
  execFileSync(pf,['build',join(root,'examples/methalox/plant.star'),'-o',join(temp,'methalox')]);
  // A small board laid out but for one connection, read back from its
  // KiCad file.
  execFileSync(pf,['build',join(root,'pathfinder/tests/fixtures/board/plant.star'),'-o',join(temp,'board')]);
  const clamps=join(temp,'panel-clamps-source');
  cpSync(join(root,'examples/explicit-panel'),clamps,{recursive:true});
  const sheet=readFileSync(join(clamps,'cabinet.star'),'utf8');
  const stated='x1_p3 = PT_2_5("X1.P3", p = fused,';
  assert(sheet.includes(stated));
  writeFileSync(join(clamps,'cabinet.star'),sheet.replace(stated,'x1_p3 = PT_2_5("X1.P3", p1 = fused, p2 = fused,'));
  writeFileSync(join(clamps,'pathfinder.json'),JSON.stringify(manifest));
  execFileSync(pf,['build',join(clamps,'plant.star'),'-o',join(temp,'panel-clamps')]);
  // The same cabinet with no wiring policy: nothing derives its wires, so
  // its nets are stated and not built.
  const unwired=join(temp,'panel-unwired-source');
  cpSync(join(root,'examples/explicit-panel'),unwired,{recursive:true});
  const policy='Cabinet(name = "CAB-EX", wiring = Wiring, layout = Layout)';
  const cabinet=readFileSync(join(unwired,'cabinet.layout.star'),'utf8');
  assert(cabinet.includes(policy));
  writeFileSync(join(unwired,'cabinet.layout.star'),cabinet.replace(policy,'Cabinet(name = "CAB-EX", layout = Layout)'));
  writeFileSync(join(unwired,'pathfinder.json'),JSON.stringify(manifest));
  execFileSync(pf,['build',join(unwired,'plant.star'),'-o',join(temp,'panel-unwired')]);
  writeFileSync(join(temp,'junction.star'),'signal = Net("signal")\n'+
    ['X1','X2','X3','X4'].map(name=>`Component("${name}", ports = {"1": signal})`).join('\n'));
  execFileSync(pf,['build',join(temp,'junction.star'),'-o',join(temp,'junction')]);
  browser=await chromium.launch({headless:true, ...(process.env.PF_BROWSER ? {executablePath:process.env.PF_BROWSER} : {})});
});
after(async()=>{await browser?.close();if(temp)rmSync(temp,{recursive:true,force:true});});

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
  assert.deepEqual(await children('toolbar'),['view-choices','domain-choices','frames','zoom']);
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

// Select a thing by the search at the browser's head, as a reader finds a
// part that is not on the sheet in front of them.
async function pick(page,path) {
  await browse(page);
  await page.locator('#search').fill(path);
  await page.locator(`#results button[data-result-kind="instances"][data-result-id="${path}"]`).click();await ready(page);
}
// The sidebar's zones, in order, with what the tabs and the first table hold.
const sidebar=page=>page.evaluate(()=>({
  zones:[...document.querySelectorAll('#inspector > [data-zone]')].filter(one=>!one.hidden).map(one=>one.dataset.zone),
  tabs:[...document.querySelectorAll('#tab-bar .tab')].map(one=>one.dataset.tab),
  labels:[...document.querySelectorAll('#tab-bar .tab')].map(one=>one.firstChild.textContent),
  // The tabs with nothing in them, dimmed in their places.
  dimmed:[...document.querySelectorAll('#tab-bar .tab.nil')].map(one=>one.dataset.tab),
  shown:document.querySelector('#tab-bar .tab[aria-selected="true"]')?.dataset.tab,
  columns:[...document.querySelectorAll('#tab-panel table:first-of-type thead th')].map(one=>one.textContent),
  name:document.querySelector('#identity .identity-name')?.firstChild?.textContent,
  selection:document.getElementById('inspector').dataset.selection,
}));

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

// Every selection has the same three zones, always drawn: identity, tabs and
// the view. A part and a module have the same four tabs in the same order;
// anything else has the table of what it is made of, About and Findings. A
// tab with nothing in it is dimmed in its place.
const PART_TABS=['Pinout','Channels','About','Findings'];
test('every selection shows the same three zones, and its tabs always in their order',async()=>{
  const {page,errors}=await open('methalox');
  const ZONES=['identity','tabs','picture'];
  // Opening a sheet selects nothing: the sidebar is the opened module, its
  // ports its io, so its first tab says IO.
  let shown=await sidebar(page);
  assert.equal(shown.selection,'none');
  assert.deepEqual(shown.zones,ZONES);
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
    assert.deepEqual(shown.zones,ZONES,path);
    assert.deepEqual(shown.tabs,PART_TABS,path);
    assert.equal(shown.labels[0],label,path);
    // Channels is dimmed, in its place, where there are none.
    assert.equal(shown.dimmed.includes('Channels'),!channels,path);
    assert(!shown.dimmed.includes('Pinout'),path);
    assert.deepEqual(shown.columns,columns,path);
  }
  // A part with no findings has its Findings tab dimmed and uncounted; one
  // with findings counts them beside its name.
  await pick(page,'plant/VEHICLE/TK-101');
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
  await pick(page,'plant/VEHICLE/TK-101');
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
  assert.deepEqual(rows.slice(0,5),['mains.L','mains.N','mains.PE','field.p','field.n']);
  assert.deepEqual(rows.slice(-2),['umbilical.present_feed','umbilical.present_sig']);
  assert.equal(rows.length,13);
  assert.equal(await page.locator('#tab-panel [data-port-id]').count(),0);
  // What each io reaches is outside the module.
  const reached=await page.locator('#tab-panel table.connections [data-select]').evaluateAll(links=>links.map(one=>one.dataset.select));
  assert(reached.length && reached.every(path=>!path.startsWith('plant/STATION/CAB-1/')),reached.join());
  assert.deepEqual(errors,[]);await page.close();
});

// --- The pinout -----------------------------------------------------------------
// The sidebar as wide as the reader drags it.
const widen=(page,width)=>page.evaluate(width=>document.documentElement.style.setProperty('--sidebar-width',`${width}px`),width);
// The pinout as it reads: each domain's band, and under it its table's
// shown columns, its groups and its rows, in order.
const pinout=page=>page.evaluate(()=>{
  const shown=one=>getComputedStyle(one).display!=='none';
  return [...document.querySelectorAll('#tab-panel .domain-band')].map(band=>{
    const table=band.nextElementSibling?.matches('table')?band.nextElementSibling:null;
    const rows=body=>[...body.querySelectorAll('tr:is([data-port-id],[data-io])')].map(row=>row.dataset.portId||row.dataset.io);
    return {domain:band.dataset.domain,off:band.classList.contains('off'),text:band.textContent,
      headings:table?[...table.querySelectorAll('thead th')].map(one=>one.textContent):[],
      columns:table?[...table.querySelectorAll('thead th')].filter(shown).map(one=>one.dataset.col):[],
      groups:table?[...table.querySelectorAll('tbody.group')].map(body=>{
        const bar=body.querySelector('tr.group-bar');
        return {key:body.dataset.group,title:bar.querySelector('.group-title').textContent,
          iface:bar.querySelector('.group-iface')?.textContent||null,signal:bar.querySelector('.sig')?.textContent||null,
          off:bar.classList.contains('off'),rows:rows(body)};
      }):[],
      loose:table?[...table.querySelectorAll('tbody:not(.group)')].flatMap(rows):[]};
  });
});
// A row of the pinout by its pin, as it reads.
const pinRow=(page,port)=>page.locator(`#tab-panel tr[data-port-id="${port}"]`).first().evaluate(row=>({
  pin:row.querySelector('[data-col=pin]').textContent,
  signal:[...row.querySelectorAll('[data-col=signal] .sig')].map(one=>one.textContent),
  more:row.querySelector('[data-col=signal] .more')?.textContent||null,
  via:row.querySelector('[data-col=via] .via-mark')?.dataset.via||null,
  name:row.querySelector('[data-col=via] .via-name')?.textContent||null,
  to:row.querySelector('[data-col=to]').textContent,
  net:row.querySelector('[data-col=net]').textContent,
  note:row.querySelector('[data-col=note]').textContent,
  off:row.classList.contains('off'),highlight:row.classList.contains('highlight'),className:row.className}));

test('a pinout is one table per domain under its band, and a domain the part has nothing in keeps its band, dimmed',async()=>{
  const {page,errors}=await open('methalox');
  await widen(page,700);
  // A valve: its coil electrical, its process side fluidic, two tables.
  await pick(page,'plant/VEHICLE/FV-101');
  let shown=await pinout(page);
  assert.deepEqual(shown.map(one=>[one.domain,one.off,one.text]),[['electrical',false,'Electrical'],['fluidic',false,'Fluidic']]);
  assert.deepEqual(shown[0].headings,['Pin','Signal','Via','To','Net','Description']);
  assert.deepEqual(shown[1].headings,['Port','Via','To','Line','Description'],'fluidic has no Signal');
  assert.deepEqual(shown[0].loose.concat(...shown[0].groups.map(one=>one.rows)).sort(),
    ['plant/VEHICLE/FV-101:face.A','plant/VEHICLE/FV-101:face.B','plant/VEHICLE/FV-101:face.C','plant/VEHICLE/FV-101:shell']);
  assert.deepEqual(shown[1].loose,['plant/VEHICLE/FV-101:a','plant/VEHICLE/FV-101:b']);
  // The two read as two things: each band under a rule, and a gap between
  // the first table and the second band.
  const apart=await page.evaluate(()=>{
    const [first,second]=document.querySelectorAll('#tab-panel .domain-band');
    return {gap:second.getBoundingClientRect().top-second.previousElementSibling.getBoundingClientRect().bottom,
      rules:[first,second].map(one=>parseFloat(getComputedStyle(one).borderTopWidth)),
      squares:[first,second].map(one=>getComputedStyle(one.querySelector('i')).backgroundColor)};
  });
  assert(apart.gap>=10,`the domains stand apart, gap ${apart.gap}`);
  assert.deepEqual(apart.rules,[2,2]);
  assert.notEqual(apart.squares[0],apart.squares[1],'each band wears its domain\'s colour');
  // An I/O terminal has nothing fluidic: its band stays, dimmed, with no
  // table and no words under it.
  await pick(page,'plant/STATION/CAB-1/K4');
  shown=await pinout(page);
  assert.deepEqual(shown.map(one=>[one.domain,one.off,one.headings.length>0]),[['electrical',false,true],['fluidic',true,false]]);
  assert.equal(await page.locator('#tab-panel .domain-band.fluidic').evaluate(band=>band.nextElementSibling),null);
  // A tank is the other way round.
  await pick(page,'plant/VEHICLE/TK-101');
  shown=await pinout(page);
  assert.deepEqual(shown.map(one=>[one.domain,one.off]),[['electrical',true],['fluidic',false]]);
  assert.deepEqual(shown[1].loose,['plant/VEHICLE/TK-101:N1','plant/VEHICLE/TK-101:N2','plant/VEHICLE/TK-101:N4','plant/VEHICLE/TK-101:well1']);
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
  assert.deepEqual(electrical.loose,['+24 V','0 V','PE'].map(one=>`plant/STATION/CAB-1/K4:${one}`));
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
  assert.deepEqual(electrical.groups[0].rows,['p_p','p_n','t_p','t_n','fill_out','vent_out','valve_ret'].map(one=>`lox.${one}`));
  assert.equal(await page.locator('#tab-panel tr[data-io="lox.p_p"] [data-col=pin]').textContent(),'p_p');
  // A module whose io is a channel shows the signal it shows on its bar.
  await pick(page,'plant/VEHICLE/AV-1/A1/LOX-P');
  [electrical]=await pinout(page);
  assert.deepEqual(electrical.groups.map(one=>[one.title,one.iface,one.signal,one.off]),[['loop','Loop420','PT-101',false]]);
  assert.deepEqual(errors,[]);await page.close();
});

test('a contact\'s face and back are two rows under its name once, and the faces choose only the drawing',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/VEHICLE/AV-1/J1');
  const [electrical]=await pinout(page);
  assert.deepEqual(electrical.loose.slice(0,4),['plant/VEHICLE/AV-1/J1:face.A','plant/VEHICLE/AV-1/J1:back.A',
    'plant/VEHICLE/AV-1/J1:face.B','plant/VEHICLE/AV-1/J1:back.B']);
  const face=await pinRow(page,'plant/VEHICLE/AV-1/J1:face.A'), back=await pinRow(page,'plant/VEHICLE/AV-1/J1:back.A');
  assert.equal(face.pin,'Aface');
  assert.equal(back.pin,'└back','the back hangs under the face, the contact named once');
  assert(face.className.includes('joined')&&back.className.includes('sub'));
  // The contact carries one signal: its chip is on the face's row only.
  assert.deepEqual([face.signal,back.signal],[['PT-101p'],[]]);
  // The table is the same whichever face the view draws.
  const rows=await tableRows(page);
  await page.locator('#picture-faces .picture-face').nth(1).click();await ready(page);
  assert.equal(await page.locator('#picture-faces [aria-selected="true"]').textContent(),'Wire entry');
  assert.deepEqual(await tableRows(page),rows);
  assert.equal(await page.locator('#picture-frame svg').count(),1);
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
  assert.deepEqual([row.via,row.name,row.to,row.net,row.off],['wire','W16 RD','X1.1.1','PT-301.p',false]);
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
  assert.deepEqual([row.via,row.name,row.to,row.net],['mate',null,'W-VEH-1/P1.A','LOX.p_p']);
  // NotConnected(): a cross, and the row dimmed.
  row=await pinRow(page,'plant/VEHICLE/AV-1/J1:back.H');
  assert.deepEqual([row.via,row.to,row.net,row.off],['nc','','',true]);
  // A pipe: the thick fluidic line, its designator, the port it runs to.
  await pick(page,'plant/VEHICLE/FV-101');
  row=await pinRow(page,'plant/VEHICLE/FV-101:a');
  assert.deepEqual([row.via,row.name,row.to,row.net],['pipe','L-101','QD-101.vehicle','L-101']);
  assert.deepEqual(await marks(page),['mate','mate','mate','mate','pipe','pipe']);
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
  // A pin on a node with no signal shows nothing.
  row=await pinRow(page,'plant/STATION/CAB-1/K4:0 V');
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
  const rows=await channels();
  assert.deepEqual(rows.find(row=>row[0]==='A1/LOX-P · loop'),['A1/LOX-P · loop','PT-101','lox.p_p · p_n','Loop420',false]);
  assert.deepEqual(rows.find(row=>row[0]==='A1/LOX-V · out1'),['A1/LOX-V · out1','FV-101','lox.fill_out','DigitalOut24V',false]);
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
  row=await pinRow(page,'plant/VEHICLE/W-VEH-1/P6:back.A');
  assert.deepEqual([row.via,row.name],['wire','W3 OG']);
  assert.deepEqual((await pinRow(page,'plant/VEHICLE/W-VEH-1/P6:face.B')).signal,['FV-101ret']);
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

// Nothing in the sidebar moves because a selection lacks something: the
// tabs and the view stand at one place and one height for a part with a
// layout and one without, a module, a cable, a conductor and a net.
test('selecting one thing after another never moves the tabs, nor the view or its height',async()=>{
  const {page,errors}=await open('methalox');
  const zones=()=>page.evaluate(()=>Object.fromEntries(['identity','tab-bar','tab-panel','picture','picture-frame'].map(id=>{
    const box=document.getElementById(id).getBoundingClientRect();
    return [id,[Math.round(box.top),Math.round(box.height)]];
  })));
  const first=await zones();
  const things=[['plant/STATION/CAB-1/K1'],['plant/STATION/CAB-1/K2'],['plant/STATION/CAB-1/X1.1'],['plant/STATION/CAB-1/F1'],
    ['plant/STATION/CAB-1/X10'],['plant/MAINS'],['plant/VEHICLE/FV-201'],['plant/VEHICLE/TT-101'],['plant/VEHICLE/W-VEH-1/P1'],
    ['plant/STATION/SKID-1/JB-1/X1.1'],['plant/VEHICLE/TK-101'],['plant/VEHICLE/AV-1'],['plant/STATION/CAB-1'],['plant/VEHICLE/W-VEH-1/W1'],
    ['W1/1','connections','plant/VEHICLE/W-VEH-1/connection:W1.1'],['+24V-F','nets','plant/STATION/CAB-1/net:+24V-F']];
  const drawn=new Set();
  for (const [path,kind,id] of things) {
    if (kind) await searchFor(page,path,kind,id); else await pick(page,path);
    assert.deepEqual(await zones(),first,path);
    // The view stands at the foot of the sidebar.
    assert.equal(await page.evaluate(()=>Math.round(document.getElementById('inspector').getBoundingClientRect().bottom-
      document.getElementById('picture').getBoundingClientRect().bottom)),0,path);
    if (await page.locator('#picture-frame svg').count()) drawn.add(path);
  }
  // Both kinds were seen: parts with a layout and things without one.
  assert(drawn.has('plant/STATION/CAB-1/K2')&&!drawn.has('plant/VEHICLE/TK-101'),[...drawn].join());
  assert.deepEqual(errors,[]);await page.close();
});

// A view with nothing to draw is an empty frame: no drawing, no sentence,
// and its tab dimmed. 3D is empty until a part has a model.
test('a view with nothing to show is an empty frame, and its tab is dimmed',async()=>{
  const {page,errors}=await open('methalox');
  const viewTabs=()=>page.locator('#picture-tabs .picture-tab').evaluateAll(tabs=>tabs.map(tab=>
    [tab.dataset.view,tab.textContent,tab.classList.contains('nil'),tab.getAttribute('aria-selected')]));
  const frame=()=>page.locator('#picture-frame').evaluate(node=>({svg:node.querySelectorAll('svg').length,text:node.innerText.trim()}));
  await pick(page,'plant/STATION/CAB-1/K2');
  assert.deepEqual(await viewTabs(),[['layout','Layout',false,'true'],['3d','3D',true,'false']]);
  assert.equal((await frame()).svg,1);
  assert.equal(await page.locator('#picture-fit').isDisabled(),false);
  for (const [path,kind,id] of [['plant/VEHICLE/TK-101'],['plant/STATION/CAB-1'],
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
  await pick(page,'plant/STATION/CAB-1/K2');
  assert.deepEqual(await frame(),{svg:0,text:''});
  assert.equal(await page.locator('#picture-tabs [data-view="3d"]').getAttribute('aria-selected'),'true');
  await page.locator('#picture-tabs [data-view="layout"]').click();
  assert.equal((await frame()).svg,1);
  assert.deepEqual(errors,[]);await page.close();
});

// About has three blocks, always, in one order: what the sheet states of
// this instance, the values it gives it, and what is true of every instance
// of its part, the datasheet last. A block with nothing keeps its place.
const aboutBlocks=page=>page.locator('#tab-panel .doc-block').evaluateAll(blocks=>blocks.map(block=>({
  title:block.querySelector('h3').textContent,
  text:[...block.querySelectorAll('.doc-text')].map(one=>one.textContent),
  values:[...block.querySelectorAll('dl.facts dt')].map(one=>[one.textContent,one.nextElementSibling.textContent]),
  empty:!!block.querySelector('.doc-none'),
  last:block.lastElementChild.tagName+'.'+block.lastElementChild.className,
  words:block.textContent})));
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
  assert.deepEqual(await page.locator('#picture-faces .picture-face').allTextContents(),['Mating face','Wire entry']);
  // A tank's values are the sheet's; it has no datasheet.
  await pick(page,'plant/VEHICLE/TK-101');
  blocks=await aboutBlocks(page);
  assert.deepEqual(blocks[1].values,[['pn','40 bar'],['volume_l','60']]);
  assert.equal(await page.locator('#tab-panel a.datasheet-link').count(),0);
  // A module's third block is its sheet, and its first counts what it holds.
  await pick(page,'plant/STATION/CAB-1');
  blocks=await aboutBlocks(page);
  assert.deepEqual(blocks.map(one=>one.title),['In this project','Attributes','The sheet']);
  assert.deepEqual(blocks[0].values.map(([key])=>key),['parts','conductors']);
  // No block explains itself in a sentence: an empty one is a dash.
  for (const one of blocks.filter(block=>block.empty)) assert.equal(one.words.replace(one.title,'').trim(),'',one.title);
  assert.deepEqual(errors,[]);await page.close();
});

// What the viewer's state is: selection, followed node, view, domain and
// scope. A click changes the one of these its row of the brief names.
const state=page=>page.locator('#canvas').evaluate(canvas=>({selected:canvas.dataset.selected,
  followed:canvas.dataset.followed,view:canvas.dataset.view,domains:canvas.dataset.domains,scope:canvas.dataset.scope}));
const sidebarText=page=>page.locator('#inspector').evaluate(node=>node.innerText);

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
  // The line where the cabinet's receptacle and the harness's plug are
  // mated: clicking it selects the mate and highlights its node.
  await page.locator(`#canvas g[data-edge-id][data-nets~="${net}"] .edge-hit`).first().dispatchEvent('click');await ready(page);
  let shown=await state(page);
  assert.match(shown.selected,/^connections:/);
  assert.notEqual(shown.followed,'');
  // Selecting the receptacle again keeps the highlight, since it is on
  // several nodes, and its rows on the highlighted node are marked.
  await pick(page,'plant/STATION/CAB-1/X10');
  shown=await state(page);
  assert.equal(shown.selected,'plant/STATION/CAB-1/X10');
  assert.notEqual(shown.followed,'');
  assert.deepEqual((await page.locator('#tab-panel tr.highlight').evaluateAll(rows=>rows.map(one=>one.dataset.portId))).sort(),
    ['plant/STATION/CAB-1/X10:back.1','plant/STATION/CAB-1/X10:back.3','plant/STATION/CAB-1/X10:face.1','plant/STATION/CAB-1/X10:face.3'],
    'its rows on the node, and only those, are marked: both loop supplies, which the EL3054 feeds from one +24 V, face and back of each contact');
  assert.deepEqual(errors,[]);await page.close();
});

test('a view is drawn on the face of the ports it reaches: a transmitter\'s connector is not its fluidic face',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/VEHICLE/PT-201');
  const face=name=>page.locator(`#picture-faces [data-face="${name}"]`);
  assert.equal(await face('electrical').getAttribute('aria-selected'),'true');
  assert.equal(await page.locator('#preview-canvas .pin-region').count(),6,'the receptacle, a region per contact');
  // Its process side has no drawing yet: its chip is dimmed, and chosen it
  // leaves the frame empty, with no word in it.
  assert.deepEqual(await page.locator('#picture-faces [data-face]').evaluateAll(chips=>chips.map(chip=>[chip.dataset.face,chip.classList.contains('nil')])),
    [['electrical',false],['fluidic',true]]);
  await face('fluidic').click();await ready(page);
  assert.equal(await face('fluidic').getAttribute('aria-selected'),'true');
  assert.equal(await page.locator('#preview-canvas').count(),0,'no drawing of its process side yet');
  assert.equal(await page.locator('#picture').evaluate(zone=>!zone.hidden&&zone.classList.contains('empty')),true);
  assert.equal(await page.locator('#picture-frame').evaluate(node=>{
    const copy=node.cloneNode(true);copy.querySelector('#picture-faces').remove();return copy.textContent;}),'','nothing but the chips');
  assert.deepEqual(errors,[]);await page.close();
});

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

// Two clicks on one place, as a reader double-clicks.
async function doubleClick(page,selector) {
  const target=page.locator(selector).first();
  await target.evaluate(node=>node.scrollIntoView({block:'center',inline:'center'}));
  const at=await target.evaluate(node=>{
    if (node.tagName==='path') {
      const svg=node.ownerSVGElement, box=svg.getBoundingClientRect(), view=svg.viewBox.baseVal;
      const point=node.getPointAtLength(node.getTotalLength()/2);
      return {x:box.left+point.x*(box.width/view.width),y:box.top+point.y*(box.height/view.height)};
    }
    const box=node.getBoundingClientRect();
    return {x:box.left+Math.min(box.width/2,12),y:box.top+Math.min(box.height/2,12)};
  });
  await page.mouse.dblclick(at.x,at.y);
}
const crumbs=page=>page.locator('#crumbs .crumb').allTextContents();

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
  // The section's sidebar holds no sentence: a name, the count line and
  // the table; its ends and its length are in About.
  assert.deepEqual(await identityLines(page),['S4','Harness section','plant / VEHICLE / W-VEH-1','']);
  assert.equal(await page.locator('#inspector p').count(),0);
  await page.locator('#tab-bar .tab[data-tab="About"]').click();
  const about=await aboutBlocks(page);
  assert.deepEqual([about[0].values,about[1].values],[[['from','B1'],['to','B2']],[['length','1800 mm']]]);
  assert.equal(await page.locator('#inspector p').count(),0);
  // The members are the build's, derived in pf-harness, not rebuilt here,
  // and its bundle's diameter is derived from what each member states.
  const built=JSON.parse(readFileSync(artifact('methalox','design.json'),'utf8'));
  const trunk=built.derived.harnesses.find(one=>one.assembly==='plant/VEHICLE/W-VEH-1').segments.S4;
  assert.deepEqual(trunk.members.map(one=>one.path.replace('plant/VEHICLE/W-VEH-1/','')),
    ['W1','W2','W11','W12','connection:W3','connection:W5','connection:W7','connection:W13','connection:W15','connection:W17']);
  assert.equal(trunk.without_diameter,undefined);
  assert.equal(trunk.diameter,8.7);
  assert.deepEqual(errors,[]);await page.close();
});

test('the schematic shows one domain, each arranged on its own, and switching keeps the selection',async()=>{
  const {page,errors}=await open('methalox');
  // The vehicle's sheet: its tanks, valves and instruments, and its harness.
  await enter(page,'plant/VEHICLE');
  const parts=()=>page.locator('#canvas g[data-instance]').evaluateAll(groups=>groups.map(one=>one.dataset.instance));
  const switcher=page.locator('#domain-choices');
  assert.equal(await switcher.isVisible(),true);
  assert.deepEqual(await switcher.locator('button').allTextContents(),['Electrical','Fluidic']);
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
  // The domain switch is only in Schematic.
  for (const name of ['layout','bom','validation']) {
    await view(page,name);
    assert.equal(await switcher.isVisible(),false,`no domain switch in ${name}`);
  }
  // A scope with one domain still says which it is; the other cannot be chosen.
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

// The hover text of the first mark a selector finds: the title of the
// nearest group that has one, which is what a reader sees pointing at it.
const hoverOf=(page,selector)=>page.evaluate(selector=>{
  for (let node=document.querySelector(`#canvas ${selector}`);node && node.id!=='canvas';node=node.parentNode) {
    const title=[...node.children].find(one=>one.tagName==='title');
    if (title) return title.textContent;
  }
  return null;
},selector);

test('the electrical schematic draws wires in their insulation colour and never in the domain blue',async()=>{
  const {page,errors}=await open('methalox');
  const blue=await page.evaluate(()=>{const probe=document.createElement('span');probe.style.color='var(--electrical)';
    document.body.appendChild(probe);const colour=getComputedStyle(probe).color;probe.remove();return colour;});
  const strokes=()=>page.locator('#canvas :is(path.edge,path.wire-paint,.junction-dot)').evaluateAll(nodes=>
    nodes.map(one=>{const style=getComputedStyle(one);return one.tagName==='circle' ? style.fill : style.stroke;}));
  for (const scope of ['plant','plant/STATION/CAB-1','plant/VEHICLE/W-VEH-1']) {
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
  await view(page,'schematic');await none('W-VEH-1 schematic');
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

// Drag a handle by a distance, as a reader drags an edge.
async function drag(page,selector,dx,dy) {
  const edge=await page.locator(selector).boundingBox();
  const x=edge.x+edge.width/2, y=edge.y+Math.min(edge.height/2,200);
  await page.mouse.move(x,y);await page.mouse.down();
  await page.mouse.move(x+dx,y+dy,{steps:6});await page.mouse.up();
}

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
  // The io of the cabinet with the longest name is whole, where a column of
  // one fixed width cut it.
  await pick(page,'plant/STATION/CAB-1');
  const longest=page.locator('#tab-panel .pin-table.ports td:first-child',{hasText:'present_feed'}).first();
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
  await enter(page,'plant/VEHICLE/W-VEH-1');
  await clickRoute(page,'#canvas g[data-connections="plant/VEHICLE/W-VEH-1/connection:W1.1"] .edge-hit');await ready(page);
  assert.equal(await selectedPath(page),'connections:plant/VEHICLE/W-VEH-1/connection:W1.1');
  const core=await state(page);
  assert.equal(core.followed,'plant/VEHICLE/W-VEH-1/connection:W1.1','a conductor is followed on its own');
  await view(page,'layout');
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

// W1 and W3 link three things each, so the harness draws them as places;
// their cores are still there to be clicked, on the line into a core's end
// and on the end's row of the cable's box.

// A module is one thing, and looks it from both sides: opened with nothing
// selected, the sidebar shows what selecting it from its parent shows.
// A net is named as read from the open sheet (CAB-1.analog.c1 from plant,
// analog.c1 inside CAB-1), so a row is compared by the net it is on and
// where it goes.
// The identity's four lines as they read, without the controls in them.
const identityLines=page=>page.locator('#identity').evaluate(node=>[...node.children].map(one=>{
  const copy=one.cloneNode(true);copy.querySelectorAll('button').forEach(control=>control.remove());return copy.textContent;}));
const sidebarWhole=page=>page.evaluate(()=>({
  // The control that opens a module in place is only where it is drawn on
  // the parent's sheet, so it is left out of what both sides show.
  identity:[...document.querySelectorAll('#identity > *')].map(one=>{
    const copy=one.cloneNode(true);copy.querySelector('.identity-frame')?.remove();return copy.textContent;}),
  tabs:[...document.querySelectorAll('#tab-bar .tab')].map(one=>[one.dataset.tab,one.querySelector('.tab-count')?.textContent||'']),
  rows:[...document.querySelectorAll('#tab-panel tbody tr')].map(one=>
    [one.dataset.io,one.dataset.net,one.querySelector('td[data-column="To"]')?.textContent]),
}));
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

// The identity zone is four lines, found by where they are: name, type,
// where it is, purpose. None is labelled, and none moves; a line a
// selection has nothing for stays, empty. A value the sheet gives a thing
// is in About, not here.
test('the identity has four unlabelled lines at the same place for every kind of selection',async()=>{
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
  const places=now=>now.map(([line,top,height])=>[line,top,height]);
  for (const [what,now] of seen) assert.deepEqual(places(now),places(seen[0][1]),what);
  for (const [what,now] of seen) for (const [,,,text] of now)
    assert(!/^(Name|Type|Where|Parent|Purpose|Attributes|Tag)\b/.test(text),`${what}: a labelled line, ${text}`);
  const text=what=>seen.find(([one])=>one===what)[1].map(one=>one[3]);
  // A part's type is its kind and the product it is; an assembly's, its
  // kind and its sheet.
  assert.deepEqual(text('plant/VEHICLE/AV-1/J1'),['J1','Connector · D38999/20FC98PN','plant / VEHICLE / AV-1','LOX tank']);
  assert.deepEqual(text('plant/VEHICLE/PT-101'),['PT-101','Pressure transmitter · Druck UNIK5000F','plant / VEHICLE','LOX tank pressure']);
  assert.deepEqual(text('plant/STATION/CAB-1/K4'),['K4','Analog input terminal · Beckhoff EL3054','plant / STATION / CAB-1','PT-301 and PT-302 loops']);
  assert.deepEqual(text('plant/VEHICLE/FV-101'),['FV-101','Cryogenic valve · Moog 54X135','plant / VEHICLE','LOX fill valve']);
  assert.deepEqual(text('plant/VEHICLE/TK-101'),['TK-101','Tank','plant / VEHICLE','LOX tank']);
  assert.deepEqual(text('plant/VEHICLE/AV-1'),['AV-1','Avionics box · vehicle/avionics.star','plant / VEHICLE','']);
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
    // The domain and the frames are a schematic's alone, and leave with it.
    assert(!('Electrical' in here) && !('collapse-all' in here),name);
    for (const [control,left] of Object.entries(here)) if (control in schematic)
      assert.equal(left,schematic[control],`${control} in ${name}`);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('a harness connector stands at the end of its branch, and a ground lead leaves at its splice as a wire end',async()=>{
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
  assert.deepEqual(placed['W29'],{glyph:'end',runs:1},'W29');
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
  // A board nobody has laid out keeps Layout, which says so: entering it
  // stays in Layout, and no board is drawn.
  await enter(page,'plant/CAB-1/PCB-1');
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
  // A bank with no layout of its own is not offered Layout.
  await enter(page,'plant/NESTED/BANK');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'schematic');
  assert.equal(await page.locator('button[data-view-choice="layout"]').isDisabled(),true);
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

test('a followed net shows each of its wires on the panel, and a picked wire is followed alone',async()=>{
  const graph=JSON.parse(readFileSync(artifact('cabinet-io','design.json'),'utf8'));
  const {estimates}=graph.derived.arrangements.find(one=>one.assembly==='plant/CAB-IO');
  const {page,errors}=await open('cabinet-io');
  await enter(page,'plant/CAB-IO');await view(page,'layout');
  // At rest no wire is drawn: the plate is the parts as mounted.
  assert.equal(await page.locator('#canvas g[data-wire]').count(),0);
  await page.locator('.pin-region[data-port-id="plant/CAB-IO/X1.L:1"]').dispatchEvent('click');await ready(page);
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
  const w1id='plant/CAB-IO/connection:W1';
  assert.equal((await state(page)).selected,`connections:${w1id}`);
  assert.equal((await state(page)).followed,w1id);
  assert.deepEqual(await page.locator('#canvas g[data-wire]').evaluateAll(gs=>gs.map(g=>g.dataset.wire)),[w1id]);
  assert.match(await page.locator('#followed-name').textContent(),/^W1( · |$)/);
  // Only the terminals it lands on stand forward.
  const lands=['a','b'].flatMap(end=>graph.derived.conductors.find(c=>c.id===w1id)[end].lands);
  assert.equal(Number(await page.locator('#canvas').getAttribute('data-highlighted')),lands.length);
  // A terminal follows its node again.
  await page.locator('.pin-region[data-port-id="plant/CAB-IO/X1.L:1"]').dispatchEvent('click');await ready(page);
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
  // W11 runs from K3 to the door lamp: it has no route on the plate. The
  // wire's name is beside its mark from 430 px.
  await widen(page,480);
  await page.locator('.pin-region[data-port-id="plant/STATION/CAB-1/K3:1"]').first().dispatchEvent('click');await ready(page);
  await page.locator('#tab-panel button[data-connection="plant/STATION/CAB-1/connection:W11"]').first().click();await ready(page);
  assert.equal((await state(page)).followed,'plant/STATION/CAB-1/connection:W11');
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
  const fields=await row.locator('.bom-field').evaluateAll(all=>all.map(one=>[one.querySelector('dt')?.textContent,one.querySelector('dd')?.textContent]));
  assert.deepEqual(fields,[['kind','ethercat-bus-coupler'],['width','44 mm'],['height','100 mm'],['depth','68 mm']]);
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
  // A jumper bar is one node. Its pins reach one spine rather than converging
  // on whichever of them its net happens to list first.
  const jumper=Object.values(await routes('plant/CAB-IO/X1.J'));
  assert.equal(jumper.length,4);
  assert(jumper.every(d=>spineOf(d)),`a node is drawn orthogonally: ${jumper}`);
  assert.equal(new Set(jumper.map(d=>spineOf(d).x)).size,1,'the pins of one node share one spine');
  assert.equal(new Set(jumper.map(d=>spineOf(d).end)).size,1,'and the spine reaches the pin they are all on');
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
  // Ports of a connector are separate nodes across one housing. Nothing may
  // put them on a shared spine, which would say they are commoned.
  const mated=await open('harness');
  await enter(mated.page,'plant/MATED-PAIR');
  const ports=Object.values(await (async id=>mated.page
    .locator(`#canvas g[data-instance="${id}"] path.internal-connection[data-join]`)
    .evaluateAll(nodes=>Object.fromEntries(nodes.map(n=>[n.dataset.join,n.getAttribute('d')]))))('plant/MATED-PAIR/X1'));
  assert.equal(ports.length,4,'every cavity of the housing spans its own port');
  assert(ports.every(d=>spineOf(d)===null),`separate ports stay separate lines: ${ports}`);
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
    'one click follows the whole node, across the drawings it reaches');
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

// The look of the test tooling: dark unless the reader chose light, and the
// three pane heads (the tree's search, the toolbar, the sidebar's name) a
// head high, their rules meeting in one line across the screen.
test('the viewer opens dark, and its two pane heads end on one rule',async()=>{
  const {page,errors}=await open('methalox');
  assert.equal(await page.evaluate(()=>document.documentElement.dataset.theme),'dark');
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

// `pf watch` keeps what a reader says about the design, and starts a
// session on it. T3 Code is stood in for by a script that records how it was
// called, as the real one would be on a reader's machine.
async function watching(dir,...args) {
  const bin=join(dir,'bin');mkdirSync(bin,{recursive:true});
  writeFileSync(join(bin,'t3'),`#!/bin/sh\nif [ "$2" = show ]; then printf '{"thread":{"threadId":"thread-1","link":"https://t3.example/thread-1"}}\\n'; exit; fi\n`+
    `printf '%s\\n' "$@" > '${join(dir,'t3.args')}'\ncat > '${join(dir,'t3.prompt')}'\nprintf '{"threadId":"thread-1"}\\n'\n`);
  chmodSync(join(bin,'t3'),0o755);
  const child=spawn(pf,['watch',join(dir,'plant.star'),'-o',join(dir,'out'),'--serve','127.0.0.1:0',...args],
    // Only the editor a test names opens anything.
    {env:{...process.env,PATH:`${bin}:${process.env.PATH}`,VISUAL:'',EDITOR:'',PF_EDITOR:''},stdio:['ignore','ignore','pipe']});
  let log='';
  const address=await new Promise((resolve,reject)=>{
    child.stderr.on('data',chunk=>{log+=chunk;const found=log.match(/serving (http:\/\/[^/]+)\//);if(found)resolve(found[1]);});
    child.on('exit',code=>reject(new Error(`pf watch exited ${code}: ${log}`)));
  });
  return {address,stop:()=>child.kill()};
}
function commentedProject(name) {
  const dir=join(temp,name);mkdirSync(dir,{recursive:true});
  writeFileSync(join(dir,'plant.star'),'Child = Module("child.star")\nComponent("K1")\nChild(name = "C")\n');
  writeFileSync(join(dir,'child.star'),'Component("X1")\n');
  return dir;
}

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

test('a comment on a part and on lines of a sheet starts a T3 Code thread, or a command for any agent',async()=>{
  const dir=commentedProject('commented');
  const served=await watching(dir,'--t3','here');
  const context=await browser.newContext({viewport:{width:1600,height:1000}});
  await context.grantPermissions(['clipboard-read','clipboard-write'],{origin:served.address});
  const page=await context.newPage();const errors=[];page.on('pageerror',e=>errors.push(e.message));
  try {
    await page.goto(served.address+'/');await ready(page);
    await page.waitForFunction(()=>document.getElementById('comments-open').getAttribute('aria-label')==='0 comments');
    // The sidebar's head comments on what it shows: here the part picked.
    await pick(page,'plant/K1');
    await page.locator('.identity-comment').click();
    assert.equal(await page.locator('#composer-on').textContent(),'plant/K1');
    assert(await page.locator('#composer-start').isVisible(),'T3 Code is enabled, so the composer offers it');
    await page.locator('#composer-text').fill('Is K1 rated for this?');
    await page.locator('#composer-save').click();
    await page.waitForFunction(()=>document.getElementById('comments-open').getAttribute('aria-label')==='1 comment');
    await page.waitForFunction(()=>document.querySelector('.identity-comment')?.textContent==='1');
    // In Source, lines are commented on as on a pull request: a + beside a
    // hovered line's number opens a box under the line; Esc puts it away.
    await view(page,'source');
    const add=line=>page.locator(`.source-line[data-line="${line}"] .source-add`);
    const opacity=line=>add(line).evaluate(button=>getComputedStyle(button).opacity);
    const writing=page.locator('.source-thread.writing');
    const focused=()=>page.waitForFunction(()=>document.activeElement?.classList.contains('source-write'));
    assert.equal(await opacity(2),'0');
    await page.locator('.source-line[data-line="2"] .source-number').hover();
    assert.equal(await opacity(2),'1');
    await add(2).click();
    assert.equal(await writing.locator('.source-thread-head').textContent(),'Comment on line 2');
    assert.equal(await writing.evaluate(box=>box.previousElementSibling.dataset.line),'2','under the line');
    await focused();
    await page.keyboard.press('Escape');
    assert.equal(await writing.count(),0);
    // Dragged over lines, the + picks each and opens the box under the last.
    await page.locator('.source-line[data-line="1"] .source-number').hover();
    await add(1).hover();await page.mouse.down();
    await page.locator('.source-line[data-line="2"] code').hover();await page.mouse.up();
    assert.equal(await writing.locator('.source-thread-head').textContent(),'Comment on lines 1-2');
    assert.deepEqual(await page.locator('.source-line.picked').evaluateAll(rows=>rows.map(row=>row.dataset.line)),['1','2']);
    await focused();
    // What is typed, and where, outlasts the view drawn again when a comment
    // changes elsewhere.
    await page.keyboard.type('Half a thought');
    const before=await page.locator('#canvas').getAttribute('data-render');
    await page.evaluate(()=>fetch('comments/1',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({text:'Is K1 rated for the load?'})}));
    await page.waitForFunction(old=>document.getElementById('canvas').dataset.render!==old,before,{timeout:10000});
    assert.equal(await page.locator('.source-write').inputValue(),'Half a thought');
    await focused();
    await page.keyboard.type(' more');
    assert.equal(await page.locator('.source-write').inputValue(),'Half a thought more');
    await page.keyboard.press('Escape');
    // A click on a number picks a line and a shift-click the lines up to it,
    // which C comments on; Ctrl+Enter keeps it and starts a thread on it.
    await page.locator('.source-line[data-line="1"] .source-number').click();
    await page.locator('.source-line[data-line="2"] .source-number').click({modifiers:['Shift']});
    assert.equal(await page.locator('.source-comment').textContent(),'Comment on lines 1-2');
    await page.keyboard.press('c');
    assert.equal(await writing.locator('.source-thread-head').textContent(),'Comment on lines 1-2');
    await focused();
    await page.keyboard.type('Why is the child a module?');
    await page.keyboard.press('Control+Enter');
    // Kept, it is shown under its lines, linked to the thread started on it.
    const under=page.locator('.source-thread[data-comment="2"]');
    await under.locator('a.comment-thread').waitFor();
    assert.equal(await under.locator('a.comment-thread').getAttribute('href'),'https://t3.example/thread-1');
    assert.equal(await under.locator('.comment-text').textContent(),'Why is the child a module?');
    assert.equal(await under.evaluate(box=>box.previousElementSibling.dataset.line),'2');
    assert.equal(await writing.count(),0);
    const args=readFileSync(join(dir,'t3.args'),'utf8').split('\n');
    assert.deepEqual(args.slice(0,5),['thread','start','--json','--title','Comment on plant.star:1-2']);
    assert.match(readFileSync(join(dir,'t3.prompt'),'utf8'),/1\. On `plant\.star` lines 1-2, as `plant` was built from it:\n```\nChild = Module\("child\.star"\)\nComponent\("K1"\)\n```\n> Why is the child a module\?/);
    await page.waitForFunction(()=>document.querySelectorAll('.source-line.commented').length===2);
    await page.locator('#comments-open').click();
    const rows=()=>page.locator('#comments .comment').evaluateAll(nodes=>nodes.map(row=>[row.dataset.comment,row.dataset.state]));
    assert.deepEqual(await rows(),[['2','sent'],['1','open']]);
    // Without T3 Code, the same comments are a command to paste in a terminal.
    await page.locator('#comments-copy').click();
    await page.waitForSelector('.comments-command');
    const command=await page.locator('.comments-command').textContent();
    assert(command.endsWith(`claude "$(curl -fsS '${served.address}/comments/prompt?ids=1')"`),command);
    assert.equal(await page.evaluate(()=>navigator.clipboard.readText()),command);
    await page.waitForFunction(()=>document.querySelector('#comments .comment[data-comment="1"]')?.dataset.state==='sent');
    // A comment shows what it is about, where it is drawn.
    await page.locator('#comments .comment[data-comment="1"] .comment-on').click();
    await page.waitForFunction(()=>document.getElementById('canvas').dataset.selected==='plant/K1');
    await page.locator('#comments .comment[data-comment="1"] button',{hasText:'Resolve'}).click();
    await page.waitForFunction(()=>document.getElementById('comments-open').getAttribute('aria-label')==='1 comment');
    assert.deepEqual(await rows(),[['2','sent']],'a resolved comment is put away');
    const kept=JSON.parse(readFileSync(join(dir,'plant.comments.json'),'utf8'));
    assert.deepEqual(kept.comments.map(one=>[one.id,one.state,one.on.kind]),[[1,'resolved','instance'],[2,'sent','lines']]);
    assert.deepEqual(errors,[]);
  } finally {await context.close();served.stop();}
});

test('authored documentation reaches the About tab',async()=>{
  const {page,errors}=await open('one');
  const docs=async()=>{
    await page.locator('#tab-bar .tab[data-tab="About"]').click();return page.locator('#tab-panel').innerText();
  };
  assert.match(await docs(),/Reduced GN2 stand: process equipment/,'with nothing selected, the sheet shows its docstring');
  await pick(page,'plant/FV-201');
  const valve=await docs();
  assert.match(valve,/Normally closed solenoid valve, energize to open\./);
  assert.match(valve,/A1 and A2 are the 24 V coil/,'component doc= prose is shown in full');
  assert.equal(await page.locator('#tab-panel .doc-block:last-child .doc-text').count(),2,'blank lines separate paragraphs');
  assert(!(await page.evaluate(()=>document.getElementById('canvas').textContent)).includes('Normally closed solenoid valve'),'long prose stays off the canvas');
  await enter(page,'plant/W-FIELD-1');
  assert.match(await docs(),/Field harness between the cabinet and the junction box/);
  await pick(page,'plant/W-FIELD-1/X1');
  assert.match(await docs(),/One mating face and its back connections/,'a reused definition documents every instance');
  assert.deepEqual(errors,[]);await page.close();
  // A rewritten docstring reaches the sheet's About after a rebuild.
  const edited=join(temp,'edited');
  cpSync(join(root,'examples/stand-1-configurable'),edited,{recursive:true});
  writeFileSync(join(edited,'pathfinder.json'),JSON.stringify({libraries:{hardware:join(root,'libraries/hardware')}}));
  const plant=join(edited,'plant.star');
  writeFileSync(plant,readFileSync(plant,'utf8').replace('Reduced GN2 stand:','Rewritten GN2 stand:'));
  execFileSync(pf,['build',plant,'-o',join(temp,'docs'),'--against',artifact('one','design.json')],{encoding:'utf8'});
  const compared=await open('docs');
  await compared.page.locator('#tab-bar .tab[data-tab="About"]').click();
  assert.match(await compared.page.locator('#tab-panel').innerText(),/Rewritten GN2 stand/);
  assert.deepEqual(compared.errors,[]);await compared.page.close();
});

test('drawings show individual conductors, and a click on a conductor selects it',async()=>{
  const {page,errors}=await open('one');
  const label=text=>page.locator('#canvas text.edge-label').filter({hasText:text}).first();
  await enter(page,'plant/W-FIELD-1');
  assert.equal(await page.locator('#canvas g[data-edge-id]').count(),24,'the mates in, and each conductor into its cable and out to the leads');
  assert.equal(await page.locator('#canvas text.edge-label').count(),0,'neither a mate nor a conductor is labelled: its look says what it is');
  assert.equal(await page.locator('#canvas g[data-instance="plant/W-FIELD-1/X1"] rect.socket').count(),16);
  // A conductor's row selects that conductor, and highlights its node.
  await page.locator('#canvas rect.cable-row-hit[data-conductor="plant/W-FIELD-1/connection:W1.7"]').dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),'connections:plant/W-FIELD-1/connection:W1.7');
  assert.equal(await page.locator('#canvas').getAttribute('data-following'),'true');
  assert(await page.locator('#canvas path.edge.selected,#canvas .wire-paint.selected').count()>0,'the selected conductor is marked');
  // Terminals keep two connections at one node, each its own line, named on hover.
  await enter(page,'plant/CAB-1');
  const wires=await page.locator('#canvas g[data-edge-id] > title').allTextContents();
  assert(wires.some(text=>text.startsWith('back.rtd1_p'))&&wires.some(text=>text.startsWith('card.rtd1_p')),`${wires}`);
  assert(!(await page.locator('#canvas text.edge-label').allTextContents()).some(text=>/Field/.test(text)),'interface names never label a line');
  assert.deepEqual(errors,[]);await page.close();
});

test('a mixed component is drawn with the symbol of the domain shown',async()=>{
  const {page,errors}=await open('one');
  const valve=()=>page.locator('#canvas g[data-instance="plant/FV-201"]');
  for (const [name,ports] of [['electrical',['A1','A2']],['fluidic',['a','b']]]) {
    await domain(page,name);
    assert.equal(await valve().getAttribute('data-symbol'),{electrical:'pf.coil',fluidic:'pf.valve.solenoid'}[name]);
    assert.deepEqual((await valve().locator('rect.socket').evaluateAll(nodes=>nodes.map(n=>n.dataset.portId.split(':').at(-1)))).sort(),ports);
    assert.equal(await valve().locator('text').filter({hasText:/^(Electrical|Fluidic)$/}).count(),0);
    await valve().scrollIntoViewIfNeeded();
    await valve().screenshot({path:join(root,`out/viewer-symbol-${name}.png`)});
  }
  assert.deepEqual(errors,[]); await page.close();
});

test('parent net tags mark the node they carry, and a box is focused by a stroke',async()=>{
  const {page,errors}=await open('one');
  await enter(page,'plant/JB-1');
  assert.equal(await page.locator('#canvas [data-instance^="@boundary:"] rect').count(),0,'parent connections have no hardware frame');
  const associations=await page.locator('#canvas g[data-edge-id] :is(path.edge,path.wire-paint)').evaluateAll(paths=>paths.map(path=>{
    const a=path.getPointAtLength(0), b=path.getPointAtLength(path.getTotalLength());
    return {horizontal:Math.abs(a.y-b.y)<.01,straight:Math.abs(path.getTotalLength()-Math.abs(a.x-b.x))<.01};
  }));
  assert(associations.length>0 && associations.every(edge=>edge.horizontal&&edge.straight),'each association runs straight from its actual pin');
  assert.equal(await page.locator('#canvas .edge-label').count(),0,'the net is named once, at the tag');
  const titles=await page.locator('#canvas g[data-edge-id] > title').allTextContents();
  assert(titles.length && titles.every(text=>/^W\d+\/\d/.test(text)),`each line names the conductor it is on hover: ${titles}`);
  assert(await page.evaluate(()=>{
    const canvas=document.getElementById('canvas').getBoundingClientRect();
    const hardware=[...document.querySelectorAll('#canvas rect.box')].map(box=>box.getBoundingClientRect());
    return [...document.querySelectorAll('#canvas .parent-net')].every(tag=>{
      const r=tag.getBoundingClientRect();
      return r.left>=canvas.left && r.right<=canvas.right && r.top>=canvas.top && r.bottom<=canvas.bottom &&
        hardware.every(box=>r.right<=box.left || r.left>=box.right || r.bottom<=box.top || r.top>=box.bottom);
    });
  }),'space for parent labels is reserved inside the drawing and outside the hardware');
  // A tag is not a control.
  await page.locator('#canvas g[data-instance="@boundary:do"] .parent-net').first().dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),'');
  assert.equal(await page.locator('#canvas').getAttribute('data-following'),null);
  await pick(page,'plant/JB-1/X2');
  await page.locator('#tab-panel tr[data-io="b.rtd1_p"] td:first-child').click();await ready(page);
  assert.equal(await page.locator('#canvas g[data-instance="@boundary:rtd"] .parent-net.highlight').count(),1);
  assert.equal(await page.locator('#canvas g[data-instance="@boundary:do"] .parent-net.highlight').count(),0,
    'a node reaches the boundaries it belongs to and no others');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-parent-nets-light.png')});
  // Keyboard focus must not outline a wire's bounding box: that rectangle
  // encloses every unrelated component the wire happens to cross.
  const focused=await page.evaluate(()=>{
    document.querySelector('#canvas g[data-edge-id] path.edge-hit[tabindex]')?.focus();
    const style=getComputedStyle(document.activeElement);
    return {outline:style.outlineStyle};
  });
  assert.equal(focused.outline,'none','no bounding-box ring');
  await page.keyboard.press('Tab');
  const boxRing=await page.evaluate(()=>{
    document.querySelector('#canvas rect.box').focus();
    const style=getComputedStyle(document.activeElement);
    return {outline:style.outlineStyle,stroke:style.stroke,effect:style.vectorEffect};
  });
  assert.equal(boxRing.outline,'none','no bounding-box ring in a drawing');
  assert.equal(boxRing.effect,'non-scaling-stroke','a focus ring keeps its width at any scale');
  assert.notEqual(boxRing.stroke,'rgba(0, 0, 0, 0)','a focused box is still marked');
  assert.deepEqual(errors,[]);await page.close();
});

test('the wheel zooms about the pointer and a right drag pans without selecting',async()=>{
  const {page,errors}=await open('one');
  await page.locator('#fit').click();
  const node=page.locator('#canvas g[data-instance="plant/CAB-1"] rect.box').first();
  const drawn=()=>page.evaluate(()=>document.getElementById('canvas').getBoundingClientRect().width);
  const fitted=await drawn();
  const before=await node.boundingBox();
  await page.mouse.move(before.x+before.width/2,before.y+before.height/2);
  await page.mouse.wheel(0,-900);
  await page.waitForFunction(w=>document.getElementById('canvas').getBoundingClientRect().width>w*1.5,fitted);
  const zoomed=await node.boundingBox();
  assert(zoomed.width>before.width*1.5,'the wheel zooms the drawing in');
  // Past the point where the drawing overflows the view, the graph coordinate
  // under the pointer must not move while zooming.
  const pointer={x:zoomed.x+zoomed.width/2,y:zoomed.y+zoomed.height/2};
  await page.mouse.move(pointer.x,pointer.y);
  const wide=await drawn();
  await page.mouse.wheel(0,-300);
  await page.waitForFunction(w=>document.getElementById('canvas').getBoundingClientRect().width>w,wide);
  const held=await node.boundingBox();
  assert(Math.abs(held.x+held.width/2-pointer.x)<2 && Math.abs(held.y+held.height/2-pointer.y)<2,
    'the point under the pointer stays under the pointer');
  const scroll=()=>page.evaluate(()=>{
    const s=document.getElementById('components');
    return {left:s.scrollLeft,top:s.scrollTop,maxLeft:s.scrollWidth-s.clientWidth,maxTop:s.scrollHeight-s.clientHeight};
  });
  const selection=await selectedPath(page);
  const start=await scroll();
  await page.mouse.move(pointer.x,pointer.y);
  await page.mouse.down({button:'right'});
  await page.mouse.move(pointer.x-140,pointer.y-70,{steps:8});
  await page.mouse.up({button:'right'});
  const panned=await scroll();
  // The drag moves the sheet by the pointer's travel, up to the edge of it.
  assert(Math.abs(panned.left-Math.min(start.left+140,start.maxLeft))<4 && Math.abs(panned.top-Math.min(start.top+70,start.maxTop))<4,
    `dragging pans the drawing, got ${JSON.stringify(panned)} from ${JSON.stringify(start)}`);
  assert(panned.left>start.left && panned.top>start.top,'both axes pan');
  assert.equal(await selectedPath(page),selection,'panning never changes the selection');
  const held2=await scroll();
  // The left button pans the same way, as it does the sidebar's picture,
  // and the press that ends a pan selects nothing.
  await page.mouse.move(pointer.x,pointer.y);
  await page.mouse.down();
  await page.mouse.move(pointer.x+60,pointer.y+30,{steps:6});
  await page.mouse.up();
  const after=await scroll();
  assert(Math.abs(after.left-(held2.left-60))<4 && Math.abs(after.top-(held2.top-30))<4,
    `the left button pans too, got ${JSON.stringify(after)} from ${JSON.stringify(held2)}`);
  assert.equal(await selectedPath(page),selection,'panning with it never changes the selection');
  await node.click();await ready(page);
  assert.equal(await selectedPath(page),'plant/CAB-1','the left button selects');
  await page.locator('#fit').click();
  assert(await page.evaluate(()=>{
    const stage=document.getElementById('components'),box=document.getElementById('canvas').getBoundingClientRect();
    return box.width<=stage.clientWidth && box.height<=stage.clientHeight;
  }),'Fit shows the whole drawing');
  assert.deepEqual(errors,[]);await page.close();
});

test('dense drawings keep component labels separate and every connection attached',async()=>{
  build('eight','--config','n_probes=8');
  const {page,errors}=await open('eight');
  // The strip X1 is a module from the hardware library: a leaf, not entered.
  const scopes=['plant','plant/CAB-1','plant/W-FIELD-1'];
  for(const scope of scopes) {
    if(scope!=='plant') await enter(page,scope);
    for (const shown of ['electrical','fluidic']) {
      await domain(page,shown).catch(()=>{});
      const overlap=await page.evaluate(()=>{
        const conflicts=[];
        for(const group of document.querySelectorAll('#canvas g[data-instance]')) {
          const texts=[...group.querySelectorAll('text')];
          for(let i=0;i<texts.length;i++) for(const b of texts.slice(i+1)) {
            const a=texts[i],ra=a.getBoundingClientRect(),rb=b.getBoundingClientRect();
            if(Math.min(ra.right,rb.right)-Math.max(ra.left,rb.left)>1 && Math.min(ra.bottom,rb.bottom)-Math.max(ra.top,rb.top)>1)
              conflicts.push([group.dataset.instance,a.textContent,b.textContent]);
          }
        }
        return conflicts;
      });
      assert.deepEqual(overlap,[],`${scope}: component labels must not overlap`);
      const detached=await page.evaluate(()=>{
        const canvas=document.getElementById('canvas');
        const ports=[...canvas.querySelectorAll('.socket')].map(rect=>{
          const box=rect.getBBox(), m=rect.getCTM();
          const corners=[[box.x,box.y],[box.x+box.width,box.y+box.height]].map(([x,y])=>new DOMPoint(x,y).matrixTransform(m));
          return {x0:Math.min(...corners.map(p=>p.x)),x1:Math.max(...corners.map(p=>p.x)),y0:Math.min(...corners.map(p=>p.y)),y1:Math.max(...corners.map(p=>p.y))};
        });
        const reaches=end=>ports.some(c=>end.x>=c.x0-7&&end.x<=c.x1+7&&end.y>=c.y0-7&&end.y<=c.y1+7);
        return [...canvas.querySelectorAll('path.edge,path.wire-paint:not(.wire-stripe)')].filter(path=>!path.closest('.crossing-marks')).flatMap(path=>{
          const ends=[path.getPointAtLength(0),path.getPointAtLength(path.getTotalLength())].map(p=>p.matrixTransform(path.getCTM()));
          return ends.filter(end=>!reaches(end)).map(()=>path.getAttribute('d'));
        });
      });
      assert.deepEqual(detached,[],`${scope}: drawn connections must reach actual ports`);
    }
    if(scope==='plant') {
      await domain(page,'fluidic');
      const tank=page.locator('#canvas g[data-instance="plant/TK-100"]');
      assert.equal(await tank.locator('rect.socket.fluidic').count(),11);
      await tank.screenshot({path:join(root,'out/viewer-reviewed-tank-eight.png')});
      await domain(page,'electrical');
    }
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('allocated cabinet ports show physical pins, and the pin table names wires and their far ends',async()=>{
  const {page,errors}=await open('one');
  await enter(page,'plant/CAB-1');
  const strip=page.locator('#canvas g[data-instance="plant/CAB-1/X1"]');
  assert((await strip.locator('.socket-label').allTextContents()).includes('3:a'));
  const connector=page.locator('#canvas g[data-instance="plant/CAB-1/X10"]');
  assert((await connector.locator('.socket-label').allTextContents()).includes('back.3'));
  await strip.screenshot({path:join(root,'out/viewer-allocated-strip.png')});
  // A module's Connections are its io, never the pins of the blocks inside.
  await strip.locator('rect.box').click();await ready(page);
  assert.equal(await page.locator('#tab-panel tr[data-port-id]').count(),0);
  assert(await page.locator('#tab-panel tr[data-io]').count()>0);
  // The strip is a module from the hardware library: a leaf, not entered.
  assert.equal(await page.locator('#instances button[data-toggle="plant/CAB-1/X1"]').count(),0);
  assert.deepEqual(errors,[]);await page.close();
});

test('crossings are plain lines',async()=>{
  const {page,errors}=await open('harness');
  await enter(page,'plant/SPLIT-HARNESS');
  // Only a dot says two wires connect, so a crossing without one is left as
  // two plain lines: no jump over it, and no clearance cut out of either.
  assert.equal(await page.locator('#canvas .wire-jump, #canvas mask').count(),0);
  await page.screenshot({path:join(root,'out/viewer-crossings-light.png')});
  assert.equal(await page.locator('.help-content,.viewer-help').count(),0,'no help text explains the interface');
  assert.deepEqual(errors,[]);await page.close();
});

test('individual field wires leave separate pins and cross without erasing each other',async()=>{
  const {page,errors}=await open('explicit');
  const box=page.locator('#canvas g[data-instance="plant/JB-1"]');
  for (const field of ['pressure','vent']) {
    const pins=box.locator(`rect.socket[aria-label^="plant/JB-1 ${field}."]`);
    assert.equal(await pins.count(),2,`${field} exposes its two separate nets`);
    const positions=await pins.evaluateAll(pins=>pins.map(pin=>pin.getAttribute('y')));
    assert.notEqual(positions[0],positions[1],'separate nets cannot leave one overlapping trunk');
  }
  assert.equal(await page.locator('#canvas .jump-clearance, #canvas mask').count(),0,'nothing is cut out of a neighbouring wire');
  await page.screenshot({path:join(root,'out/viewer-field-crossings-light.png')});
  assert.deepEqual(errors,[]);await page.close();
});

test('an authored shared net paints filled dots where its routes branch',async()=>{
  const {page,errors}=await open('junction');
  const dot=page.locator('#canvas .junction-dot').first();
  assert(await dot.count(),'shared net branches have junction dots');
  assert.notEqual(await dot.evaluate(el=>getComputedStyle(el).fill),'none');
  await page.screenshot({path:join(root,'out/viewer-junctions.png')});
  await follow(page,await page.locator('#canvas rect.socket[data-port-id]').first().getAttribute('data-port-id'));
  assert(await page.locator('#canvas .junction-dot.highlight').count());
  assert.deepEqual(errors,[]);await page.close();
});

// Read off the drawing: where the lines of one net leave a point in three or
// four directions, the net branches, and a dot must be there and nowhere
// else; and no line eases its corner at a dot, so a branch meets the dot
// square instead of curving past it.
test('a function frames its parts with its doc, and no line crosses a frame',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/STATION/CAB-1');
  const drawn=await page.evaluate(()=>{
    const frames=[...document.querySelectorAll('#canvas g.function')].map(group=>{
      const rect=group.querySelector('.function-frame').getBBox(), at=group.transform.baseVal.consolidate().matrix;
      return {name:group.dataset.function,x:at.e,y:at.f,width:rect.width,height:rect.height,
        doc:[...group.querySelectorAll('.function-doc')].map(line=>line.textContent).join(' ')};
    });
    const inside=(frame,p)=>p.x>=frame.x-.5&&p.x<=frame.x+frame.width+.5&&p.y>=frame.y-.5&&p.y<=frame.y+frame.height+.5;
    const lines=[...document.querySelectorAll('#canvas g[data-edge-id] .edge-hit')].map(path=>{
      const length=path.getTotalLength(), points=[0,.25,.5,.75,1].map(t=>path.getPointAtLength(length*t));
      return {id:path.closest('g[data-edge-id]').dataset.edgeId,
        frames:frames.filter(frame=>points.every(p=>inside(frame,p))).map(frame=>frame.name)};
    });
    const flags=[...document.querySelectorAll('#canvas g.interruption')].map(point=>({
      label:point.querySelector('.net-tag-label').textContent,title:point.querySelector('title').textContent,
      lines:point.querySelectorAll('text').length}));
    return {frames,lines,flags};
  });
  assert.deepEqual(drawn.frames.map(frame=>frame.name),
    ['Mains entry','24 V supply','Vehicle charging','Umbilical','Skid loops','Controller','Operator door']);
  assert.match(drawn.frames[1].doc,/^G1 makes 24 V DC from the mains/);
  assert(drawn.lines.length);
  assert.deepEqual(drawn.lines.filter(line=>line.frames.length!==1).map(line=>line.id),[],'every line stays in one frame');
  // W5 runs from F1 in the supply to a block in the umbilical: two halves,
  // each in its own frame, each ending at a flag that says where it goes on.
  const halves=drawn.lines.filter(line=>line.id.startsWith('edge:plant/STATION/CAB-1/connection:W5@'));
  assert.equal(halves.length,2);
  assert.notDeepEqual(halves[0].frames,halves[1].frames);
  const fused=drawn.flags.filter(flag=>flag.label==='+24V-F');
  assert(fused.length>=2);
  assert(fused.every(flag=>flag.lines===1 && /^\+24V-F\nContinues in /.test(flag.title)),JSON.stringify(fused));
  assert(fused.some(flag=>/24 V supply/.test(flag.title)));
  assert.deepEqual(errors,[]);await page.close();
});

test('a net\'s lines branch only at a dot, and meet it square',async()=>{
  const {page,errors}=await open('methalox');
  const read=()=>page.evaluate(()=>{
    const lines=[...document.querySelectorAll('#canvas g[data-edge-id]')].map(group=>{
      const d=group.querySelector('.edge-hit')?.getAttribute('d') || '';
      const numbers=[...d.matchAll(/([MLQ])([^MLQ]*)/g)].map(([,op,rest])=>[op,rest.trim().split(/[\s,]+/).map(Number)]);
      const points=[], eased=[];
      for (const [op,n] of numbers) {
        if (op==='Q') { eased.push({x:n[0],y:n[1]}); points.push({x:n[0],y:n[1]},{x:n[2],y:n[3]}); }
        else points.push({x:n[0],y:n[1]});
      }
      // A bridge is one conductor: its comb branches as one net.
      return {id:group.dataset.edgeId,nets:group.dataset.bridge?[`bridge:${group.dataset.bridge}`]:group.dataset.nets.split(' '),points,eased};
    });
    const dots=[...document.querySelectorAll('#canvas circle.junction-dot')].filter(dot=>!dot.closest('g[data-instance]'))
      .map(dot=>`${dot.cx.baseVal.value},${dot.cy.baseVal.value}`);
    return {lines,dots};
  });
  const branches=lines=>{
    const found=new Set(), near=(a,b)=>Math.abs(a-b)<.01;
    const nets=new Set(lines.flatMap(line=>line.nets));
    for (const net of nets) {
      const spans=lines.filter(line=>line.nets.includes(net)).flatMap(line=>line.points.slice(1).map((b,i)=>({a:line.points[i],b,id:line.id})))
        .filter(s=>!near(s.a.x,s.b.x)||!near(s.a.y,s.b.y));
      const on=(s,p)=>near(s.a.y,s.b.y) ? near(p.y,s.a.y) && p.x>=Math.min(s.a.x,s.b.x)-.01 && p.x<=Math.max(s.a.x,s.b.x)+.01
        : near(p.x,s.a.x) && p.y>=Math.min(s.a.y,s.b.y)-.01 && p.y<=Math.max(s.a.y,s.b.y)+.01;
      const candidates=spans.flatMap(s=>[s.a,s.b]);
      for (const h of spans.filter(s=>near(s.a.y,s.b.y))) for (const v of spans.filter(s=>near(s.a.x,s.b.x))) candidates.push({x:v.a.x,y:h.a.y});
      for (const p of candidates) {
        const through=spans.filter(s=>on(s,p));
        if (new Set(through.map(s=>s.id)).size<2) continue;
        const ways=new Set(through.flatMap(s=>[s.a,s.b]).filter(q=>!near(q.x,p.x)||!near(q.y,p.y))
          .map(q=>!near(q.x,p.x) ? (q.x>p.x?'E':'W') : (q.y>p.y?'S':'N')));
        if (ways.size>=3) found.add(`${p.x},${p.y}`);
      }
    }
    return [...found].sort();
  };
  for (const scope of ['plant/STATION/CAB-1','plant/VEHICLE/W-VEH-1','plant']) {
    await enter(page,scope);
    const {lines,dots}=await read();
    assert.deepEqual([...new Set(dots)].sort(),branches(lines),`${scope}: a dot where the net branches, and only there`);
    const at=new Set(dots);
    const eased=lines.flatMap(line=>line.eased.filter(p=>at.has(`${p.x},${p.y}`)).map(()=>line.id));
    assert.deepEqual(eased,[],`${scope}: no line eases its corner at a dot`);
    if (scope==='plant/STATION/CAB-1') assert(dots.length,'the cabinet\'s +24 V net branches');
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('a shared cable shows its datasheet, length, pairs and shield construction',async()=>{
  const {page,errors}=await open('harness');
  await pick(page,'plant/DATA-LINK/W1');
  await page.locator('#tab-bar .tab[data-tab="About"]').click();
  assert.match((await aboutBlocks(page))[1].words,/2500 mm/,'its length is one of its values');
  const details=await page.locator('#tab-panel').innerText();
  assert.match(details,/Belden/);
  assert.match(details,/9842/);
  assert.match(details,/pairs/);
  assert.match(details,/screens/);
  assert.equal(await page.locator('#tab-panel a.datasheet-link').getAttribute('href'),'https://catalog.belden.com/techdata/EN/9842_techdata.pdf');
  assert.deepEqual(errors,[]);await page.close();
});

test('Validation lists the scope findings, and a finding names the things it is about',async()=>{
  // This one reads a build as `pf build` wrote it. The sheet states three
  // requirements. Two are verified from the design; nothing computes a
  // voltage drop, so the third is open: a requirement nobody verified is
  // never shown as met. Beside them is what the cabinet's layout concluded,
  // what the generic field devices' pins state (nothing), and the eight
  // field-cable ends there, which nothing says how to finish.
  const {page,errors}=await open('cabinet-io');
  assert.equal(await page.locator('#count-fail').getAttribute('aria-label'),'0 failed');
  assert.equal(await page.locator('#count-insufficient').getAttribute('aria-label'),'17 insufficient');
  await view(page,'validation');
  assert.equal(await page.locator('[data-region="sidebar"]').isVisible(),true,'the sidebar keeps its place');
  assert.deepEqual(await page.locator('[data-finding-row]').filter({hasText:'no check engine'}).locator('.validation-outcome').allTextContents(),
    ['Insufficient information']);
  const text=await page.locator('#report').innerText();
  assert.match(text,/plant states "voltage-drop", and no check engine present implements it/);
  assert.match(text,/every subject is at most 5000 mm/);
  assert.match(text,/no two subjects are connected/);
  assert.match(text,/plant\/connection:W101\.1#a lands on plant\/TT-101:1 and nothing says how it is finished/);
  // A finding expands in the report; the things it is about select there.
  await page.locator('[data-finding-row]').filter({hasText:'voltage-drop'}).locator('button').click();await ready(page);
  assert.equal(await page.locator('.validation-detail-row').count(),1);
  await page.locator('#report [data-finding-subject="plant/W103"]').first().click();await ready(page);
  assert.equal(await selectedPath(page),'plant/W103');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'validation','selecting never changes the view');
  // Inside the cabinet nothing was stated, and its wires were derived.
  await enter(page,'plant/CAB-IO');
  const inside=await page.locator('#report').innerText();
  assert.match(inside,/pin 2: the terminated conductor is within the pin's accepted size and insulation diameter/);
  assert.match(inside,/\d+ parts, \d+ rails? and \d+ ducts? fit .* without overlapping/);
  assert.doesNotMatch(inside,/no check engine/);
  assert.deepEqual(errors,[]);await page.close();
});

test('one port is the same port in the mating face, the wire entry, and the schematic',async()=>{
  const {page,errors}=await open('harness');
  await enter(page,'plant/DATA-LINK');
  assert.equal(await page.locator('#picture-frame svg').count(),0,'a module has no drawing of its own');
  await follow(page,'plant/DATA-LINK/X1:3');
  assert.equal(await page.locator('#picture-frame svg').count(),1);
  // The faces are chosen in the frame, each by its short name.
  assert.deepEqual(await page.locator('#picture-faces .picture-face').allTextContents(),['Mating face','Wire entry']);
  const region=id=>page.locator(`#picture .pin-region[data-port="${id}"]`);
  assert.match(await region('3').getAttribute('class'),/highlight/);
  assert.doesNotMatch(await region('1').getAttribute('class'),/highlight/);
  const at=async id=>Number(await region(id).getAttribute('cx'));
  const mating=await at('3');
  await page.locator('#picture-faces .picture-face',{hasText:'Wire entry'}).click();
  // The other side of one part: the shape moves, the port does not.
  assert.notEqual(await at('3'),mating);
  assert.match(await region('3').getAttribute('class'),/highlight/);
  // The schematic marks the same port.
  assert.match(await page.locator('#canvas rect.socket[data-port-id="plant/DATA-LINK/X1:3"]').getAttribute('class'),/highlight/);
  // The reader keeps the face they chose while reading other parts.
  await pick(page,'plant/DATA-LINK/W1');await pick(page,'plant/DATA-LINK/X1');
  assert.equal(await page.locator('#picture-faces .picture-face[aria-selected=true]').textContent(),'Wire entry');
  assert.deepEqual(errors,[]);await page.close();
});

test('a cable with no stated construction paints a named scheme and credits it',async()=>{
  const {page,errors}=await open('harness');
  await enter(page,'plant/SCHEME-CABLE');
  await domain(page,'electrical');
  for(const code of ['WH','VT','GY/PK','RD/BU'])
    assert(await page.locator(`#canvas [data-wire-colour="${code}"]`).count()>0,code);
  await pick(page,'plant/SCHEME-CABLE/W1');
  await page.locator('#tab-bar .tab[data-tab="About"]').click();
  assert.match(await page.locator('#tab-panel').innerText(),/DIN 47100/);
  assert.deepEqual(errors,[]);await page.close();
});

test('a connection with no authored conductor stays a quiet hairline, not a second kind of wire',async()=>{
  const {page,errors}=await open('one');
  await enter(page,'plant/CAB-1');
  await domain(page,'electrical');
  assert.match(await hoverOf(page,'path.edge.logical-link'),/Nothing built: drawn as its net/);
  const links=page.locator('#canvas path.edge.logical-link');
  assert(await links.count()>0);
  // The hairline is the whole drawing of that connection: no casing to imply
  // insulation, and no colour to imply a conductor nobody authored.
  const groups=await links.evaluateAll(paths=>paths.map(path=>{
    const group=path.closest('g[data-edge-id]');
    const style=getComputedStyle(path);
    const hairline=parseFloat(getComputedStyle(document.getElementById('canvas')).getPropertyValue('--hairline'))||1;
    return {paint:group.querySelectorAll('.wire-paint').length,width:style.strokeWidth,dash:style.strokeDasharray,hairline};
  }));
  assert(groups.every(g=>g.paint===0),'a net connection draws no conductor');
  assert(groups.every(g=>parseFloat(g.width)<=Math.max(1.5,g.hairline)+.01&&g.dash!=='none'),'a net connection stays a thin dotted line');
  await follow(page,'plant/CAB-1/A_RTD:1');
  assert(await page.locator('#canvas path.edge.logical-link.highlight').count()>0,'a followed node still reads through');
  assert.deepEqual(errors,[]);await page.close();
});

test('electrical wires paint their insulation colours, shaded per theme, also while followed',async()=>{
  const {page,errors}=await open('harness');
  await enter(page,'plant/DATA-LINK');
  await domain(page,'electrical');
  const stripes=page.locator('#canvas [data-wire-colour="WH/BU"]');
  assert(await stripes.count()>0);
  assert(await page.locator('#canvas [data-wire-colour="BU/WH"]').count()>0);
  assert.equal(await stripes.first().locator('.wire-stripe').count(),1);
  assert.equal(await page.locator('#canvas .wire-casing').count(),0);
  const read=()=>stripes.first().locator('.wire-paint').evaluateAll(paths=>paths.map(p=>getComputedStyle(p).stroke));
  // Insulation is shaded per theme so it holds against the sheet.
  await theme(page,'light');
  assert.deepEqual(await read(),['rgb(169, 161, 138)','rgb(36, 105, 216)']);
  await theme(page,'dark');
  assert.deepEqual(await read(),['rgb(255, 255, 255)','rgb(63, 127, 230)']);
  await page.screenshot({path:join(root,'out/viewer-wire-colours-dark.png')});
  await theme(page,'light');
  // Following a node never repaints a conductor.
  await follow(page,(await page.locator('#canvas g[data-instance="plant/DATA-LINK/X1"] rect.socket[data-port-id]').first().getAttribute('data-port-id')));
  const followed=page.locator('#canvas path.wire-paint.edge.highlight');
  assert(await followed.count()>0);
  const followedInk=await followed.first().evaluate(path=>{
    const probe=document.createElementNS('http://www.w3.org/2000/svg','path');
    probe.style.stroke=getComputedStyle(path).getPropertyValue('--wire');
    path.parentNode.appendChild(probe);const own=getComputedStyle(probe).stroke;probe.remove();
    return {drawn:getComputedStyle(path).stroke,own};
  });
  assert.equal(followedInk.drawn,followedInk.own,'a followed conductor is drawn in its own insulation colour');
  await page.locator('#stop').click();await ready(page);
  await enter(page,'plant/POWER-BREAKOUT');
  assert(await page.locator('#canvas [data-wire-colour="RD"]').count()>0);
  assert(await page.locator('#canvas [data-wire-colour="BK"]').count()>0);
  assert.deepEqual(errors,[]);await page.close();
});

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
  // A cabinet with no layout has no Layout to offer: the interconnect
  // drawing is a system's.
  await enter(page,'plant/CAB-1');
  assert.equal(await page.locator('button[data-view-choice="layout"]').isDisabled(),true);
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
  const rail=placed.filter(one=>/\/X[123]\.\w+$/.test(one.id)).sort((a,b)=>a.x-b.x);
  assert.equal(rail.length,15);
  const middle=one=>one.y+one.height/2;
  assert(rail.every(one=>Math.abs(middle(one)-middle(rail[0]))<0.01),'one rail is one row');
  assert.deepEqual(rail.map(one=>one.id.split('/').pop()),
    ['X1.1','X1.2','X1.3','X1.4','X2.1','X2.2','X2.3','X2.4','X2.5','X2.6','X3.P1','X3.P2','X3.P3','X3.M1','X3.M2']);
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
  assert.deepEqual([about[0].values,about[1].values],[[['from','Controller end'],['to','Breakout']],[['length','600 mm']]]);
  await page.locator('#tab-bar .tab[data-tab="Carries"]').click();
  const members=await page.locator('#tab-panel table.carries tr[data-member]').evaluateAll(rows=>rows.map(row=>row.cells[0].querySelector('.connection-link').textContent));
  assert.deepEqual(members,['W1','W4','W5','W6'],'loose conductors, in natural order');
  // A conductor states its cut; its route is the sections it runs through.
  await searchFor(page,'W5','connections','plant/SPLIT-HARNESS/connection:W5');
  await page.locator('#tab-bar .tab[data-tab="About"]').click();
  assert.match((await aboutBlocks(page))[1].words,/900 mm/,'its cut is one of its values');
  await page.locator('#tab-bar .tab[data-tab="Ends"]').click();
  assert.deepEqual(await page.locator('#tab-panel .connection-facts [data-section]').evaluateAll(links=>links.map(one=>one.dataset.section)),
    ['S1','S3']);
  await view(page,'validation');
  assert.match(await page.locator('#report').innerText(),/W5 is cut 900 mm and routed 1100 mm: 200 mm short/);
  await view(page,'layout');
  await page.screenshot({path:join(root,'out/viewer-loom.png'),fullPage:true});
  // A harness with no formboard is not offered Layout.
  await enter(page,'plant/DATA-LINK');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'schematic');
  assert.equal(await page.locator('button[data-view-choice="layout"]').isDisabled(),true);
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


async function bom(page) {
  await page.locator('button[data-view-choice="bom"]').click();
  await page.waitForFunction(()=>{const c=document.getElementById('canvas');return c.dataset.render&&c.dataset.view==='bom';});
}
const bomRows=page=>page.locator('.bom-table tbody tr[data-bom-row] .bom-title').allTextContents();
const bomGroups=page=>page.locator('.bom-table tbody tr.bom-group th').allTextContents();

test('the BOM is a peer destination that reports the whole scope and keeps its drawing waiting',async()=>{
  const {page,errors}=await open('bom');
  await bom(page);
  assert.equal(await page.locator('button[data-view-choice="bom"]').getAttribute('aria-pressed'),'true');
  assert.equal(await page.locator('#view-choices button[data-view-choice="schematic"]').getAttribute('aria-pressed'),'false');
  assert.equal(await page.locator('#components').isHidden(),true);
  assert.equal(await page.locator('#zoom').isHidden(),true);
  assert.equal(await page.locator('#report h2,#report .hint,#report .report-summary').count(),0,'no heading, no sentence');
  assert.deepEqual(await bomGroups(page),['.','CAB-1','CAB-1/W-1'],'the root rolls up its nested cabinet and the harness inside it');
  const wire=page.locator('.bom-table tbody tr').filter({hasText:'bulk-wire'});
  assert.match(await wire.textContent(),/200 mm known; 1 unrecorded/,
    'a partly measured stock reports what is known instead of a short total');
  // The view switch returns to the drawing.
  await view(page,'schematic');
  assert.equal(await page.locator('#components').isHidden(),false);
  // Entering a scope keeps the question being asked; only the object changes.
  await bom(page);
  await enter(page,'plant/CAB-1');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'bom','entering a cabinet does not change the question');
  await enter(page,'plant/CAB-1/W-1');
  assert.deepEqual(await bomGroups(page),['.']);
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
  const row=page.locator('.bom-table tbody tr').filter({hasText:'generic-4-contact-connector'});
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
  assert.deepEqual((await bomRows(page)).slice(0,3),['stand-frame','generic-4-contact-connector','bolt'],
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
  assert.match(lines[1],/^"plant","stand-frame"/);
  // A bulk wire bought by the metre has no ports, so no domain says it is
  // relevant: it stays on the bill under any filter.
  assert.match(lines.find(line=>line.includes('bulk-wire')),/"2","","200","1","unclassified"/);
  assert.deepEqual(errors,[]);
  await page.close();
});

test('a BOM comparison reports each build separately',async()=>{
  const {page,errors}=await open('bom-removed');
  await bom(page);
  const connectors=page.locator('.bom-table tbody tr').filter({hasText:'generic-4-contact-connector'});
  assert.deepEqual((await connectors.locator('td').allTextContents()).slice(1),
    ['1','Not recorded','2','-1','Not recorded','Not recorded'],
    'the removed connector leaves the current quantity at one and the previous at two');
  const wire=page.locator('.bom-table tbody tr').filter({hasText:'bulk-wire'});
  assert.deepEqual((await wire.locator('td').allTextContents()).slice(1),
    ['2','100 mm known; 1 unrecorded','2','0','200 mm known; 1 unrecorded','Not recorded'],
    'a shorter cut is reported without inventing a delta against an unknown total');
  await page.screenshot({path:join(root,'out/viewer-bom.png')});
  const added=(await open('bom-added')).page;
  await bom(added);
  assert.deepEqual((await added.locator('.bom-table tbody tr').filter({hasText:'generic-4-contact-connector'})
    .locator('td').allTextContents()).slice(1),['3','Not recorded','2','+1','Not recorded','Not recorded']);
  assert.match(await added.locator('.bom-table tbody tr').filter({hasText:'bulk-wire'}).textContent(),
    /300 mm known; 1 unrecorded/);
  assert.deepEqual(errors,[]);
  await added.close();await page.close();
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
    const connectors=page.locator('.bom-table tbody tr').filter({hasText:'generic-4-contact-connector'});
    assert.equal(await connectors.locator('td').nth(1).textContent(),'2');
    content=readFileSync(artifact('bom-removed','design.json'),'utf8');
    await page.waitForFunction(()=>[...document.querySelectorAll('.bom-table tbody tr')]
      .some(row=>row.textContent.includes('generic-4-contact-connector') && row.children[1]?.textContent==='1'));
    assert.equal(await page.locator('#canvas').getAttribute('data-view'),'bom');
    assert.match(await page.locator('#report button[data-sort="quantity"]').textContent(),/↑$/,'the sort survives a rebuild');
    const revised=JSON.parse(content);
    for (const one of revised.instances) if (one.aspects?.part?.kind==='generic-4-contact-connector') one.aspects.part.specification='revised';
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
  assert.deepEqual((await spec('0.5 mm2').locator('td').allTextContents()).slice(1,5),
    ['0','Not recorded','2','-2'],'the old specification is emptied rather than quietly renamed');
  assert.deepEqual((await spec('0.75 mm2').locator('td').allTextContents()).slice(1,5),
    ['2','200 mm known; 1 unrecorded','0','+2']);
  // The cuts that moved are named by the group they are in now.
  assert.deepEqual(await spec('0.5 mm2').locator('[data-bom-instance]').allTextContents(),['CAB-1/W-1/W1','CAB-1/W-1/W2']);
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
    await page.waitForFunction(()=>document.getElementById('freshness').textContent==='Up to date');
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
    assert.equal(await page.locator('#freshness').textContent(),'Up to date');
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
  assert(await page.locator('#canvas .route-conductor').count()>0,'the followed conductor is exposed along the loom');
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

test('the overview names each line by what is built and each port by its part, never by an interface or a count',async()=>{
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
  assert(harness.includes('X1:face.1')&&skid.includes('JB-1/X1.1:1'),'a pin is named by the part and pin it is');
  assert(![...harness,...skid].some(label=>['jb','jb2','field','field2'].includes(label)),'no pin stands for an interface');
  assert.deepEqual(errors,[]);await page.close();
});

// --- Step 3: the sidebar and the drawings read connections ------------------
// The rows of the sidebar's tables, each as its cells' text and the links
// they hold.
const tableRows=page=>page.locator('#tab-panel table tbody tr').evaluateAll(rows=>rows.map(row=>({
  port:row.dataset.portId||row.dataset.io||null, connection:row.dataset.connection||null, unbuilt:row.dataset.unbuilt==='true',
  cells:[...row.cells].map(cell=>cell.textContent),
  nets:[...row.querySelectorAll('[data-net]')].map(one=>one.dataset.net),
  links:[...row.querySelectorAll('[data-port],[data-select]')].map(one=>one.dataset.port||one.dataset.select)})));
const headings=page=>page.locator('#tab-panel table thead').evaluateAll(heads=>heads.map(head=>
  [...head.querySelectorAll('th')].map(cell=>cell.textContent)));
// The face shown, and the switcher's faces.
const faces=page=>page.evaluate(()=>({
  tabs:[...document.querySelectorAll('#picture-faces [data-face]')].map(one=>one.dataset.face),
  chosen:document.querySelector('#picture-faces [aria-selected="true"]')?.dataset.face||null,
  pictures:document.querySelectorAll('#picture-frame svg').length,
  picture:document.querySelector('#picture-frame svg')?.dataset.face||null,
  tables:document.querySelectorAll('#tab-panel table').length,
  table:document.querySelector('#tab-panel table')?.dataset.face||null}));
async function searchFor(page,text,kind,id) {
  await browse(page);await page.locator('#search').fill(text);
  await page.locator(`#results button[data-result-kind="${kind}"][data-result-id="${id}"]`).click();await ready(page);
}

test('a plug shows what is built at each port: a conductor at its wire entry, a mate at its face',async()=>{
  const {page,errors}=await open('methalox');
  await pick(page,'plant/STATION/W-FLD-1/X1');
  // Both sides of contact 1 are in the one table, whichever face the
  // drawing shows: the face row names the contact, the back hangs under it.
  const rows=await tableRows(page);
  const face=rows.find(row=>row.port==='plant/STATION/W-FLD-1/X1:face.1');
  const entry=rows.find(row=>row.port==='plant/STATION/W-FLD-1/X1:back.1');
  assert.equal(rows.indexOf(entry),rows.indexOf(face)+1);
  // Mating face: mated to the cabinet's receptacle, named from where the
  // two meet, the STATION; what it carries, and the net it is on.
  assert.deepEqual(face.cells,['1face','PT-301p+1','','CAB-1/X10.1','PT-301.wall.p','']);
  assert.deepEqual(face.links,['plant/STATION/CAB-1/X10:face.1']);
  // Wire entry: the conductor by its designator and colour, and the junction
  // box terminal it lands on; its signal is the face's, said once.
  assert.deepEqual(entry.cells,['└back','','W1/1 BN','SKID-1/JB-1/X1.1.1','PT-301.jb.p','']);
  assert.deepEqual(entry.links,['plant/STATION/SKID-1/JB-1/X1.1:1']);
  const mark=port=>page.locator(`#tab-panel tr[data-port-id="${port}"] .via-mark`).getAttribute('data-via');
  assert.deepEqual([await mark(face.port),await mark(entry.port)],['mate','wire']);
  // A face chosen in the drawing changes the drawing only.
  await page.locator('#picture-faces [data-face="phoenix.HEAVYCON.plug.HC-B_10-I-UT-M.wire-entry"]').click();await ready(page);
  assert.deepEqual(await tableRows(page),rows);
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

test('every table has the columns of what is selected, and no other',async()=>{
  const {page,errors}=await open('methalox');
  const PIN=['Pin','Signal','Via','To','Net','Description'], PORT=['Port','Via','To','Line','Description'],
    IO=['Io','Signal','Via','To','Net','Description'], CONNECTION=['Connection','Signal','From','To'];
  // Electrical things with ports: a terminal, a connector, an I/O terminal.
  // A table's first heading is its domain's word for a port, and whichever
  // face the drawing shows, the table is the same.
  for (const path of ['plant/STATION/CAB-1/X1.1','plant/STATION/W-FLD-1/X1','plant/STATION/CAB-1/K2']) {
    await pick(page,path);
    for (const face of await page.locator('#picture-faces [data-face]').all()) {
      await face.click();await ready(page);
      assert.deepEqual(await headings(page),[PIN],path);
    }
    assert.deepEqual(await headings(page),[PIN],path);
  }
  // A valve: its coil is electrical, its process face fluidic, a table each,
  // the fluidic one with no Signal.
  await pick(page,'plant/VEHICLE/FV-201');
  assert.deepEqual(await headings(page),[PIN,PORT],'valve');
  // A module's ports are its io fields.
  await pick(page,'plant/STATION/CAB-1');
  assert.deepEqual(await headings(page),[IO],'module');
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

test('a part shows one face at a time in its drawing, and every pin in its table whichever face is shown',async()=>{
  const {page,errors}=await open('methalox');
  // A connector: two faces, one drawing at a time; one table with both.
  await pick(page,'plant/STATION/W-FLD-1/X1');
  let shown=await faces(page);
  assert.deepEqual(shown.tabs,['phoenix.HEAVYCON.plug.HC-B_10-I-UT-M.mating-face','phoenix.HEAVYCON.plug.HC-B_10-I-UT-M.wire-entry'],'mating face first');
  assert.deepEqual([shown.pictures,shown.tables],[1,1]);
  assert.equal(shown.picture,shown.chosen);
  const rows=await tableRows(page);
  assert(rows.some(row=>row.port.endsWith(':face.1'))&&rows.some(row=>row.port.endsWith(':back.1')),'both faces in the table');
  await page.locator('#picture-faces [data-face="phoenix.HEAVYCON.plug.HC-B_10-I-UT-M.wire-entry"]').click();await ready(page);
  shown=await faces(page);
  assert.deepEqual([shown.chosen,shown.picture],Array(2).fill('phoenix.HEAVYCON.plug.HC-B_10-I-UT-M.wire-entry'));
  assert.deepEqual([shown.pictures,shown.tables],[1,1]);
  assert.deepEqual(await tableRows(page),rows,'the face chosen changes the drawing only');
  // A part in both domains: its faces are its domains, a table each.
  await pick(page,'plant/VEHICLE/FV-201');
  shown=await faces(page);
  assert.deepEqual(shown.tabs,['electrical','fluidic']);
  assert.equal(shown.tables,2);
  const ports=()=>page.locator('#tab-panel table').evaluateAll(tables=>tables.map(table=>
    [...table.querySelectorAll('tr[data-port-id]')].map(row=>row.dataset.portId)));
  // The valve's coil is on its own D38999 receptacle; its process ports are fluidic.
  const both=[['plant/VEHICLE/FV-201:face.A','plant/VEHICLE/FV-201:face.B','plant/VEHICLE/FV-201:face.C','plant/VEHICLE/FV-201:shell'],
    ['plant/VEHICLE/FV-201:a','plant/VEHICLE/FV-201:b']];
  assert.deepEqual(await ports(),both);
  await page.locator('#picture-faces [data-face="fluidic"]').click();await ready(page);
  assert.equal((await faces(page)).chosen,'fluidic');
  assert.deepEqual(await ports(),both);
  // A part with one face has nothing to choose: no chips, its one drawing
  // and its one table.
  await pick(page,'plant/STATION/CAB-1/X1.1');
  shown=await faces(page);
  assert.deepEqual([shown.tabs,shown.pictures,shown.tables],[[],1,1]);
  assert.equal(await page.locator('#picture-faces').count(),0);
  // Following a To link opens the face of the port it names in the drawing.
  await pick(page,'plant/STATION/W-FLD-1/X1');
  await page.locator('#picture-faces [data-face="phoenix.HEAVYCON.plug.HC-B_10-I-UT-M.mating-face"]').click();await ready(page);
  await pick(page,'plant/STATION/SKID-1/JB-1/X1.1');
  await page.locator('#tab-panel [data-port="plant/STATION/W-FLD-1/X1:back.1"]').click();await ready(page);
  assert.equal(await selectedPath(page),'plant/STATION/W-FLD-1/X1');
  shown=await faces(page);
  assert.deepEqual([shown.chosen,shown.picture],['phoenix.HEAVYCON.plug.HC-B_10-I-UT-M.wire-entry','phoenix.HEAVYCON.plug.HC-B_10-I-UT-M.wire-entry']);
  assert(await page.locator('#tab-panel tr[data-port-id="plant/STATION/W-FLD-1/X1:back.1"]').count());
  assert.deepEqual(errors,[]);await page.close();
});

test('the overview draws one line per connection, named by its designator on hover, and its colour is the line\'s',async()=>{
  const {page,errors}=await open('methalox');
  // The station's sheet, where the field harness's conductors are lines.
  await enter(page,'plant/STATION');
  await domain(page,'electrical');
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

test('the two clamps of a distribution block on one net are one place in the Schematic, and two rows in its table',async()=>{
  const check=async name=>{
    const {page,errors}=await open(name);
    await enter(page,'plant/CAB-EX');
    await pick(page,'plant/CAB-EX/X1.P3');
    // The table: one row per clamp, each with its own conductor.
    const rows=await tableRows(page);
    assert.deepEqual(rows.map(row=>[row.port,row.cells[2]]),[
      ['plant/CAB-EX/X1.P3:1','W3 RD'],['plant/CAB-EX/X1.P3:2','W4 RD'],['plant/CAB-EX/X1.P3:bridge','']]);
    // The drawing: the two clamps are one place for +24V-F, and both lines
    // end on it.
    const drawn=await page.evaluate(()=>{
      const sockets=[...document.querySelectorAll('#canvas rect.socket[data-port-id^="plant/CAB-EX/X1.P3:"]')];
      return {sockets:sockets.map(one=>[one.dataset.portId,one.querySelector('title')?.textContent.split('\n')[0]]),
        edges:[...document.querySelectorAll('#canvas g[data-edge-id]')].map(one=>one.dataset.edgeId).sort()};
    });
    assert.deepEqual(drawn.sockets,[['plant/CAB-EX/X1.P3:1','1–2'],['plant/CAB-EX/X1.P3:bridge','bridge']]);
    const projected=await designOf(page).then(design=>{
      const idx=PF.index(design);
      const view=PF.project(idx,'plant/CAB-EX');
      const place=view.sockets.get('socket:plant/CAB-EX/X1.P3:1');
      return view.edges.filter(edge=>edge.a===place.id||edge.b===place.id).map(edge=>edge.label).sort();
    });
    assert.deepEqual(projected,['W3','W4']);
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
  // The two clamps of X0.L on one net are one place, named once.
  const block=await sockets('plant/STATION/CAB-1/X0.L');
  assert.deepEqual(block.map(one=>one.name),['1–2']);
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
  // every card alike: the EtherCAT block's power contacts, on four cards.
  await page.locator('#canvas rect.socket[data-port-id="plant/STATION/CAB-1/K2:+24 V"]').dispatchEvent('click');await ready(page);
  const plates=await page.locator('#canvas g[data-instance] rect.socket-band.highlight').evaluateAll(bands=>bands.map(band=>{
    const card=band.closest('g[data-instance]').querySelector('rect.box');
    const [x,w,width]=[band.x.baseVal.value,band.width.baseVal.value,card.width.baseVal.value];
    return {edge:x===0||Math.abs(x+w-width)<.5,narrower:w<width/2+.5};
  }));
  assert(plates.length>=2);
  assert(plates.every(one=>one.edge&&one.narrower),JSON.stringify(plates));
  assert.deepEqual(errors,[]);await page.close();
});

// --- Feature 10: a cable is one box its conductors pass through -------------
// A cable's box on the sheet shown: its rows, top to bottom, and the lines
// that run in and out of each.
const cableOf=(page,cable)=>page.evaluate(cable=>{
  const box=document.querySelector(`#canvas g[data-instance="cable:${cable}"]`);
  if (!box) return null;
  const rows=[...box.querySelectorAll('rect.cable-row-hit')].sort((a,b)=>a.y.baseVal.value-b.y.baseVal.value);
  const lines=id=>[...document.querySelectorAll(`#canvas g[data-edge-id][data-connections="${id}"]`)].map(one=>one.dataset.edgeId.slice(-2));
  return {head:[...box.querySelectorAll('.node-title,.node-subtitle')].map(one=>one.textContent),
    rows:rows.map(row=>({id:row.dataset.conductor,name:row.getAttribute('aria-label').split(' ').pop(),lines:lines(row.dataset.conductor).sort()})),
    twists:[...box.querySelectorAll('.cable-twist')].map(one=>one.dataset.pair),
    dashed:[...box.querySelectorAll('path.screen-row')].map(one=>one.getAttribute('stroke-dasharray'))};
},cable);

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
  await page.locator(`#canvas rect.cable-row-hit[data-conductor="${id('W1','2')}"]`).dispatchEvent('click');await ready(page);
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

test('on the harness Layout a conductor\'s own end is named by its designator and its type',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/VEHICLE/W-VEH-1');await view(page,'layout');
  const end=page.locator('#canvas g[data-placed="plant/VEHICLE/W-VEH-1/connection:W29"]');
  assert.equal(await end.locator('.route-part-name').textContent(),'W29');
  assert.equal(await end.locator('.route-part-type').textContent(),'M22759_16_22_5');
  const text=await page.locator('#canvas').evaluate(node=>[node.textContent,...[...node.querySelectorAll('[aria-label]')].map(one=>one.getAttribute('aria-label'))].join('\n'));
  assert.doesNotMatch(text,/connection:/,'no label shows an internal id');
  assert.deepEqual(errors,[]);await page.close();
});


// The system's Layout is the interconnect drawing: the P&ID's parts with
// their symbols, the bodies, and one line per run pf-system derived.
const layoutOf=async(name,scope='plant')=>{
  const {page,errors}=await open(name);
  if (scope!=='plant') await enter(page,scope);
  await view(page,'layout');
  return {page,errors,system:PF.index(JSON.parse(readFileSync(artifact(name,'design.json'),'utf8'))).systems.get(scope)};
};
// The centre of each drawn part, in drawing units, by path.
const centres=(page,selector,key)=>page.locator(selector).evaluateAll((groups,key)=>Object.fromEntries(groups.map(g=>{
  const b=g.getBBox(), m=g.transform?.baseVal?.consolidate()?.matrix;
  const frame=g.querySelector('rect.box')?.getBBox() || b;
  return [g.dataset[key],[frame.x+(m?.e||0)+frame.width/2,frame.y+(m?.f||0)+frame.height/2]];
})),key);
const near=(a,b,tolerance=1)=>Math.hypot(a[0]-b[0],a[1]-b[1])<=tolerance;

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

// Every leg of a bundle, and where its line ends: a line runs from a leg to
// the point the bundle splits at, or from there to a leg.
const legsOf=(page,run)=>page.locator(`#canvas g[data-run="${run}"] path.carrier-casing`).evaluateAll(paths=>
  paths.flatMap(p=>[[p.dataset.leg,p.dataset.from],[p.dataset.legTo,p.dataset.to]]).filter(([leg])=>leg));

test('the boxes are bodies, and the vehicle harness is one bundle ending on each box, device and the ground stud',async()=>{
  const {page,errors}=await layoutOf('methalox','plant/VEHICLE');
  const H='plant/VEHICLE/W-VEH-1';
  const legs=await legsOf(page,H);
  // It leaves the vehicle at its umbilical io, open on this sheet.
  assert.deepEqual(legs.map(([leg])=>leg).sort(),['AV-1/J1','AV-1/J2','AV-1/J3','BAT-1/J1','FV-101','FV-201','GND-1',
    'PT-101','PT-201','TT-101','TT-201','VV-102','VV-202'].map(one=>`plant/VEHICLE/${one}`).concat(['open:umbilical']).sort());
  // No point is drawn where it splits: its lines meet there, and its name is written there.
  assert.equal(await page.locator(`#canvas [data-split="${H}"] circle`).count(),0);
  assert.equal(await page.locator(`#canvas [data-split="${H}"] text`).textContent(),'W-VEH-1');
  const split=(await page.locator(`#canvas [data-split="${H}"]`).getAttribute('data-at')).split(',').map(Number);
  const meeting=await page.locator(`#canvas g[data-run="${H}"] path.carrier-casing`).evaluateAll(paths=>
    paths.map(p=>[p.dataset.from,p.dataset.to].map(one=>one.split(',').map(Number))));
  assert(meeting.every(ends=>ends.some(end=>Math.hypot(end[0]-split[0],end[1]-split[1])<=4)),'every line of it meets at the split');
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
  assert.deepEqual(legs.sort(),['open:spare','plant/CTRL-1/X1','plant/NODE-A/X1','plant/NODE-B/X1']);
  assert.equal(await page.locator('#canvas [data-split="plant/W-TRUNK-1"]').count(),1,'one bundle, splitting once');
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
  assert(ends.some(nets=>nets.includes('battery.bus_p')),'a line carries the bus');
  const pin=page.locator('#canvas g[data-instance="plant/VEHICLE/BAT-1/J1"] [data-port-id="plant/VEHICLE/BAT-1/J1:face.D"]');
  assert.equal(await pin.count(),1);
  const before=await state(page), designBefore=readFileSync(artifact('methalox','design.json'),'utf8');
  // One click on the toggle closes it: a box with its io, and nothing else changes.
  await page.locator('#canvas [data-frame-toggle="plant/VEHICLE/BAT-1"]').click();await ready(page);
  assert.equal(await frame.count(),0);
  assert.equal(await page.locator('#canvas g[data-instance="plant/VEHICLE/BAT-1"] rect.box').count(),1,'closed, it is a box');
  assert.equal(await page.locator('#canvas g[data-instance="plant/VEHICLE/BAT-1/K1"]').count(),0);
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

test('a module from a library is a leaf: no toggle in the tree, not entered from a drawing, still on the bill',async()=>{
  const {page,errors}=await open('library');
  // The browser lists it as one module, with nothing under it.
  assert.equal(await page.locator('#instances button[data-toggle="plant/B1"]').count(),0);
  assert.equal(await page.locator('#instances button[data-instance="plant/B1/J1"]').count(),0);
  // A double click on it in the drawing selects it and enters nothing.
  await doubleClick(page,'#canvas g[data-instance="plant/B1"] rect.box');await ready(page);
  assert.equal((await state(page)).scope,'plant');
  assert.equal(await selectedPath(page),'plant/B1');
  assert.equal(await page.locator('#canvas [data-frame-toggle="plant/B1"]').count(),0,'and it is never drawn open');
  // What is bought inside it is still on the bill of materials.
  await view(page,'bom');
  const bill=await page.locator('#report').innerText();
  assert.match(bill,/H-2/);assert.match(bill,/S-1/);assert.match(bill,/C-1/);
  assert.deepEqual(errors,[]);await page.close();
});

test('a module of the project is unaffected: it opens as before',async()=>{
  const {page,errors}=await open('methalox');
  assert.equal(await page.locator('#instances button[data-toggle="plant/STATION"]').count(),1);
  await doubleClick(page,'#canvas g[data-instance="plant/STATION"] rect.box');
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.scope==='plant/STATION');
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
  assert(carrying.length>=1&&carrying.length<legs.length,JSON.stringify(legs));
  assert.equal(carrying.length,2,JSON.stringify(legs));
  assert((await traced()).length>0);
  // A stretch the trace does not take stands back, as on the harness's own view.
  assert.equal(await page.locator('#canvas [data-run="plant/VEHICLE/W-VEH-1"] path.carrier-casing.off-trace').count(),legs.length-2);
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
  assert.equal(umbilical.length,12);
  assert.equal(umbilical.filter(one=>one.side==='WEST').length,6,JSON.stringify(umbilical));
  // The field harness: its plug's mating side toward the cabinet, its wires
  // toward the skid.
  await enter(page,'plant/STATION');
  const field=await page.locator('#canvas g[data-instance="plant/STATION/W-FLD-1"] .socket-label').evaluateAll(labels=>labels.map(label=>({
    text:label.textContent,anchor:label.getAttribute('text-anchor')})));
  const faceSide=new Set(field.filter(one=>one.text.includes('face')).map(one=>one.anchor));
  const backSide=new Set(field.filter(one=>one.text.includes('back')).map(one=>one.anchor));
  assert.equal(faceSide.size,1);assert.equal(backSide.size,1);
  assert.notDeepEqual([...faceSide],[...backSide],JSON.stringify(field));
  // A harness that splits: a row is left free between two connectors.
  await enter(page,'plant/VEHICLE');
  const rows=(await sides('plant/VEHICLE/W-VEH-1')).filter(one=>one.side==='EAST').map(one=>one.y).sort((a,b)=>a-b);
  const steps=new Set(rows.slice(1).map((y,i)=>Math.round(y-rows[i])));
  assert(steps.size===2,`rows a step apart, and two steps between groups: ${[...steps]}`);
  assert.deepEqual(errors,[]);await page.close();
});

test('a connector is read across: its face toward what it meets, its wires on the other side',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/W-UMB-1');await domain(page,'electrical');
  const pins=path=>page.locator(`#canvas g[data-instance="${path}"] .socket-label`).evaluateAll(labels=>labels.map(label=>({
    text:label.textContent,anchor:label.getAttribute('text-anchor'),y:Math.round(+label.getAttribute('y'))})));
  const centre=path=>page.locator(`#canvas g[data-instance="${path}"] rect.box`).first().evaluate(r=>{const b=r.getBoundingClientRect();return b.x+b.width/2;});
  // The station's insert X1, then the wires, then the vehicle's plug P1.
  const [x1,p1]=[await pins('plant/W-UMB-1/X1'),await pins('plant/W-UMB-1/P1')];
  assert(await centre('plant/W-UMB-1/X1')<await centre('plant/W-UMB-1/P1'));
  const side=(pins,part)=>[...new Set(pins.filter(one=>one.text.startsWith(part)).map(one=>one.anchor))];
  // A label on the left starts at its pin, one on the right ends at it.
  assert.deepEqual([side(x1,'face'),side(x1,'back')],[['start'],['end']],JSON.stringify(x1));
  assert.deepEqual([side(p1,'face'),side(p1,'back')],[['end'],['start']],JSON.stringify(p1));
  // Each face pin stands on the row of the pin behind it.
  for (const pin of [...x1,...p1].filter(one=>one.text.startsWith('face.'))) {
    const back=[...x1,...p1].find(one=>one.text===pin.text.replace('face.','back.'));
    if (back) assert.equal(back.y,pin.y,pin.text);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('a cabinet\'s layout shows each face of its enclosure beside the plate, with what is on it',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant/STATION/CAB-1');
  await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-faces'),'bottom door');
  // The door holds the start button and the lamp; the bottom the two wall
  // connectors and a gland, which opens its part.
  const on=face=>page.locator(`#canvas g[data-face="${face}"] [data-on-face]`).evaluateAll(rects=>rects.map(r=>r.dataset.onFace));
  assert.deepEqual(await on('door'),['plant/STATION/CAB-1/S1','plant/STATION/CAB-1/H1']);
  assert.deepEqual(await on('bottom'),['plant/STATION/CAB-1/X10','plant/STATION/CAB-1/X11','bottom:1.3']);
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
  for (const [id,count,sheet,first] of [['plant/VEHICLE/W-VEH-1',8,'vehicle/harness.star','Board'],
    ['plant/STATION/CAB-1',7,'station/cabinet.star','Mounting plate']]) {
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
  for (const point of loom.points) assert(point.mm,'where each node is in mm stays on it');
  assert.match(await page.locator('#canvas').getAttribute('aria-label'),/not to scale/);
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

// A point on a drawn piece of the board, where a reader would aim: the
// middle of a pad, or a point along a track.
async function boardPoint(page,selector) {
  const target=page.locator(selector).first();
  return target.evaluate(node=>{
    const length=node.getTotalLength?.() || 0, point=length && node.tagName==='path' && node.classList.contains('track')
      ? node.getPointAtLength(Math.min(length/2,length)) : null;
    if (!point) { const box=node.getBoundingClientRect(); return {x:box.left+box.width/2,y:box.top+box.height/2}; }
    const screen=new DOMPoint(point.x,point.y).matrixTransform(node.getScreenCTM());
    return {x:screen.x,y:screen.y};
  });
}
const FC='plant/VEHICLE/AV-1/A1';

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
  assert.match(await page.locator('#view-tip').textContent(),/U2 · 1/);
  assert.deepEqual(errors,[]);await page.close();
});

test('a pad on the board follows its node into the schematic and the 3D view, and a part picked in 3D is selected everywhere',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,FC);await view(page,'layout');
  const canvas=page.locator('#canvas');
  const at=await boardPoint(page,`#canvas path.pad[data-port="${FC}/U2:1"]`);
  await page.mouse.click(at.x,at.y);await ready(page);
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

// The sidebar's view of a part on a board: its footprint alone and its
// model alone, drawn by what draws the main view's board and its 3D.
const zoneTabs=page=>page.locator('#picture-tabs .picture-tab').evaluateAll(tabs=>tabs.map(tab=>
  [tab.dataset.view,tab.classList.contains('nil'),tab.getAttribute('aria-selected')]));
// What the frame holds: its drawing's boxes, each pad's port and number,
// and whatever text is in it that is not a pad's number.
const zoneDrawing=page=>page.evaluate(()=>{
  const frame=document.getElementById('picture-frame'), canvas=document.getElementById('preview-canvas');
  const box=node=>{const r=node.getBoundingClientRect();return {left:r.left,top:r.top,right:r.right,bottom:r.bottom,width:r.width,height:r.height};};
  return {frame:box(frame), svg:canvas&&box(canvas), sheet:canvas&&box(canvas.querySelector('.board-sheet')),
    face:canvas?.dataset.face||null, solid:frame.querySelectorAll('canvas').length,
    pads:[...frame.querySelectorAll('.pad')].map(pad=>({port:pad.dataset.portId||null,lit:pad.classList.contains('highlight'),
      control:pad.getAttribute('role')==='button',layer:pad.closest('.board-cu').dataset.layer,...box(pad)})),
    // A number's type size is its size on the screen, in px.
    numbers:[...frame.querySelectorAll('.pad-number:not(.unread)')].map(label=>({number:label.textContent,port:label.dataset.port||null,
      px:Number(label.getAttribute('font-size'))*Math.hypot(label.getScreenCTM().a,label.getScreenCTM().b),...box(label)})),
    hidden:frame.querySelectorAll('.pad-number.unread').length,
    drawings:Object.fromEntries(['board-silk','board-fab','board-courtyard'].map(kind=>[kind,
      [...frame.querySelectorAll(`.${kind}`)].map(group=>group.dataset.layer+':'+group.querySelectorAll('path').length).join()])),
    text:[...frame.querySelectorAll('text:not(.pad-number)')].map(one=>one.textContent)};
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
  assert.deepEqual([frame.solid,frame.svg,frame.pads.length,frame.text],[1,null,0,[]]);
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

// --- The agent ------------------------------------------------------------------
// Served by `pf watch`, the page offers an agent three tools and runs the
// calls the server hands it. The relay here is a fake: it serves the page,
// keeps the tools it is offered, hands out calls one at a time and keeps
// the reader's changes the page sends.
async function relay(name,{answer='relay',comments=null}={}) {
  const seen=[],queue=[],held=[],results=new Map(),changes=[];let tools=null,calls=0;
  const server=createServer((req,res)=>{
    let body='';req.on('data',chunk=>body+=chunk);req.on('end',()=>{
      seen.push(`${req.method} ${req.url}`);
      const json=(status,value)=>{res.writeHead(status,{'Content-Type':'application/json'});res.end(value===undefined?'':JSON.stringify(value));};
      // With `comments`, the server keeps them as pf watch does.
      if (comments && req.url==='/comments') {
        if (req.method==='POST') {
          const {text,on}=JSON.parse(body),comment={id:comments.length+1,text,on,state:'open',created:0};
          comments.push(comment);return json(200,comment);
        }
        return json(200,{version:1,comments,sessions:{}});
      }
      if (!req.url.startsWith('/agent/')) {res.setHeader('Content-Type','text/html');return res.end(readFileSync(artifact(name,'index.html')));}
      if (answer==='404') return json(404,{error:'no relay'});
      if (answer==='page') {res.setHeader('Content-Type','text/html');return res.end(readFileSync(artifact(name,'index.html')));}
      if (req.url==='/agent/tools') {tools=JSON.parse(body).tools;return json(200,{});}
      if (req.url==='/agent/changes') {changes.push(JSON.parse(body).changes);return json(200,{});}
      if (req.url.startsWith('/agent/result/')) {
        results.get(decodeURIComponent(req.url.slice('/agent/result/'.length)))?.(JSON.parse(body));return json(200,{});
      }
      if (req.url==='/agent/next') {
        const give=()=>{const call=queue.shift();call?json(200,call):(res.writeHead(204),res.end());};
        if (queue.length) return give();
        const timer=setTimeout(()=>{held.splice(held.indexOf(hand),1);give();},2000);
        const hand=()=>{clearTimeout(timer);give();};held.push(hand);return;
      }
      json(404,{});
    });
  });
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
  const page=await browser.newPage({viewport:{width:1600,height:1000}});
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.goto(`http://127.0.0.1:${server.address().port}/`);await ready(page);
  const call=(tool,input)=>new Promise(resolve=>{
    const id=`call-${++calls}`;results.set(id,resolve);queue.push({id,tool,input});held.shift()?.();
  });
  const close=async()=>{await page.close();for (const hand of held.splice(0)) hand();server.closeAllConnections();
    await new Promise(resolve=>server.close(resolve));};
  return {page,errors,seen,changes,call,close,tools:()=>tools};
}
const act=(agent,...steps)=>agent.call('act',{steps});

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
    assert.deepEqual(toggles.map(one=>one.label),['Schematic','Layout','3D','BOM','Source','Validation','Electrical','Fluidic']);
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
