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
// nobody verified and nothing else (docs/v2/checks.md). Most Validation tests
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
  await page.locator(`#instances button[data-open-instance="${id}"]`).click();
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
async function domains(page,...active) {
  for (const domain of ['electrical','fluidic']) {
    const toggle=page.locator(`button[data-domain-choice="${domain}"]`);
    if (await toggle.getAttribute('aria-pressed')===String(active.includes(domain))) continue;
    await toggle.click();await ready(page);
  }
  assert.equal(await page.locator('#canvas').getAttribute('data-domains'),
    ['electrical','fluidic'].filter(d=>active.includes(d)).join('+') || 'none');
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
  execFileSync(pf,['build',join(root,'examples/relay-valve/plant.star'),'-o',join(temp,'relay')]);
  execFileSync(pf,['build',join(root,'examples/layout-placements/plant.star'),'-o',join(temp,'removed-placements'),
    '--config','include_cabinet=false',
    '--against',artifact('placements','design.json')]);
  // The completed review places the one part the example leaves out. Where
  // hardware sits is a file beside the sheet, so the variant is a copy of the
  // example with that file completed.
  const completed=join(temp,'complete-source');
  cpSync(join(root,'examples/layout-placements'),completed,{recursive:true});
  const cabinetLayout=JSON.parse(readFileSync(join(completed,'cabinet.layout.json'),'utf8'));
  cabinetLayout.placements.UNPLACED={at:[80,420]};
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

test('authored cabinet placements retain hardware, contact identities, and partial data across domains and scopes',async()=>{
  const graph=JSON.parse(readFileSync(artifact('placements','design.json'),'utf8'));
  assert(!(graph.derived.findings || []).some(one=>one.check.startsWith('route-')),
    'a placement-only cabinet never triggers harness route checks');
  const {page,errors}=await open('placements');
  await enter(page,'plant/CAB-1');await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'placements');
  assert.equal(await page.locator('#canvas').getAttribute('data-availability'),'partial');
  assert.match(await page.locator('#view-context').textContent(),/Cabinet layout/);
  assert.doesNotMatch(await page.locator('#view-notice').textContent(),/UNPLACED/);
  assert.equal(await page.locator('#canvas [data-section]').count(),0);
  const geometry=()=>page.locator('#canvas [data-placed]').evaluateAll(nodes=>nodes.map(one=>
    [one.dataset.placed,one.getAttribute('transform'),one.querySelector('rect.box').getAttribute('height')]));
  const placed=await geometry();
  assert.equal(placed.length,4);
  const contact=page.locator('#canvas .pin-region[data-port-id="plant/CAB-1/X1:1"]');
  await contact.focus();await page.keyboard.press('Enter');await ready(page);
  assert.equal(await page.evaluate(()=>document.activeElement.dataset.portId),'plant/CAB-1/X1:1');
  assert.equal(await page.locator('#detail-title').textContent(),'plant/CAB-1/X1',
    'a contact follows its potential and opens the part it belongs to');
  const followed=await page.locator('#canvas').getAttribute('data-highlighted');
  assert.equal(followed,'2');
  for (const set of [['electrical'],['fluidic'],[],['electrical','fluidic']]) {
    await domains(page,...set);
    assert.deepEqual(await geometry(),placed,'domains never move or remove placed hardware');
    assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),followed);
    assert.equal(await page.locator('#canvas .pin-region[data-port-id="plant/CAB-1/V1:E"]').count(),Number(set.includes('electrical')));
    assert.equal(await page.locator('#canvas .pin-region[data-port-id="plant/CAB-1/V1:F"]').count(),Number(set.includes('fluidic')));
    if (!set.includes('electrical')) {
      assert.equal(await page.locator('#canvas .highlight').count(),0);
      assert.match(await page.locator('#view-notice').textContent(),/2 followed contacts are in a hidden domain/);
    }
    if (!set.length) assert.match(await page.locator('#view-notice').textContent(),/No connection domains selected/);
  }
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-placements.png')});
  await enter(page,'plant/CAB-1/X1');
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'component');
  assert.equal(await page.locator('#canvas .pin-region').count(),4);
  await view(page,'schematic');
  assert.equal(await page.locator('#canvas g[data-instance="plant/CAB-1/X1"]').count(),1);
  assert.equal(await page.locator('#canvas rect.socket[data-port-id]').count(),4);
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),followed);
  // A layout belongs to a sheet, so this board has the placement its sheet's
  // other instance has. Circuit edges still do not stand in for tracks.
  await view(page,'layout');await enter(page,'plant/CAB-1/PCB-1');
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'placements');
  assert.equal(await page.locator('#canvas [data-placed="plant/CAB-1/PCB-1/P1"]').count(),1);
  assert.equal(await page.locator('#canvas path.edge').count(),0,'circuit edges cannot stand in for board tracks');
  await enter(page,'plant/CAB-1/PCB-1/P1');
  const pad=page.locator('#canvas .pin-region[data-port-id="plant/CAB-1/PCB-1/P1:1"]');
  await pad.click();await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),'plant/CAB-1/PCB-1/P1');
  await view(page,'schematic');
  assert.equal(await page.locator('#canvas rect.socket[data-port-id="plant/CAB-1/PCB-1/P1:1"].highlight').count(),1);
  await view(page,'layout');await enter(page,'plant/CAB-1/FRAME');
  assert.equal(await page.locator('#canvas').getAttribute('data-availability'),'unavailable');
  await view(page,'schematic');
  assert.equal(await page.locator('#canvas g[data-instance="plant/CAB-1/FRAME"]').count(),1);
  await enter(page,'plant/EMPTY');await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-availability'),'ready');
  assert.match(await page.locator('#view-empty').textContent(),/contains no placements or routes/);
  assert.deepEqual(errors,[]);await page.close();
});

test('removed placement scopes use their previous contacts and never overlay them on a current layout',async()=>{
  const {page,errors}=await open('removed-placements');
  await view(page,'layout');await enter(page,'plant/CAB-1');
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'placements');
  await page.locator('#canvas .pin-region[data-port-id="plant/CAB-1/X1:1"]').click();await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-snapshot'),'previous');
  assert.equal(await page.locator('#canvas .pin-region.highlight').count(),2);
  await enter(page,'plant');
  assert.equal(await page.locator('#canvas').getAttribute('data-availability'),'ready');
  assert.equal(await page.locator('#canvas [data-placed]').count(),3);
  assert.equal(await page.locator('#canvas .highlight').count(),0);
  assert.match(await page.locator('#view-notice').textContent(),/another snapshot/);
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),'2');
  await enter(page,'plant/CAB-1');
  assert.equal(await page.locator('#canvas .pin-region.highlight').count(),2);
  assert.deepEqual(errors,[]);await page.close();
});

test('review examples distinguish completed placements, partial nested modules, and placed board components',async()=>{
  const {page,errors}=await open('complete-placements');
  await enter(page,'plant/CAB-1');await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-availability'),'ready');
  assert.equal(await page.locator('#canvas [data-placed]').count(),5);
  assert.doesNotMatch(await page.locator('#view-notice').textContent(),/No placement recorded/);
  assert.equal(await page.locator('#canvas [data-placed="plant/CAB-1/UNPLACED"]').count(),1);
  await enter(page,'plant/NESTED');
  assert.equal(await page.locator('#canvas').getAttribute('data-availability'),'partial');
  assert.doesNotMatch(await page.locator('#view-notice').textContent(),/No placement recorded/);
  await view(page,'validation');
  assert.match(await page.locator('.layout-coverage').textContent(),/No placement recorded for: plant\/NESTED\/BANK\/X2/);
  await view(page,'layout');
  assert.equal(await page.locator('#canvas [data-placed="plant/NESTED/BANK/X1"]').count(),1);
  assert.equal(await page.locator('#canvas [data-placed="plant/NESTED/BANK/X2"]').count(),0);
  await page.locator('#canvas .pin-region[data-port-id="plant/NESTED/BANK/X1:1"]').click();await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),'2');
  await enter(page,'plant/NESTED/BANK');
  assert.equal(await page.locator('#canvas').getAttribute('data-availability'),'unavailable');
  await view(page,'schematic');
  assert.equal(await page.locator('#canvas g[data-instance="plant/NESTED/BANK/X2"] rect.box.highlight').count(),1);
  await enter(page,'plant/PCB-PLACED');await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'placements');
  assert.doesNotMatch(await page.locator('#view-notice').textContent(),/board pads|Drawing coordinates/);
  assert.equal(await page.locator('#canvas [data-placed="plant/PCB-PLACED/P1"]').count(),1);
  await page.locator('#canvas .pin-region[data-port-id="plant/PCB-PLACED/P1:1"]').click();await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),'plant/PCB-PLACED/P1');
  assert.deepEqual(errors,[]);await page.close();
});

test('cabinet I/O example exposes every sourced library product and traces a terminal face to the field',async()=>{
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
    assert.equal(await page.locator('#detail-title').textContent(),instance.path);
    assert.match(await page.locator('#detail').innerText(),new RegExp(mpn));
    assert.equal(await page.locator('#detail .datasheet-link').count(),1);
  }
  const rtd=products.get('EL3204');
  await page.locator('#search').fill(rtd.path);
  await page.locator(`#results button[data-result-id="${rtd.path}"]`).click();await ready(page);
  await page.locator('#search').fill('');
  assert.equal(await page.locator('#preview-canvas .pin-region').count(),8);
  await page.locator('#preview-canvas .pin-region[data-contact="1"]').click();await ready(page);
  const circuit=graph.derived.nodes.find(node=>node.ports.includes(`${rtd.path}:1`));
  assert(circuit.ports.includes('plant/TT-101:1'),'the contact reaches the field probe through its wires and terminal block');
  assert.equal(Number(await page.locator('#canvas').getAttribute('data-highlighted')),circuit.ports.length);
  await page.screenshot({path:join(root,'out/viewer-cabinet-io-contact.png')});
  assert.deepEqual(errors,[]);await page.close();
});

// A supply interface typed with classes makes its nets say what they carry.
test('a net shows the class its type gave it',async()=>{
  const {page,errors}=await open('cabinet-io');
  await page.locator('#search').fill('supply.p');
  await page.locator('#results button[data-result-id="plant/net:supply.p"]').click();await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),'plant/net:supply.p');
  assert.match(await page.locator('#detail').innerText(),/Class\s+dc24v/);
  // The node runs through the fuse; its two sides are two potentials.
  await page.locator('#detail button[title^="node:"]').first().click();await ready(page);
  const text=await page.locator('#detail').innerText();
  // The sheet types both sides, so both carry dc24v, one each side.
  assert.match(text,/Potentials \(2\)/);
  assert.match(text,/supply\.p\s+dc24v/);
  assert.match(text,/\+24V-F\.1\s+dc24v/);
  assert.deepEqual(errors,[]);await page.close();
});

// A relay contact and a valve seat join only in a state: drawn as an open
// contact with what closes it written on it, never as part of a node.
test('a contact that joins only in a state is drawn open and says what closes it',async()=>{
  const {page,errors}=await open('relay');
  const relay=page.locator('#canvas g[data-instance="plant/K12"]');
  assert.equal(await relay.locator('.internal-connection.conditional').count(),2);
  // Each label's own text; its tooltip says the rest, in no node among it.
  const labels=(await relay.locator('.condition-label').allTextContents()).map(t=>t.match(/^when (not )?energised/)[0]).sort();
  assert.deepEqual(labels,['when energised','when not energised']);
  assert.match((await relay.locator('.condition-label').allTextContents()).join(' '),/In no node/);
  assert.equal(await page.locator('#legend-conditional').isHidden(),false);
  const valve=(await page.locator('#canvas g[data-instance="plant/HV-001"] text').allTextContents()).join(' ');
  assert.match(valve,/seat · when open/);assert.match(valve,/as built: not open/);
  // The inspector says what energising the coil does.
  await page.locator('#search').fill('K12');
  await page.locator('#results button[data-result-id="plant/K12"]').click();await ready(page);
  const detail=await page.locator('#detail').innerText();
  assert.match(detail,/Energising coil A1–A2/);
  assert.match(detail,/joins no · 11–14/);assert.match(detail,/breaks nc · 11–12/);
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
  await enter(page,'plant/CAB-IO');
  await page.locator(`#canvas rect.socket[data-port-id="plant/CAB-IO/X1.N5:1"]`).click();await ready(page);
  assert.match(await page.locator('#detail').innerText(),/X1\.N5\.1/);
  assert.doesNotMatch(await page.locator('#detail').innerText(),/%2E/);
  assert.deepEqual(errors,[]);await page.close();
});

test('explicit stand traces the named temperature circuit across assemblies',async()=>{
  const {page,errors}=await open('explicit');
  await enter(page,'plant/CAB-1');
  await page.locator('rect.socket[data-port-id="plant/CAB-1/A_RTD:1"]').click();
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.highlighted==='14');
  await enter(page,'plant/JB-1');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),'14');
  assert.deepEqual(errors,[]);
  await page.close();
});

// The focus is one mechanic asked of two kinds of object. Whichever way it was
// started, every sheet reads the same three roles: the subject, what it
// reaches, and the rest of the drawing standing back.
test('selecting hardware reads it, following a net traces it, and only the trace is highlighted',async()=>{
  const {page,errors}=await open('showcase');
  const canvas=()=>page.locator('#canvas');
  await enter(page,'plant/CAB-1');
  assert.equal(await canvas().getAttribute('data-following'),null);

  // Selecting hardware changes what the panel describes and nothing else. The
  // contact table is what it describes, and it leads.
  await page.locator('#instances button[data-instance="plant/CAB-1/K4"]').click();await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),'plant/CAB-1/K4');
  assert.equal(await canvas().getAttribute('data-following'),null,
    'choosing a component highlights nothing: the highlight is spent on traces');
  assert.equal(await canvas().getAttribute('data-highlighted'),'0');
  assert.equal(await page.locator('#canvas g[data-instance="plant/CAB-1/K4"] rect.box.selected').count(),1,
    'it carries the selection ground, which says nothing about connection');
  assert.equal(await page.locator('#canvas rect.box.highlight').count(),0);
  assert.equal(await page.locator('.tree-row.on-trace').count(),0);
  const first=page.locator('#detail .pin-table .net-row').first();
  assert(await page.locator('#detail .pin-table').count()>0,'the contact table is there to be read');
  assert(await page.locator('#detail .panel-aside').count()>0,'and the rest of the part folds behind it');

  // Following a contact from that table traces its potential everywhere.
  await first.locator('.net-select').click();await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),'plant/CAB-1/K4',
    'a followed contact is a way in, not a new subject');
  assert.equal(await canvas().getAttribute('data-following'),'true');
  assert(Number(await canvas().getAttribute('data-highlighted'))>0);
  assert.match(await page.locator('#highlight-summary').textContent(),
    /^Following \S+ · \d+ ports across \d+ objects$/);
  assert(await page.locator('#canvas rect.box.highlight').count()>0,
    'the hardware it runs through is marked');
  assert(await page.locator('#canvas > g:not(.on-trace)').count()>0,
    'and the rest of the sheet stands back rather than going away');
  assert(await page.locator('.tree-row.on-trace').count()>0,
    'the tree marks every branch the potential passes through');

  // The trace survives reading the parts it passes through: choosing
  // hardware is not a way of losing your place. (That it also crosses to
  // the Layout drawing is checked again when that drawing returns.)
  const following=await canvas().getAttribute('data-highlighted');
  await page.locator('#instances button[data-instance="plant/CAB-1/K7"]').click();await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),'plant/CAB-1/K7');
  assert.equal(await canvas().getAttribute('data-highlighted'),following,
    'reading a component never disturbs the potential being followed');
  await page.keyboard.press('Escape');await ready(page);
  assert.equal(await canvas().getAttribute('data-following'),null,'Escape puts the whole sheet back');
  assert.equal(await page.locator('.tree-row.on-trace').count(),0);
  assert.deepEqual(errors,[]);await page.close();
});

// A contact table is read while holding the harness, so it carries what the
// reader can see in their hand: the colour of the conductor on each contact.
test('the contact table names the insulation colour of what lands on each pin',async()=>{
  const {page,errors}=await open('harness');
  await enter(page,'plant/DATA-LINK');
  await page.locator('#instances button[data-instance="plant/DATA-LINK/X1"]').click();await ready(page);
  const swatches=page.locator('#detail .pin-table .net-row .wire-swatch');
  assert(await swatches.count()>0,'every contact on a conductor shows its colour');
  const labelled=await page.locator('#detail .pin-table .net-row td.net-cell')
    .evaluateAll(cells=>cells.map(cell=>cell.title));
  assert(labelled.some(title=>/^[A-Z]{2}(\/[A-Z]{2})*$/.test(title)),
    'and names it, so a colour nobody can distinguish is still readable');
  assert.deepEqual(errors,[]);await page.close();
});

test('offline assembly navigation, highlighting, and search',async()=>{
  const {page,errors}=await open('one');
  const requests=[];page.on('request',r=>requests.push(r.url()));
  assert(await page.locator('#canvas g[data-instance="plant/CAB-1"]').count());
  await enter(page,'plant/CAB-1');
  await page.locator('rect.socket[data-port-id="plant/CAB-1/A_RTD:1"]').click();
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.highlighted==='14');
  assert.match(await page.locator('#highlight-status').innerText(),/14 ports across \d+ objects/,
    'one click follows the whole potential, across the drawings it reaches');
  await page.locator('#breadcrumb button').first().click();await ready(page);
  const geometry=()=>page.evaluate(()=>Object.fromEntries([...document.querySelectorAll('#canvas g[data-instance]')]
    .map(g=>[g.dataset.instance,g.getAttribute('transform')+' '+g.querySelector('rect.box')?.getAttribute('height')])));
  const highlighted=await geometry();
  for(const id of ['plant/CAB-1','plant/W-FIELD-1'])
    assert.equal(await page.locator(`#canvas g[data-instance="${id}"] rect.box.highlight`).count(),1,
      `${id} carries part of the potential`);
  assert.equal(await page.locator('#canvas .badge').count(),0,'a highlight adds no labels to a box');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-root.png'),fullPage:true});
  await page.keyboard.press('Escape');await ready(page);
  assert.equal(await page.locator('#canvas rect.box.highlight').count(),0,'Escape clears the highlight');
  assert.deepEqual(await geometry(),highlighted,'highlighting never moves or resizes a box');
  await page.locator('#canvas g[data-instance="plant/W-FIELD-1"] rect.box').dblclick();
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.scope==='plant/W-FIELD-1');
  await page.locator('#search').fill('TT-101');
  await page.locator('#results button[data-result-id="plant/TT-101"]').click();await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),'plant/TT-101');
  await page.keyboard.press('Escape');
  await ready(page);
  assert.equal(await page.locator('#canvas .highlight').count(),0);
  await page.waitForTimeout(1200);
  assert.deepEqual(requests,[],'file previews must not fetch anything');assert.deepEqual(errors,[]);
  await page.screenshot({path:join(root,'out/viewer-acceptance.png'),fullPage:true});
  await page.close();
});

test('tree separates expansion, selection and opening while preserving branches and keyboard focus',async()=>{
  const {page,errors}=await open('one');
  const toggle=path=>page.locator(`#instances button[data-toggle="${path}"]`);
  const choose=path=>page.locator(`#instances button[data-instance="${path}"]`);
  const row=path=>page.locator(`#instances .tree-row[data-path="${path}"]`);
  await toggle('plant/W-FIELD-1').focus();
  await page.keyboard.press('Space');
  assert.equal(await toggle('plant/W-FIELD-1').getAttribute('aria-expanded'),'true');
  assert(await toggle('plant/W-FIELD-1').evaluate(el=>el===document.activeElement));
  assert.equal(await page.evaluate(()=>document.getElementById('canvas').dataset.scope),'plant');
  assert.equal(await page.locator('#detail-title').textContent(),'plant');
  await toggle('plant/W-FIELD-1/W1').click();
  await choose('plant/W-FIELD-1/W1').focus();
  await page.keyboard.press('Enter');await ready(page);
  assert.equal(await page.evaluate(()=>document.getElementById('canvas').dataset.scope),'plant/W-FIELD-1');
  assert.equal(await page.locator('#detail-title').textContent(),'plant/W-FIELD-1/W1');
  assert.equal(await row('plant/W-FIELD-1').getAttribute('aria-current'),'location');
  assert.match(await row('plant/W-FIELD-1/W1').getAttribute('class'),/selected/);
  assert(await choose('plant/W-FIELD-1/W1').evaluate(el=>el===document.activeElement));
  await page.keyboard.press('Tab');await page.keyboard.press('Enter');await ready(page);
  assert.equal(await page.evaluate(()=>document.getElementById('canvas').dataset.scope),'plant/W-FIELD-1/W1');
  await enter(page,'plant/CAB-1');
  assert.equal(await toggle('plant/W-FIELD-1/W1').getAttribute('aria-expanded'),'true');
  await toggle('plant/CAB-1').click();
  await page.locator('#canvas g[data-instance="plant/CAB-1/A_RTD"] rect.box').click();await ready(page);
  assert.equal(await toggle('plant/CAB-1').getAttribute('aria-expanded'),'true','canvas selection reveals its ancestors');
  await toggle('plant').click();
  assert.equal(await choose('plant/CAB-1/A_RTD').isVisible(),false);
  await page.locator('#canvas g[data-instance="plant/CAB-1/A_RTD"] rect.box').click();await ready(page);
  assert.equal(await choose('plant/CAB-1/A_RTD').isVisible(),true,'reselecting reveals a collapsed branch again');
  assert.equal(await toggle('plant/W-FIELD-1/W1').getAttribute('aria-expanded'),'true');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-tree-light.png')});
  await page.locator('#theme').selectOption('dark');
  await page.screenshot({path:join(root,'out/viewer-tree-dark.png')});
  assert.deepEqual(errors,[]);await page.close();
});

test('search shows parent context and reveals a result inside collapsed branches',async()=>{
  const {page,errors}=await open('one');
  await page.locator('#search').fill('W1');
  const result=page.locator('#results button[data-result-id="plant/W-FIELD-1/W1"]');
  assert.equal(await result.locator('.result-name').textContent(),'W1');
  assert.equal(await result.locator('.result-context').textContent(),'in plant/W-FIELD-1');
  await result.click();await ready(page);
  assert.equal(await page.evaluate(()=>document.getElementById('canvas').dataset.scope),'plant/W-FIELD-1');
  const selected=page.locator('#instances button[data-instance="plant/W-FIELD-1/W1"]');
  assert.equal(await selected.isVisible(),true);
  assert.equal(await selected.getAttribute('aria-pressed'),'true');
  assert.equal(await page.locator('#instances button[data-toggle="plant/W-FIELD-1/W1"]').getAttribute('aria-expanded'),'false','selecting a module does not expand or open it');
  const inViewport=await selected.evaluate(el=>{
    const row=el.getBoundingClientRect(),viewport=document.getElementById('tree-scroll').getBoundingClientRect();
    return row.top>=viewport.top && row.bottom<=viewport.bottom;
  });
  assert(inViewport,'search reveals the selected row within the tree viewport');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-tree-search.png')});
  await page.setViewportSize({width:720,height:900});
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  await result.click();await ready(page);
  assert(await selected.evaluate(el=>{
    const row=el.getBoundingClientRect(),viewport=document.getElementById('tree-scroll').getBoundingClientRect();
    return row.top>=viewport.top && row.bottom<=viewport.bottom;
  }),'a reveal stays correct with narrow-screen search results');
  assert.deepEqual(errors,[]);await page.close();
});

test('comparison shows added and removed instances, ports and edges with changes-only navigation',async()=>{
  for(const [name,state] of [['two','added'],['removed','removed']]) {
    const {page,errors}=await open(name);
    assert(await page.locator(`#canvas g[data-instance="plant/TT-102"] rect.${state}`).count());
    assert(await page.locator(`#canvas path.edge.${state}`).count());
    await page.locator('#changes-only').check();await ready(page);
    assert(await page.locator('#instances button[data-instance="plant/TT-102"]').count());
    assert.equal(await page.locator('#instances button[data-instance="plant/FRAME"]').count(),0);
    await enter(page,'plant/CAB-1');
    assert(await page.locator(`rect.socket[data-port-id="plant/CAB-1/A_RTD:3"].${state}`).count());
    await page.locator(`rect.socket[data-port-id="plant/CAB-1/A_RTD:3"].${state}`).click();await ready(page);
    // A removed contact is followed through the build that still has it.
    assert.match(await page.locator('#highlight-status').innerText(),
      new RegExp(`14 ports across \\d+ objects${state==='removed'?' \\(previous build\\)':''}`));
    await page.locator('#search').fill('FRAME');
    await page.locator('#results button[data-result-id="plant/FRAME"]').click();await ready(page);
    assert.equal(await page.locator('#changes-only').isChecked(),false,'search reveals a result hidden by the comparison filter');
    assert.equal(await page.locator('#instances button[data-instance="plant/FRAME"]').getAttribute('aria-pressed'),'true');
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
    await page.locator('#instances button[data-toggle="plant/CAB-1"]').click();
    fail=true;await page.waitForFunction(()=>document.getElementById('live').textContent.includes('paused'));
    assert.equal(await page.locator('#summary').textContent(),'plant');
    content=readFileSync(artifact('two','design.json'),'utf8');fail=false;
    await page.waitForFunction(()=>document.querySelector('rect.socket[data-port-id="plant/CAB-1/A_RTD:3"]'));await ready(page);
    assert.equal(await page.evaluate(()=>document.getElementById('canvas').dataset.scope),'plant/CAB-1');
    assert.equal(await page.locator('#instances button[data-toggle="plant/W-FIELD-1/W1"]').getAttribute('aria-expanded'),'true','live updates preserve unrelated expanded branches');
    assert.equal(await page.locator('#instances button[data-toggle="plant/CAB-1"]').getAttribute('aria-expanded'),'false','live updates preserve deliberately collapsed branches');
    assert(await page.locator('rect.socket[data-port-id="plant/CAB-1/A_RTD:3"]').count());
    const hostile=JSON.parse(content);const card=hostile.instances.find(i=>i.path==='plant/CAB-1/A_RTD');card.attributes={...card.attributes,tag:'<img src=x onerror="window.injected=1">'};content=JSON.stringify(hostile);
    await page.waitForTimeout(1300);
    await page.locator('#canvas g[data-instance="plant/CAB-1/A_RTD"] rect.box').click();
    await page.locator('#detail .panel-aside').filter({hasText:'Technical details'}).locator('summary').click();
    assert.match(await page.locator('#detail').textContent(),/<img src=x/);
    assert.equal(await page.evaluate(()=>window.injected),undefined);
    assert.equal(await page.locator('#detail img').count(),0);assert(hits>=3);assert.deepEqual(errors,[]);
  } finally {await page.close();await new Promise(resolve=>server.close(resolve));}
});

test('authored documentation reaches the inspector and documentation-only changes are explained',async()=>{
  const {page,errors}=await open('one');
  // Prose folds behind a disclosure so it never stands between the reader and
  // the contact table; opening it is what a reader does to read it.
  const openDocs=async()=>{
    const docs=page.locator('#detail .panel-aside').filter({hasText:'Documentation'}).first();
    if (await docs.count()) await docs.locator('summary').click();
  };
  const detail=()=>page.locator('#detail').innerText();
  await openDocs();
  assert.match(await detail(),/Reduced GN2 stand: process equipment/,'the root shows its module docstring');
  await page.locator('#instances button[data-instance="plant/FV-201"]').click();
  await openDocs();
  const valve=await detail();
  assert.match(valve,/Documentation/);
  assert.match(valve,/Normally closed solenoid valve, energize to open\./);
  assert.match(valve,/A1 and A2 are the 24 V coil/,'component doc= prose is shown in full');
  assert.equal(await page.locator('#detail .doc-text').count(),2,'blank lines separate paragraphs');
  assert(!(await page.evaluate(()=>document.getElementById('canvas').textContent)).includes('Normally closed solenoid valve'),'long prose stays off the canvas');
  await page.locator('#instances button[data-instance="plant/HV-001"]').click();
  const plain=await detail();
  assert(!plain.includes('Documentation'),'objects without documentation show no empty section');
  await enter(page,'plant/W-FIELD-1');
  await openDocs();
  assert.match(await detail(),/Field harness between the cabinet and the junction box/);
  await page.locator('#instances button[data-instance="plant/W-FIELD-1/X1"]').click();
  await openDocs();
  assert.match(await detail(),/One mating face and its back connections/,'a reused definition documents every instance');
  assert.deepEqual(errors,[]);
  // A documentation-only rebuild must not read as a connectivity change.
  const edited=join(temp,'edited');
  cpSync(join(root,'examples/stand-1-configurable'),edited,{recursive:true});
  writeFileSync(join(edited,'pathfinder.json'),JSON.stringify({libraries:{hardware:join(root,'libraries/hardware')}}));
  const plant=join(edited,'plant.star');
  writeFileSync(plant,readFileSync(plant,'utf8').replace('Reduced GN2 stand:','Rewritten GN2 stand:'));
  execFileSync(pf,['build',plant,'-o',join(temp,'docs'),'--against',artifact('one','design.json')],{encoding:'utf8'});
  const compared=await open('docs');
  assert.match(await compared.page.locator('#diff-summary').innerText(),/0 added · 0 removed · 1 changed records/,'rewording a docstring changes one record and no connections');
  await compared.page.locator('#detail .panel-aside').filter({hasText:'Documentation'}).first().locator('summary').click();
  const root_detail=await compared.page.locator('#detail').innerText();
  assert.match(root_detail,/Rewritten GN2 stand/);
  assert.match(root_detail,/Only the documentation changed\. Ports, nets, and connections are unchanged\./);
  await compared.page.locator('#instances button[data-instance="plant/FV-201"]').click();
  assert(!(await compared.page.locator('#detail').innerText()).includes('Only the documentation changed'),'unchanged objects say nothing about documentation');
  assert.deepEqual(compared.errors,[]);
});

test('drawings show individual conductors and a connection reports what it carries',async()=>{
  const {page,errors}=await open('one');
  const label=text=>page.locator('#canvas text.edge-label').filter({hasText:text}).first();
  const detail=()=>page.locator('#detail').innerText();
  // The overview keeps product-to-product wiring bundled.
  await label('8 connections').click();
  const bundle=await detail();
  assert.match(bundle,/Bundle · Electrical · 8 connections/);
  assert.equal(await page.locator('.interface-type p').textContent(),'Field');
  assert.equal(await page.locator('#detail .conductor-name').count(),8);
  await enter(page,'plant/W-FIELD-1');
  assert.equal(await page.locator('#canvas g[data-edge-id]').count(),16,'leads in and the cores out to the leads are all drawn');
  assert.equal(await page.locator('#canvas text.edge-label').count(),8,'parent net tags replace repeated labels on the leads');
  assert.equal(await page.locator('#canvas g[data-instance="plant/W-FIELD-1/X1"] rect.socket').count(),16);
  await label('W1 · A.rtd1_p').click();
  const core=await detail();
  assert.match(core,/Cable · Electrical · 1 conductor/);
  assert.match(core,/A cable: a module with one component per conductor/,'the carrier brings its documentation');
  assert.match(core,/From:.*X1/s);
  assert.match(core,/rtd1_p/);
  assert.match(await page.locator('#detail .conductor-meta').first().innerText(),/0\.5 mm2 · 18000 mm · core/);
  // Following a connection follows its whole potential, and Escape clears it.
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.highlighted==='14');
  assert.match(await page.locator('#highlight-status').innerText(),/14 ports across \d+ objects/);
  const strokes=await page.evaluate(()=>{
    const all=[...document.querySelectorAll('#canvas path.edge.electrical')], read=el=>{
      const style=getComputedStyle(el); return {stroke:style.stroke,width:style.strokeWidth};
    };
    return {followed:read(all.find(e=>e.classList.contains('highlight'))),
      plain:read(all.find(e=>!e.classList.contains('highlight')))};
  });
  // A followed potential keeps its own ink; the rest of the sheet stands back.
  assert.equal(strokes.followed.stroke,strokes.plain.stroke,'a followed potential keeps its colour');
  assert(await page.evaluate(()=>[...document.querySelectorAll('#canvas > g:not(.on-trace):not(defs)')]
    .some(g=>Number(getComputedStyle(g).opacity)<1)),'everything off the trace is faded');
  assert.equal(await page.locator('#canvas path.edge.selected').count(),1);
  await page.keyboard.press('Escape');
  await page.waitForFunction(()=>document.getElementById('highlight-status').hidden);
  await ready(page);
  assert.equal(await page.evaluate(()=>document.getElementById('canvas').dataset.highlighted),'0');
  assert.equal(await page.locator('#canvas path.edge.selected').count(),0,'Escape releases the followed connection too');
  assert.equal(await page.locator('#detail-title').textContent(),'plant/W-FIELD-1','and returns the inspector to the open drawing');
  // A cable is a module of cores: its connection names the carrier and offers
  // the drawing of what is inside it.
  await label('W1 · A.rtd1_p').click();await ready(page);
  assert.equal(await page.getByRole('button',{name:'Open connection drawing'}).count(),1);
  assert.match(await detail(),/Carried by W1/);
  // Terminals keep two named connections at one potential.
  await enter(page,'plant/CAB-1');
  const wires=await page.locator('#canvas text.edge-label').allTextContents();
  assert(wires.includes('back.rtd1_p')&&wires.includes('card.rtd1_p'),`${wires}`);
  assert(!wires.some(text=>/Field/.test(text)),'interface names never label a single wire');
  await label('card.rtd1_p').click();
  assert.match(await detail(),/Connection · Electrical · 1 conductor/);
  assert.match(await detail(),/From:.*X1/s);
  assert.deepEqual(errors,[]);
});

test('mixed components group independent symbols and keep pure domain drawings clean',async()=>{
  const {page,errors}=await open('one');
  const valve=()=>page.locator('#canvas g[data-instance="plant/FV-201"]');
  assert.equal(await valve().locator('[data-symbol-part]').count(),2);
  assert.equal(await valve().locator('.symbol-group').count(),1);
  assert.equal(await valve().locator('rect.socket[data-port-id]').count(),4);
  await valve().locator('.box').click(); await ready(page);
  assert.doesNotMatch(await page.locator('#detail').innerText(),/Independent domain drawings/);
  for (const theme of ['light','dark']) {
    await page.selectOption('#theme',theme);
    await valve().scrollIntoViewIfNeeded();
    await valve().screenshot({path:join(root,`out/viewer-symbol-group-${theme}.png`)});
  }
  await valve().locator('rect.socket[data-port-id="plant/FV-201:A1"]').click(); await ready(page);
  assert.equal(await valve().locator('[data-symbol-part="electrical"].highlight').count(),1);
  assert.equal(await valve().locator('[data-symbol-part="fluidic"].highlight').count(),0);
  assert.match(await page.locator('#highlight-status').innerText(),/ports/);
  await page.keyboard.press('Escape'); await ready(page);
  await valve().locator('.box').click(); await ready(page);
  for (const [lens,name,ports] of [['fluidic','pf.valve',['a','b']],['electrical','pf.coil',['A1','A2']]]) {
    await domains(page,lens);
    assert.equal(await valve().getAttribute('data-symbol'),name);
    assert.equal(await valve().locator('[data-symbol-part],.symbol-group').count(),0);
    assert.deepEqual((await valve().locator('rect.socket').evaluateAll(nodes=>nodes.map(n=>n.dataset.portId.split(':').at(-1)))).sort(),ports);
    assert.equal(await page.locator('#detail-title').textContent(),'plant/FV-201');
    assert.doesNotMatch(await page.locator('#detail').innerText(),/Drawn as/);
    assert(!(await page.locator('#detail').innerText()).includes('Independent domain drawings'));
    await page.selectOption('#theme','light');
    await valve().scrollIntoViewIfNeeded();
    await valve().screenshot({path:join(root,`out/viewer-symbol-${lens}.png`)});
    await page.locator('#fit').click();
    await page.screenshot({path:join(root,`out/viewer-symbol-sheet-${lens}.png`)});
  }
  await domains(page,'electrical','fluidic');
  assert.equal(await valve().locator('[data-symbol-part]').count(),2);
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-symbol-overview.png')});
  assert.deepEqual(errors,[]); await page.close();
});

test('parent net tags highlight independently, and cable conductors stay visible',async()=>{
  const {page,errors}=await open('one');
  await enter(page,'plant/JB-1');
  assert.equal(await page.locator('#canvas [data-instance^="@boundary:"] rect').count(),0,'parent connections have no hardware frame');
  const associations=await page.locator('#canvas g[data-edge-id] path.edge').evaluateAll(paths=>paths.map(path=>{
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
  const parent=page.locator('#canvas g[data-instance="@boundary:do"] .parent-net').first();
  await parent.click();await ready(page);
  assert.equal(await parent.getAttribute('class').then(value=>value.includes('highlight')),true);
  assert.equal(await page.locator('#canvas .box.selected').count(),0,'a parent net is not an instance selection');
  await page.locator('#canvas rect.socket[aria-label="plant/JB-1/X2 b.rtd1_p"]').click();await ready(page);
  assert.equal(await page.locator('#canvas g[data-instance="@boundary:rtd"] .parent-net.highlight').count(),1);
  assert.equal(await page.locator('#canvas g[data-instance="@boundary:do"] .parent-net.highlight').count(),0,
    'a potential reaches the boundaries it belongs to and no others');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-parent-nets-light.png')});
  await page.selectOption('#theme','dark');
  await page.screenshot({path:join(root,'out/viewer-parent-nets-dark.png')});
  await page.selectOption('#theme','light');
  await domains(page,'fluidic');
  assert.equal(await page.locator('#canvas g[data-instance="@boundary:rtd"]').count(),0);
  // The domain set now follows the reader rather than the scope, so the cable
  // below is read with the domain that carries it turned back on.
  await domains(page,'electrical','fluidic');
  await page.keyboard.press('Escape');await ready(page);
  await page.locator('#search').fill('plant/W101');
  await page.locator('#results button[data-result-id="plant/W101"]').click();await ready(page);
  // A cable is a module of cores; opened on its own, each core is drawn as a
  // part whose own net joins its two ends.
  await enter(page,'plant/W101');
  const wire=page.locator('#canvas .internal-connection').first();
  assert.equal(await page.locator('#canvas .internal-connection').count(),2);
  await page.locator('#canvas g[data-instance="plant/W101/1"]').scrollIntoViewIfNeeded();
  const point=await wire.evaluate(path=>{
    const p=path.getPointAtLength(path.getTotalLength()/2).matrixTransform(path.getScreenCTM());
    return {x:p.x,y:p.y};
  });
  await page.mouse.click(point.x,point.y);await ready(page);
  assert.equal(await page.locator('#canvas .internal-connection.highlight').count(),1);
  await page.keyboard.press('Escape');await ready(page);
  await page.locator('#search').fill('plant/W-FIELD-1/X1');
  await page.locator('#results button[data-result-id="plant/W-FIELD-1/X1"]').click();await ready(page);
  const connector=page.locator('#canvas g[data-instance="plant/W-FIELD-1/X1"]');
  await connector.locator('.node-title.caption').click();await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),'plant/W-FIELD-1/X1');
  await connector.locator('rect.socket').first().click();await ready(page);
  assert.equal(await connector.locator('.symbol.highlight').count(),0,'one contact does not recolor unrelated connector rows');
  assert.equal(await connector.locator('rect.socket.highlight').count(),2);
  assert.equal(await connector.locator('rect.box.highlight').count(),0,
    'a connector shows the contacts on the potential, not a recoloured box');
  // Keyboard focus must not outline a wire's bounding box: that rectangle
  // encloses every unrelated component the wire happens to cross.
  await page.keyboard.press('Tab');
  const focused=await page.evaluate(()=>{
    document.querySelector('#canvas g[data-edge-id] path.edge-hit').focus();
    const style=getComputedStyle(document.activeElement);
    return {visible:document.activeElement.matches(':focus-visible'),outline:style.outlineStyle,
      stroke:style.stroke,opacity:style.strokeOpacity};
  });
  assert.equal(focused.visible,true,'a connection is reachable by keyboard');
  assert.equal(focused.outline,'none','no bounding-box ring');
  // Nor the browser's own default ring, which some draw on a plain :focus.
  const clicked=await page.evaluate(()=>{
    document.getElementById('search').click();
    document.querySelector('#canvas g[data-edge-id] path.edge-hit').focus();
    return getComputedStyle(document.activeElement).outlineStyle;
  });
  assert.equal(clicked,'none','no ring on a wire focused by pointer either');
  assert.notEqual(focused.stroke,'rgba(0, 0, 0, 0)','focus is shown along the wire itself');
  // A box is shown as focused too, but by a stroke rather than by an outline:
  // an outline is measured in pixels and then drawn through the drawing's own
  // transform, so its width follows the scale instead of the reader.
  const boxRing=await page.evaluate(()=>{
    document.querySelector('#canvas rect.box').focus();
    const style=getComputedStyle(document.activeElement);
    return {outline:style.outlineStyle,stroke:style.stroke,width:style.strokeWidth,effect:style.vectorEffect};
  });
  assert.equal(boxRing.outline,'none','no bounding-box ring in a drawing');
  assert.equal(boxRing.effect,'non-scaling-stroke','a focus ring keeps its width at any scale');
  assert.notEqual(boxRing.stroke,'rgba(0, 0, 0, 0)','a focused box is still marked');
  for(const theme of ['light','dark']) {
    await page.selectOption('#theme',theme);
    await connector.screenshot({path:join(root,`out/viewer-reviewed-connector-${theme}.png`)});
  }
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
  const selection=await page.locator('#detail-title').textContent();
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
  assert.equal(await page.locator('#detail-title').textContent(),selection,'panning never changes the selection');
  const held2=await scroll();
  await page.mouse.move(pointer.x,pointer.y);
  await page.mouse.down();
  await page.mouse.move(pointer.x-90,pointer.y-40,{steps:6});
  await page.mouse.up();
  assert.deepEqual(await scroll(),held2,'the left button never pans');
  await node.click();await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),'plant/CAB-1','the left button selects');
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
  const scopes=['plant','plant/CAB-1','plant/CAB-1/X10','plant/CAB-1/X1','plant/W-FIELD-1','plant/W-FIELD-1/W1'];
  for(const scope of scopes) {
    if(scope!=='plant') {
      await page.locator('#search').fill(scope);
      await page.locator(`#results button[data-result-id="${scope}"]`).click();await ready(page);
      await enter(page,scope);
    }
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
    if(scope==='plant') {
      const tank=page.locator('#canvas g[data-instance="plant/TK-100"]');
      assert.equal(await tank.locator('rect.socket.fluidic').count(),11);
      await tank.screenshot({path:join(root,'out/viewer-reviewed-tank-eight.png')});
    }
    const detached=await page.evaluate(()=>{
      const canvas=document.getElementById('canvas');
      // A contact is the row or anchor square its wire lands on.
      const contacts=[...canvas.querySelectorAll('.socket')].map(rect=>{
        const box=rect.getBBox(), m=rect.getCTM();
        const corners=[[box.x,box.y],[box.x+box.width,box.y+box.height]].map(([x,y])=>new DOMPoint(x,y).matrixTransform(m));
        return {x0:Math.min(...corners.map(p=>p.x)),x1:Math.max(...corners.map(p=>p.x)),y0:Math.min(...corners.map(p=>p.y)),y1:Math.max(...corners.map(p=>p.y))};
      });
      const reaches=end=>contacts.some(c=>end.x>=c.x0-7&&end.x<=c.x1+7&&end.y>=c.y0-7&&end.y<=c.y1+7);
      return [...canvas.querySelectorAll('path.edge')].filter(path=>!path.closest('.crossing-marks')).flatMap(path=>{
        const ends=[path.getPointAtLength(0),path.getPointAtLength(path.getTotalLength())].map(p=>p.matrixTransform(path.getCTM()));
        return ends.filter(end=>!reaches(end)).map(()=>path.getAttribute('d'));
      });
    });
    assert.deepEqual(detached,[],`${scope}: drawn connections must reach actual contacts`);
    assert.equal(await page.evaluate(()=>document.getElementById('layout-status').textContent),'',
      `${scope}: a finished drawing reports nothing`);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('allocated cabinet contacts show physical pins and connection details link to them',async()=>{
  const {page,errors}=await open('one');
  await enter(page,'plant/CAB-1');
  const strip=page.locator('#canvas g[data-instance="plant/CAB-1/X1"]');
  assert((await strip.locator('.socket-label').allTextContents()).includes('3:a'));
  const connector=page.locator('#canvas g[data-instance="plant/CAB-1/X10"]');
  assert((await connector.locator('.socket-label').allTextContents()).includes('back.3'));
  await strip.screenshot({path:join(root,'out/viewer-allocated-strip.png')});
  await page.locator('#canvas g[data-edge-id]').filter({has:page.locator('text.edge-label').filter({hasText:/^back\.fill_out$/})}).locator('text.edge-label').last().click();
  const table=page.locator('#detail .pin-table');
  assert.equal(await table.locator('tr[data-port-id]').count(),2);
  assert.equal(await table.locator('tr[data-port-id="plant/CAB-1/X1/3:a"]').count(),1);
  assert.equal(await table.locator('tr[data-port-id="plant/CAB-1/X10:back.3"]').count(),1);
  assert.match(await table.innerText(),/back.fill_out/);
  assert(!(await strip.locator('.socket-label').allTextContents()).some(label=>label.includes('fill_out')));
  await strip.locator('rect.box').click();await ready(page);
  assert.equal(await page.locator('#detail .pin-table tr[data-port-id]').count(),16,'a strip lists all descendant pins');
  assert.deepEqual(await page.locator('#detail .pin-group').allTextContents(),['1','2','3','4','5','6','7','8'],'each component appears once with its local name');
  const row=page.locator('#detail tr[data-port-id="plant/CAB-1/X1/3:a"]');
  assert.match(await row.innerText(),/back.fill_out/);
  await row.locator('td').first().locator('button').click();await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),'plant/CAB-1/X1','selecting a row keeps component details open');
  assert.equal(await row.locator('.net-select').getAttribute('aria-pressed'),'true');
  assert(await page.locator('#canvas .edge.highlight').count());
  await page.keyboard.press('Escape');await ready(page);
  assert.equal(await row.locator('.net-select').getAttribute('aria-pressed'),'false');
  await row.locator('td').last().click({position:{x:2,y:2}});await ready(page);
  assert.equal(await row.locator('.net-select').getAttribute('aria-pressed'),'true','cell space selects the net');
  await page.screenshot({path:join(root,'out/viewer-net-selection-light.png')});
  await page.locator('#theme').selectOption('dark');
  await page.screenshot({path:join(root,'out/viewer-net-selection-dark.png')});
  await page.locator('#theme').selectOption('light');
  await row.locator('.net-select').focus();await page.keyboard.press('Space');await ready(page);
  assert(await row.locator('.net-select').evaluate(el=>el===document.activeElement),'highlighting preserves table focus');
  // A row follows; it never changes the subject. The trace reports the net it
  // is on, and that name is the one way into the net's own record.
  const net = await row.getAttribute('data-net-id');
  assert.equal(await page.locator('#detail-title').textContent(),'plant/CAB-1/X1',
    'following from a row leaves the component being read open');
  await page.locator('#highlight-summary .net-link').click();await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),net,'the followed net opens its details');
  await enter(page,'plant/CAB-1/X1');
  const terminal=page.locator('#canvas g[data-instance="plant/CAB-1/X1/3"]');
  assert(!(await terminal.locator('text').allTextContents()).includes('fill_out'),'circuit names do not repeat in symbol captions');
  await page.screenshot({path:join(root,'out/viewer-pin-table.png')});
  await terminal.locator('.node-title').click();await ready(page);
  assert.equal(await page.locator('#detail .pin-group').count(),0,'a selected component needs no repeated heading');
  assert.deepEqual(await page.locator('#detail .pin-table thead th').allTextContents(),['Pin','Net']);
  assert.equal(await page.locator('#detail .pin-table tr[data-port-id]').count(),2);
  assert.deepEqual(errors,[]);await page.close();
});

test('crossings are plain lines and interaction help is tucked away',async()=>{
  const {page,errors}=await open('harness');
  await enter(page,'plant/SPLIT-HARNESS');
  // Only a dot says two wires connect, so a crossing without one is left as
  // two plain lines: no jump over it, and no clearance cut out of either.
  assert.equal(await page.locator('#canvas .wire-jump, #canvas mask').count(),0);
  await page.screenshot({path:join(root,'out/viewer-crossings-light.png')});
  await page.locator('#theme').selectOption('dark');
  await page.screenshot({path:join(root,'out/viewer-crossings-dark.png')});
  await page.locator('#instances button[data-instance="plant/SPLIT-HARNESS/X3"]').click();await ready(page);
  assert.equal(await page.locator('#detail > .link').filter({hasText:/^Parent:/}).count(),0);
  assert.equal(await page.locator('#detail h3').filter({hasText:/^Route$/}).count(),0);
  assert.equal(await page.locator('.help-content').isVisible(),false);
  await page.locator('.viewer-help summary').click();
  assert.equal(await page.locator('.help-content').isVisible(),true);
  assert.match(await page.locator('.help-content').innerText(),/follow its potential/);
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
  await box.scrollIntoViewIfNeeded();
  await box.locator('rect.socket[aria-label="plant/JB-1 vent.out"]').click();await ready(page);
  assert.equal(await page.locator('#canvas .jump-clearance, #canvas mask').count(),0,'nothing is cut out of a neighbouring wire');
  await page.screenshot({path:join(root,'out/viewer-field-crossings-light.png')});
  await page.selectOption('#theme','dark');
  await page.screenshot({path:join(root,'out/viewer-field-crossings-dark.png')});
  assert.deepEqual(errors,[]);await page.close();
});

test('an authored shared net paints filled dots where its routes branch',async()=>{
  const {page,errors}=await open('junction');
  const dot=page.locator('#canvas .junction-dot').first();
  assert(await dot.count(),'shared net branches have junction dots');
  assert.notEqual(await dot.evaluate(el=>getComputedStyle(el).fill),'none');
  await page.screenshot({path:join(root,'out/viewer-junctions.png')});
  await dot.click();await ready(page);
  assert(await page.locator('#canvas .junction-dot.highlight').count());
  assert.deepEqual(errors,[]);await page.close();
});


test('shared cable details show datasheet, declared length, pairs, and shield construction',async()=>{
  const {page,errors}=await open('harness');
  await enter(page,'plant/DATA-LINK');
  const cable=page.locator('#canvas g[data-instance="plant/DATA-LINK/W1"]');
  await cable.locator('rect.box').click({position:{x:12,y:12}});await ready(page);
  const details=await page.locator('#detail').innerText();
  assert.match(details,/Belden/);
  assert.match(details,/9842/);
  assert.match(details,/2500 mm/);
  assert.match(details,/Twisted pairs/);
  assert.match(details,/P1/);
  assert.match(details,/foil \+ braid.*drain D/);
  assert.equal(await page.getByRole('link',{name:'Datasheet'}).getAttribute('href'),'https://catalog.belden.com/techdata/EN/9842_techdata.pdf');
  await page.screenshot({path:join(root,'out/viewer-harness-spec.png')});
  assert.deepEqual(errors,[]);await page.close();
});

test('Validation owns check results and keeps component details focused on the component',async()=>{
  // This one reads a build as `pf build` wrote it. The sheet states three
  // requirements. Two are verified from the design; nothing computes a
  // voltage drop, so the third is open: a requirement nobody verified is
  // never shown as met. Beside them is what
  // the cabinet's layout concluded: thirteen wires long enough, one rail
  // within its length, and one whose end cap states no width. And each of
  // the eight field-cable cores lands on a terminal whose landing table
  // asks how an end is finished, which nothing says: eight open terminations.
  const {page,errors}=await open('cabinet-io');
  const detail=()=>page.locator('#detail').innerText();
  assert.doesNotMatch(await detail(),/Checks:/,'component details leave validation to its dedicated view');
  await view(page,'validation');
  assert.equal(await page.locator('.inspector').isHidden(),true);
  assert.equal(await page.locator('.workspace').evaluate(node=>node.classList.contains('validation-focus')),true);
  assert.equal(await page.locator('.validation-counts').getAttribute('aria-label'),
    '0 failed · 10 insufficient · 38 passed · 57 not applicable');
  assert.equal(await page.locator('.validation-summary').getAttribute('data-verdict'),'insufficient');
  assert.deepEqual(await page.locator('[data-finding-row]').filter({hasText:'no check engine'}).locator('.validation-outcome').allTextContents(),
    ['Insufficient information']);
  const text=await page.locator('#report').innerText();
  assert.match(text,/plant states "voltage-drop", and no check engine present implements it/);
  assert.match(text,/every subject is at most 5000 mm/);
  assert.match(text,/no two subjects are connected/);
  assert.match(text,/plant\/W101\/1:b lands on plant\/CAB-IO\/X1\.1:1 and nothing says how it is finished/);
  // A finding expands in the report, where its links reach the hardware it is about.
  await page.locator('[data-finding-row]').filter({hasText:'voltage-drop'}).locator('button').click();await ready(page);
  assert.equal(await page.locator('.validation-detail-row').count(),1);
  await page.locator('#report .finding.insufficient [data-locate-subject="plant/W103"]').click();await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),'plant/W103');
  assert.doesNotMatch(await detail(),/Checks:/);
  // Inside the cabinet nothing was stated, and its wires were derived. What
  // is there is each wire held to the point it lands on, and the one thing
  // the layout could not conclude keeps it open.
  await enter(page,'plant/CAB-IO');
  await view(page,'validation');
  assert.equal(await page.locator('.validation-summary').getAttribute('data-verdict'),'insufficient');
  const inside=await page.locator('#report').innerText();
  assert.match(inside,/pin 2: the terminated conductor is within the contact's accepted size and insulation diameter/);
  assert.match(inside,/K7 states no height, so whether everything fits the panel without overlapping is not known/);
  assert.doesNotMatch(inside,/no check engine/);
  assert.deepEqual(errors,[]);await page.close();
});

test('one contact is the same contact in the mating face, the wire entry, and the schematic',async()=>{
  const {page,errors}=await open('harness');
  await enter(page,'plant/DATA-LINK');
  const preview=page.locator('#preview');
  assert.equal(await preview.isVisible(),false,'a module has no face of its own');
  // Following a potential in the schematic reaches the physical face.
  await page.locator('#canvas rect.socket[data-port-id="plant/DATA-LINK/X1:3"]').click();await ready(page);
  assert.equal(await preview.isVisible(),true);
  assert.deepEqual(await page.locator('.view-choice').allTextContents(),['Mating face','Wire entry']);
  const region=id=>page.locator(`#preview-canvas .pin-region[data-contact="${id}"]`);
  assert.equal(await region('3').getAttribute('class'),'pin-region electrical highlight ');
  assert.equal(await region('1').getAttribute('class'),'pin-region electrical  ');
  const at=async id=>Number(await region(id).getAttribute('cx'));
  const mating=await at('3');
  await page.locator('.view-choice',{hasText:'Wire entry'}).click();
  // The other side of one part: the shape moves, the contact does not.
  assert.notEqual(await at('3'),mating);
  assert.equal(await region('3').getAttribute('class'),'pin-region electrical highlight ');
  // Clicking the face does what clicking the schematic pin does.
  await page.locator('#canvas rect.socket[data-port-id="plant/DATA-LINK/X1:1"]').click();await ready(page);
  assert.equal(await region('3').getAttribute('class'),'pin-region electrical  ');
  await region('3').click();await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),'plant/DATA-LINK/X1',
    'a contact on a face is the contact on the sheet: both follow, and both keep the part open');
  assert.equal(await region('3').getAttribute('class'),'pin-region electrical highlight ');
  // The reader keeps the face they chose while moving around one component.
  assert.equal(await page.locator('.view-choice[aria-pressed=true]').textContent(),'Wire entry');
  const note=await page.locator('#preview-note').textContent();
  assert.match(note,/10\.6 × 10\.6 mm/);
  assert.match(note,/4 of 4 contacts shown/);
  assert.match(note,/not a manufacturer drawing/);
  // A face is drawn in millimetres and shown a few hundred pixels wide, so a
  // mark stated in pixels and drawn through that transform arrives tens of
  // pixels thick. Whatever marks the focused contact stays thin beside it.
  await page.keyboard.press('Tab');
  const ring=await page.evaluate(()=>{
    const contact=document.querySelector('#preview-canvas .pin-region[data-contact="3"]');
    contact.focus();
    const style=getComputedStyle(contact),canvas=document.getElementById('preview-canvas');
    const scale=canvas.getBoundingClientRect().width/canvas.viewBox.baseVal.width;
    return {visible:contact.matches(':focus-visible'),across:contact.getBoundingClientRect().width,
      outline:style.outlineStyle==='none' ? 0 : parseFloat(style.outlineWidth)*scale,
      stroke:parseFloat(style.strokeWidth)*(style.vectorEffect==='non-scaling-stroke' ? 1 : scale)};
  });
  assert.equal(ring.visible,true,'a contact is reachable by keyboard');
  assert.equal(ring.outline,0,'no ring measured in pixels and then scaled with the drawing');
  assert(ring.stroke>0 && ring.stroke<ring.across/4,
    `a focused contact is marked, not swallowed: ${ring.stroke} px on a ${ring.across} px contact`);
  // Selecting redraws the face, and the reader is put back where they stood.
  await page.keyboard.press('Enter');await ready(page);
  assert.equal(await page.evaluate(()=>document.activeElement.dataset.contact),'3');
  assert.deepEqual(errors,[]);await page.close();
});

test('a cable with no stated construction paints a named scheme and credits it',async()=>{
  const {page,errors}=await open('harness');
  await enter(page,'plant/SCHEME-CABLE');
  await domains(page,'electrical');
  // Both the solid rows and the scheme's first two striped rows reach the drawing.
  for(const code of ['WH','VT','GY/PK','RD/BU'])
    assert(await page.locator(`#canvas [data-wire-colour="${code}"]`).count()>0,code);
  // The cable is a module of cores, and the construction is the cable's own.
  await page.locator('#instances button[data-instance="plant/SCHEME-CABLE/W1"]').click();await ready(page);
  const details=await page.locator('#detail').innerText();
  assert.match(details,/Core colours/);
  assert.match(details,/DIN 47100/);
  assert.deepEqual(errors,[]);await page.close();
});

test('a connection with no authored conductor stays a quiet hairline, not a second kind of wire',async()=>{
  const {page,errors}=await open('one');
  await enter(page,'plant/CAB-1');
  await domains(page,'electrical');
  assert.equal(await page.locator('#legend-logical').isVisible(),true);
  const links=page.locator('#canvas path.edge.logical-link');
  assert(await links.count()>0);
  // The hairline is the whole drawing of that connection: no casing to imply
  // insulation, and no colour swatch to imply a conductor nobody authored.
  const groups=await links.evaluateAll(paths=>paths.map(path=>{
    const group=path.closest('g[data-edge-id]');
    const style=getComputedStyle(path);
    const hairline=parseFloat(getComputedStyle(document.getElementById('canvas')).getPropertyValue('--hairline'))||1;
    return {paint:group.querySelectorAll('.wire-paint').length,width:style.strokeWidth,dash:style.strokeDasharray,hairline};
  }));
  assert(groups.every(g=>g.paint===0),'a net connection draws no conductor');
  // Thin is a hairline: the sheet opens fitted, where the floor of one screen
  // pixel can be wider than the flat width.
  assert(groups.every(g=>parseFloat(g.width)<=Math.max(1.5,g.hairline)+.01&&g.dash!=='none'),'a net connection stays a thin dotted line');
  assert.match(await links.first().locator('title').textContent(),/no conductor authored/);
  await page.locator('rect.socket[data-port-id="plant/CAB-1/A_RTD:1"]').click();await ready(page);
  assert(await page.locator('#canvas path.edge.logical-link.highlight').count()>0,'a followed potential still reads through');
  // Wire colour belongs to the electrical domain rather than to one drawing,
  // so the combined view keeps both the conductors and this hairline.
  await domains(page,'electrical','fluidic');
  assert(await page.locator('#canvas path.edge.logical-link').count()>0,
    'the combined view still distinguishes a connection nobody wired');
  assert.equal(await page.locator('#legend-logical').isVisible(),true);
  await domains(page,'fluidic');
  assert.equal(await page.locator('#canvas path.edge.logical-link').count(),0,
    'with electrical off there are no electrical connections to draw');
  assert.equal(await page.locator('#legend-logical').isVisible(),false);
  assert.deepEqual(errors,[]);await page.close();
});

test('electrical wires paint physical colours on their own and the domain colour beside fluidic',async()=>{
  const {page,errors}=await open('harness');
  await enter(page,'plant/DATA-LINK');
  await domains(page,'electrical');
  const stripes=page.locator('#canvas [data-wire-colour="WH/BU"]');
  assert(await stripes.count()>0);
  assert(await page.locator('#canvas [data-wire-colour="BU/WH"]').count()>0);
  assert.equal(await stripes.first().locator('.wire-stripe').count(),1);
  // One plain line per conductor: no casing drawn around the insulation colour.
  assert.equal(await page.locator('#canvas .wire-casing').count(),0);
  const read=()=>stripes.first().locator('.wire-paint').evaluateAll(paths=>paths.map(p=>getComputedStyle(p).stroke));
  // Insulation is shaded per theme so it holds against the sheet: white
  // cannot show on cream, and blue lifts on charcoal.
  assert.deepEqual(await read(),['rgb(169, 161, 138)','rgb(36, 105, 216)']);
  await page.locator('#theme').selectOption('dark');
  assert.deepEqual(await read(),['rgb(255, 255, 255)','rgb(63, 127, 230)']);
  await page.screenshot({path:join(root,'out/viewer-wire-colours-dark.png')});
  await page.locator('#theme').selectOption('light');
  await page.screenshot({path:join(root,'out/viewer-wire-colours-light.png')});
  // Following a potential never repaints a conductor: its insulation colour
  // and its stripe are what a reader matches against the cable in their hand.
  await page.locator('#canvas g[data-instance="plant/DATA-LINK/X1"] rect.socket').first().click();await ready(page);
  const followed=page.locator('#canvas path.wire-paint.edge.highlight');
  assert(await followed.count()>0);
  const followedInk=await followed.first().evaluate(path=>{
    const probe=document.createElementNS('http://www.w3.org/2000/svg','path');
    probe.style.stroke=getComputedStyle(path).getPropertyValue('--wire');
    path.parentNode.appendChild(probe);const own=getComputedStyle(probe).stroke;probe.remove();
    return {drawn:getComputedStyle(path).stroke,own};
  });
  assert.equal(followedInk.drawn,followedInk.own,'a followed conductor is drawn in its own insulation colour');
  await page.keyboard.press('Escape');await ready(page);
  // Beside fluidic lines the domain is the distinction, so every conductor is the electrical colour.
  await domains(page,'electrical','fluidic');
  assert.equal(await page.locator('#canvas .wire-paint').count(),0,'the combined view paints no insulation colours');
  const electrical=await page.evaluate(()=>getComputedStyle(document.documentElement).getPropertyValue('--electrical').trim());
  const inks=await page.locator('#canvas path.edge.electrical:not(.logical-link)').evaluateAll(paths=>[...new Set(paths.map(p=>getComputedStyle(p).stroke))]);
  const probe=await page.evaluate(c=>{const el=document.createElement('div');el.style.color=c;document.body.append(el);const v=getComputedStyle(el).color;el.remove();return v;},electrical);
  assert.deepEqual(inks,[probe]);
  await domains(page,'fluidic');
  assert.equal(await page.locator('#canvas path.edge.electrical').count(),0,'with electrical off no conductor is drawn');
  await domains(page,'electrical');
  await enter(page,'plant/POWER-BREAKOUT');
  assert(await page.locator('#canvas [data-wire-colour="RD"]').count()>0);
  assert(await page.locator('#canvas [data-wire-colour="BK"]').count()>0);
  assert.deepEqual(errors,[]);await page.close();
});

// The view and the domains are the reader's, not the scope's: every scope can
// be asked either question, in any combination of domains, and the answer never
// silently becomes a different question or loses the potential being followed.
test('both views are selectable at every scope, and the four domain states all hold',async()=>{
  const {page,errors}=await open('one');
  const state=async()=>page.locator('#canvas').evaluate(canvas=>({...canvas.dataset}));
  const pressed=name=>page.locator(`button[data-view-choice="${name}"]`).getAttribute('aria-pressed');
  assert.deepEqual([(await state()).view,(await state()).domains],['schematic','electrical+fluidic'],
    'a design opens on connectivity with both domains');

  // Both views are offered at the root and inside a cabinet that has no
  // layout at all: missing data is a state inside the view, never a
  // reason to take the control away or answer a different question.
  for (const scope of ['plant','plant/CAB-1']) {
    if (scope !== 'plant') await enter(page,scope);
    for (const name of ['layout','schematic']) {
      assert.equal(await page.locator(`button[data-view-choice="${name}"]`).isEnabled(),true,
        `${scope} can still be asked for ${name}`);
      await view(page,name);
      assert.equal(await pressed(name),'true');
      assert.equal((await state()).scope,scope,'asking a different question never moves the reader');
    }
  }
  await view(page,'layout');
  // The cabinet has no layout, but its connector and terminal strip are
  // each reached somewhere, so there is equipment to draw.
  assert.equal(await page.locator('#canvas').getAttribute('data-availability'),'ready',
    'a cabinet without a layout still shows where its contents are reached');
  await view(page,'schematic');

  // A followed potential is not a casualty of a filter. It survives the domain
  // that carries it being switched off, and comes back when it is switched on.
  await page.locator('#breadcrumb button').first().click();await ready(page);
  await page.locator('#canvas rect.socket[data-port-id]').first().click();await ready(page);
  const followed=await page.locator('#canvas').getAttribute('data-highlighted');
  assert(Number(followed)>0);
  const selection=await page.locator('#detail-title').textContent();
  for (const set of [['electrical'],['fluidic'],[],['electrical','fluidic']]) {
    await domains(page,...set);
    assert.equal(await page.locator('#detail-title').textContent(),selection,
      'a domain filter never changes what is selected');
    assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),followed,
      'nor how much of the design is on the followed potential');
  }
  await domains(page);
  assert.equal(await page.locator('#canvas path.edge').count(),0,'no domain, no connections');
  assert.match(await page.locator('#view-notice').innerText(),/No connection domains are selected/);
  assert.equal(await page.locator('#canvas g[data-instance]').count()>0,true,
    'the hardware the design classifies in neither domain stays on the sheet');
  await page.screenshot({path:join(root,'out/viewer-domains-none.png')});
  await page.getByRole('button',{name:'Show all domains'}).click();await ready(page);
  assert.equal((await state()).domains,'electrical+fluidic');

  // The domains are the reader's choice, so navigation does not revise them.
  await domains(page,'fluidic');
  await enter(page,'plant/CAB-1');
  assert.deepEqual([(await state()).view,(await state()).domains],['schematic','fluidic'],
    'entering a cabinet keeps both the question and the domains');
  assert.deepEqual(errors,[]);await page.close();
});

// Increment B's acceptance exercise: reach a cabinet's connector from the stand
// root, follow one contact without entering the cabinet, and read an entry that
// terminates on terminals inside without claiming they are mounted on the wall.
test('equipment shows where it is reached from outside, and a contact traces from there',async()=>{
  const {page,errors}=await open('explicit');
  await view(page,'layout');
  const canvas=()=>page.locator('#canvas');
  assert.equal(await canvas().getAttribute('data-provider'),'interconnections');
  assert.equal(await canvas().getAttribute('data-availability'),'partial',
    'a carrier reaching equipment through nothing declared is counted, not hidden');
  assert.doesNotMatch(await page.locator('#view-notice').innerText(), /no endpoint is declared/);
  assert.match(await page.locator('#view-context').innerText(),/schematic arrangement/,
    'the representation names itself rather than captioning every drawing');

  // Equipment carries the access marks. A harness is a carrier here, so its own
  // ends are the ends of its route rather than points on a body.
  const points=page.locator('#canvas [data-boundary][data-access-side="equipment"]');
  // The cabinet is reached at a connector. The box is reached at entries:
  // from the field, and from each of its instruments.
  assert.deepEqual([...new Set(await points.evaluateAll(ns=>ns.map(n=>n.dataset.accessKind)))].sort(),
    ['connector','entry']);

  // The cabinet's connector, from the stand root.
  const connector=page.locator('#canvas [data-boundary$="X10:face~connector"]');
  await connector.click();await ready(page);
  const component = await connector.getAttribute('data-component');
  assert.equal(await page.locator('#detail-title').textContent(),component);
  assert.equal(await canvas().getAttribute('data-scope'),'plant');
  const rows=page.locator('#detail .net-row');
  assert(await rows.count()>0);

  // Following a contact follows its potential and leaves the table open.
  await rows.first().click();await ready(page);
  const followed=Number(await canvas().getAttribute('data-highlighted'));
  assert(followed>0);
  assert.equal(await page.locator('#detail-title').textContent(),component,
    'a followed contact is a way in, not a new subject');
  assert.equal(await canvas().getAttribute('data-scope'),'plant');
  assert(await page.locator('#canvas .boundary-access.carrying').count()>0,
    'the boundaries carrying that potential say so');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-boundaries.png')});

  // Contact identity is the graph's, not the drawing's: the ports the table
  // names are the same ports the schematic highlighted.
  const graph=JSON.parse(readFileSync(artifact('explicit','design.json'),'utf8'));
  const access=[...PF.index(graph).boundaries.values()].find(a=>a.scope==='plant/CAB-1');
  const ports=await rows.evaluateAll(ns=>ns.map(n=>n.dataset.portId));
  assert(access.contacts.every(contact=>ports.includes(contact.port)),
    'the component includes every exposed contact');
  for (const port of ports) assert(graph.ports.some(p=>p.id===port),'and every one is a real port');

  // An entry is how the box is reached; terminals are what is behind it.
  await page.locator('#canvas [data-boundary$="X2:a~entry"]').click();await ready(page);
  const entry=await page.locator('#detail').innerText();
  assert.match(entry,/Entry · field/);
  // The way in and what is behind it are two declared fields, shown as two.
  assert.match(entry,/Reached as[\s\S]*Entry[\s\S]*Terminates on[\s\S]*Terminals/);
  assert.match(entry,/Contacts owned by 8 components/,'a strip is a row of blocks, not one object');
  assert.equal(await page.locator('#detail .contact-table tbody tr').count(),8);
  assert.equal(await page.locator('#detail-title').textContent(),'X2.a');

  // Switching to Schematic keeps the boundary selected and the trace.
  await view(page,'schematic');
  assert.equal(await page.locator('#detail-title').textContent(),'X2.a');
  await view(page,'layout');
  assert.equal(await page.locator('#canvas [data-boundary].selected').count(),1);

  // A hidden domain quietens an access; the equipment keeps its place.
  const bodies=await page.locator('#canvas [data-equipment]').count();
  await domains(page);
  assert.equal(await page.locator('#canvas [data-equipment]').count(),bodies,
    'filtering connections never removes hardware from a physical drawing');
  assert.equal(await page.locator('#canvas .boundary-access.quiet').count(),await page.locator('#canvas [data-boundary]').count());
  assert(await page.locator('#canvas .carrier').count()>0,'and the carriers keep their place too');
  assert.match(await page.locator('#view-notice').innerText(),/access points are in a hidden domain/);
  await domains(page,'electrical','fluidic');
  assert.deepEqual(errors,[]);await page.close();
});

// Increment C's acceptance exercise: a harness is a connection in the drawing
// above it — thick, openable in place, and carrying exactly what it carries.
test('a harness is drawn as the connection it is, and opens where it is drawn',async()=>{
  const {page,errors}=await open('explicit');
  await view(page,'layout');
  const route=page.locator('#canvas [data-carrier="plant/W-FIELD-1"]');
  assert(await route.count()>0,'the stand shows CAB-1 connected to JB-1 by W-FIELD-1');
  assert.match(await route.first().locator('.carrier-label').textContent(),/W-FIELD-1 · Harness$/);
  // A bundle is heavier than a single cable, because that is what it is.
  const weight=selector=>page.locator(selector).first().evaluate(n=>
    parseFloat(getComputedStyle(n.querySelector('.carrier-casing')).strokeWidth));
  assert(await weight('#canvas [data-carrier="plant/W-FIELD-1"]')>await weight('#canvas [data-carrier="plant/W101"]'),
    'a harness reads as a bundle beside an ordinary cable');

  // Clicking says which assembly it is and leaves the trace alone; the second
  // click of a double-click opens it.
  await page.locator('#canvas [data-boundary$="X10:face~connector"]').click();await ready(page);
  await page.locator('#detail .net-row').first().click();await ready(page);
  const followed=await page.locator('#canvas').getAttribute('data-highlighted');
  assert.equal(await page.locator('#canvas').getAttribute('data-following'),'true');
  assert.match(await page.locator('#highlight-summary').textContent(),/^Following /);
  await clickRoute(page,'#canvas [data-carrier="plant/W-FIELD-1"] .carrier-hit');await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),'plant/W-FIELD-1');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),followed,
    'selecting a carrier never replaces the potential being followed');
  assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant');
  assert(await page.locator('#canvas .carrier.carrying').count()>0,'and the routes carrying it say so');
  // The trace stands forward because everything else stands back.
  assert(await page.locator('#canvas > g:not(.on-trace)').count()>0,
    'a trace leaves the rest of the sheet drawn, not removed');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-interconnections.png')});

  await clickRoute(page,'#canvas [data-carrier="plant/W-FIELD-1"] .carrier-hit',{count:2});
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.scope==='plant/W-FIELD-1');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'layout',
    'opening a harness keeps the question being asked');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),followed,
    'and the potential being followed');

  // Parent connectivity is unchanged: a harness is still a body there.
  await page.locator('#breadcrumb button').first().click();await ready(page);
  await view(page,'schematic');
  assert(await page.locator('#canvas g[data-instance="plant/W-FIELD-1"]').count()>0,
    'the drawing that answers connectivity still draws the harness as the object it is');
  assert.deepEqual(errors,[]);await page.close();
});

// A carrier is coloured by what it physically is, read from the nets its own
// conductors sit on. The key beside the sheet names only what the sheet draws.
test('pipes, cables and harnesses are told apart by ink as well as by weight',async()=>{
  const {page,errors}=await open('showcase');
  await view(page,'layout');
  const material=id=>page.locator(`#canvas [data-carrier="${id}"]`).first().getAttribute('data-carrier-material');
  assert.equal(await material('plant/L-001'),'pipe','a tube carries a fluid line');
  assert.equal(await material('plant/W101'),'wiring','a signal cable carries conductors');
  assert.equal(await material('plant/W-FIELD-1'),'wiring');
  const ink=id=>page.locator(`#canvas [data-carrier="${id}"] .carrier-casing`).first()
    .evaluate(n=>getComputedStyle(n).stroke);
  const [pipe,cable,harness]=await Promise.all(
    ['plant/L-001','plant/W101','plant/W-FIELD-1'].map(ink));
  assert.equal(new Set([pipe,cable,harness]).size,3,
    'a pipe, a cable and a harness are three different inks');
  assert.equal(pipe,await page.evaluate(()=>{
    const probe=document.createElement('span');
    probe.style.color='var(--fluidic)';document.body.appendChild(probe);
    const ink=getComputedStyle(probe).color;probe.remove();return ink;
  }),'a pipe is drawn in the ink the fluidic domain already uses');
  // A key names what is on this sheet. A cabinet draws no carrier, so it
  // offers no carrier key rather than naming kinds it does not show.
  const keys=()=>page.locator('#drawing-legend .legend-carrier:visible').allTextContents();
  assert.deepEqual(await keys(),['Harness','Cable','Pipe']);
  await enter(page,'plant/CAB-1');await ready(page);
  assert.deepEqual(await keys(),[]);
  assert.deepEqual(errors,[]);await page.close();
});

// Placement coordinates order the sheet; they are not measured. What is drawn
// on them has a size, so a body authored at rail pitch is drawn small rather
// than drawn over its neighbour.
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
  // The strip keeps the order the layout lists it in, on one row, and each
  // block is drawn at its datasheet width: a 12 mm terminal next to a 5.2 mm
  // block is 12 to 5.2 on the sheet.
  const rail=placed.filter(one=>/X1\.\d+$/.test(one.id)).sort((a,b)=>a.x-b.x);
  assert.equal(rail.length,12);
  assert(rail.every(one=>Math.abs(one.y-rail[0].y)<0.01),'one rail is one row');
  assert.deepEqual(rail.map(one=>one.id.split('/').pop()),
    ['X1.1','X1.2','X1.3','X1.4','X1.5','X1.6','X1.7','X1.8','X1.9','X1.10','X1.11','X1.12']);
  const width=id=>placed.find(one=>one.id===id).width;
  assert(Math.abs(width('plant/CAB-1/K2')/width('plant/CAB-1/X1.1')-12/5.2)<0.001,'drawn to one scale');
  // The jumper bar is drawn, fitted into the five blocks it commons.
  assert.equal(await page.locator('#canvas g[data-placed="plant/CAB-1/X1.J"].fitted').count(),1);
  // Mounting hardware is drawn and opens its part, not an instance.
  await page.locator('#canvas [data-rail="R1"] rect.panel-rail').click();await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),'Rail R1');
  assert.match(await page.locator('#detail').innerText(),/NS 35\/ 7,5 PERF 2000MM/);
  assert.deepEqual(errors,[]);await page.close();
});

test('a branched harness keeps one identity and highlights only the leg that carries',async()=>{
  const {page,errors}=await open('branched');
  await view(page,'layout');
  // The harness is the connection, so it is drawn as one: no body and no hub.
  // Its own conductors say which ends they run between, so each leg is a run
  // between two of them rather than a spoke off an invented centre.
  assert.equal(await page.locator('#canvas [data-carrier-body]').count(),0,
    'a harness is not also a box');
  assert.equal(await page.locator('#canvas [data-carrier-branch]').count(),0,
    'nothing here leaves three ends common, so nothing needs a meeting point');
  const routes=page.locator('#canvas [data-carrier="plant/W-TRUNK-1"]');
  assert.equal(await routes.count(),3,'three legs of one harness');
  assert.deepEqual(await page.locator('#canvas .carrier-label').allTextContents(),
    Array(3).fill('W-TRUNK-1 · Harness'),
    'each leg says which harness it is and what it carries');
  assert.equal(await page.locator('#canvas [data-boundary][data-access-side="equipment"]').count(),3,
    'each landed leg reaches the connector its declaration names');
  // The leg that is built and landed on nothing is drawn as what it is. Its
  // label names the endpoint the design declares and says nothing more; the
  // open mark carries the rest, and the key says what the mark means.
  assert.equal(await page.locator('#canvas [data-open-end]').count(),1);
  const loose=page.locator('#canvas [data-open-end]');
  assert.equal(await loose.locator('.boundary-label').textContent(),'W-TRUNK-1.spare · leads');
  assert.equal(await page.locator('#legend-open-end,#legend-boundary').count(),0);
  assert.match(await loose.locator('.carrier-free-end').getAttribute('aria-label'),
    /W-TRUNK-1\.spare · landed on nothing/,'what the mark shows, a reader who cannot see it is told');
  assert.equal(await page.locator('#view-notice').isVisible(),false,
    'every end here is declared, so there is nothing to report');

  // Following one node's circuit lights the legs that carry it and no others.
  await page.locator('#canvas [data-boundary*="NODE-A"]').click();await ready(page);
  await page.locator('#detail .net-row').first().click();await ready(page);
  assert.equal(await page.locator('#canvas .carrier.carrying').count(),1,
    'nothing joins the legs inside the harness, so one circuit runs down one leg');
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-branched-harness.png')});

  // The trace survives going into the harness and back out again.
  const followed=await page.locator('#canvas').getAttribute('data-highlighted');
  await clickRoute(page,'#canvas .carrier.carrying .carrier-hit',{count:2});
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.scope==='plant/W-TRUNK-1');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),followed);
  await page.locator('#breadcrumb button').first().click();await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),followed);
  assert.equal(await routes.evaluateAll(ns=>ns.filter(n=>n.classList.contains('carrying')).length),1,
    'and comes back to the same leg');
  assert.deepEqual(errors,[]);await page.close();
});

// Milestone 3's acceptance exercise: follow one pin through a split harness,
// keep the selection when the drawing changes, tell a mechanical split from a
// splice, and read the cut and the route as two numbers.
test('a loom is another drawing of the same harness, not a second set of objects',async()=>{
  const page=(await browser.newPage({viewport:{width:1600,height:1000}}));
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.goto(pathToFileURL(artifact('harness','index.html')).href);await ready(page);
  await enter(page,'plant/SPLIT-HARNESS');
  await view(page,'layout');
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'loom',
    'an authored layout is the assembly of this harness');
  assert.equal(await page.locator('#canvas g[data-section]').count(),4,'four runs of harness');
  assert.equal(await page.locator('#canvas g[data-branch="B1"]').count(),1,'one breakout');
  assert.equal(await page.locator('#canvas g[data-placed="plant/SPLIT-HARNESS/SP1"]').count(),1,
    'a splice is placed hardware, not a point in the route');
  // No segment lists what it carries. Every wire's route is derived from
  // where its ends land, W6's too, so none is left without one.
  assert.doesNotMatch(await page.locator('#view-notice').innerText(),/W6/);
  await view(page,'validation');
  assert.doesNotMatch(await page.locator('#report').innerText(),/No route section recorded for/);
  await view(page,'layout');

  // One pin, followed in the schematic, is the same conductor in the loom.
  await view(page,'schematic');
  await page.locator('#canvas rect.socket[data-port-id="plant/SPLIT-HARNESS/X1:2"]').click();
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.highlighted!=='0');
  await view(page,'layout');
  assert.equal(await page.locator('#detail-title').textContent(),'plant/SPLIT-HARNESS/X1',
    'switching drawings never changes what is selected');
  const exposed=section=>page.locator(`#canvas g[data-section="${section}"] path.route-conductor[data-conductor="plant/SPLIT-HARNESS/W4"]`).count();
  assert.equal(await exposed('S1'),1,'the followed wire is exposed through the trunk');
  assert.equal(await exposed('S2'),1,'and through the leg it actually takes');
  assert.equal(await exposed('S3'),0,'and nowhere it does not go');
  for (const placed of ['X1','X2'])
    assert.equal(await page.locator(`#canvas g[data-placed="plant/SPLIT-HARNESS/${placed}"] rect.highlight`).count(),1,
      `${placed} is on the followed potential`);
  assert.equal(await page.locator('#canvas g[data-placed="plant/SPLIT-HARNESS/X3"] rect.highlight').count(),0);
  const placements=()=>page.locator('#canvas [data-placed]').evaluateAll(nodes=>nodes.map(n=>n.getAttribute('transform')));
  const geometry=await placements();
  await domains(page);
  assert.equal(await page.locator('#canvas .route-conductor, #canvas .highlight, #canvas .pin-region').count(),0);
  assert.equal(await page.locator('#canvas [data-section]').count(),4,'neutral bundle bodies remain');
  assert.deepEqual(await placements(),geometry);
  await domains(page,'electrical','fluidic');
  assert.equal(await exposed('S1'),1,'restoring the domain restores the same conductor');

  // A breakout divides the bundle; a splice divides a conductor.
  await page.locator('#canvas g[data-branch="B1"] .route-branch').click();
  assert.equal(await page.locator('#detail-title').textContent(),'Breakout');
  const breakout=await page.locator('#detail').innerText();
  assert.match(breakout,/The bundle divides here and the conductors do not/);
  assert.match(breakout,/a splice, which is a component with ports of its own/);
  assert.match(breakout,/S1[\s\S]*S2[\s\S]*S3[\s\S]*S4/,'every run meeting here is listed');

  // A run of harness states its own dimension, and says so as a route.
  await page.locator('#canvas g[data-section="S1"] path.route-hit').click();
  assert.equal(await page.locator('#detail-title').textContent(),'Route S1');
  const trunk=await page.locator('#detail').innerText();
  assert.match(trunk,/600 mm of harness. This is the run itself, not the cut length/);
  assert.match(trunk,/W1[\s\S]*W4[\s\S]*W5/,'the trunk names what it carries');

  // Component details state the two quantities; Validation owns the conclusion.
  await page.locator('#instances button[data-instance="plant/SPLIT-HARNESS/W5"]').click();
  const wire=await page.locator('#detail').innerText();
  assert.match(wire,/Routed 1100 mm · cut 900 mm/);
  assert.doesNotMatch(wire,/is cut 900 mm and routed 1100 mm/);
  await view(page,'validation');
  assert.match(await page.locator('#report').innerText(),/W5 is cut 900 mm and routed 1100 mm: 200 mm short/);
  await view(page,'layout');
  const passing=await page.locator('#instances button[data-instance="plant/SPLIT-HARNESS/W4"]');
  await passing.click();
  assert.match(await page.locator('#detail').innerText(),/Routed 1000 mm · cut 1100 mm/);

  await page.screenshot({path:join(root,'out/viewer-loom.png'),fullPage:true});

  // A harness nobody has drawn a layout for keeps the view and says what is
  // missing; Schematic is offered rather than substituted.
  await enter(page,'plant/DATA-LINK');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'layout',
    'entering a scope never changes the question being asked');
  assert.match(await page.locator('#view-empty').innerText(),
    /No layout is authored for DATA-LINK/);
  assert.equal(await page.locator('#canvas').getAttribute('data-availability'),'unavailable');
  await page.getByRole('button',{name:'Open Schematic'}).click();await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'schematic');
  assert.deepEqual(errors,[]);
  await page.close();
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
  await page.locator('#bom-choice').click();
  await page.waitForFunction(()=>{const c=document.getElementById('canvas');return c.dataset.render&&c.dataset.view==='bom';});
}
const bomRows=page=>page.locator('.bom-table tbody tr td:first-child .link').allTextContents();

test('the BOM is a peer destination that reports the whole scope and keeps its drawing waiting',async()=>{
  const {page,errors}=await open('bom');
  await bom(page);
  // Exactly one view is active, and the report never claims to be a drawing.
  assert.equal(await page.locator('#bom-choice').getAttribute('aria-pressed'),'true');
  for (const name of ['schematic','layout'])
    assert.equal(await page.locator(`#view-choices button[data-view-choice="${name}"]`).getAttribute('aria-pressed'),'false');
  assert.equal(await page.locator('#components').isHidden(),true);
  assert.equal(await page.locator('#drawing-legend').isHidden(),true);
  assert.equal(await page.locator('#zoom-in').isHidden(),true);
  assert.match(await page.locator('#view-context').textContent(),/Skid · BOM/);
  assert.match(await page.locator('.report-summary').textContent(),/^9 of 9 recorded part instances shown · 7 rows/);
  assert.deepEqual(await page.locator('.bom-assembly > summary').allTextContents(),
    ['. · 1 current part','CAB-1 · 5 current parts','CAB-1/W-1 · 3 current parts'],
    'the root rolls up its nested cabinet and the harness inside it');
  const wire=page.locator('.bom-table tbody tr').filter({hasText:'bulk-wire'});
  assert.match(await wire.textContent(),/200 mm known; 1 unrecorded/,
    'a partly measured stock reports what is known instead of a short total');
  assert.match(await page.locator('.bom-table tbody tr').filter({hasText:'bolt'}).textContent(),/Unclassified material/);
  // The report returns to whichever drawing was last being read.
  await page.locator('.report-controls button').filter({hasText:'Return to Schematic'}).click();
  await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'schematic');
  assert.equal(await page.locator('#components').isHidden(),false);
  // Entering a scope keeps the question being asked; only the object changes.
  await bom(page);
  await enter(page,'plant/CAB-1');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'bom','entering a cabinet does not change the question');
  assert.match(await page.locator('.report-summary').textContent(),/^8 of 8 recorded part instances shown/);
  await enter(page,'plant/CAB-1/W-1');
  assert.match(await page.locator('.report-summary').textContent(),/^3 of 3 recorded part instances shown/);
  assert.deepEqual(await page.locator('.bom-assembly > summary').allTextContents(),['. · 3 current parts']);
  await enter(page,'plant/CAB-1');await enter(page,'plant/CAB-1/BOLT');
  assert.deepEqual(await bomRows(page),['bolt'],'a leaf answers with its own part rather than an empty view');
  await enter(page,'plant/NO-PART');
  assert.equal(await page.locator('.report-empty').textContent(),'No parts recorded in this scope.');
  assert.equal(await page.locator('#bom-choice').getAttribute('aria-pressed'),'true','an empty scope never drops the view');
  assert.deepEqual(errors,[]);
  await page.close();
});

test('BOM domain filters narrow the table without changing the scope totals',async()=>{
  const {page,errors}=await open('bom');
  await bom(page);
  await domains(page,'electrical');
  assert.deepEqual(await bomRows(page),
    ['stand-frame','bolt','generic-4-contact-connector','solenoid-valve','bulk-wire','heat-shrink-sleeve']);
  assert.match(await page.locator('.report-summary').textContent(),/^8 of 9 recorded part instances shown/,
    'the full-scope total stays beside the filtered rows');
  assert.match(await page.locator('#view-notice').textContent(),/Domain filters hide some recorded parts/);
  await domains(page,'fluidic');
  assert.deepEqual(await bomRows(page),['stand-frame','bolt','flow-sensor','solenoid-valve','heat-shrink-sleeve'],
    'the dual-domain valve appears once under either domain, never twice');
  await domains(page);
  assert.deepEqual(await bomRows(page),['stand-frame','bolt','heat-shrink-sleeve'],
    'with both domains off the unclassified material is still material');
  assert.match(await page.locator('#view-notice').textContent(),/No connection domains selected/);
  // A selected group hidden by a filter is explained rather than forgotten.
  await page.locator('#show-all-domains').click();await ready(page);
  await page.locator('.bom-table tbody tr').filter({hasText:'generic-4-contact-connector'}).locator('.link').click();
  assert.equal(await page.locator('#detail-title').textContent(),'BOM constituents');
  await domains(page,'fluidic');
  assert.equal(await page.locator('.bom-table tbody tr.selected').count(),0);
  assert.match(await page.locator('#detail').textContent(),/hidden by the domain filters/);
  assert.match(await page.locator('#detail').textContent(),/2 current/,'its real quantity is still reported');
  assert.deepEqual(errors,[]);
  await page.close();
});

test('a BOM row selects and locates without tracing, navigating, or disturbing the drawing',async()=>{
  const {page,errors}=await open('bom');
  // Follow a potential in the drawing first: reading a table must not lose it.
  await page.locator('#canvas g[data-instance="plant/CAB-1"]').click();
  await enter(page,'plant/CAB-1');
  await page.locator('#canvas rect.socket[data-port-id]').first().click();await ready(page);
  const followed=await page.locator('#canvas').getAttribute('data-highlighted');
  assert.notEqual(followed,'0');
  await bom(page);
  const row=page.locator('.bom-table tbody tr').filter({hasText:'generic-4-contact-connector'});
  await row.locator('.link').click();
  assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant/CAB-1','selecting a row never changes scope');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'bom');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),followed,'a row is not a contact and traces nothing');
  assert.equal(await row.getAttribute('class'),'selected');
  assert.equal(await page.locator('#preview').isHidden(),true,'an aggregate has no single physical body to preview');
  assert.deepEqual(await page.locator('#detail [data-bom-instance]').allTextContents(),['X1','X2']);
  // Inspecting a constituent updates the shared inspector in place; only the
  // explicit Locate action moves the reader to the hardware in a drawing.
  await page.locator('#detail [data-bom-instance="plant/CAB-1/X2"]').click();
  assert.equal(await page.locator('#detail-title').textContent(),'plant/CAB-1/X2');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'bom','inspecting a constituent stays in the report');
  await bom(page);
  await page.locator('.bom-table tbody tr').filter({hasText:'bulk-wire'}).locator('.link').click();
  await page.locator('#detail [data-locate-instance="plant/CAB-1/W-1/W2"]').click();await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'schematic','Locate returns to the last drawing');
  assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant/CAB-1/W-1');
  assert.equal(await page.locator('#detail-title').textContent(),'plant/CAB-1/W-1/W2');
  assert.deepEqual(errors,[]);
  await page.close();
});

test('report sorting, expansion and scroll are the report"s own state, kept apart from a drawing"s viewport',async()=>{
  const page=(await browser.newPage({viewport:{width:1000,height:420},acceptDownloads:true}));
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.goto(pathToFileURL(artifact('bom','index.html')).href);await ready(page);
  await bom(page);
  await page.locator('.report-controls select').selectOption('quantity');await ready(page);
  await page.locator('button[data-report-focus="direction"]').click();await ready(page);
  assert.equal(await page.evaluate(()=>document.activeElement.dataset.reportFocus),'direction',
    're-rendering the table puts the keyboard back where it was');
  assert.deepEqual((await bomRows(page)).slice(0,3),['stand-frame','generic-4-contact-connector','bolt'],
    'sorting orders rows within each assembly rather than across the whole scope');
  await page.locator('.bom-assembly[data-assembly="plant/CAB-1"] > summary').click();
  await page.locator('#report').evaluate(node=>node.scrollTop=80);
  await page.waitForFunction(()=>document.getElementById('report').scrollTop===80);
  await view(page,'schematic');
  // The sheet opens fitted; zoom in so there is paper to scroll across.
  for (let i=0;i<4;i++) await page.locator('#zoom-in').click();
  await page.locator('#components').evaluate(node=>node.scrollTop=40);
  await bom(page);
  assert.equal(await page.locator('#report').evaluate(node=>node.scrollTop),80,'the table returns to the row being read');
  assert.equal(await page.locator('.report-controls select').inputValue(),'quantity');
  assert.equal(await page.locator('.bom-assembly[data-assembly="plant/CAB-1"]').evaluate(node=>node.open),false);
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

test('a BOM comparison reports each build separately and hides unchanged rows on request',async()=>{
  const {page,errors}=await open('bom-removed');
  await bom(page);
  assert.match(await page.locator('.report-summary').textContent(),
    /^8 of 8 recorded part instances shown · 7 rows · Previous scope: 9 recorded part instances/);
  const connectors=page.locator('.bom-table tbody tr').filter({hasText:'generic-4-contact-connector'});
  assert.deepEqual((await connectors.locator('td').allTextContents()).slice(1),
    ['1','Not recorded','2','-1','Not recorded','Not recorded'],
    'the removed connector leaves the current quantity at one and the previous at two');
  const wire=page.locator('.bom-table tbody tr').filter({hasText:'bulk-wire'});
  assert.deepEqual((await wire.locator('td').allTextContents()).slice(1),
    ['2','100 mm known; 1 unrecorded','2','0','200 mm known; 1 unrecorded','Not recorded'],
    'a shorter cut is reported without inventing a delta against an unknown total');
  await page.locator('#changes-only').check();await ready(page);
  assert.deepEqual(await bomRows(page),['generic-4-contact-connector','bulk-wire']);
  assert.match(await page.locator('#view-notice').textContent(),/Unchanged BOM rows are hidden/);
  assert.match(await page.locator('.report-summary').textContent(),/Previous scope: 9 recorded part instances/,
    'the filters narrow the table, never the scope it describes');
  // A row that exists only in the previous build keeps its own constituents.
  await page.locator('#changes-only').uncheck();await ready(page);
  await connectors.locator('.link').click();
  await page.screenshot({path:join(root,'out/viewer-bom.png')});
  assert.deepEqual(await page.locator('#detail [data-bom-instance]').allTextContents(),['CAB-1/X1','CAB-1/X2']);
  assert.match(await page.locator('#detail').textContent(),/Previous only in this group/);
  const added=(await open('bom-added')).page;
  await bom(added);
  assert.deepEqual((await added.locator('.bom-table tbody tr').filter({hasText:'generic-4-contact-connector'})
    .locator('td').allTextContents()).slice(1),['3','Not recorded','2','+1','Not recorded','Not recorded']);
  assert.match(await added.locator('.bom-table tbody tr').filter({hasText:'bulk-wire'}).textContent(),
    /300 mm known; 1 unrecorded/);
  assert.deepEqual(errors,[]);
  await added.close();await page.close();
});

test('a rebuilt design updates the BOM in place, keeps the report"s state, and says when a group is gone',async()=>{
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
    await page.locator('.report-controls select').selectOption('quantity');await ready(page);
    await page.locator('.bom-assembly[data-assembly="plant/CAB-1/W-1"] > summary').click();
    const connectors=page.locator('.bom-table tbody tr').filter({hasText:'generic-4-contact-connector'});
    await connectors.locator('.link').click();
    assert.deepEqual(await page.locator('#detail [data-bom-instance]').allTextContents(),['CAB-1/X1','CAB-1/X2']);
    // A rebuild that removes one of the two connectors keeps the group, its
    // selection, and the reader's sort and collapsed section.
    content=readFileSync(artifact('bom-removed','design.json'),'utf8');
    await page.waitForFunction(()=>document.querySelectorAll('#detail [data-bom-instance]').length===1);await ready(page);
    assert.equal(await page.locator('#canvas').getAttribute('data-view'),'bom');
    assert.equal(await page.locator('.report-controls select').inputValue(),'quantity');
    assert.equal(await page.locator('.bom-assembly[data-assembly="plant/CAB-1/W-1"]').evaluate(node=>node.open),false);
    assert.equal(await connectors.locator('td').nth(1).textContent(),'1');
    assert.deepEqual(await page.locator('#detail [data-bom-instance]').allTextContents(),['CAB-1/X1'],
      'the surviving group keeps the selection and reports what is left in it');
    // Re-specifying the part makes it a different part, so the old group is
    // reported as gone rather than quietly re-pointed at the new one.
    const revised=JSON.parse(content);
    for (const one of revised.instances) if (one.aspects?.part?.kind==='generic-4-contact-connector') one.aspects.part.specification='revised';
    content=JSON.stringify(revised);
    await page.waitForFunction(()=>[...document.querySelectorAll('.bom-table tbody tr')]
      .some(row=>row.textContent.includes('revised')));
    assert.match(await page.locator('#detail').textContent(),/no longer recorded/);
    assert.equal(await page.locator('#preview').isHidden(),true);
    assert.deepEqual(errors,[]);
  } finally {await page.close();await new Promise(resolve=>server.close(resolve));}
});

test('switching to the BOM cannot be overwritten by the drawing that was still being laid out',async()=>{
  const {page,errors}=await open('one');
  await bom(page);
  // Ask for a large schematic and change the question before it can finish.
  await page.locator('#view-choices button[data-view-choice="schematic"]').click();
  await page.locator('#bom-choice').click();
  await page.waitForTimeout(1500);
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'bom');
  assert.equal(await page.locator('#report').isVisible(),true);
  assert.equal(await page.locator('#components').isHidden(),true);
  assert.equal(await page.locator('#layout-status').isHidden(),true,'a stale layout never writes over the report"s status');
  assert.equal(await page.locator('#bom-choice').getAttribute('aria-pressed'),'true');
  assert(await page.locator('.bom-table tbody tr').count()>0);
  await view(page,'schematic');
  assert.equal(await page.locator('#components').isHidden(),false,'the drawing still lays out after the detour');
  assert.deepEqual(errors,[]);
  await page.close();
});

test('re-specifying a part moves it to another group and neither group speaks for the other',async()=>{
  const {page,errors}=await open('bom-respec');
  await bom(page);
  assert.match(await page.locator('.report-summary').textContent(),
    /^9 of 9 recorded part instances shown · 8 rows · Previous scope: 9 recorded part instances/,
    'the same nine parts, now in eight groups rather than seven');
  const spec=text=>page.locator('.bom-table tbody tr').filter({hasText:text});
  assert.deepEqual((await spec('0.5 mm2').locator('td').allTextContents()).slice(1,5),
    ['0','Not recorded','2','-2'],'the old specification is emptied rather than quietly renamed');
  assert.deepEqual((await spec('0.75 mm2').locator('td').allTextContents()).slice(1,5),
    ['2','200 mm known; 1 unrecorded','0','+2']);
  // The cuts themselves never moved, so the group they left points at the
  // hardware as it is now instead of claiming it lost its specification.
  await spec('0.5 mm2').locator('.link').click();
  assert.deepEqual(await page.locator('#detail [data-bom-instance]').allTextContents(),
    ['CAB-1/W-1/W1','CAB-1/W-1/W2']);
  const departed=await page.locator('#detail li').first().textContent();
  assert.match(departed,/Previous only in this group/);
  assert.match(departed,/Previous length: 200 mm/);
  assert(!departed.includes('Current length'),'a part that left the group reports no length in it');
  assert.match(departed,/Inspection opens this instance's current specification/);
  await page.locator('#detail [data-locate-instance="plant/CAB-1/W-1/W1"]').click();await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant/CAB-1/W-1');
  assert.equal(await page.locator('#detail-title').textContent(),'plant/CAB-1/W-1/W1');
  await bom(page);
  await page.locator('#changes-only').check();await ready(page);
  assert.deepEqual(await bomRows(page),['bulk-wire','bulk-wire'],'only the two groups the change moved material between');
  assert.deepEqual(errors,[]);
  await page.close();
});

test('Validation retains full-scope verdict under filters, exports displayed rows, and scopes cross-boundary checks once',async()=>{
  const {page,errors}=await open('validation');
  await view(page,'validation');
  const cross=()=>page.locator('[data-finding-row]').filter({hasText:'mating-interface'});
  assert.equal(await cross().count(),1);
  assert.equal(await page.locator('.validation-summary').getAttribute('data-verdict'),'fail');
  await page.getByLabel('Outcome',{exact:true}).selectOption('pass');await ready(page);
  await domains(page,'fluidic');
  assert.equal(await page.locator('[data-finding-row]').count(),0);
  assert.equal(await page.locator('.validation-summary').getAttribute('data-verdict'),'fail');
  assert.match(await page.locator('.validation-hidden').textContent(),/1 failed or insufficient/);
  await page.getByRole('button',{name:'Reveal unresolved checks'}).click();await ready(page);
  assert.equal(await cross().count(),1);
  const download=page.waitForEvent('download');
  await page.getByRole('button',{name:'Export JSON'}).click();
  const file=await download, data=JSON.parse(readFileSync(await file.path(),'utf8'));
  assert.equal(data.current.state,'fail');
  assert.equal(data.findings.length,await page.locator('[data-finding-row]').count());
  assert.equal(data.freshness.state,'offline');
  await enter(page,'plant/A');
  assert.equal(await cross().count(),1);assert.match(await cross().textContent(),/outside this scope/);
  await enter(page,'plant/A/UNRELATED');
  assert.equal(await page.locator('.validation-summary').getAttribute('data-verdict'),'none');
  await page.locator('#breadcrumb button').first().click();await ready(page);await enter(page,'plant/B');
  assert.equal(await cross().count(),1);
  await page.locator('#breadcrumb button').first().click();await ready(page);await enter(page,'plant/UNUSED');
  assert.equal(await page.locator('.validation-summary').getAttribute('data-verdict'),'not-applicable');
  assert.deepEqual(errors,[]);await page.close();
});

test('Validation selection and Locate preserve the potential and domains, and report state is independent from BOM',async()=>{
  const {page,errors}=await open('validation');
  await enter(page,'plant/A');
  await page.locator('#canvas [data-port-id]').first().click();await ready(page);
  const highlight=await page.locator('#canvas').getAttribute('data-highlighted');
  assert(Number(highlight)>0);
  await view(page,'validation');
  await page.locator('[data-finding-row]').filter({hasText:'mating-interface'}).locator('button').click();await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),highlight);
  assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant/A');
  assert.equal(await page.locator('#preview').isHidden(),true);
  assert.equal(await page.locator('.inspector').isHidden(),true);
  await domains(page,'fluidic');
  assert.match(await page.locator('#report').textContent(),/hidden by the current filters/);
  await page.locator('#report [data-locate-subject="plant/B/X"]').click();await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'schematic');
  assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant/B');
  assert.equal(await page.locator('#canvas').getAttribute('data-domains'),'fluidic');
  assert.equal(await page.locator('#canvas').getAttribute('data-highlighted'),highlight);
  await view(page,'validation');
  await page.getByLabel('Outcome',{exact:true}).selectOption('not-applicable');await ready(page);
  await page.getByLabel('Sort',{exact:true}).selectOption('check');await ready(page);
  await view(page,'bom');
  await page.locator('.report-controls select').selectOption('quantity');await ready(page);
  await view(page,'validation');
  assert.equal(await page.getByLabel('Sort',{exact:true}).inputValue(),'check');
  assert.equal(await page.getByLabel('Outcome',{exact:true}).inputValue(),'not-applicable');
  await view(page,'bom');assert.equal(await page.locator('.report-controls select').inputValue(),'quantity');
  assert.deepEqual(errors,[]);await page.close();
});

test('Validation comparisons distinguish resolved checks from removed coverage and retain old subjects',async()=>{
  const {page,errors}=await open('validation-fixed');await view(page,'validation');
  assert.equal(await page.locator('.validation-summary').getAttribute('data-verdict'),'pass');
  assert.match(await page.locator('.validation-summary').textContent(),/Previous scope: Recorded checks failed/);
  await page.locator('#changes-only').check();await ready(page);
  const cross=page.locator('[data-finding-row]').filter({hasText:'mating-interface'});
  assert.match(await cross.textContent(),/Resolved/);
  await cross.locator('button').click();await ready(page);
  assert.match(await page.locator('#report').textContent(),/Wrong|does not state/);
  assert.match(await page.locator('#report').textContent(),/Previous build/);
  await page.locator('#report [data-locate-subject="plant/A/X"]').last().click();await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-design-snapshot'),'previous');
  assert.match(await page.locator('#view-context').textContent(),/Previous build/);
  assert.equal(await page.locator('#detail-title').textContent(),'plant/A/X');
  assert.deepEqual(errors,[]);await page.close();
  const removed=await open('validation-removed');await view(removed.page,'validation');
  assert.equal(await removed.page.locator('.validation-summary').getAttribute('data-verdict'),'not-applicable');
  const oldCross=removed.page.locator('[data-finding-row]').filter({hasText:'mating-interface'});
  assert.match(await oldCross.textContent(),/No longer recorded/);
  await oldCross.locator('button').click();await ready(removed.page);
  assert.match(await removed.page.locator('#report').textContent(),/does not establish/);
  await removed.page.locator('#report [data-locate-subject="plant/A/X"]').click();await ready(removed.page);
  assert.equal(await removed.page.locator('#canvas').getAttribute('data-scope'),'plant/A');
  assert.deepEqual(removed.errors,[]);await removed.page.close();
});

test('Validation shows stale results on build failure and refreshes on recovery without losing report state',async()=>{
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
    await page.waitForFunction(()=>document.getElementById('live').textContent.includes('checking every second'));
    await page.getByLabel('Sort',{exact:true}).selectOption('check');await ready(page);
    state={version:1,state:'failed',revision:'2',error:'plant.star:12: invalid source <img src=x>'};
    await page.waitForFunction(()=>document.getElementById('build-freshness').dataset.state==='failed');
    assert.match(await page.locator('.validation-summary').textContent(),/Last good build/);
    assert.match(await page.locator('#build-freshness').textContent(),/plant.star:12/);
    assert.equal(await page.locator('#build-freshness img').count(),0);
    assert.equal(await page.locator('.validation-summary').getAttribute('data-verdict'),'fail');
    await page.screenshot({path:join(root,'out/viewer-validation-stale.png')});
    content=readFileSync(artifact('validation-fixed','design.json'),'utf8');
    state={version:1,state:'ready',revision:'3',error:null};
    await page.waitForFunction(()=>document.querySelector('.validation-summary')?.dataset.verdict==='pass');
    assert.equal(await page.locator('#build-freshness').isHidden(),true);
    assert.equal(await page.getByLabel('Sort',{exact:true}).inputValue(),'check');
    await page.locator('[data-finding-row]').filter({hasText:'mating-interface'}).locator('button').click();await ready(page);
    content=readFileSync(artifact('validation-removed','design.json'),'utf8');
    state={version:1,state:'ready',revision:'4',error:null};
    await page.waitForFunction(()=>document.querySelector('.validation-summary')?.dataset.verdict==='not-applicable');
    assert.match(await page.locator('#report').textContent(),/No longer recorded/);
    assert.equal(await page.locator('.inspector').isHidden(),true);
    assert.deepEqual(errors,[]);
  } finally {await page.close();await new Promise(resolve=>server.close(resolve));}
});

test('Validation is usable in light, dark and narrow layouts and cannot be overwritten by a pending drawing',async()=>{
  const {page,errors}=await open('validation');
  await view(page,'validation');
  for(const theme of ['light','dark']) {
    await page.locator('#theme').selectOption(theme);
    await page.screenshot({path:join(root,`out/viewer-validation-${theme}.png`)});
    assert.equal(await page.locator('#zoom-in').isHidden(),true);
    assert.equal(await page.locator('#drawing-legend').isHidden(),true);
    assert.equal(await page.locator('.inspector').isHidden(),true);
  }
  await page.setViewportSize({width:720,height:1000});
  await page.screenshot({path:join(root,'out/viewer-validation-narrow.png'),fullPage:true});
  assert.equal(await page.locator('#validation-choice').isVisible(),true);
  await page.locator('[data-view-choice="schematic"]').click();
  await page.locator('#validation-choice').click();await ready(page);
  await page.waitForTimeout(300);
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'validation');
  assert.equal(await page.locator('#report').isVisible(),true);
  assert.equal(await page.locator('#layout-status').isHidden(),true);
  assert.deepEqual(errors,[]);await page.close();
});


test('showcase harness exposes connector pinouts without routine UI commentary',async()=>{
  const {page,errors}=await open('showcase');
  assert.doesNotMatch(await page.locator('#summary').textContent(),/instances|ports|nodes/);
  assert.equal(await page.locator('.tree-hint').count(),0);
  await enter(page,'plant/W-FIELD-1');await view(page,'layout');
  // On the loom a connector is its side view; its pinout is the component's
  // own drawing, which the panel shows once it is chosen.
  assert.equal(await page.locator('#canvas .pin-region').count(),0);
  for (const connector of ['X1','X2','X3'])
    assert.equal(await page.locator(`#canvas [data-placed="plant/W-FIELD-1/${connector}"][data-glyph="connector"]`).count(),1);
  assert.doesNotMatch(await page.locator('#view-notice').textContent(),/Drawing coordinates|Authored|follow a conductor/);
  // Choosing the side view chooses the connector it shows, so the panel
  // opens on its face, and a pin there follows the conductor along the loom.
  await page.locator('#canvas [data-placed="plant/W-FIELD-1/X1"] rect.route-placement').click();await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),'plant/W-FIELD-1/X1/X');
  assert.equal(await page.locator('#preview .pin-region').count(),4);
  assert.doesNotMatch(await page.locator('#detail').textContent(),/Connections:|Physical layout|placed objects|Open module|Open Layout/);
  await page.locator('#preview .pin-region[data-port-id="plant/W-FIELD-1/X1/X:face.1"]').click();await ready(page);
  assert.equal(await page.locator('#detail-title').textContent(),'plant/W-FIELD-1/X1/X');
  assert(await page.locator('#canvas .route-conductor').count()>0,'the followed conductor is exposed along the loom');
  assert.equal(await page.locator('#preview-note').isVisible(),false);
  await page.locator('#fit').click();
  await page.screenshot({path:join(root,'out/viewer-showcase-harness.png')});
  assert.deepEqual(errors,[]);await page.close();
});

// The field harness bonds its drains to the supply's earth, which PS-1 and
// CAB-1 share. The bond is made where the harness lands, so the sheet draws
// its three runs and no fourth one out to the supply.
test('a harness end on a shared earth lands where the harness already goes',async()=>{
  const {page,errors}=await open('showcase');
  await view(page,'layout');
  const routes=await page.evaluate(()=>[...document.querySelectorAll('#canvas [data-carrier="plant/W-FIELD-1"]')].map(g=>g.dataset.route));
  assert.deepEqual(routes,[0,1,2].map(n=>`route:plant/W-FIELD-1#${n}`));
  assert.deepEqual(errors,[]);await page.close();
});

// A cable is a module of its cores, and the formboard routes the cores. On the
// loom it is still one cable: it has a route and a cut, and a run lists it once.
test('a cable on the loom has its route and cut, and a run names its cores with it',async()=>{
  const {page,errors}=await open('showcase');
  await enter(page,'plant/W-FIELD-1');await view(page,'layout');
  await page.locator('#instances button[data-instance="plant/W-FIELD-1/W1"]').click();await ready(page);
  assert.deepEqual(await page.locator('#detail h3').filter({hasText:/^Route$/}).locator('+ ul button').allTextContents(),
    ['S1','S4','TRUNK'],'the runs its cores take');
  assert.match(await page.locator('#detail').innerText(),/Routed 5000 mm · cut 5500 mm/,'route and cut, named as two');
  await page.locator('#canvas g[data-section="TRUNK"] path.route-hit').click();await ready(page);
  const detail=await page.locator('#detail').innerText();
  assert.match(detail,/Cables and wires \(3\)/,'three cables run through the trunk, not sixteen cores');
  assert.deepEqual(await page.locator('#detail h3:has-text("Cables and wires") + ul li a, #detail h3:has-text("Cables and wires") + ul li button')
    .allTextContents(),['W1','W2','W3']);
  assert.deepEqual((await page.locator('#detail .conductor-name').allTextContents()).slice(0,6),
    ['W1 · 1','W1 · 2','W1 · 3','W1 · 4','W1 · D','W1 · S'],'a core is named with its cable');
  // A generic cable says what it is made of, once, and its purpose once.
  await page.locator('#instances button[data-instance="plant/W101"]').click();await ready(page);
  const facts=table=>page.locator(`#detail table:has(caption:text-is("${table}")) tr`).evaluateAll(rows=>
    rows.map(row=>[row.querySelector('th').textContent,row.querySelector('td').textContent]));
  assert.deepEqual(await facts('Specification'),[['cores','2'],['gauge','0.5 mm2'],['jacket','PUR'],['twisted','true']]);
  assert.deepEqual(await facts('Attributes'),[['length','2500 mm']],'the purpose is the line under its name');
  assert.deepEqual(errors,[]);await page.close();
});

test('double-clicking a part on the loom opens a drawing of it, never an empty page',async()=>{
  const {page,errors}=await open('showcase');
  await enter(page,'plant/W-FIELD-1');await view(page,'layout');
  const scope=()=>page.locator('#canvas').getAttribute('data-scope');
  // A connector opens on its own face, not on the module wrapped around it.
  await page.locator('#canvas [data-placed="plant/W-FIELD-1/X1"] rect.route-placement').dblclick();
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.scope==='plant/W-FIELD-1/X1/X');await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-provider'),'component');
  assert.equal(await page.locator('#canvas .pin-region').count(),4);
  // A cable has no assembly of its own, so it opens on its connectivity.
  await enter(page,'plant/W-FIELD-1');await view(page,'layout');
  await page.locator('#canvas [data-placed="plant/W-FIELD-1/W1"] rect.route-placement').dblclick();
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.scope==='plant/W-FIELD-1/W1');await ready(page);
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'schematic');
  assert(await page.locator('#canvas rect.socket').count()>0);
  // A placed card opens from anywhere on it, its face included.
  await enter(page,'plant/CAB-1');await view(page,'layout');
  await page.locator('#canvas [data-placed="plant/CAB-1/K2"] [data-representation]').dblclick();
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.scope==='plant/CAB-1/K2');
  assert.equal(await scope(),'plant/CAB-1/K2');
  // Two plain clicks are a double-click even though the first one redraws the
  // sheet: the browser no longer counts them as a pair, so the viewer does.
  for (const [target,into] of [['[data-equipment="plant/CAB-1"] rect.box','plant/CAB-1'],
    ['[data-carrier="plant/W-FIELD-1"] .carrier-hit','plant/W-FIELD-1']]) {
    await enter(page,'plant');await view(page,'layout');
    await page.locator('#fit').click();await ready(page);
    const at=await page.locator(`#canvas ${target}`).first().evaluate(node=>{
      if (node.tagName==='path') { const p=node.getPointAtLength(node.getTotalLength()*.3).matrixTransform(node.getScreenCTM()); return {x:p.x,y:p.y}; }
      // Somewhere on the body itself: its edges carry the marks of where it
      // is reached, and a click on one of those selects that instead.
      const box=node.getBoundingClientRect();
      for (let y=box.y+box.height-10;y>box.y;y-=8) for (let x=box.x+10;x<box.right;x+=8)
        if (document.elementFromPoint(x,y)===node) return {x,y};
      return {x:box.x+10,y:box.y+box.height-10};
    });
    await page.mouse.click(at.x,at.y);await page.waitForTimeout(120);await page.mouse.click(at.x,at.y);
    await page.waitForFunction(id=>document.getElementById('canvas').dataset.scope===id,into);
  }
  assert.deepEqual(errors,[]);await page.close();
});

test('system assembly places connector halves on their owning sides and selects each component',async()=>{
  const {page,errors}=await open('showcase');
  await view(page,'layout');
  const cabinet=page.locator('#canvas [data-equipment="plant/CAB-1"]');
  const inner=cabinet.locator('[data-component="plant/CAB-1/X11/X"]');
  const outer=cabinet.locator('[data-component="plant/W-FIELD-1/X2/X"]');
  const box=await cabinet.locator('rect.box').boundingBox();
  for (const [target,inside] of [[inner,true],[outer,false]]) {
    const mark=await target.locator('.boundary-mark').boundingBox();
    // Half a pixel of slack: a half sits flush on the wall, and a sheet opened
    // fitted puts that edge between device pixels.
    assert.equal(mark.x>=box.x-.5 && mark.x+mark.width<=box.x+box.width+.5,inside);
    assert(mark.y>box.y && mark.y+mark.height<box.y+box.height);
    await target.focus();await page.keyboard.press('Enter');await ready(page);
    assert.equal(await page.locator('#detail-title').textContent(),await target.getAttribute('data-component'));
    assert.equal(await page.locator('#canvas').getAttribute('data-scope'),'plant');
    assert.equal(await page.locator('#preview .pin-region').count(),4);
    assert.equal(await target.evaluate(node=>node.classList.contains('selected')),true);
  }
  await page.locator('#preview .pin-region').first().click();await ready(page);
  assert(await inner.evaluate(node=>node.classList.contains('carrying')));
  assert(await outer.evaluate(node=>node.classList.contains('carrying')));
  await domains(page);
  assert.equal(await inner.count(),1);assert.equal(await outer.count(),1);
  await domains(page,'electrical');
  await outer.locator('.boundary-mark').dblclick();
  await page.waitForFunction(()=>document.querySelector('#canvas').dataset.scope==='plant/W-FIELD-1/X2/X');
  assert.equal(await page.locator('#canvas .pin-region').count(),4);
  assert.deepEqual(errors,[]);await page.close();
});


test('assembly routes stay orthogonal and connector halves meet at the wall',async()=>{
  const {page,errors}=await open('showcase');
  await view(page,'layout');
  const inspect=()=>page.evaluate(()=>{
    const failures=[];
    for (const route of document.querySelectorAll('#canvas .carrier-casing')) {
      const points=[...route.getAttribute('d').matchAll(/[ML]\s*([-\d.e]+)\s+([-\d.e]+)/g)].map(m=>[Number(m[1]),Number(m[2])]);
      for(let i=1;i<points.length;i++) if(Math.abs(points[i][0]-points[i-1][0])>0.01 && Math.abs(points[i][1]-points[i-1][1])>0.01)
        failures.push(route.parentElement.dataset.route);
    }
    const cabinet=document.querySelector('[data-equipment="plant/CAB-1"]');
    const translation=cabinet.transform.baseVal.getItem(0).matrix;
    for (const label of cabinet.querySelectorAll('[data-access-side="carrier"] .boundary-label')) {
      const box=label.getBBox(), left=box.x+translation.e, right=left+box.width,
        top=box.y+translation.f, bottom=top+box.height;
      for (const route of document.querySelectorAll('#canvas .carrier-casing')) {
        const pts=[...route.getAttribute('d').matchAll(/[ML]\s*([-\d.e]+)\s+([-\d.e]+)/g)].map(m=>[Number(m[1]),Number(m[2])]);
        for(let i=1;i<pts.length;i++) {
          const [a,b]=[pts[i-1],pts[i]];
          if(a[1]===b[1] && a[1]>top && a[1]<bottom && Math.max(a[0],b[0])>left && Math.min(a[0],b[0])<right)
            failures.push(`route crosses label ${label.textContent}`);
          if(a[0]===b[0] && a[0]>left && a[0]<right && Math.max(a[1],b[1])>top && Math.min(a[1],b[1])<bottom)
            failures.push(`route crosses label ${label.textContent}`);
        }
      }
    }
    const wall=Number(cabinet.querySelector('rect.box').getAttribute('width'));
    const inner=cabinet.querySelector('[data-component="plant/CAB-1/X11/X"] .boundary-mark');
    const outer=cabinet.querySelector('[data-component="plant/W-FIELD-1/X2/X"] .boundary-mark');
    const edge=Number(outer.getAttribute('x'))+Number(outer.getAttribute('width'));
    const offset=cabinet.transform.baseVal.getItem(0).matrix;
    const anchor={x:offset.e+edge,y:offset.f+Number(outer.getAttribute('y'))+Number(outer.getAttribute('height'))/2};
    const attached=[...document.querySelectorAll('.carrier-casing')].some(path=>[path.getPointAtLength(0),path.getPointAtLength(path.getTotalLength())].some(p=>Math.hypot(p.x-anchor.x,p.y-anchor.y)<0.01));
    return {failures,wall,insideEdge:Number(inner.getAttribute('x'))+Number(inner.getAttribute('width')),outsideEdge:Number(outer.getAttribute('x')),attached};
  });
  for(const domain of [['electrical','fluidic'],['electrical'],['fluidic']]) {
    await domains(page,...domain);
    const result=await inspect();
    assert.deepEqual(result.failures,[]);
    assert.equal(result.insideEdge,result.wall);assert.equal(result.outsideEdge,result.wall);
    assert(result.attached,'harness starts at the outer connector edge');
  }
  assert.equal(await page.locator('[data-equipment="plant/CAB-1"] .boundary-unresolved').count(),0);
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
  assert.equal(await page.locator('#detail-title').textContent(),'plant/A/X');
  assert.equal(await page.locator('[data-mate][data-component="plant/A/X"].selected').count(),1);
  assert.equal(await page.locator('[data-mate][data-component="plant/B/X"].selected').count(),0);
  await page.locator('#detail tr[data-port-id="plant/A/X:face.1"] .net-select').click();await ready(page);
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
  const original=readFileSync(join(sheet,'harness.star'),'utf8'), plug='X2 = Connector(name = "X2", ITF = Four, face = actuators, back = v, gender = "female", pinout = CONTACTS)\n';
  assert(original.includes(plug),'the showcase still has the plug this replaces');
  const harness=original.replace(plug,'')
    .replace('"A.1": v.c1, "A.2": v.c2, "A.3": v.c3, "A.4": v.c4,','"A.1": actuators.c1, "A.2": actuators.c2, "A.3": actuators.c3, "A.4": actuators.c4,')
    .replace('Heatshrink("H1"','terminate(Ferrule(FERRULE_05, on = actuators))\nHeatshrink("H1"')
    .replace('analog = io(','load("@pf/terminations.star", "Ferrule", "terminate")\nload("@hardware/ferrules.star", "FERRULE_05")\nanalog = io(');
  assert.doesNotMatch(harness,/v\.c1|"X2"/);assert.match(harness,/terminate\(Ferrule/);
  writeFileSync(join(sheet,'harness.star'),harness);
  const manifest=JSON.parse(readFileSync(join(root,'pathfinder.json'),'utf8'));
  for (const name of Object.keys(manifest.libraries||{})) manifest.libraries[name]=resolve(root,manifest.libraries[name]);
  writeFileSync(join(sheet,'pathfinder.json'),JSON.stringify(manifest));
  execFileSync(pf,['build',join(sheet,'plant.star'),'-o',join(temp,'connector-leads')]);
  const graph=JSON.parse(readFileSync(artifact('connector-leads','design.json'),'utf8'));
  const access=[...PF.index(graph).boundaries.values()].find(a=>a.scope==='plant/W-FIELD-1' && a.io==='actuators');
  assert.equal(access.kind,'leads');
  assert(!graph.derived.mates.some(mate=>mate.connectors.some(path=>path.startsWith('plant/CAB-1/X11/'))),
    'the cabinet connector the leads face mates with nothing');
  assert(graph.derived.mates.some(mate=>mate.connectors.some(path=>path.startsWith('plant/W-FIELD-1/'))),
    'while the plugs the harness keeps still do');
  assert.deepEqual(graph.derived.terminations.filter(one=>one.module==='plant/W-FIELD-1').map(one=>[one.form,one.ends.length]),
    Array(4).fill(['ferrule',1]),'each lead is crimped, as a termination rather than a part with pins');
  const {page,errors}=await open('connector-leads');await view(page,'layout');
  const cabinet=page.locator('[data-equipment="plant/CAB-1"]');
  const gap=cabinet.locator('.boundary-unresolved[data-attachment]');
  assert.equal(await gap.count(),1);
  assert.notEqual(await gap.evaluate(n=>getComputedStyle(n).strokeDasharray),'none');
  const connector=await cabinet.locator('[data-component="plant/CAB-1/X11/X"] .boundary-mark').boundingBox();
  const leads=await cabinet.locator('[data-access-side="carrier"][data-access-kind="leads"]').boundingBox();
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
      assert.notEqual(await page.locator('#detail-title').textContent(),'plant');
    }
    assert.deepEqual(errors,[]);await page.close();
  }
});


test('grouped connectivity names endpoints locally and keeps interface types out of drawing labels',async()=>{
  const {page,errors}=await open('showcase');
  const labels=await page.locator('#canvas .edge-label').allTextContents();
  for(const name of ['analog','actuators','auxiliary'])assert(labels.includes(`${name} · 4 connections`));
  assert(labels.includes('12 connections'));
  assert(!labels.some(label=>/Four|Field/.test(label)));
  const harness=await page.locator('[data-instance="plant/W-FIELD-1"] .socket-label').allTextContents();
  const junction=await page.locator('[data-instance="plant/JB-1"] .socket-label').allTextContents();
  assert(harness.includes('jb'));assert(junction.includes('field'));
  assert.deepEqual(errors,[]);await page.close();
});
