import test, {before, after} from 'node:test';
import assert from 'node:assert/strict';
import {chromium} from 'playwright';
import {cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {resolve, join} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {execFileSync} from 'node:child_process';
import {createServer} from 'node:http';
import {createRequire} from 'node:module';

const require=createRequire(import.meta.url);
const PF=require('./model.js');
const PFBom=require('./bom.js');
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
const unusedFinding={id:'contact-fit:plant/UNUSED/X',check:'contact-fit',outcome:'not-applicable',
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
async function open(name) {
  const page=await browser.newPage({viewport:{width:1600,height:1000}});
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.goto(pathToFileURL(artifact(name,'index.html')).href);await ready(page);
  return {page,errors};
}
async function enter(page,id) {
  const parts=id.split('/');
  for (let n=2;n<parts.length;n++) {
    const toggle=page.locator(`#instances button[data-toggle="${parts.slice(0,n).join('/')}"]`);
    if (await toggle.count() && await toggle.getAttribute('aria-expanded')==='false') await toggle.click();
  }
  await page.locator(`#instances button[data-instance="${id}"]`).dblclick();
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
  const at=await target.evaluate(node=>{
    const svg=node.ownerSVGElement, box=svg.getBoundingClientRect(), view=svg.viewBox.baseVal;
    const point=node.getPointAtLength(node.getTotalLength()/2);
    return {x:box.left+point.x*(box.width/view.width),y:box.top+point.y*(box.height/view.height)};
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
// Follow the potential on one pin: select its part and click its row in the
// part's Connections table.
async function follow(page,port) {
  const part=port.slice(0,port.lastIndexOf(':'));
  await pick(page,part);
  // A contact a connector shows from both sides is a row of both its tables.
  const row=page.locator(`#tab-panel tr[data-port-id="${port}"]`).first();
  if (!await row.isVisible()) {
    for (const tab of await page.locator('#tab-panel .table-tabs .tab').all()) {
      await tab.click();
      if (await row.isVisible()) break;
    }
  }
  await row.locator('td[data-column="Net"]').click();await ready(page);
}
// The Layout drawings read where hardware sits, which under
// kernel v2 is a formboard or layout file beside a sheet, and where a module
// is reached, which is derived. The tests of those drawings below are the
// ones written for kernel v1, changed only where the answer is now derived
// and no longer authored.
before(async()=>{
  temp=mkdtempSync(join(tmpdir(),'pf-browser-'));
  execFileSync(pf,['build',join(root,'examples/stand-showcase/plant.star'),'-o',join(temp,'showcase')]);
  build('one');build('two','--config','n_probes=2','--against',artifact('one','design.json'));
  build('removed','--against',artifact('two','design.json'));
  execFileSync(pf,['build',join(root,'examples/harnessing/plant.star'),'-o',join(temp,'harness')]);
  execFileSync(pf,['build',join(root,'examples/stand-1/plant.star'),'-o',join(temp,'explicit')]);
  execFileSync(pf,['build',join(root,'examples/cabinet-io/plant.star'),'-o',join(temp,'cabinet-io')]);
  execFileSync(pf,['build',join(root,'examples/branched-harness/plant.star'),'-o',join(temp,'branched')]);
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
  writeFileSync(join(temp,'junction.star'),'signal = Net("signal")\n'+
    ['X1','X2','X3','X4'].map(name=>`Component("${name}", pins = {"1": signal})`).join('\n'));
  execFileSync(pf,['build',join(temp,'junction.star'),'-o',join(temp,'junction')]);
  browser=await chromium.launch({headless:true, ...(process.env.PF_BROWSER ? {executablePath:process.env.PF_BROWSER} : {})});
});
after(async()=>{await browser?.close();if(temp)rmSync(temp,{recursive:true,force:true});});

// The screen is five regions, and each holds only what its row of the brief
// allows: the tree search and instances; the toolbar the breadcrumb, the view
// switch, the domain switch and zoom; the drawing the drawing and no legend;
// the bottom bar what is followed, the findings, freshness and the theme.
test('each of the five regions holds only what its row allows',async()=>{
  const {page,errors}=await open('showcase');
  const regions=await page.evaluate(()=>[...document.querySelectorAll('[data-region]')].map(one=>one.dataset.region));
  assert.deepEqual(regions,['tree','toolbar','drawing','sidebar','bottom']);
  // Nothing is drawn outside them.
  const outside=await page.evaluate(()=>[...document.body.children].filter(one=>
    !['SCRIPT','DIALOG'].includes(one.tagName) && !one.matches('.workspace,[data-region]')).map(one=>one.outerHTML.slice(0,80)));
  assert.deepEqual(outside,[]);
  assert.equal(await page.locator('body > header, .workspace > header, main > header').count(),0);
  const children=region=>page.locator(`[data-region="${region}"]`).evaluate(node=>
    [...node.children].filter(one=>!one.hidden).map(one=>one.id));
  assert.deepEqual(await children('tree'),['search','results','tree-scroll']);
  assert.deepEqual(await children('toolbar'),['breadcrumb','view-choices','domain-choices','zoom']);
  assert.deepEqual(await children('drawing'),['components']);
  assert.deepEqual(await page.locator('[data-region="bottom"]').evaluate(node=>[...node.children].map(one=>one.id)),
    ['followed','finding-counts','freshness','theme']);
  // No label names a control whose options name themselves, and nothing says
  // where you are: the breadcrumb and the pressed choice already do.
  const words=await page.locator('body').evaluate(node=>node.innerText);
  for (const label of ['View','Domains','Appearance','Viewing','Instances','Help'])
    assert(!new RegExp(`(^|\\n)${label}(\\n|$)`).test(words),`no "${label}" label`);
  assert.equal(await page.locator('#breadcrumb button').first().textContent(),'plant');
  // The tree holds nothing about the selection.
  await page.locator('#instances button[data-instance="plant/PS-1"]').click();await ready(page);
  assert.equal(await page.locator('[data-region="tree"] .selected,[data-region="tree"] .on-trace,[data-region="tree"] [aria-pressed="true"]').count(),0);
  // The toolbar holds controls only; the drawing holds no sentence.
  assert.deepEqual(await page.locator('[data-region="toolbar"] :is(p,label,span:not([id]))').allTextContents(),[]);
  assert.equal(await page.locator('[data-region="drawing"] p').count(),0);
  // The bottom bar: findings in this scope as counts that open Validation,
  // build freshness, and the theme at the right end without a label.
  assert.match(await page.locator('#count-fail').textContent(),/^\d+ failed$/);
  assert.match(await page.locator('#count-insufficient').textContent(),/^\d+ insufficient$/);
  assert.equal(await page.locator('#freshness').textContent(),'Offline');
  await page.locator('#count-insufficient').click();await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'validation');
  assert.equal(await page.locator('[data-region="sidebar"]').isVisible(),true);
  await theme(page,'dark');
  assert.equal(await page.evaluate(()=>document.documentElement.dataset.theme),'dark');
  const bar=await page.locator('[data-region="bottom"]').boundingBox(), toggle=await page.locator('#theme').boundingBox();
  assert(Math.abs(bar.x+bar.width-(toggle.x+toggle.width))<20,'the theme switch is at the right end');
  assert.deepEqual(errors,[]);await page.close();
});

// Select a thing from the tree, opening the branches above it.
async function pick(page,path) {
  const parts=path.split('/');
  for (let n=2;n<parts.length;n++) {
    const toggle=page.locator(`#instances button[data-toggle="${parts.slice(0,n).join('/')}"]`);
    if (await toggle.count() && await toggle.getAttribute('aria-expanded')==='false') await toggle.click();
  }
  await page.locator(`#instances button[data-instance="${path}"]`).click();await ready(page);
}
// The sidebar's zones, in order, with what the tabs and the first table hold.
const sidebar=page=>page.evaluate(()=>({
  zones:[...document.querySelectorAll('#inspector > [data-zone]')].filter(one=>!one.hidden).map(one=>one.dataset.zone),
  tabs:[...document.querySelectorAll('#tab-bar .tab')].map(one=>one.dataset.tab),
  labels:[...document.querySelectorAll('#tab-bar .tab')].map(one=>one.textContent),
  columns:[...document.querySelectorAll('#tab-panel table:first-of-type thead th')].map(one=>one.textContent),
  name:document.querySelector('#identity .identity-name')?.textContent,
  selection:document.getElementById('inspector').dataset.selection,
}));

test('each kind of selection shows its zones in order and its Connections columns',async()=>{
  const {page,errors}=await open('showcase');
  // Opening a sheet selects nothing: the sidebar is the opened module, its
  // counts its attributes.
  let shown=await sidebar(page);
  assert.equal(shown.selection,'none');
  assert.deepEqual(shown.zones,['identity','tabs']);
  assert.equal(shown.name,'plant');
  assert.deepEqual(shown.tabs.filter(tab=>tab!=='Findings'),['Documentation']);
  assert.match(await page.locator('#identity [data-line="attributes"]').textContent(),/^\d+ parts · \d+ wires and cables$/);
  for (const [path,kind,zones,columns] of [
    ['plant/CAB-1/K1','component',['identity','picture','tabs'],['Pin','Net','Conductor','To']],
    ['plant/CAB-1','module',['identity','tabs'],['Io','Net','To']],
    ['plant/CAB-1/W5','wire',['identity','tabs'],['End','To','Net']],
    ['plant/W-FIELD-1/W1/1','core',['identity','tabs'],['End','To','Net']],
    ['plant/W-FIELD-1/W1','cable',['identity','tabs'],['Core','Colour','End a','End b']],
  ]) {
    await pick(page,path);
    shown=await sidebar(page);
    assert.equal(shown.selection,kind,path);
    assert.deepEqual(shown.zones,zones,path);
    assert.deepEqual(shown.tabs.filter(tab=>tab!=='Findings'),['Connections','Documentation'],path);
    assert.deepEqual(shown.columns,columns,path);
  }
  // A wire's Connections also names the sections it runs through, from end a.
  await pick(page,'plant/W-FIELD-1/W1/1');
  assert.deepEqual(await page.locator('#tab-panel table.sections tr[data-section]').evaluateAll(rows=>rows.map(row=>row.dataset.section)),
    ['S1','S1B','TRUNK','S4']);
  // A harness section: what it carries, under a tab named Carries.
  await enter(page,'plant/W-FIELD-1');await view(page,'layout');
  await page.locator('#canvas [data-section="TRUNK"] .route-hit').dispatchEvent('click');await ready(page);
  shown=await sidebar(page);
  assert.equal(shown.selection,'section');
  assert.deepEqual(shown.zones,['identity','tabs']);
  assert.deepEqual(shown.tabs,['Carries']);
  assert.deepEqual(shown.columns,['Designator','Type','Colour','Gauge','From','To']);
  // Mounting hardware: its id and its part, and The part.
  await enter(page,'plant/CAB-1');await view(page,'layout');
  await page.locator('#canvas [data-rail] rect.panel-rail').first().click();await ready(page);
  shown=await sidebar(page);
  assert.equal(shown.selection,'mounting');
  assert.deepEqual(shown.zones,['identity','tabs']);
  assert.deepEqual(shown.tabs,['Documentation']);
  assert.equal(await page.locator('#tab-panel .doc-block h3').allTextContents().then(one=>one.join()),'The part');
  // No disclosure, no collapsible section and no free heading anywhere.
  for (const path of ['plant/CAB-1/K1','plant/CAB-1','plant/W-FIELD-1/W1']) {
    await pick(page,path);
    for (const tab of await page.locator('#tab-bar .tab').all()) {
      await tab.click();
      assert.equal(await page.locator('#inspector details,#inspector summary').count(),0);
      const headings=await page.locator('#inspector :is(h1,h2,h3,h4)').allTextContents();
      assert(headings.every(one=>['In this project','The part','The sheet','Mating face','Wire entry'].includes(one)),`free heading: ${headings}`);
    }
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('a module lists its io and no pin of anything inside it',async()=>{
  const {page,errors}=await open('showcase');
  await pick(page,'plant/CAB-1');
  const rows=await page.locator('#tab-panel table.connections tbody tr').evaluateAll(rows=>rows.map(row=>row.dataset.io));
  // One row per io field, in the order the sheet declares them.
  assert.deepEqual(rows.slice(0,5),['supply.p','supply.n','supply.pe','analog.c1','analog.c2']);
  assert.deepEqual(rows.slice(-2),['analog_screen','auxiliary_screen']);
  assert.equal(rows.length,17);
  assert.equal(await page.locator('#tab-panel [data-port-id]').count(),0);
  // What each io reaches is outside the module.
  const reached=await page.locator('#tab-panel table.connections [data-select]').evaluateAll(links=>links.map(one=>one.dataset.select));
  assert(reached.length && reached.every(path=>!path.startsWith('plant/CAB-1/')),reached.join());
  assert.deepEqual(errors,[]);await page.close();
});

test('selecting ten components in a row never moves the picture or the tabs',async()=>{
  const {page,errors}=await open('showcase');
  const parts=['plant/CAB-1/K1','plant/CAB-1/K2','plant/CAB-1/X1.1','plant/CAB-1/X1.F1','plant/CAB-1/X10',
    'plant/PS-1','plant/FV-201','plant/TT-101','plant/W-FIELD-1/X1','plant/JB-1/X2.1'];
  let first=null;
  for (const path of parts) {
    await pick(page,path);
    assert.equal((await sidebar(page)).selection,'component',path);
    const edges=await page.evaluate(()=>['picture','tabs'].map(id=>Math.round(document.getElementById(id).getBoundingClientRect().top)));
    first??=edges;
    assert.deepEqual(edges,first,path);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('the Documentation tab puts what is true of every instance in The part, the datasheet first',async()=>{
  const {page,errors}=await open('showcase');
  await pick(page,'plant/CAB-1/X1.F1');
  // The purpose in this project is the identity's, and is not said again.
  assert.equal(await page.locator('#identity [data-line="purpose"]').textContent(),'24 V DC control circuit fuse');
  await page.locator('#tab-bar .tab[data-tab="Documentation"]').click();
  assert.deepEqual(await page.locator('#tab-panel .doc-block h3').allTextContents(),['The part']);
  assert.doesNotMatch(await page.locator('#tab-panel').textContent(),/24 V DC control circuit fuse/);
  // The datasheet link is the first line of The part, under its heading.
  const part=page.locator('#tab-panel .doc-block').first();
  assert.deepEqual(await part.evaluate(block=>[...block.children].slice(0,2).map(one=>one.tagName+'.'+one.className)),
    ['H3.','A.datasheet-link']);
  assert.match(await part.locator('a.datasheet-link').getAttribute('href'),/wago\.com/);
  // A module's second block is its sheet.
  await pick(page,'plant/CAB-1');
  await page.locator('#tab-bar .tab[data-tab="Documentation"]').click();
  assert.deepEqual(await page.locator('#tab-panel .doc-block h3').allTextContents(),['The sheet']);
  assert.deepEqual(errors,[]);await page.close();
});

// What the viewer's state is: selection, followed potential, view, domain and
// scope. A click changes the one of these its row of the brief names.
const state=page=>page.locator('#canvas').evaluate(canvas=>({selected:canvas.dataset.selected,
  followed:canvas.dataset.followed,view:canvas.dataset.view,domains:canvas.dataset.domains,scope:canvas.dataset.scope}));
const sidebarText=page=>page.locator('#inspector').evaluate(node=>node.innerText);

test('a click on a thing in the drawing or the tree selects it, and highlights its one potential',async()=>{
  const {page,errors}=await open('showcase');
  const before=await state(page);
  assert.equal(before.selected,'');
  // A part on several potentials is selected, and nothing is highlighted.
  await page.locator('#canvas [data-instance="plant/PS-1"] rect.box').first().click();await ready(page);
  assert.deepEqual(await state(page),{...before,selected:'plant/PS-1'});
  assert.equal((await sidebar(page)).name,'PS-1');
  // A pin on a part's card selects the part and highlights that pin's potential.
  const pin=page.locator('#canvas [data-instance="plant/TT-101"] .socket').first();
  const port=await pin.getAttribute('data-port-id');
  await pin.click();await ready(page);
  assert.deepEqual(await state(page),{...before,selected:'plant/TT-101',followed:(await state(page)).followed});
  assert.notEqual((await state(page)).followed,'');
  assert.equal(await page.locator(`#tab-panel tr.highlight[data-port-id="${port}"]`).count(),1,'the pin marks its row');
  // A wire selects that conductor, and highlights the potential it is on.
  const wire=page.locator('#canvas g[data-edge-id][data-conductors*="plant/W101"] .edge-hit').first();
  await wire.dispatchEvent('click');await ready(page);
  const picked=await state(page);
  assert.match(picked.selected,/^plant\/W101\//);
  assert.notEqual(picked.followed,'');
  assert.deepEqual(picked,{...before,selected:picked.selected,followed:picked.followed});
  // A tree row selects, and opens nothing.
  await pick(page,'plant/CAB-1/K1');
  assert.deepEqual(await state(page),{...picked,selected:'plant/CAB-1/K1'});
  assert.deepEqual(errors,[]);await page.close();
});

test('a click on empty drawing clears the selection, and nothing else',async()=>{
  const {page,errors}=await open('showcase');
  await pick(page,'plant/PS-1');
  await page.locator('#tab-panel tr[data-net] td[data-column="Net"]').first().click();await ready(page);
  const before=await state(page);
  assert.notEqual(before.followed,'');
  await page.locator('#canvas').dispatchEvent('click');await ready(page);
  assert.deepEqual(await state(page),{...before,selected:''});
  assert.equal((await sidebar(page)).selection,'none');
  assert.deepEqual(errors,[]);await page.close();
});

test('a click anywhere in a row of a table highlights its potential and marks the row, and changes nothing else',async()=>{
  const {page,errors}=await open('showcase');
  await pick(page,'plant/CAB-1/K2');
  const before=await state(page), text=await sidebarText(page);
  assert.equal(before.followed,'','a part on several potentials highlights none when selected');
  const row=page.locator('#tab-panel table.connections tr[data-net]:has(td[data-column="To"] [data-select])').first();
  const net=await row.getAttribute('data-net');
  const marked=()=>page.locator('#tab-panel tr.highlight').evaluateAll(rows=>rows.map(one=>one.dataset.net));
  for (const column of ['Pin','Net','Conductor']) {
    await page.keyboard.press('Escape');await ready(page);
    assert.equal((await state(page)).followed,'');
    await row.locator(`td[data-column="${column}"]`).click();await ready(page);
    assert.deepEqual(await state(page),{...before,followed:net},`the ${column} cell highlights the row's potential`);
    assert.equal(await row.evaluate(one=>one.classList.contains('highlight')),true,`${column}: the row is marked`);
    assert((await marked()).includes(net));
  }
  // Highlighting never changes what the sidebar shows.
  assert.equal(await sidebarText(page),text);
  // What is highlighted is in the bottom bar, with the trace table and Stop.
  assert.equal(await page.locator('#followed').isVisible(),true);
  assert.equal(await page.locator('#followed-name').textContent(),await row.locator('td[data-column="Net"]').textContent());
  assert.equal(await page.locator('#trace').isVisible(),false);
  await page.locator('#trace-open').click();
  assert.equal(await page.locator('#trace').isVisible(),true);
  const rows=await page.locator('#trace-rows tr').count();
  assert(rows>=2,`the trace table lists the potential, got ${rows} rows`);
  // The trace is listed nowhere but in the trace table.
  assert.equal(await page.locator('#instances .on-trace,#inspector .on-trace').count(),0);
  assert.equal(await page.locator('body').evaluate(node=>/ports across|Following /.test(node.innerText)),false);
  // A row of the trace table names a part, and selects it.
  const traced=page.locator('#trace-rows tr').first(), part=await traced.getAttribute('data-select');
  await traced.click();await ready(page);
  assert.deepEqual(await state(page),{...before,followed:net,selected:part});
  // Stop ends the highlighting and changes nothing else.
  await page.locator('#stop').click();await ready(page);
  assert.deepEqual(await state(page),{...before,selected:part});
  assert.equal(await page.locator('#followed').isVisible(),false);
  // The To cell is a link: it selects the far part, keeps the potential
  // highlighted, and the far part's row on it is marked.
  await pick(page,'plant/CAB-1/K2');
  await row.locator('td[data-column="Pin"]').click();await ready(page);
  const to=row.locator('td[data-column="To"] [data-select]').first();
  const [far,port]=[await to.getAttribute('data-select'),await to.getAttribute('data-port')];
  assert.equal(await to.evaluate(one=>getComputedStyle(one).textDecorationLine),'underline','a link looks like one');
  await to.click();await ready(page);
  assert.deepEqual(await state(page),{...before,selected:far,followed:net});
  assert.equal(await page.locator(`#tab-panel tr[data-port-id="${port}"]`).evaluate(one=>one.classList.contains('highlight')),true,
    'the matching row is marked in the far part\'s table');
  assert.deepEqual(errors,[]);await page.close();
});

test('a link in a Carries row selects what it names and keeps the potential the row highlights',async()=>{
  const {page,errors}=await open('showcase');
  await enter(page,'plant/W-FIELD-1');await view(page,'layout');
  await page.locator('#canvas [data-section="TRUNK"] .route-hit').dispatchEvent('click');await ready(page);
  const at=await state(page);
  // A cable's own row is on several potentials and highlights nothing.
  const cable=page.locator('#tab-panel table.carries tr[data-member]').first();
  assert.equal(await cable.getAttribute('data-net'),null);
  await cable.locator('td[data-column="Type"]').click();await ready(page);
  assert.deepEqual(await state(page),at);
  // A core's row highlights its potential and is marked.
  const row=page.locator('#tab-panel table.carries tr[data-member]').nth(1);
  const [member,net]=[await row.getAttribute('data-member'),await row.getAttribute('data-net')];
  await row.locator('td[data-column="Type"]').click();await ready(page);
  assert.deepEqual(await state(page),{...at,followed:net});
  assert.equal(await row.evaluate(one=>one.classList.contains('highlight')),true);
  // Its designator is a link: it selects that core and keeps the potential.
  await row.locator('td[data-column="Designator"] [data-select]').click();await ready(page);
  assert.deepEqual(await state(page),{...at,followed:net,selected:member});
  assert(await page.locator('#tab-panel table.connections tr.highlight').count()>0,'its rows on the potential are marked');
  // No table row holds a Follow button, anywhere.
  for (const path of ['plant/CAB-1/K1','plant/W-FIELD-1/W1','plant/CAB-1']) {
    await pick(page,path);
    assert.equal(await page.locator('#tab-panel button').evaluateAll(buttons=>buttons.filter(one=>/^Follow$/.test(one.textContent)).length),0);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('a potential highlighted in the drawing marks the selected component\'s rows on it',async()=>{
  const {page,errors}=await open('showcase');
  await pick(page,'plant/CAB-1/X10');
  assert.equal((await state(page)).followed,'');
  const row=page.locator('#tab-panel tr[data-port-id="plant/CAB-1/X10:face.1"]');
  const net=await row.getAttribute('data-net');
  assert.equal(await row.evaluate(one=>one.classList.contains('highlight')),false);
  // A line with no wire or core of its own, from the cabinet to the harness.
  await page.locator(`#canvas g[data-conductors=""][data-nets~="${net}"] .edge-hit`).first().dispatchEvent('click');await ready(page);
  const shown=await state(page);
  assert.equal(shown.selected,'plant/CAB-1/X10','the selection stays');
  assert.notEqual(shown.followed,'');
  assert.deepEqual((await page.locator('#tab-panel tr.highlight').evaluateAll(rows=>rows.map(one=>one.dataset.portId))).sort(),
    ['plant/CAB-1/X10:back.1','plant/CAB-1/X10:face.1'],'its rows on the potential, and only those, are marked');
  assert.deepEqual(errors,[]);await page.close();
});

test('a pin in the picture of a terminal highlights its potential and marks its row',async()=>{
  const {page,errors}=await open('showcase');
  await pick(page,'plant/CAB-1/K5');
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

test('a connector shows its mating face and its wire entry, each as its own table, mating face first',async()=>{
  const {page,errors}=await open('showcase');
  await pick(page,'plant/W-FIELD-1/X1');
  assert.deepEqual(await page.locator('#tab-panel .face-block h3').allTextContents(),['Mating face','Wire entry']);
  assert.deepEqual(await page.locator('#tab-panel .face-block').evaluateAll(blocks=>blocks.map(block=>
    [...block.querySelectorAll('thead th')].map(cell=>cell.textContent))),
    [['Contact','Net','Mates with'],['Contact','Net','Conductor','To']]);
  assert.equal(await page.locator('#tab-panel .table-tabs,#tab-panel [role="tab"]').count(),0,'no domain or face tab stands in for them');
  const faces=page.locator('#tab-panel .face-block');
  assert.deepEqual(await faces.nth(0).locator('tr[data-port-id]').evaluateAll(rows=>rows.map(one=>one.dataset.portId)),
    [1,2,3,4].map(n=>`plant/W-FIELD-1/X1:face.${n}`));
  // Mates with names the other connector and its contact.
  assert.deepEqual(await faces.nth(0).locator('td[data-column="Mates with"] [data-port]').evaluateAll(links=>links.map(one=>one.dataset.port)),
    [1,2,3,4].map(n=>`plant/CAB-1/X10:face.${n}`));
  assert.deepEqual(await faces.nth(1).locator('tr[data-port-id]').evaluateAll(rows=>rows.map(one=>one.dataset.portId)),
    [1,2,3,4].map(n=>`plant/W-FIELD-1/X1:back.${n}`));
  // A component with one face keeps one table.
  await pick(page,'plant/CAB-1/K1');
  assert.equal(await page.locator('#tab-panel .face-block').count(),0);
  assert.equal(await page.locator('#tab-panel table.connections').count(),1);
  assert.deepEqual(errors,[]);await page.close();
});

test('the overview draws one line per wire or core, and a core is clicked where it is drawn',async()=>{
  const {page,errors}=await open('showcase');
  const design=JSON.parse(readFileSync(artifact('showcase','design.json'),'utf8'));
  const lines=await page.locator('#canvas g[data-edge-id]').evaluateAll(groups=>groups.map(group=>({
    conductors:group.dataset.conductors.split(' ').filter(Boolean),nets:group.dataset.nets.split(' ').filter(Boolean)})));
  assert(lines.every(line=>line.conductors.length===1||(!line.conductors.length&&line.nets.length===1)),
    'a line is one wire or core, or one net where nothing is drawn carrying it');
  for (const cable of ['plant/W101','plant/W102','plant/W103','plant/W104','plant/W106']) {
    const cores=design.derived.conductors.map(one=>one.instance).filter(path=>path.startsWith(cable+'/'));
    assert(cores.length>0,cable);
    const drawn=lines.filter(line=>line.conductors.some(path=>path.startsWith(cable+'/')));
    assert.equal(drawn.length,cores.length,`${cable}: as many lines as cores`);
  }
  const core=design.derived.conductors.map(one=>one.instance).find(path=>path.startsWith('plant/W101/'));
  await page.locator(`#canvas g[data-conductors="${core}"] .edge-hit`).first().dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),core);
  assert.equal((await sidebar(page)).selection,'core');
  assert.deepEqual(errors,[]);await page.close();
});

test('no string the viewer shows calls one wire or one core a conductor',async()=>{
  const {page,errors}=await open('showcase');
  // Where "conductor" stays: a statement about wires and cores together.
  // A column heading is set in capitals, which innerText reads as written.
  const together=[/\bConductor\b/g,/\bCONDUCTOR\b/g,/\b\d+ conductors\b/gi,/[Nn]o conductor authored/g,/the conductors do not/g,/Multiple adjacent conductors/g];
  const said=new Set();
  const read=async()=>{
    for (const one of await page.evaluate(()=>[document.body.innerText,
      ...[...document.querySelectorAll('[title],[aria-label]')].flatMap(node=>[node.getAttribute('title'),node.getAttribute('aria-label')]),
      ...[...document.querySelectorAll('title')].map(node=>node.textContent)].filter(Boolean)))
      said.add(one);
  };
  await read();
  for (const path of ['plant/CAB-1/W5','plant/W-FIELD-1/W1/1','plant/W-FIELD-1/W1','plant/W-FIELD-1/X1','plant/CAB-1/K1']) {
    await pick(page,path);await read();
  }
  await enter(page,'plant/W-FIELD-1');await read();
  await view(page,'layout');await read();
  await page.locator('#canvas [data-section="TRUNK"] .route-hit').dispatchEvent('click');await ready(page);await read();
  await enter(page,'plant/CAB-1');await read();
  const left=[...said].map(text=>together.reduce((rest,pattern)=>rest.replace(pattern,''),text)).filter(text=>/conductor/i.test(text));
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
const crumbs=page=>page.locator('#breadcrumb button').allTextContents();

test('a double click on a module or an assembly enters it, in the tree, Schematic and Layout',async()=>{
  const {page,errors}=await open('showcase');
  const entered=async(scope,crumb)=>{
    await page.waitForFunction(id=>{const c=document.getElementById('canvas');return c.dataset.render&&c.dataset.scope===id;},scope);
    assert.deepEqual(await crumbs(page),crumb);
    assert.equal(await page.locator('#breadcrumb [aria-current="location"]').textContent(),crumb.at(-1));
    // Entering opens the drawing with nothing selected.
    assert.equal(await selectedPath(page),'');
  };
  // A module in the tree.
  await page.locator('#instances button[data-instance="plant/JB-1"]').dblclick();
  await entered('plant/JB-1',['plant','JB-1']);
  // An assembly in Schematic.
  await page.locator('#breadcrumb button').first().click();await ready(page);
  await doubleClick(page,'#canvas g[data-instance="plant/CAB-1"] rect.box');
  await entered('plant/CAB-1',['plant','CAB-1']);
  assert.equal((await state(page)).view,'schematic');
  // A cabinet in Layout.
  await page.locator('#breadcrumb button').first().click();await ready(page);
  await view(page,'layout');
  await doubleClick(page,'#canvas g[data-equipment="plant/CAB-1"] rect.box');
  await entered('plant/CAB-1',['plant','CAB-1']);
  assert.equal((await state(page)).view,'layout');
  // The harness in Layout.
  await page.locator('#breadcrumb button').first().click();await ready(page);
  await doubleClick(page,'#canvas g[data-carrier="plant/W-FIELD-1"] .carrier-hit');
  await entered('plant/W-FIELD-1',['plant','W-FIELD-1']);
  // A component is not entered: a double click selects it, twice.
  await page.locator('#instances button[data-instance="plant/PS-1"]').dblclick();await ready(page);
  assert.equal((await state(page)).scope,'plant/W-FIELD-1');
  assert.equal(await selectedPath(page),'plant/PS-1');
  // Nothing in the tree or the drawing is an open control any more.
  assert.equal(await page.locator('[data-open-instance],.open-control,.tree-open').count(),0);
  assert.deepEqual(errors,[]);await page.close();
});

test('the trunk of the field harness carries three cables, each with its cores under it, in order',async()=>{
  const {page,errors}=await open('showcase');
  await enter(page,'plant/W-FIELD-1');await view(page,'layout');
  await page.locator('#canvas [data-section="TRUNK"] .route-hit').dispatchEvent('click');await ready(page);
  const rows=await page.locator('#tab-panel table.carries tbody tr').evaluateAll(rows=>rows.map(row=>
    `${row.classList.contains('core') ? '  ' : ''}${row.dataset.member.replace('plant/W-FIELD-1/','')}`));
  // Cables by designator; under each its cores in the cable's own order, a
  // screen's drain after its screen. The trunk carries no single wire.
  assert.deepEqual(rows,['W1','  W1/1','  W1/2','  W1/3','  W1/4','  W1/S','  W1/D',
    'W2','  W2/1','  W2/2','  W2/3','  W2/4',
    'W3','  W3/1','  W3/2','  W3/3','  W3/4','  W3/S','  W3/D']);
  assert.equal(await page.locator('#tab-panel .carries-count').textContent(),'3 cables · 0 single wires · 16 conductors');
  // The section's sidebar holds no sentence: a name, its ends, its length,
  // the count line and the table.
  assert.deepEqual(await page.locator('#identity').evaluate(node=>[...node.children].map(one=>one.textContent)),
    ['TRUNK','Harness section','plant/W-FIELD-1','','Cabinet fan-in to JB fan-out · 4200 mm']);
  assert.equal(await page.locator('#inspector p').count(),0);
  // The members are the build's, derived in pf-harness, not rebuilt here.
  const built=JSON.parse(readFileSync(artifact('showcase','design.json'),'utf8'));
  const trunk=built.derived.harnesses.find(one=>one.assembly==='plant/W-FIELD-1').segments.TRUNK;
  assert.deepEqual(trunk.members.map(one=>one.path.replace('plant/W-FIELD-1/','')),['W1','W2','W3']);
  assert.deepEqual(trunk.without_diameter.map(one=>one.replace('plant/W-FIELD-1/','')),['W1','W2','W3']);
  assert.deepEqual(errors,[]);await page.close();
});

test('the schematic shows one domain, and switching it keeps every part where it is',async()=>{
  const {page,errors}=await open('showcase');
  const parts=()=>page.locator('#canvas g[data-instance]').evaluateAll(groups=>Object.fromEntries(
    groups.map(one=>[one.dataset.instance,one.getAttribute('transform')])));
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
  const both=Object.keys(electrical).filter(path=>path in fluidic);
  assert(both.length>=5,`parts drawn in both domains: ${both.join(', ')}`);
  for (const path of both) assert.equal(fluidic[path],electrical[path],`${path} keeps its place`);
  assert(!('plant/PS-1' in fluidic),'a part in one domain is not drawn in the other');
  assert.equal(await page.locator('#canvas g[data-edge-id] path.edge.electrical').count(),0);
  // The domain switch is only in Schematic.
  for (const name of ['layout','bom','validation']) {
    await view(page,name);
    assert.equal(await switcher.isVisible(),false,`no domain switch in ${name}`);
  }
  // A scope with one domain has no choice to make.
  await view(page,'schematic');await enter(page,'plant/CAB-1');
  assert.equal(await switcher.isVisible(),false);
  assert.equal(await page.locator('#canvas').getAttribute('data-domains'),'electrical');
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
  const {page,errors}=await open('showcase');
  const blue=await page.evaluate(()=>{const probe=document.createElement('span');probe.style.color='var(--electrical)';
    document.body.appendChild(probe);const colour=getComputedStyle(probe).color;probe.remove();return colour;});
  const strokes=()=>page.locator('#canvas :is(path.edge,path.wire-paint,.junction-dot)').evaluateAll(nodes=>
    nodes.map(one=>{const style=getComputedStyle(one);return one.tagName==='circle' ? style.fill : style.stroke;}));
  for (const scope of ['plant','plant/CAB-1','plant/W-FIELD-1']) {
    if (scope!=='plant') await enter(page,scope);
    assert.equal(await page.locator('#canvas').getAttribute('data-domains'),'electrical');
    const drawn=await strokes();
    assert(drawn.length>0,scope);
    assert(!drawn.includes(blue),`${scope}: nothing is blue because it is electrical`);
  }
  // In CAB-1 the policy's wires are red, blue and white, and drawn so.
  await enter(page,'plant/CAB-1');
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
  const {page,errors}=await open('showcase');
  const none=async where=>assert.equal(await page.locator('#drawing-legend,.legend,.legend-entry').count(),0,`${where}: a legend`);
  // The root's electrical schematic: a connection with no conductor behind it.
  await none('plant electrical');
  assert.match(await hoverOf(page,'.logical-link'),/No conductor authored/);
  // Layout draws both domains, and a carrier says which it holds.
  await view(page,'layout');await none('plant layout');
  assert.match(await hoverOf(page,'.carrier.wiring:not(.harness) .carrier-hit'),/Electrical/);
  assert.match(await hoverOf(page,'.carrier.pipe .carrier-hit'),/Fluidic/);
  assert.match(await hoverOf(page,'.carrier.harness .carrier-hit'),/Harness/);
  // The harness's loom: a bundle says it is one.
  await enter(page,'plant/W-FIELD-1');await none('W-FIELD-1 layout');
  assert.match(await hoverOf(page,'.route-casing'),/Harness bundle/);
  await view(page,'schematic');await none('W-FIELD-1 schematic');
  assert.deepEqual(errors,[]);await page.close();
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

test('the sidebar is as wide as its edge is dragged, keeps that width, and cuts no value off',async()=>{
  const {page,errors}=await open('showcase');
  const width=()=>page.locator('#inspector').evaluate(node=>Math.round(node.getBoundingClientRect().width));
  const before=await width();
  await drag(page,'#sidebar-edge',-140,0);
  assert.equal(await width(),before+140,'dragging the left edge widens the sidebar');
  await page.reload();await ready(page);
  assert.equal(await width(),before+140,'a reload keeps the width');
  // At its narrowest every value of a table is whole: a long one wraps.
  await drag(page,'#sidebar-edge',2000,0);
  const narrowest=await width();
  assert.equal(narrowest,280);
  for (const path of ['plant/CAB-1/K1','plant/CAB-1/K5','plant/CAB-1/X1.1','plant/CAB-1','plant/W-FIELD-1/W1',
    'plant/W-FIELD-1/W1/1','plant/W-FIELD-1/X1','plant/JB-1/X2.1']) {
    await pick(page,path);
    const cut=await page.evaluate(()=>{
      const panel=document.getElementById('tab-panel'), edge=panel.getBoundingClientRect().right, found=[];
      if (panel.scrollWidth>panel.clientWidth+1) found.push('the tab scrolls sideways');
      for (const cell of panel.querySelectorAll('td,th')) {
        if (cell.scrollWidth>cell.clientWidth+1) found.push(`cut: ${cell.textContent}`);
        if (cell.getBoundingClientRect().right>edge+1) found.push(`outside: ${cell.textContent}`);
      }
      return found;
    });
    assert.deepEqual(cut,[],path);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('the picture is as tall as its edge is dragged, and zooms, pans and fits',async()=>{
  const {page,errors}=await open('showcase');
  await pick(page,'plant/CAB-1/K5');
  const height=()=>page.locator('#picture').evaluate(node=>Math.round(node.getBoundingClientRect().height));
  const before=await height();
  await drag(page,'#picture-edge',0,120);
  assert.equal(await height(),before+120,'dragging the lower edge makes the picture taller');
  const tabs=await page.locator('#tabs').evaluate(node=>Math.round(node.getBoundingClientRect().top));
  await pick(page,'plant/CAB-1/K1');
  assert.equal(await height(),before+120,'the next selection keeps the height');
  assert.equal(await page.locator('#tabs').evaluate(node=>Math.round(node.getBoundingClientRect().top)),tabs);
  await pick(page,'plant/CAB-1/K5');
  const framing=()=>page.locator('#picture-frame svg').evaluate(node=>{
    const box=node.viewBox.baseVal;return {x:box.x,y:box.y,width:box.width,height:box.height};});
  const whole=await framing();
  assert.deepEqual(whole,{x:0,y:0,width:12,height:100},'a face opens whole');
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

test('a wire, a core, a terminal on one potential and a net in a table highlight it in Schematic and Layout',async()=>{
  const {page,errors}=await open('showcase');
  const highlighted=async(what,layoutHas)=>{
    const shown=await state(page);
    assert.notEqual(shown.followed,'',`${what} highlights its potential`);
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
  await enter(page,'plant/CAB-1');
  // A wire.
  await clickRoute(page,'#canvas g[data-conductors="plant/CAB-1/W5"] .edge-hit');await ready(page);
  assert.equal(await selectedPath(page),'plant/CAB-1/W5');
  await highlighted('a wire','.panel-part.highlight');
  // A terminal on one potential.
  await page.locator('#canvas g[data-instance="plant/CAB-1/X1.1"] rect.box').first().dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),'plant/CAB-1/X1.1');
  await highlighted('a terminal on one potential','.panel-part.highlight');
  // A component on several potentials highlights nothing.
  await page.locator('#canvas g[data-instance="plant/CAB-1/K1"] rect.box').first().dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),'plant/CAB-1/K1');
  assert.equal((await state(page)).followed,'','a component on several potentials highlights nothing');
  // A net clicked in a table.
  await page.locator('#tab-panel tr[data-net] td[data-column="Net"]').first().click();await ready(page);
  await highlighted('a net in a table','.panel-part.highlight');
  // A core, in its cable's drawing; the harness's Layout exposes it.
  await enter(page,'plant/W-FIELD-1/W1');
  await page.locator('#canvas g[data-instance="plant/W-FIELD-1/W1/1"] rect.box').dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),'plant/W-FIELD-1/W1/1');
  const core=await state(page);
  assert.notEqual(core.followed,'','a core highlights its potential');
  await page.locator('#breadcrumb button',{hasText:'W-FIELD-1'}).click();await ready(page);
  await view(page,'layout');
  assert.equal((await state(page)).followed,core.followed,'the highlight stays in Layout');
  assert(await page.locator('#canvas .route-conductor').count()>0,'the loom exposes the core');
  await page.keyboard.press('Escape');await ready(page);
  assert.equal((await state(page)).followed,'');
  // A line that is no wire or core of its own, between two modules on the
  // overview, highlights its potential and selects nothing.
  await enter(page,'plant');await view(page,'schematic');
  const at=await state(page);
  await clickRoute(page,'#canvas g[data-edge-id]:has(.edge-hit[aria-label="analog.c1"]) .edge-hit');await ready(page);
  const line=await state(page);
  assert.notEqual(line.followed,'');
  assert.deepEqual(line,{...at,followed:line.followed});
  assert.deepEqual(errors,[]);await page.close();
});

// W1 and W3 link three things each, so the harness draws them as places;
// their cores are still there to be clicked, on the line into a core's end
// and on the end's row of the cable's box.
test('a core of a cable drawn as a box is selected from the line into it and from its row',async()=>{
  const {page,errors}=await open('showcase');
  await enter(page,'plant/W-FIELD-1');
  await clickRoute(page,'#canvas g[data-edge-id][data-nets="plant/W-FIELD-1/net:X1.back%2E1"] .edge-hit');await ready(page);
  const line=await state(page);
  assert.equal(line.selected,'plant/W-FIELD-1/W1/1','the line from X1 into W1 is the core');
  assert.notEqual(line.followed,'','and highlights its potential');
  assert.equal((await sidebar(page)).selection,'core');
  await page.keyboard.press('Escape');await page.locator('#canvas').click({position:{x:5,y:5}});await ready(page);
  const row=page.locator('#canvas [data-instance="plant/W-FIELD-1/W1"] rect.socket').filter({has:page.locator('title',{hasText:/^1:a\n/})});
  assert.equal(await row.count(),1);
  await row.dispatchEvent('click');await ready(page);
  const end=await state(page);
  assert.equal(end.selected,'plant/W-FIELD-1/W1/1','the row 1:a is the core\'s end');
  assert.equal(end.followed,line.followed);
  assert.equal(await page.locator('#tab-panel tr.highlight[data-end="a"]').count(),1,'its end a row is marked');
  assert.deepEqual(errors,[]);await page.close();
});

// A module is one thing, and looks it from both sides: opened with nothing
// selected, the sidebar shows what selecting it from its parent shows.
// A net is named as read from the open sheet (CAB-1.analog.c1 from plant,
// analog.c1 inside CAB-1), so a row is compared by the net it is on and
// where it goes.
const sidebarWhole=page=>page.evaluate(()=>({
  identity:[...document.querySelectorAll('#identity > *')].map(one=>one.textContent),
  tabs:[...document.querySelectorAll('#tab-bar .tab')].map(one=>one.textContent),
  rows:[...document.querySelectorAll('#tab-panel tbody tr')].map(one=>
    [one.dataset.io,one.dataset.net,one.querySelector('td[data-column="To"]')?.textContent]),
}));
test('a module looks the same opened as selected from its parent, its findings included',async()=>{
  const {page,errors}=await open('showcase');
  await pick(page,'plant/CAB-1');
  const outside=await sidebarWhole(page);
  assert(outside.tabs.some(tab=>/^Findings \(\d+\)$/.test(tab)),outside.tabs.join());
  await enter(page,'plant/CAB-1');
  assert.equal(await selectedPath(page),'');
  assert.deepEqual(await sidebarWhole(page),outside);
  await page.locator('#tab-bar .tab[data-tab="Findings"]').click();
  assert.match(await page.locator('#tab-panel').textContent(),/panel-fit/,'the cabinet\'s own finding is seen from inside');
  assert.deepEqual(errors,[]);await page.close();
});

// The identity zone is five lines, found by where they are: name, type,
// parent, purpose, attributes. None is labelled, and none moves.
test('the identity has five unlabelled lines at the same place for every kind of selection',async()=>{
  const {page,errors}=await open('showcase');
  const lines=()=>page.locator('#identity > *').evaluateAll(nodes=>nodes.map(one=>{
    const box=one.getBoundingClientRect();
    return [one.dataset.line,Math.round(box.top),Math.round(box.height),one.textContent];
  }));
  const seen=[];
  const record=async what=>{
    const now=await lines();
    assert.deepEqual(now.map(([line])=>line),['name','type','parent','purpose','attributes'],what);
    seen.push([what,now]);
  };
  for (const path of ['plant/CAB-1/K4','plant/CAB-1','plant/CAB-1/W5','plant/W-FIELD-1/W1/1','plant/W-FIELD-1/W1']) {
    await pick(page,path);await record(path);
  }
  await enter(page,'plant/W-FIELD-1');await view(page,'layout');
  await page.locator('#canvas [data-section="S1B"] .route-hit').dispatchEvent('click');await ready(page);
  await record('section S1B');
  await enter(page,'plant/CAB-1');
  await page.locator('#canvas [data-rail] rect.panel-rail').first().dispatchEvent('click');await ready(page);
  await record('a rail');
  const places=now=>now.map(([line,top,height])=>[line,top,height]);
  for (const [what,now] of seen) assert.deepEqual(places(now),places(seen[0][1]),what);
  for (const [what,now] of seen) for (const [,,,text] of now)
    assert(!/^(Name|Type|Parent|Purpose|Attributes|Tag)\b/.test(text),`${what}: a labelled line, ${text}`);
  const text=what=>seen.find(([one])=>one===what)[1].map(one=>one[3]);
  assert.deepEqual(text('plant/CAB-1/K4').slice(0,4),['K4','Digital output terminal','plant/CAB-1','FV-201 and VV-202 coils']);
  assert.deepEqual(text('section S1B').slice(0,3),['S1B','Harness section','plant/W-FIELD-1']);
  assert.deepEqual(text('plant/W-FIELD-1/W1/1').slice(0,3),['W1/1','Core','plant/W-FIELD-1']);
  assert.match(text('plant/CAB-1/W5')[4],/mm2 · .*mm/,'a wire\'s values are its attributes');
  assert.match(text('plant/CAB-1')[4],/^\d+ parts · \d+ wires and cables$/);
  assert.deepEqual(errors,[]);await page.close();
});

// Whatever runs between two ends is called what its part is: a wire, a
// core, a tube. A tube in the P&ID is never a wire.
test('a tube, a wire and a core each say what they are',async()=>{
  const {page,errors}=await open('showcase');
  for (const [path,type] of [['plant/L-001','Tube'],['plant/CAB-1/W5','Wire'],['plant/W-FIELD-1/W1/1','Core']]) {
    await pick(page,path);
    assert.equal(await page.locator('#identity [data-line="type"]').textContent(),type,path);
  }
  await page.locator('[data-domain-choice="fluidic"]').click();await ready(page);
  await page.locator('#canvas g[data-conductors="plant/L-001"] .edge-hit').first().dispatchEvent('click');await ready(page);
  assert.equal(await page.locator('#identity [data-line="type"]').textContent(),'Tube');
  assert.doesNotMatch(await page.locator('#inspector').innerText(),/\bwire\b/i,'nothing calls the tube a wire');
  assert.deepEqual(errors,[]);await page.close();
});

// A pin is a way in wherever a part is drawn with its pins: on its face on
// the cabinet's plate, and on its card in Schematic.
test('a contact on a part in the cabinet Layout and its pin in Schematic select the part and highlight the contact',async()=>{
  const {page,errors}=await open('showcase');
  await enter(page,'plant/CAB-1');await view(page,'layout');
  const contact=page.locator('#canvas g[data-placed="plant/CAB-1/K5"] .pin-region[role="button"]').first();
  const port=await contact.getAttribute('data-port-id');
  await contact.dispatchEvent('click');await ready(page);
  const there=await state(page);
  assert.equal(there.selected,'plant/CAB-1/K5');
  assert.notEqual(there.followed,'');
  assert.equal(await page.locator(`#tab-panel tr.highlight[data-port-id="${port}"]`).count(),1,'its row is marked');
  assert.equal(await page.locator('#tab-panel tr.highlight').count(),1,'and no other');
  await page.keyboard.press('Escape');await ready(page);
  await pick(page,'plant/CAB-1/K1');
  await view(page,'schematic');
  await page.locator(`#canvas [data-instance="plant/CAB-1/K5"] rect.socket[data-port-id="${port}"]`).dispatchEvent('click');await ready(page);
  const here=await state(page);
  assert.equal(here.selected,'plant/CAB-1/K5');
  assert.equal(here.followed,there.followed,'the same contact, the same potential');
  assert.equal(await page.locator(`#tab-panel tr.highlight[data-port-id="${port}"]`).count(),1);
  assert.deepEqual(errors,[]);await page.close();
});

test('the label of every view and domain button is centred in it',async()=>{
  const {page,errors}=await open('showcase');
  const offsets=await page.locator('[data-region="toolbar"] .toolbar-choice').evaluateAll(buttons=>buttons.map(one=>{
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
  const {page,errors}=await open('showcase');
  const edges=()=>page.locator('[data-region="toolbar"] button').evaluateAll(buttons=>buttons.map(one=>
    `${one.textContent} ${Math.round(one.getBoundingClientRect().left)}`));
  const schematic=await edges();
  assert(schematic.some(one=>one.startsWith('Electrical ')),'the domain switch is there in Schematic');
  for (const name of ['layout','bom','validation']) {
    await view(page,name);
    assert.deepEqual(await edges(),schematic,`the toolbar in ${name}`);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('a harness connector stands at the end of its branch, and a drain leaves at a breakout as a wire end',async()=>{
  const {page,errors}=await open('showcase');
  await enter(page,'plant/W-FIELD-1');await view(page,'layout');
  const placed=await page.evaluate(()=>{
    const ends=[...document.querySelectorAll('#canvas g[data-section] path.route-casing')].map(path=>{
      const n=path.getAttribute('d').match(/-?[\d.]+/g).map(Number);return [[n[0],n[1]],[n[2],n[3]]];});
    return Object.fromEntries([...document.querySelectorAll('#canvas g[data-placed]')].map(group=>{
      const [x,y]=group.getAttribute('transform').match(/translate\(([-\d.]+),([-\d.]+)\)/).slice(1).map(Number);
      const runs=ends.filter(end=>end.some(([px,py])=>Math.hypot(px-x,py-y)<.5)).length;
      return [group.dataset.placed.split('/').at(-1),{glyph:group.dataset.glyph,runs}];
    }));
  });
  // One run reaches each plug: no conductor runs on through it.
  for (const name of ['X1','X2','X3']) assert.deepEqual(placed[name],{glyph:'connector',runs:1},name);
  // A drain ends as a wire end, at the end of its own run from a breakout.
  for (const name of ['W-D1','W-D3']) assert.deepEqual(placed[name],{glyph:'end',runs:1},name);
  assert.equal(await page.locator('#canvas [data-branch]').count(),4,'two fan-outs and a breakout per drain');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-showcase-harness.png')});
  assert.deepEqual(errors,[]);await page.close();
});

test('a part in both domains is framed around the half shown, in the same place in both',async()=>{
  const {page,errors}=await open('showcase');
  const frames={};
  for (const name of ['electrical','fluidic']) {
    await domain(page,name);
    for (const path of ['plant/PT-101','plant/TT-101','plant/FV-201']) {
      // Measured on screen and turned back into drawing units.
      const frame=await page.locator(`#canvas g[data-instance="${path}"]`).evaluate(group=>{
        const rect=group.querySelector('rect.box'), box=rect.getBoundingClientRect();
        const scale=box.height/rect.height.baseVal.value;
        const art=[...group.querySelectorAll('g.symbol[data-symbol-part]')].map(one=>one.getBoundingClientRect());
        return {at:group.getAttribute('transform'),height:rect.height.baseVal.value,
          top:(Math.min(...art.map(one=>one.top))-box.top)/scale,bottom:(Math.max(...art.map(one=>one.bottom))-box.top)/scale};
      });
      // No empty half: the half shown stands in the middle of its frame,
      // with no lane kept for the other domain above or below it.
      assert(Math.abs(frame.top-(frame.height-frame.bottom))<=24,`${path} in ${name}: ${JSON.stringify(frame)}`);
      (frames[path]||=[]).push(frame.at);
    }
  }
  for (const [path,[electrical,fluidic]] of Object.entries(frames)) assert.equal(fluidic,electrical,`${path} keeps its place`);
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
  // A board has no crate and so no layout: Layout is not offered for it.
  await enter(page,'plant/CAB-1/PCB-1');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'schematic');
  assert.equal(await page.locator('button[data-view-choice="layout"]').count(),0);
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
  // A bank with no layout of its own, and a board, are not offered Layout.
  for (const scope of ['plant/NESTED/BANK','plant/PCB-PLACED']) {
    await enter(page,scope);
    assert.equal(await page.locator('#canvas').getAttribute('data-view'),'schematic',scope);
    assert.equal(await page.locator('button[data-view-choice="layout"]').count(),0,scope);
  }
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
    assert.equal(await body.locator('rect.socket').count(),graph.ports.filter(port=>port.instance===instance.path).length);
  }
  assert.equal(await page.locator('#canvas g[data-instance^="junction:"]').count(),0,'folded terminal blocks do not leave anonymous endpoints');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-cabinet-io.png')});
  for (const [mpn,instance] of products) {
    await page.locator('#search').fill(instance.path);
    await page.locator(`#results button[data-result-id="${instance.path}"]`).click();await ready(page);
    assert.equal(await selectedPath(page),instance.path);
    await page.locator('#tab-bar .tab[data-tab="Documentation"]').click();
    assert.match(await page.locator('#tab-panel').innerText(),new RegExp(mpn));
    assert.equal(await page.locator('#tab-panel .datasheet-link').count(),1);
  }
  await page.locator('#search').fill('');
  const rtd=products.get('EL3204');
  await follow(page,`${rtd.path}:1`);
  const circuit=graph.derived.nodes.find(node=>node.ports.includes(`${rtd.path}:1`));
  assert(circuit.ports.includes('plant/TT-101:1'),'the contact reaches the field probe through its wires and terminal block');
  assert.equal(Number(await page.locator('#canvas').getAttribute('data-highlighted')),circuit.ports.length);
  assert.equal(await page.locator('#picture .pin-region.highlight').count(),1,'the picture marks the followed contact');
  await page.screenshot({path:join(root,'out/viewer-cabinet-io-contact.png')});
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
  // Contacts of a connector are separate nodes across one housing. Nothing may
  // put them on a shared spine, which would say they are commoned.
  const mated=await open('harness');
  await enter(mated.page,'plant/MATED-PAIR');
  const contacts=Object.values(await (async id=>mated.page
    .locator(`#canvas g[data-instance="${id}"] path.internal-connection[data-join]`)
    .evaluateAll(nodes=>Object.fromEntries(nodes.map(n=>[n.dataset.join,n.getAttribute('d')]))))('plant/MATED-PAIR/X1'));
  assert.equal(contacts.length,4,'every cavity of the housing spans its own contact');
  assert(contacts.every(d=>spineOf(d)===null),`separate contacts stay separate lines: ${contacts}`);
  assert.deepEqual(errors,[]);assert.deepEqual(mated.errors,[]);await mated.page.close();
});

test('a name Pathfinder composed reads back the way it was written',async()=>{
  const graph=JSON.parse(readFileSync(artifact('cabinet-io','design.json'),'utf8'));
  // X1.N5 has a dot in its own name, so the separator between the instance and
  // the pin is escaped to keep the ID unique. That escaping is identity, not
  // language, and it must not reach anything anyone reads.
  const net=graph.nets.find(net=>net.id.endsWith('net:X1%2EN5.1'));
  assert(net,'the composed ID keeps the escaping that makes it unique');
  assert.equal(net.name,'X1.N5.1');
  assert(!graph.nets.some(net=>net.name?.includes('%2E')),'no name carries Pathfinder’s own escaping');
  const {page,errors}=await open('cabinet-io');
  await pick(page,'plant/CAB-IO/X1.N5');
  assert.match(await page.locator('#tab-panel').innerText(),/X1\.N5\.1/);
  assert.doesNotMatch(await page.locator('#inspector').innerText(),/%2E/);
  assert.deepEqual(errors,[]);await page.close();
});

test('explicit stand traces the named temperature circuit across assemblies',async()=>{
  const {page,errors}=await open('explicit');
  await follow(page,'plant/CAB-1/A_RTD:1');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),'14');
  await enter(page,'plant/JB-1');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),'14');
  assert.deepEqual(errors,[]);
  await page.close();
});

// Selecting and following are two mechanics, and only following lights the
// drawing: the subject stands forward with what it reaches, the rest back.
test('selecting hardware reads it, following a net traces it, and only the trace is highlighted',async()=>{
  const {page,errors}=await open('showcase');
  const canvas=()=>page.locator('#canvas');
  await enter(page,'plant/CAB-1');
  assert.equal(await canvas().getAttribute('data-following'),null);
  await pick(page,'plant/CAB-1/K4');
  assert.equal(await canvas().getAttribute('data-following'),null,
    'choosing a component highlights nothing: the highlight is spent on traces');
  assert.equal(await canvas().getAttribute('data-highlighted'),'0');
  assert.equal(await page.locator('#canvas g[data-instance="plant/CAB-1/K4"] rect.box.selected').count(),1,
    'it carries the selection ground, which says nothing about connection');
  assert.equal(await page.locator('#canvas rect.box.highlight').count(),0);
  // Following from the Connections table traces the potential everywhere.
  await page.locator('#tab-panel tr[data-net] td[data-column="Net"]').first().click();await ready(page);
  assert.equal(await selectedPath(page),'plant/CAB-1/K4','a followed net leaves the part selected');
  assert.equal(await canvas().getAttribute('data-following'),'true');
  assert(Number(await canvas().getAttribute('data-highlighted'))>0);
  assert(await page.locator('#canvas rect.box.highlight').count()>0,'the hardware it runs through is marked');
  assert(await page.locator('#canvas > g:not(.on-trace)').count()>0,
    'and the rest of the sheet stands back rather than going away');
  // Reading the parts it passes through never loses the trace.
  const following=await canvas().getAttribute('data-highlighted');
  await pick(page,'plant/CAB-1/K7');
  assert.equal(await canvas().getAttribute('data-highlighted'),following,
    'reading a component never disturbs the potential being followed');
  await page.locator('#stop').click();await ready(page);
  assert.equal(await canvas().getAttribute('data-following'),null,'Stop puts the whole sheet back');
  assert.equal(await selectedPath(page),'plant/CAB-1/K7');
  assert.deepEqual(errors,[]);await page.close();
});

test('the Connections table names the wire or core on each pin, and the wire its colour',async()=>{
  const {page,errors}=await open('harness');
  await pick(page,'plant/DATA-LINK/X1');
  const wires=(await page.locator('#tab-panel table.connections td[data-column="Conductor"]').allTextContents()).filter(Boolean);
  assert(wires.length>0,'a contact with a wire or core on it names it');
  await pick(page,`plant/${wires[0]}`);
  assert.equal(await selectedPath(page),`plant/${wires[0]}`);
  assert.match(await page.locator('#identity').innerText(),/[A-Z]{2}(\/[A-Z]{2})* · /,'the wire says its colour');
  assert.deepEqual(errors,[]);await page.close();
});

test('offline assembly navigation, highlighting, and search',async()=>{
  const {page,errors}=await open('one');
  const requests=[];page.on('request',r=>requests.push(r.url()));
  assert(await page.locator('#canvas g[data-instance="plant/CAB-1"]').count());
  await follow(page,'plant/CAB-1/A_RTD:1');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),'14',
    'one click follows the whole potential, across the drawings it reaches');
  assert.equal(await page.locator('#followed').isVisible(),true);
  const geometry=()=>page.evaluate(()=>Object.fromEntries([...document.querySelectorAll('#canvas g[data-instance]')]
    .map(g=>[g.dataset.instance,g.getAttribute('transform')+' '+g.querySelector('rect.box')?.getAttribute('height')])));
  const highlighted=await geometry();
  for(const id of ['plant/CAB-1','plant/W-FIELD-1'])
    assert.equal(await page.locator(`#canvas g[data-instance="${id}"] rect.box.highlight`).count(),1,
      `${id} carries part of the potential`);
  assert.equal(await page.locator('#canvas .badge').count(),0,'a highlight adds no labels to a box');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-root.png'),fullPage:true});
  await page.locator('#stop').click();await ready(page);
  assert.equal(await page.locator('#canvas rect.box.highlight').count(),0,'Stop clears the highlight');
  assert.deepEqual(await geometry(),highlighted,'highlighting never moves or resizes a box');
  await enter(page,'plant/W-FIELD-1');
  await page.locator('#search').fill('TT-101');
  await page.locator('#results button[data-result-id="plant/TT-101"]').click();await ready(page);
  assert.equal(await selectedPath(page),'plant/TT-101');
  assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant/W-FIELD-1');
  await page.waitForTimeout(1200);
  assert.deepEqual(requests,[],'file previews must not fetch anything');assert.deepEqual(errors,[]);
  await page.screenshot({path:join(root,'out/viewer-acceptance.png'),fullPage:true});
  await page.close();
});

test('tree separates expansion, selection and opening while preserving branches and keyboard focus',async()=>{
  const {page,errors}=await open('one');
  const toggle=path=>page.locator(`#instances button[data-toggle="${path}"]`);
  const choose=path=>page.locator(`#instances button[data-instance="${path}"]`);
  await toggle('plant/W-FIELD-1').focus();
  await page.keyboard.press('Space');
  assert.equal(await toggle('plant/W-FIELD-1').getAttribute('aria-expanded'),'true');
  assert(await toggle('plant/W-FIELD-1').evaluate(el=>el===document.activeElement));
  assert.equal(await page.evaluate(()=>document.getElementById('canvas').dataset.scope),'plant');
  assert.equal(await selectedPath(page),'');
  await toggle('plant/W-FIELD-1/W1').click();
  // Selecting from the tree selects and opens nothing.
  await choose('plant/W-FIELD-1/W1').focus();
  await page.keyboard.press('Enter');await ready(page);
  assert.equal(await page.evaluate(()=>document.getElementById('canvas').dataset.scope),'plant');
  assert.equal(await selectedPath(page),'plant/W-FIELD-1/W1');
  assert(await choose('plant/W-FIELD-1/W1').evaluate(el=>el===document.activeElement));
  // A double click on it enters it, and clears the selection.
  await choose('plant/W-FIELD-1/W1').dblclick();
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.scope==='plant/W-FIELD-1/W1');await ready(page);
  assert.equal(await selectedPath(page),'');
  await enter(page,'plant/CAB-1');
  assert.equal(await toggle('plant/W-FIELD-1/W1').getAttribute('aria-expanded'),'true','opening keeps other branches as they were');
  // A component has no drawing of its own to enter.
  await toggle('plant/CAB-1').click();
  await choose('plant/CAB-1/A_RTD').dblclick();await ready(page);
  assert.equal(await page.evaluate(()=>document.getElementById('canvas').dataset.scope),'plant/CAB-1');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-tree-light.png')});
  await theme(page,'dark');
  await page.screenshot({path:join(root,'out/viewer-tree-dark.png')});
  assert.deepEqual(errors,[]);await page.close();
});

test('search shows parent context and selects a result without moving the drawing',async()=>{
  const {page,errors}=await open('one');
  await page.locator('#search').fill('W1');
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
test('the viewer opens dark, and its three pane heads end on one rule',async()=>{
  const {page,errors}=await open('showcase');
  assert.equal(await page.evaluate(()=>document.documentElement.dataset.theme),'dark');
  for (const path of ['plant/CAB-1/K4','plant/CAB-1','plant/W-FIELD-1/W1/1']) {
    await pick(page,path);
    const heads=await page.evaluate(()=>['#search','.toolbar','#identity .identity-name'].map(selector=>{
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
test('the domain tabs hang on the sheet at its top left, out of the toolbar row',async()=>{
  const {page,errors}=await open('showcase');
  const place=()=>page.evaluate(()=>{
    const bar=document.querySelector('.toolbar').getBoundingClientRect(), tabs=document.getElementById('domain-choices').getBoundingClientRect();
    const sheet=document.getElementById('components').getBoundingClientRect();
    return {below:Math.round(tabs.top-bar.bottom),left:Math.round(tabs.left-sheet.left),bar:Math.round(bar.height)};
  });
  assert.deepEqual(await place(),{below:0,left:0,bar:44});
  await page.locator('[data-domain-choice="fluidic"]').click();await ready(page);
  assert.deepEqual(await place(),{below:0,left:0,bar:44});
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
    // A removed contact is followed through the build that still has it.
    await follow(page,'plant/CAB-1/A_RTD:3');
    assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),'14');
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
    await page.locator('#instances button[data-toggle="plant/W-FIELD-1"]').click();
    await page.locator('#instances button[data-toggle="plant/W-FIELD-1/W1"]').click();
    // CAB-1 is open in the tree from entering it; close it on purpose.
    if (await page.locator('#instances button[data-toggle="plant/CAB-1"]').getAttribute('aria-expanded')==='true')
      await page.locator('#instances button[data-toggle="plant/CAB-1"]').click();
    fail=true;await page.waitForFunction(()=>document.getElementById('freshness').textContent==='Live paused');
    assert.equal(await page.locator('#breadcrumb button').first().textContent(),'plant');
    content=readFileSync(artifact('two','design.json'),'utf8');fail=false;
    await page.waitForFunction(()=>document.querySelector('rect.socket[data-port-id="plant/CAB-1/A_RTD:3"]'));await ready(page);
    assert.equal(await page.evaluate(()=>document.getElementById('canvas').dataset.scope),'plant/CAB-1');
    assert.equal(await page.locator('#instances button[data-toggle="plant/W-FIELD-1/W1"]').getAttribute('aria-expanded'),'true','live updates preserve unrelated expanded branches');
    assert.equal(await page.locator('#instances button[data-toggle="plant/CAB-1"]').getAttribute('aria-expanded'),'false','live updates preserve deliberately collapsed branches');
    const hostile=JSON.parse(content);const card=hostile.instances.find(i=>i.path==='plant/CAB-1/A_RTD');card.attributes={...card.attributes,tag:'<img src=x onerror="window.injected=1">'};content=JSON.stringify(hostile);
    await page.waitForTimeout(1300);
    await page.locator('#canvas g[data-instance="plant/CAB-1/A_RTD"] rect.box').click();await ready(page);
    // A tag that is not the name is one of the instance's values, shown as text.
    assert.match(await page.locator('#identity [data-line="attributes"]').textContent(),/<img src=x/);
    assert.equal(await page.evaluate(()=>window.injected),undefined);
    assert.equal(await page.locator('#inspector img').count(),0);assert(hits>=3);assert.deepEqual(errors,[]);
  } finally {await page.close();await new Promise(resolve=>server.close(resolve));}
});

test('authored documentation reaches the Documentation tab',async()=>{
  const {page,errors}=await open('one');
  const docs=async()=>{
    const tab=page.locator('#tab-bar .tab[data-tab="Documentation"]');
    if (!await tab.count()) return '';
    await tab.click();return page.locator('#tab-panel').innerText();
  };
  assert.match(await docs(),/Reduced GN2 stand: process equipment/,'with nothing selected, the sheet shows its docstring');
  await pick(page,'plant/FV-201');
  const valve=await docs();
  assert.match(valve,/Normally closed solenoid valve, energize to open\./);
  assert.match(valve,/A1 and A2 are the 24 V coil/,'component doc= prose is shown in full');
  assert.equal(await page.locator('#tab-panel .doc-text').count(),2,'blank lines separate paragraphs');
  assert(!(await page.evaluate(()=>document.getElementById('canvas').textContent)).includes('Normally closed solenoid valve'),'long prose stays off the canvas');
  await enter(page,'plant/W-FIELD-1');
  assert.match(await docs(),/Field harness between the cabinet and the junction box/);
  await pick(page,'plant/W-FIELD-1/X1');
  assert.match(await docs(),/One mating face and its back connections/,'a reused definition documents every instance');
  assert.deepEqual(errors,[]);await page.close();
  // A rewritten docstring reaches the sheet's Documentation after a rebuild.
  const edited=join(temp,'edited');
  cpSync(join(root,'examples/stand-1-configurable'),edited,{recursive:true});
  writeFileSync(join(edited,'pathfinder.json'),JSON.stringify({libraries:{hardware:join(root,'libraries/hardware')}}));
  const plant=join(edited,'plant.star');
  writeFileSync(plant,readFileSync(plant,'utf8').replace('Reduced GN2 stand:','Rewritten GN2 stand:'));
  execFileSync(pf,['build',plant,'-o',join(temp,'docs'),'--against',artifact('one','design.json')],{encoding:'utf8'});
  const compared=await open('docs');
  await compared.page.locator('#tab-bar .tab[data-tab="Documentation"]').click();
  assert.match(await compared.page.locator('#tab-panel').innerText(),/Rewritten GN2 stand/);
  assert.deepEqual(compared.errors,[]);await compared.page.close();
});

test('drawings show individual conductors, and a click on a conductor selects it',async()=>{
  const {page,errors}=await open('one');
  const label=text=>page.locator('#canvas text.edge-label').filter({hasText:text}).first();
  await enter(page,'plant/W-FIELD-1');
  assert.equal(await page.locator('#canvas g[data-edge-id]').count(),16,'leads in and the cores out to the leads are all drawn');
  assert.equal(await page.locator('#canvas text.edge-label').count(),8,'parent net tags replace repeated labels on the leads');
  assert.equal(await page.locator('#canvas g[data-instance="plant/W-FIELD-1/X1"] rect.socket').count(),16);
  // A core's label selects that core, and highlights its potential.
  await label('W1 · A.rtd1_p').click();await ready(page);
  assert.match(await selectedPath(page),/^plant\/W-FIELD-1\/W1\//);
  assert.equal(await page.locator('#canvas').getAttribute('data-following'),'true');
  assert(await page.locator('#canvas path.edge.selected,#canvas .wire-paint.selected').count()>0,'the selected core is marked');
  // Terminals keep two named connections at one potential.
  await enter(page,'plant/CAB-1');
  const wires=await page.locator('#canvas text.edge-label').allTextContents();
  assert(wires.includes('back.rtd1_p')&&wires.includes('card.rtd1_p'),`${wires}`);
  assert(!wires.some(text=>/Field/.test(text)),'interface names never label a single wire');
  assert.deepEqual(errors,[]);await page.close();
});

test('a mixed component draws the half of its symbol in the shown domain',async()=>{
  const {page,errors}=await open('one');
  const valve=()=>page.locator('#canvas g[data-instance="plant/FV-201"]');
  for (const [name,ports] of [['electrical',['A1','A2']],['fluidic',['a','b']]]) {
    await domain(page,name);
    assert.deepEqual(await valve().locator('[data-symbol-part]').evaluateAll(parts=>parts.map(one=>one.dataset.symbolPart)),[name]);
    assert.deepEqual((await valve().locator('rect.socket').evaluateAll(nodes=>nodes.map(n=>n.dataset.portId.split(':').at(-1)))).sort(),ports);
    assert.equal(await valve().locator('text').filter({hasText:/^(Electrical|Fluidic)$/}).count(),0);
    await valve().scrollIntoViewIfNeeded();
    await valve().screenshot({path:join(root,`out/viewer-symbol-${name}.png`)});
  }
  assert.deepEqual(errors,[]); await page.close();
});

test('parent net tags mark the potential they carry, and a box is focused by a stroke',async()=>{
  const {page,errors}=await open('one');
  await enter(page,'plant/JB-1');
  assert.equal(await page.locator('#canvas [data-instance^="@boundary:"] rect').count(),0,'parent connections have no hardware frame');
  const associations=await page.locator('#canvas g[data-edge-id] :is(path.edge,path.wire-paint)').evaluateAll(paths=>paths.map(path=>{
    const a=path.getPointAtLength(0), b=path.getPointAtLength(path.getTotalLength());
    return {horizontal:Math.abs(a.y-b.y)<.01,straight:Math.abs(path.getTotalLength()-Math.abs(a.x-b.x))<.01};
  }));
  assert(associations.length>0 && associations.every(edge=>edge.horizontal&&edge.straight),'each association runs straight from its actual pin');
  assert.equal(await page.locator('#canvas .edge-label').count(),0,'the parent net is named once at the tag');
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
  await page.locator('#tab-panel tr[data-io="b.rtd1_p"] td[data-column="Net"]').click();await ready(page);
  assert.equal(await page.locator('#canvas g[data-instance="@boundary:rtd"] .parent-net.highlight').count(),1);
  assert.equal(await page.locator('#canvas g[data-instance="@boundary:do"] .parent-net.highlight').count(),0,
    'a potential reaches the boundaries it belongs to and no others');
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
  await page.mouse.move(pointer.x,pointer.y);
  await page.mouse.down();
  await page.mouse.move(pointer.x-90,pointer.y-40,{steps:6});
  await page.mouse.up();
  assert.deepEqual(await scroll(),held2,'the left button never pans');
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
  const scopes=['plant','plant/CAB-1','plant/CAB-1/X1','plant/W-FIELD-1','plant/W-FIELD-1/W1'];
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
        const contacts=[...canvas.querySelectorAll('.socket')].map(rect=>{
          const box=rect.getBBox(), m=rect.getCTM();
          const corners=[[box.x,box.y],[box.x+box.width,box.y+box.height]].map(([x,y])=>new DOMPoint(x,y).matrixTransform(m));
          return {x0:Math.min(...corners.map(p=>p.x)),x1:Math.max(...corners.map(p=>p.x)),y0:Math.min(...corners.map(p=>p.y)),y1:Math.max(...corners.map(p=>p.y))};
        });
        const reaches=end=>contacts.some(c=>end.x>=c.x0-7&&end.x<=c.x1+7&&end.y>=c.y0-7&&end.y<=c.y1+7);
        return [...canvas.querySelectorAll('path.edge,path.wire-paint:not(.wire-stripe)')].filter(path=>!path.closest('.crossing-marks')).flatMap(path=>{
          const ends=[path.getPointAtLength(0),path.getPointAtLength(path.getTotalLength())].map(p=>p.matrixTransform(path.getCTM()));
          return ends.filter(end=>!reaches(end)).map(()=>path.getAttribute('d'));
        });
      });
      assert.deepEqual(detached,[],`${scope}: drawn connections must reach actual contacts`);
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

test('allocated cabinet contacts show physical pins, and the pin table names wires and their far ends',async()=>{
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
  await enter(page,'plant/CAB-1/X1');
  const terminal=page.locator('#canvas g[data-instance="plant/CAB-1/X1/3"]');
  assert(!(await terminal.locator('text').allTextContents()).includes('fill_out'),'circuit names do not repeat in symbol captions');
  await terminal.locator('.node-title').click();await ready(page);
  assert.deepEqual(await page.locator('#tab-panel table.connections thead th').allTextContents(),['Pin','Net','Conductor','To']);
  assert.equal(await page.locator('#tab-panel table.connections tr[data-port-id]').count(),2);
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

test('a shared cable shows its datasheet, length, pairs and shield construction',async()=>{
  const {page,errors}=await open('harness');
  await pick(page,'plant/DATA-LINK/W1');
  assert.match(await page.locator('#identity').innerText(),/2500 mm/);
  await page.locator('#tab-bar .tab[data-tab="Documentation"]').click();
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
  // and the eight field-cable cores whose ends nothing says how to finish.
  const {page,errors}=await open('cabinet-io');
  assert.equal(await page.locator('#count-fail').textContent(),'0 failed');
  assert.equal(await page.locator('#count-insufficient').textContent(),'10 insufficient');
  await view(page,'validation');
  assert.equal(await page.locator('[data-region="sidebar"]').isVisible(),true,'the sidebar keeps its place');
  assert.deepEqual(await page.locator('[data-finding-row]').filter({hasText:'no check engine'}).locator('.validation-outcome').allTextContents(),
    ['Insufficient information']);
  const text=await page.locator('#report').innerText();
  assert.match(text,/plant states "voltage-drop", and no check engine present implements it/);
  assert.match(text,/every subject is at most 5000 mm/);
  assert.match(text,/no two subjects are connected/);
  assert.match(text,/plant\/W101\/1:b lands on plant\/CAB-IO\/X1\.1:1 and nothing says how it is finished/);
  // A finding expands in the report; the things it is about select there.
  await page.locator('[data-finding-row]').filter({hasText:'voltage-drop'}).locator('button').click();await ready(page);
  assert.equal(await page.locator('.validation-detail-row').count(),1);
  await page.locator('#report [data-finding-subject="plant/W103"]').first().click();await ready(page);
  assert.equal(await selectedPath(page),'plant/W103');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'validation','selecting never changes the view');
  // Inside the cabinet nothing was stated, and its wires were derived.
  await enter(page,'plant/CAB-IO');
  const inside=await page.locator('#report').innerText();
  assert.match(inside,/pin 2: the terminated conductor is within the contact's accepted size and insulation diameter/);
  assert.match(inside,/K7 states no height, so whether everything fits the panel without overlapping is not known/);
  assert.doesNotMatch(inside,/no check engine/);
  assert.deepEqual(errors,[]);await page.close();
});

test('one contact is the same contact in the mating face, the wire entry, and the schematic',async()=>{
  const {page,errors}=await open('harness');
  await enter(page,'plant/DATA-LINK');
  assert.equal(await page.locator('#picture').isVisible(),false,'a module has no picture of its own');
  await follow(page,'plant/DATA-LINK/X1:3');
  assert.equal(await page.locator('#picture').isVisible(),true);
  assert.deepEqual(await page.locator('#picture-tabs .picture-tab').allTextContents(),['Mating face','Wire entry']);
  const region=id=>page.locator(`#picture .pin-region[data-contact="${id}"]`);
  assert.match(await region('3').getAttribute('class'),/highlight/);
  assert.doesNotMatch(await region('1').getAttribute('class'),/highlight/);
  const at=async id=>Number(await region(id).getAttribute('cx'));
  const mating=await at('3');
  await page.locator('#picture-tabs .picture-tab',{hasText:'Wire entry'}).click();
  // The other side of one part: the shape moves, the contact does not.
  assert.notEqual(await at('3'),mating);
  assert.match(await region('3').getAttribute('class'),/highlight/);
  // The schematic marks the same contact.
  assert.match(await page.locator('#canvas rect.socket[data-port-id="plant/DATA-LINK/X1:3"]').getAttribute('class'),/highlight/);
  // The reader keeps the face they chose while reading other parts.
  await pick(page,'plant/DATA-LINK/W1');await pick(page,'plant/DATA-LINK/X1');
  assert.equal(await page.locator('#picture-tabs .picture-tab[aria-selected=true]').textContent(),'Wire entry');
  assert.deepEqual(errors,[]);await page.close();
});

test('a cable with no stated construction paints a named scheme and credits it',async()=>{
  const {page,errors}=await open('harness');
  await enter(page,'plant/SCHEME-CABLE');
  await domain(page,'electrical');
  for(const code of ['WH','VT','GY/PK','RD/BU'])
    assert(await page.locator(`#canvas [data-wire-colour="${code}"]`).count()>0,code);
  await pick(page,'plant/SCHEME-CABLE/W1');
  await page.locator('#tab-bar .tab[data-tab="Documentation"]').click();
  assert.match(await page.locator('#tab-panel').innerText(),/DIN 47100/);
  assert.deepEqual(errors,[]);await page.close();
});

test('a connection with no authored conductor stays a quiet hairline, not a second kind of wire',async()=>{
  const {page,errors}=await open('one');
  await enter(page,'plant/CAB-1');
  await domain(page,'electrical');
  assert.match(await hoverOf(page,'path.edge.logical-link'),/No conductor authored/);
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
  assert(await page.locator('#canvas path.edge.logical-link.highlight').count()>0,'a followed potential still reads through');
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
  // Following a potential never repaints a conductor.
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
  for (const scope of ['plant','plant/CAB-1']) {
    if (scope !== 'plant') await enter(page,scope);
    for (const name of ['layout','schematic']) {
      await view(page,name);
      assert.equal(await pressed(name),'true');
      assert.equal((await state()).scope,scope,'asking a different question never moves the reader');
    }
  }
  await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-availability'),'ready',
    'a cabinet without a layout still shows where its contents are reached');
  await view(page,'schematic');
  // A followed potential and the selection survive a domain switch.
  await enter(page,'plant');
  await follow(page,'plant/TT-101:1');
  const followed=await page.locator('#canvas').getAttribute('data-highlighted');
  assert(Number(followed)>0);
  for (const name of ['fluidic','electrical']) {
    await domain(page,name);
    assert.equal(await selectedPath(page),'plant/TT-101','a domain switch never changes what is selected');
    assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),followed,
      'nor how much of the design is on the followed potential');
  }
  // The domain is the reader's choice, so navigation does not revise it.
  await domain(page,'fluidic');
  await enter(page,'plant/W-FIELD-1');await enter(page,'plant');
  assert.equal((await state()).domains,'fluidic');
  assert.deepEqual(errors,[]);await page.close();
});

// Reach a cabinet's connector from the stand root and follow one contact
// without entering the cabinet.
test('equipment shows where it is reached from outside, and a contact traces from there',async()=>{
  const {page,errors}=await open('explicit');
  await view(page,'layout');
  const canvas=()=>page.locator('#canvas');
  assert.equal(await canvas().getAttribute('data-provider'),'interconnections');
  assert.equal(await canvas().getAttribute('data-availability'),'partial');
  const points=page.locator('#canvas [data-boundary][data-access-side="equipment"]');
  assert.deepEqual([...new Set(await points.evaluateAll(ns=>ns.map(n=>n.dataset.accessKind)))].sort(),
    ['connector','entry']);
  // The cabinet's connector selects the connector, and the scope stays.
  const connector=page.locator('#canvas [data-boundary$="X10:face~connector"]');
  await connector.click();await ready(page);
  const component=await connector.getAttribute('data-component');
  assert.equal(await selectedPath(page),component);
  assert.equal(await canvas().getAttribute('data-scope'),'plant');
  const rows=page.locator('#tab-panel tr[data-port-id]');
  assert(await rows.count()>0);
  // Following a contact from its table traces it and keeps the part selected.
  await rows.first().locator('td[data-column="Net"]').click();await ready(page);
  assert(Number(await canvas().getAttribute('data-highlighted'))>0);
  assert.equal(await selectedPath(page),component);
  assert(await page.locator('#canvas .boundary-access.carrying').count()>0,
    'the boundaries carrying that potential say so');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-boundaries.png')});
  // The table names the graph's own ports.
  const graph=JSON.parse(readFileSync(artifact('explicit','design.json'),'utf8'));
  const access=[...PF.index(graph).boundaries.values()].find(a=>a.scope==='plant/CAB-1');
  const ports=await rows.evaluateAll(ns=>ns.map(n=>n.dataset.portId));
  assert(access.contacts.every(contact=>ports.includes(contact.port)),'the component includes every exposed contact');
  for (const port of ports) assert(graph.ports.some(p=>p.id===port),'and every one is a real port');
  // An entry onto a strip of blocks is no one part: it selects the box.
  await page.locator('#canvas [data-boundary$="X2:a~entry"]').click();await ready(page);
  assert.equal(await selectedPath(page),'plant/JB-1');
  assert.deepEqual(errors,[]);await page.close();
});

// A harness is a connection in the drawing above it: thick, and carrying
// exactly what it carries.
test('a harness is drawn as the connection it is',async()=>{
  const {page,errors}=await open('explicit');
  await view(page,'layout');
  const route=page.locator('#canvas [data-carrier="plant/W-FIELD-1"]');
  assert(await route.count()>0,'the stand shows CAB-1 connected to JB-1 by W-FIELD-1');
  assert.match(await route.first().locator('.carrier-label').textContent(),/W-FIELD-1 · Harness$/);
  const weight=selector=>page.locator(selector).first().evaluate(n=>
    parseFloat(getComputedStyle(n.querySelector('.carrier-casing')).strokeWidth));
  assert(await weight('#canvas [data-carrier="plant/W-FIELD-1"]')>await weight('#canvas [data-carrier="plant/W101"]'),
    'a harness reads as a bundle beside an ordinary cable');
  await page.locator('#canvas [data-boundary$="X10:face~connector"]').click();await ready(page);
  await page.locator('#tab-panel tr[data-port-id] td[data-column="Net"]').first().click();await ready(page);
  const followed=await page.locator('#canvas').getAttribute('data-highlighted');
  await clickRoute(page,'#canvas [data-carrier="plant/W-FIELD-1"] .carrier-hit');await ready(page);
  assert.equal(await selectedPath(page),'plant/W-FIELD-1');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),followed,
    'selecting a carrier never replaces the potential being followed');
  assert(await page.locator('#canvas .carrier.carrying').count()>0,'and the routes carrying it say so');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-interconnections.png')});
  // A double click on the harness enters it.
  await clickRoute(page,'#canvas [data-carrier="plant/W-FIELD-1"] .carrier-hit',{count:2});
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.scope==='plant/W-FIELD-1');await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'layout','opening a harness keeps the view');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),followed,'and the potential being followed');
  assert.deepEqual(errors,[]);await page.close();
});

// In Layout both domains are drawn together, so there blue and orange say
// which a carrier is, and its hover text says it in words.
test('pipes, cables and harnesses are told apart by ink as well as by weight',async()=>{
  const {page,errors}=await open('showcase');
  await view(page,'layout');
  const material=id=>page.locator(`#canvas [data-carrier="${id}"]`).first().getAttribute('data-carrier-material');
  assert.equal(await material('plant/L-001'),'pipe','a tube carries a fluid line');
  assert.equal(await material('plant/W101'),'wiring','a signal cable carries conductors');
  const ink=id=>page.locator(`#canvas [data-carrier="${id}"] .carrier-casing`).first()
    .evaluate(n=>getComputedStyle(n).stroke);
  const [pipe,cable,harness]=await Promise.all(['plant/L-001','plant/W101','plant/W-FIELD-1'].map(ink));
  assert.equal(new Set([pipe,cable,harness]).size,3,'a pipe, a cable and a harness are three different inks');
  assert.equal(pipe,await page.evaluate(()=>{
    const probe=document.createElement('span');
    probe.style.color='var(--fluidic)';document.body.appendChild(probe);
    const ink=getComputedStyle(probe).color;probe.remove();return ink;
  }),'a pipe is drawn in the fluidic domain ink');
  for (const [id,word] of [['plant/L-001','Fluidic'],['plant/W101','Electrical'],['plant/W-FIELD-1','Harness']])
    assert.match(await hoverOf(page,`[data-carrier="${id}"] .carrier-hit`),new RegExp(word),id);
  assert.deepEqual(errors,[]);await page.close();
});

test('a measured cabinet is drawn to scale, its parts side by side and never on top of each other',async()=>{
  const {page,errors}=await open('showcase');
  await enter(page,'plant/CAB-1');await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'panel');
  // A bridge or jumper bar sits in the blocks it commons; every other part
  // has the plate to itself.
  const placed=await page.locator('#canvas g[data-placed]:not(.fitted)').evaluateAll(nodes=>nodes.map(node=>{
    const rect=node.querySelector('rect.box');
    const [x,y,width,height]=['x','y','width','height'].map(name=>Number(rect.getAttribute(name)));
    return {id:node.dataset.placed, x, y, width, height};
  }));
  assert(placed.length>20,'the cabinet places a full terminal strip');
  for (const a of placed) for (const b of placed) {
    if (a.id===b.id) continue;
    const apart=a.x+a.width<=b.x+0.01 || b.x+b.width<=a.x+0.01 || a.y+a.height<=b.y+0.01 || b.y+b.height<=a.y+0.01;
    assert(apart,`${a.id} and ${b.id} cover each other`);
  }
  // The strip keeps the order the Panel lists it in, on one row, and each
  // block is drawn at its datasheet width.
  const rail=placed.filter(one=>/X1\.\d+$/.test(one.id)).sort((a,b)=>a.x-b.x);
  assert.equal(rail.length,12);
  assert(rail.every(one=>Math.abs(one.y-rail[0].y)<0.01),'one rail is one row');
  assert.deepEqual(rail.map(one=>one.id.split('/').pop()),
    ['X1.1','X1.2','X1.3','X1.4','X1.5','X1.6','X1.7','X1.8','X1.9','X1.10','X1.11','X1.12']);
  const width=id=>placed.find(one=>one.id===id).width;
  assert(Math.abs(width('plant/CAB-1/K2')/width('plant/CAB-1/X1.1')-12/5.2)<0.001,'drawn to one scale');
  assert.equal(await page.locator('#canvas g[data-placed="plant/CAB-1/X1.J"].fitted').count(),1);
  // Mounting hardware is drawn and selects its part, not an instance.
  await page.locator('#canvas [data-rail="R1"] rect.panel-rail').click();await ready(page);
  assert.equal(await selectedPath(page),'mounting:rail:R1');
  assert.equal(await page.locator('#identity .identity-name').textContent(),'Rail R1');
  assert.match(await page.locator('#identity').innerText(),/NS 35\/ 7,5 PERF/);
  assert.deepEqual(errors,[]);await page.close();
});

test('a branched harness keeps one identity and highlights only the leg that carries',async()=>{
  const {page,errors}=await open('branched');
  await view(page,'layout');
  assert.equal(await page.locator('#canvas [data-carrier-body]').count(),0,'a harness is not also a box');
  assert.equal(await page.locator('#canvas [data-carrier-branch]').count(),0,
    'nothing here leaves three ends common, so nothing needs a meeting point');
  const routes=page.locator('#canvas [data-carrier="plant/W-TRUNK-1"]');
  assert.equal(await routes.count(),3,'three legs of one harness');
  assert.deepEqual(await page.locator('#canvas .carrier-label').allTextContents(),Array(3).fill('W-TRUNK-1 · Harness'));
  assert.equal(await page.locator('#canvas [data-boundary][data-access-side="equipment"]').count(),3);
  assert.equal(await page.locator('#canvas [data-open-end]').count(),1);
  assert.equal(await page.locator('#canvas [data-open-end] .boundary-label').textContent(),'W-TRUNK-1.spare · leads');
  // Following one node's circuit lights the legs that carry it and no others.
  await page.locator('#canvas [data-boundary*="NODE-A"]').click();await ready(page);
  await page.locator('#tab-panel tr[data-port-id] td[data-column="Net"]').first().click();await ready(page);
  assert.equal(await page.locator('#canvas .carrier.carrying').count(),1,
    'nothing joins the legs inside the harness, so one circuit runs down one leg');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-branched-harness.png')});
  // The trace survives going into the harness and back out again.
  const followed=await page.locator('#canvas').getAttribute('data-highlighted');
  await enter(page,'plant/W-TRUNK-1');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),followed);
  await page.locator('#breadcrumb button').first().click();await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),followed);
  assert.equal(await routes.evaluateAll(ns=>ns.filter(n=>n.classList.contains('carrying')).length),1);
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
  const exposed=section=>page.locator(`#canvas g[data-section="${section}"] path.route-conductor[data-conductor="plant/SPLIT-HARNESS/W4"]`).count();
  assert.equal(await exposed('S1'),1,'the followed wire is exposed through the trunk');
  assert.equal(await exposed('S2'),1,'and through the leg it actually takes');
  assert.equal(await exposed('S3'),0,'and nowhere it does not go');
  for (const placed of ['X1','X2'])
    assert.equal(await page.locator(`#canvas g[data-placed="plant/SPLIT-HARNESS/${placed}"] rect.highlight`).count(),1,
      `${placed} is on the followed potential`);
  assert.equal(await page.locator('#canvas g[data-placed="plant/SPLIT-HARNESS/X3"] rect.highlight').count(),0);
  // A breakout is a place in the harness, not a thing to select.
  await page.locator('#canvas g[data-branch="B1"] .route-branch').dispatchEvent('click');await ready(page);
  assert.equal(await selectedPath(page),'plant/SPLIT-HARNESS/X1');
  // A section states its own length, and carries what the build says.
  await page.locator('#canvas g[data-section="S1"] path.route-hit').dispatchEvent('click');await ready(page);
  assert.deepEqual(await page.locator('#identity').evaluate(node=>[...node.children].map(one=>one.textContent)),
    ['S1','Harness section','plant/SPLIT-HARNESS','Trunk','Controller end to Breakout · 600 mm']);
  const members=await page.locator('#tab-panel table.carries tr[data-member]').evaluateAll(rows=>rows.map(row=>row.dataset.member.split('/').pop()));
  assert.deepEqual(members,['W1','W4','W5','W6'],'single wires, in natural order');
  // A wire states its cut; its route is the sections it runs through.
  await pick(page,'plant/SPLIT-HARNESS/W5');
  assert.match(await page.locator('#identity').innerText(),/900 mm/);
  assert.deepEqual(await page.locator('#tab-panel table.sections tr[data-section]').evaluateAll(rows=>rows.map(row=>row.dataset.section)),
    ['S1','S3']);
  await view(page,'validation');
  assert.match(await page.locator('#report').innerText(),/W5 is cut 900 mm and routed 1100 mm: 200 mm short/);
  await view(page,'layout');
  await page.screenshot({path:join(root,'out/viewer-loom.png'),fullPage:true});
  // A harness with no formboard is not offered Layout.
  await enter(page,'plant/DATA-LINK');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'schematic');
  assert.equal(await page.locator('button[data-view-choice="layout"]').count(),0);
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
    const parts=graph.instances.filter(one=>one.aspects?.part);
    const fitted=(graph.derived.terminations||[]).reduce((sum,one)=>sum+one.parts.length,0);
    assert.equal(rows.reduce((sum,row)=>sum+row.quantity,0),parts.length+fitted,`${name} counts each Part instance once`);
    assert.equal(new Set(rows.flatMap(row=>row.instances)).size,parts.length);
    assert.equal(rows.filter(row=>row.termination).reduce((sum,row)=>sum+row.quantity,0),fitted);
  }
  // The branched harness's spare leg is crimped into ferrules, one per core
  // end, on the harness's own bill.
  const branched=PFBom.snapshot(PF.index(JSON.parse(readFileSync(artifact('branched','design.json'),'utf8'))),'plant')
    .rows.find(row=>row.termination);
  assert.deepEqual([branched.assembly,branched.part.kind,branched.quantity,branched.instances],['plant/W-TRUNK-1','ferrule',2,[]]);
  assert.deepEqual(branched.terminations,['plant/W-TRUNK-1/W-S/1:b','plant/W-TRUNK-1/W-S/2:b']);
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
  assert.match(lines.find(line=>line.includes('bulk-wire')),/"2","","200","1","electrical"/);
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
  assert.equal(await page.locator('#count-fail').textContent(),'1 failed');
  await page.getByLabel('Outcome',{exact:true}).selectOption('pass');await ready(page);
  assert.equal(await page.locator('[data-finding-row]').count(),0);
  assert.equal(await page.locator('#count-fail').textContent(),'1 failed','the bottom bar counts the scope, not the filter');
  await page.getByLabel('Outcome',{exact:true}).selectOption('all');await ready(page);
  const download=page.waitForEvent('download');
  await page.getByRole('button',{name:'Export JSON'}).click();
  const file=await download, data=JSON.parse(readFileSync(await file.path(),'utf8'));
  assert.equal(data.current.state,'fail');
  assert.equal(data.findings.length,await page.locator('[data-finding-row]').count());
  assert.equal(data.freshness.state,'offline');
  await enter(page,'plant/A');
  assert.equal(await cross().count(),1);
  await page.locator('#breadcrumb button').first().click();await ready(page);await enter(page,'plant/B');
  assert.equal(await cross().count(),1);
  await page.locator('#breadcrumb button').first().click();await ready(page);await enter(page,'plant/UNUSED');
  assert.deepEqual([...new Set(await page.locator('[data-finding-row]').evaluateAll(rows=>rows.map(row=>row.dataset.outcome)))],['not-applicable']);
  assert.deepEqual(errors,[]);await page.close();
});

test('Validation keeps the potential and the scope, and its state is independent from the BOM',async()=>{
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
    await page.waitForFunction(()=>document.getElementById('freshness').textContent==='Live');
    await page.locator('#report button[data-sort="check"]').click();await ready(page);
    state={version:1,state:'failed',revision:'2',error:'plant.star:12: invalid source <img src=x>'};
    await page.waitForFunction(()=>document.getElementById('freshness').dataset.state==='failed');
    assert.equal(await page.locator('#freshness').textContent(),'Build failed');
    assert.equal(await page.locator('img').count(),0);
    assert.equal(await page.locator('#count-fail').textContent(),'1 failed','the last good build is still shown');
    await page.screenshot({path:join(root,'out/viewer-validation-stale.png')});
    content=readFileSync(artifact('validation-fixed','design.json'),'utf8');
    state={version:1,state:'ready',revision:'3',error:null};
    await page.waitForFunction(()=>document.getElementById('count-fail').textContent==='0 failed');
    assert.equal(await page.locator('#freshness').textContent(),'Live');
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

test('the showcase harness shows its connectors on the loom and their pinouts in the sidebar',async()=>{
  const {page,errors}=await open('showcase');
  await enter(page,'plant/W-FIELD-1');await view(page,'layout');
  // On the loom a connector is its side view; its pinout is its picture.
  assert.equal(await page.locator('#canvas .pin-region').count(),0);
  for (const connector of ['X1','X2','X3'])
    assert.equal(await page.locator(`#canvas [data-placed="plant/W-FIELD-1/${connector}"][data-glyph="connector"]`).count(),1);
  await page.locator('#canvas [data-placed="plant/W-FIELD-1/X1"] rect.route-placement').click();await ready(page);
  assert.equal(await selectedPath(page),'plant/W-FIELD-1/X1');
  assert.equal(await page.locator('#picture .pin-region').count(),4);
  await page.locator('#tab-panel tr[data-port-id="plant/W-FIELD-1/X1:face.1"] td[data-column="Net"]').click();await ready(page);
  assert.equal(await selectedPath(page),'plant/W-FIELD-1/X1');
  assert(await page.locator('#canvas .route-conductor').count()>0,'the followed conductor is exposed along the loom');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-showcase-harness.png')});
  assert.deepEqual(errors,[]);await page.close();
});

// The field harness lands its drains on PE blocks in CAB-1, where its plugs
// already go, so the sheet draws its three runs and no fourth one.
test('a harness end on a shared earth lands where the harness already goes',async()=>{
  const {page,errors}=await open('showcase');
  await view(page,'layout');
  const routes=await page.evaluate(()=>[...document.querySelectorAll('#canvas [data-carrier="plant/W-FIELD-1"]')].map(g=>g.dataset.route));
  assert.deepEqual(routes,[0,1,2].map(n=>`route:plant/W-FIELD-1#${n}`));
  assert.deepEqual(errors,[]);await page.close();
});

// A cable is a module of its cores, and the formboard routes the cores: a core
// names the runs it takes; the cable states its cut.
test('a cable states its cut, and its cores the runs they take',async()=>{
  const {page,errors}=await open('showcase');
  await pick(page,'plant/W-FIELD-1/W1');
  assert.deepEqual(await page.locator('#identity').evaluate(node=>[...node.children].map(one=>one.textContent)),
    ['W1','Cable','plant/W-FIELD-1','4 cores, screened, PVC jacket','5500 mm']);
  await pick(page,'plant/W-FIELD-1/W1/1');
  assert.deepEqual(await page.locator('#tab-panel table.sections tr[data-section]').evaluateAll(rows=>rows.map(row=>row.dataset.section)),
    ['S1','S1B','TRUNK','S4'],'the runs a core takes, from its end a');
  // A generic cable says what it is made of in The part, once.
  await pick(page,'plant/W101');
  await page.locator('#tab-bar .tab[data-tab="Documentation"]').click();
  const part=await page.locator('#tab-panel .doc-block').first().innerText();
  for (const fact of [/cores\s+2/,/gauge\s+0\.5 mm2/,/jacket\s+PUR/,/twisted\s+true/]) assert.match(part,fact);
  assert(!(await page.locator('#tab-panel table.facts td:first-child').allTextContents()).includes('length'),'the length is in the identity, once');
  assert.deepEqual(errors,[]);await page.close();
});

test('a double click on a placed part selects it and opens nothing',async()=>{
  const {page,errors}=await open('showcase');
  await enter(page,'plant/W-FIELD-1');await view(page,'layout');
  const glyph=await page.locator('#canvas [data-placed="plant/W-FIELD-1/X1"] rect.route-placement').boundingBox();
  await page.mouse.dblclick(glyph.x+glyph.width/2,glyph.y+glyph.height/2);await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant/W-FIELD-1');
  assert.equal(await selectedPath(page),'plant/W-FIELD-1/X1');
  await enter(page,'plant/CAB-1');await view(page,'layout');
  await page.locator('#fit').click();
  const card=await page.locator('#canvas [data-placed="plant/CAB-1/K2"] rect.box').boundingBox();
  await page.mouse.dblclick(card.x+card.width/2,card.y+card.height/2);await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant/CAB-1');
  assert.equal(await selectedPath(page),'plant/CAB-1/K2');
  assert.deepEqual(errors,[]);await page.close();
});

test('system assembly places connector halves on their owning sides and selects each component',async()=>{
  const {page,errors}=await open('showcase');
  await view(page,'layout');
  const cabinet=page.locator('#canvas [data-equipment="plant/CAB-1"]');
  const inner=cabinet.locator('[data-component="plant/CAB-1/X11"]');
  const outer=cabinet.locator('[data-component="plant/W-FIELD-1/X2"]');
  const box=await cabinet.locator('rect.box').boundingBox();
  for (const [target,inside] of [[inner,true],[outer,false]]) {
    const mark=await target.locator('.boundary-mark').boundingBox();
    assert.equal(mark.x>=box.x-.5 && mark.x+mark.width<=box.x+box.width+.5,inside);
    assert(mark.y>box.y && mark.y+mark.height<box.y+box.height);
    await target.focus();await page.keyboard.press('Enter');await ready(page);
    assert.equal(await selectedPath(page),await target.getAttribute('data-component'));
    assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant');
    assert.equal(await page.locator('#picture .pin-region').count(),4);
    assert.equal(await target.evaluate(node=>node.classList.contains('selected')),true);
  }
  await page.locator('#tab-panel tr[data-port-id] td[data-column="Net"]').first().click();await ready(page);
  assert(await inner.evaluate(node=>node.classList.contains('carrying')));
  assert(await outer.evaluate(node=>node.classList.contains('carrying')));
  assert.deepEqual(errors,[]);await page.close();
});

test('assembly routes stay orthogonal and connector halves meet at the wall',async()=>{
  const {page,errors}=await open('showcase');
  await view(page,'layout');
  const result=await page.evaluate(()=>{
    const failures=[];
    for (const route of document.querySelectorAll('#canvas .carrier-casing')) {
      const points=[...route.getAttribute('d').matchAll(/[ML]\s*([-\d.e]+)\s+([-\d.e]+)/g)].map(m=>[Number(m[1]),Number(m[2])]);
      for(let i=1;i<points.length;i++) if(Math.abs(points[i][0]-points[i-1][0])>0.01 && Math.abs(points[i][1]-points[i-1][1])>0.01)
        failures.push(route.parentElement.dataset.route);
    }
    const cabinet=document.querySelector('[data-equipment="plant/CAB-1"]');
    const wall=Number(cabinet.querySelector('rect.box').getAttribute('width'));
    const inner=cabinet.querySelector('[data-component="plant/CAB-1/X11"] .boundary-mark');
    const outer=cabinet.querySelector('[data-component="plant/W-FIELD-1/X2"] .boundary-mark');
    const edge=Number(outer.getAttribute('x'))+Number(outer.getAttribute('width'));
    const offset=cabinet.transform.baseVal.getItem(0).matrix;
    const anchor={x:offset.e+edge,y:offset.f+Number(outer.getAttribute('y'))+Number(outer.getAttribute('height'))/2};
    const attached=[...document.querySelectorAll('.carrier-casing')].some(path=>[path.getPointAtLength(0),path.getPointAtLength(path.getTotalLength())].some(p=>Math.hypot(p.x-anchor.x,p.y-anchor.y)<0.01));
    return {failures,wall,insideEdge:Number(inner.getAttribute('x'))+Number(inner.getAttribute('width')),outsideEdge:Number(outer.getAttribute('x')),attached};
  });
  assert.deepEqual(result.failures,[]);
  assert.equal(result.insideEdge,result.wall);assert.equal(result.outsideEdge,result.wall);
  assert(result.attached,'harness starts at the outer connector edge');
  const gap=page.locator('[data-equipment="plant/JB-1"] .boundary-unresolved[data-attachment]').first();
  assert(await gap.count()>0,'flying leads meeting an entry retain a dashed attachment');
  assert.notEqual(await gap.evaluate(n=>getComputedStyle(n).strokeDasharray),'none');
  assert.deepEqual(errors,[]);await page.close();
});

test('two bodies plugged straight into each other are drawn with their halves meeting',async()=>{
  // A's plug mates B's receptacle; nothing runs between the two cabinets.
  const {page,errors}=await open('validation');
  await view(page,'layout');
  const canvas=page.locator('#canvas');
  assert.equal(await canvas.getAttribute('data-provider'),'interconnections');
  assert.equal(await canvas.getAttribute('data-mates'),'1');
  assert.equal(await page.locator('#canvas .carrier-casing').count(),0,'a mate is no route');
  const geometry=()=>page.evaluate(()=>{
    const at=path=>{
      const group=document.querySelector(`[data-equipment="${path}"]`), shift=group.transform.baseVal.getItem(0).matrix;
      const box=group.querySelector('rect.box');
      return {group,shift,left:shift.e,right:shift.e+Number(box.getAttribute('width')),top:shift.f};
    };
    const a=at('plant/A'), b=at('plant/B');
    const half=(body,component)=>{
      const mark=body.group.querySelector(`[data-mate][data-component="${component}"] .boundary-mark`);
      const x=body.shift.e+Number(mark.getAttribute('x')), y=body.shift.f+Number(mark.getAttribute('y'));
      return {left:x,right:x+Number(mark.getAttribute('width')),middle:y+Number(mark.getAttribute('height'))/2,
        plug:mark.classList.contains('plug'),flange:!!mark.parentElement.querySelector('.plug-flange'),
        side:mark.parentElement.dataset.accessSide,mate:mark.parentElement.dataset.mate};
    };
    return {a:{left:a.left,right:a.right,top:a.top},b:{left:b.left,right:b.right,top:b.top},
      plug:half(a,'plant/A/X'),receptacle:half(b,'plant/B/X')};
  });
  const result=await geometry();
  // The plug stands out of A's wall, flange home, and meets B's receptacle
  // at B's wall: the same picture a carrier's plug makes at a receptacle.
  assert.equal(result.plug.plug,true);assert.equal(result.plug.flange,true);
  assert.equal(result.receptacle.plug,false,'the receptacle is the body\'s own square');
  assert.equal(result.plug.side,'equipment');assert.equal(result.receptacle.side,'equipment');
  assert.equal(result.plug.mate,'mate:plant/A/X+plant/B/X');assert.equal(result.receptacle.mate,result.plug.mate);
  const near=(x,y)=>Math.abs(x-y)<0.01;
  const [left,right]=result.a.left<result.b.left ? [result.a,result.b] : [result.b,result.a];
  assert(near(right.left-left.right,result.plug.right-result.plug.left),'the bodies stand one plug apart');
  assert(near(result.a.top,result.b.top));
  assert(near(result.plug.middle,result.receptacle.middle),'the halves are on one line');
  if (left===result.a) {
    assert(near(result.plug.left,result.a.right));assert(near(result.plug.right,result.receptacle.left));
    assert(near(result.receptacle.left,result.b.left));
  } else {
    assert(near(result.plug.right,result.a.left));assert(near(result.plug.left,result.receptacle.right));
    assert(near(result.receptacle.right,result.b.right));
  }
  // Either half selects its own housing; following a contact on the link
  // marks both halves, as it does a carrier's plug and its receptacle.
  await page.locator('[data-mate][data-component="plant/A/X"]').click();await ready(page);
  assert.equal(await selectedPath(page),'plant/A/X');
  assert.equal(await page.locator('[data-mate][data-component="plant/A/X"].selected').count(),1);
  assert.equal(await page.locator('[data-mate][data-component="plant/B/X"].selected').count(),0);
  await page.locator('#tab-panel tr[data-port-id="plant/A/X:face.1"] td[data-column="Net"]').click();await ready(page);
  assert.equal(await page.locator('[data-mate].carrying').count(),2);
  assert.equal(await page.locator('[data-equipment].on-trace').count(),2);
  // Nothing else on the sheet shares the pair's treatment.
  assert.equal(await page.locator('[data-equipment="plant/UNUSED"] [data-mate]').count(),0);
  assert.deepEqual(errors,[]);await page.close();
  // Compared with a build that drops the pair, the pair is still drawn the
  // way it stood, and both bodies say they were removed.
  const removed=await open('validation-removed');
  await view(removed.page,'layout');
  assert.equal(await removed.page.locator('#canvas [data-mate]').count(),2);
  assert.equal(await removed.page.locator('[data-equipment="plant/A"] rect.box.removed').count(),1);
  assert.equal(await removed.page.locator('[data-equipment="plant/B"] rect.box.removed').count(),1);
  assert.deepEqual(removed.errors,[]);await removed.page.close();
});


test('a connector facing flying leads keeps a dashed gap instead of a connector pair',async()=>{
  // The showcase harness, with its actuator plug replaced by flying leads:
  // the cable's cores land on the io themselves, each crimped into a
  // ferrule. Flying leads do not mate, so the build derives no pair for them.
  const sheet=join(temp,'connector-leads-source');
  cpSync(join(root,'examples/stand-showcase'),sheet,{recursive:true});
  const original=readFileSync(join(sheet,'harness.star'),'utf8');
  const plug=/x2 = MSTB4\("X2"[^\n]*\n[^\n]*\n/;
  assert.match(original,plug,'the showcase still has the plug this replaces');
  let harness=original.replace(plug,'').replace(/land\(x2\.back\d, Ferrule\(FERRULE_05\)\)\n/g,'');
  for (const n of [1,2,3,4]) harness=harness.replace(`"A.${n}": x2.back${n}`,`"A.${n}": actuators.c${n}`);
  harness=harness.replace('Heatshrink("H1"','terminate(Ferrule(FERRULE_05, on = actuators))\nHeatshrink("H1"');
  assert.doesNotMatch(harness,/x2\.|"X2"/);assert.match(harness,/terminate\(Ferrule\(FERRULE_05, on = actuators\)\)/);
  writeFileSync(join(sheet,'harness.star'),harness);
  const formboard=JSON.parse(readFileSync(join(sheet,'harness.formboard.json'),'utf8'));
  delete formboard.nodes.X2;delete formboard.segments.S2;
  writeFileSync(join(sheet,'harness.formboard.json'),JSON.stringify(formboard));
  const manifest=JSON.parse(readFileSync(join(root,'pathfinder.json'),'utf8'));
  for (const name of Object.keys(manifest.libraries||{})) manifest.libraries[name]=resolve(root,manifest.libraries[name]);
  writeFileSync(join(sheet,'pathfinder.json'),JSON.stringify(manifest));
  execFileSync(pf,['build',join(sheet,'plant.star'),'-o',join(temp,'connector-leads')]);
  const graph=JSON.parse(readFileSync(artifact('connector-leads','design.json'),'utf8'));
  const access=[...PF.index(graph).boundaries.values()].find(a=>a.scope==='plant/W-FIELD-1' && a.io==='actuators');
  assert.equal(access.kind,'leads');
  assert(!graph.derived.mates.some(mate=>mate.connectors.includes('plant/CAB-1/X11')),
    'the cabinet connector the leads face mates with nothing');
  assert(graph.derived.mates.some(mate=>mate.connectors.some(path=>path.startsWith('plant/W-FIELD-1/'))),
    'while the plugs the harness keeps still do');
  assert.deepEqual(graph.derived.terminations.filter(one=>one.ends.every(end=>/W-FIELD-1\/W2\/\d:a$/.test(end)))
    .map(one=>[one.form,one.ends.length]),Array(4).fill(['ferrule',1]),'each lead is crimped, as a termination');
  const {page,errors}=await open('connector-leads');await view(page,'layout');
  const cabinet=page.locator('[data-equipment="plant/CAB-1"]');
  const gap=cabinet.locator('.boundary-unresolved[data-attachment*="actuators"]');
  assert.equal(await gap.count(),1);
  assert.notEqual(await gap.evaluate(n=>getComputedStyle(n).strokeDasharray),'none');
  const connector=await cabinet.locator('[data-component="plant/CAB-1/X11"] .boundary-mark').boundingBox();
  const leads=await cabinet.locator('[data-access-side="carrier"][data-access-kind="leads"][data-boundary*="actuators"]').boundingBox();
  assert(leads.x>connector.x+connector.width,'a visible gap separates unlike terminations');
  assert.deepEqual(errors,[]);await page.close();
});

test('ordinary assembly attachments use component sides and exposed leads introduce no extra hardware',async()=>{
  for(const example of ['showcase','explicit','branched']) {
    const {page,errors}=await open(example);await view(page,'layout');
    const corners=await page.evaluate(()=>{
      const points=[...document.querySelectorAll('.carrier-casing')].flatMap(p=>[p.getPointAtLength(0),p.getPointAtLength(p.getTotalLength())]);
      const bad=[];
      for(const body of document.querySelectorAll('[data-equipment]')) {
        if(body.querySelector('[data-access-side="equipment"]'))continue;
        const rect=body.querySelector('rect.box'),t=body.transform.baseVal.getItem(0).matrix;
        const width=Number(rect.getAttribute('width')),height=Number(rect.getAttribute('height'));
        for(const p of points)for(const x of [t.e,t.e+width])for(const y of [t.f,t.f+height])
          if(Math.hypot(p.x-x,p.y-y)<1)bad.push(body.dataset.equipment);
      }
      return bad;
    });
    assert.deepEqual(corners,[],`${example}: cables and pipes must not terminate at box corners`);
    assert.equal(await page.locator('[data-access-kind="leads"] circle').count(),0);
    assert.equal(await page.locator('#legend-open-end,#legend-boundary').count(),0);
    if(example==='showcase') {
      assert(await page.locator('[data-access-kind="leads"] .exposed-leads').count()>0);
      assert(await page.locator('[data-equipment="plant/JB-1"] .boundary-unresolved').count()>0);
    }
    if(example==='branched') {
      const end=page.locator('[data-open-end] .carrier-free-end');
      assert.equal(await end.locator('circle').count(),0);
      await end.click();await ready(page);
      assert.notEqual(await selectedPath(page),'');
    }
    assert.deepEqual(errors,[]);await page.close();
  }
});


test('the overview names each line by its circuit and each pin by its part, never by an interface or a count',async()=>{
  const {page,errors}=await open('showcase');
  const labels=await page.locator('#canvas .edge-label').allTextContents();
  for(const name of ['analog','actuators','auxiliary'])
    for(const n of [1,2,3,4]) assert(labels.includes(`${name}.c${n}`),`${name}.c${n}`);
  assert(!labels.some(label=>/connections|Four|Field/.test(label)));
  const harness=await page.locator('[data-instance="plant/W-FIELD-1"] .socket-label').allTextContents();
  const junction=await page.locator('[data-instance="plant/JB-1"] .socket-label').allTextContents();
  assert(harness.includes('X1:face.1')&&junction.includes('X2.1:1'),'a pin is named by the part and pin it is');
  assert(![...harness,...junction].some(label=>['jb','field'].includes(label)),'no pin stands for an interface');
  assert.deepEqual(errors,[]);await page.close();
});
