// What the browser suites share: the builds they open, the browser, and the
// helpers that read and drive a page. Each suite is its own file, so
// `node --test` runs them side by side.
import assert from 'node:assert/strict';
import {chromium} from 'playwright';
import {chmodSync, cpSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {resolve, join} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {execFileSync, spawn} from 'node:child_process';
import {createServer} from 'node:http';

import * as PF from '../src/model.ts';
import * as PFBom from '../src/bom.ts';
export const root=fileURLToPath(new URL('../../../',import.meta.url));
// Pages are assembled from the viewer as `build.mjs` bundles it into `dist`,
// not the one built into `pf`: a change to the viewer needs no cargo build.
process.env.PF_VIEWER ??= fileURLToPath(new URL('..',import.meta.url));
export const pf=process.env.PF_BIN || join(root,'pathfinder/target/debug/pf');
export const source=join(root,'examples/stand-1-configurable/plant.star');
export let browser, temp;
export const build=(out,...args)=>execFileSync(pf,['build',source,'-o',join(temp,out),...args],{encoding:'utf8'});
// CI builds the read-only example pages once for all browser processes.
// Modified fixtures and standalone runs still use the suite's own directory.
const examples=process.env.PF_TEST_EXAMPLES;
export const artifact=(dir,file)=>{
  if(examples && ['one','two','explicit','harness','cabinet-io','branched','methalox','panel'].includes(dir))
    return join(examples,dir,file);
  need(dir);return join(temp,dir,file);
};
// No check engine ships with the kernel: a build carries the requirements
// nobody verified and nothing else. Most Validation tests
// are about the view and not about any one check, so they hand the view
// findings in the shape an engine writes them. The records in the build stay
// exactly what `pf build` wrote; only `derived.findings` is replaced, in the
// saved design and in both snapshots inlined into the page.
export const inline=value=>JSON.stringify(value).replace(/&/g,'\\u0026').replace(/</g,'\\u003c').replace(/>/g,'\\u003e')
  .replace(/\u2028/g,'\\u2028').replace(/\u2029/g,'\\u2029');
export function withFindings(name,findings,previous) {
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
export const WRONG_KEY='demo-4/plug/B does not state that it mates with demo-4/receptacle/A';
export const matingFinding=(outcome,message)=>({id:'mating-interface:plant/A/X+plant/B/X',check:'mating-interface',outcome,
  subjects:['plant/A/X','plant/B/X'],message,coverage:['plant/A/X','plant/B/X'],domains:['electrical']});
export const unusedFinding={id:'conductor-fit:plant/UNUSED/X',check:'conductor-fit',outcome:'not-applicable',
  subjects:['plant/UNUSED/X'],message:'no conductor is terminated in this housing',
  coverage:['plant/UNUSED/X'],domains:['electrical']};
// The theme is one button that switches to the other theme.
export async function theme(page,name) {
  if (await page.evaluate(()=>document.documentElement.dataset.theme)!==name) await page.locator('#theme').click();
  assert.equal(await page.evaluate(()=>document.documentElement.dataset.theme),name);
}
export const setTheme=theme;
export async function ready(page) {
  await page.waitForFunction(()=>document.getElementById('canvas').dataset.render);
}
// The design a page was built with, as the page holds it.
export const designOf=async page=>JSON.parse(await page.locator('#design').textContent());
export async function open(name) {
  const page=await browser.newPage({colorScheme:'dark',viewport:{width:1600,height:1000}});
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.goto(pathToFileURL(artifact(name,'index.html')).href);await ready(page);
  return {page,errors};
}
// The browser drops from the breadcrumb; it is opened before anything in it
// is used, its search cleared.
export async function browse(page) {
  // Pressed on its mark: a press on a module above the open one opens that module.
  if (await page.locator('#browser').isHidden()) await page.locator('#scope-button svg').click();
}
export async function enter(page,id) {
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
export async function view(page,name) {
  await page.locator(`button[data-view-choice="${name}"]`).click();
  await page.waitForFunction(n=>{const c=document.getElementById('canvas');return c.dataset.render&&c.dataset.view===n;},name);
}
// An orthogonal route bends, so the centre of its bounding box is usually off
// the line. Aim at a point on the path itself, the way a reader does.
export async function clickRoute(page,selector,{count=1,hover=false}={}) {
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
  if (hover) await page.mouse.move(at.x,at.y);
  else await page.mouse.click(at.x,at.y,{clickCount:count});
}
// The schematic's one domain, chosen where the scope has both.
export async function domain(page,name) {
  const choice=page.locator(`button[data-domain-choice="${name}"]`);
  if (await choice.isVisible() && await choice.getAttribute('aria-pressed')!=='true') {await choice.click();await ready(page);}
  assert.equal(await page.locator('#canvas').getAttribute('data-domains'),name);
}
// A connector's rows as the schematic draws them, each read from the side
// its wire comes in on: how far from that edge each of its marks stands
// (null where it has none), its texts, and the ports its row holds.
export const contacts=(page,path)=>page.locator(`#canvas g[data-instance="${path}"] g.contact`).evaluateAll(rows=>rows.map(row=>{
  const width=row.closest('g[data-instance]').querySelector('rect.box').width.baseVal.value;
  const from=x=>row.dataset.wireSide==='EAST'?width-x:x;
  const span=selector=>{
    const one=row.querySelector(selector);if (!one) return null;
    const box=one.getBBox();return {from:Math.min(from(box.x),from(box.x+box.width)),to:Math.max(from(box.x),from(box.x+box.width)),y:box.y+box.height/2};
  };
  const port=one=>({port:one.dataset.portId,y:one.y.baseVal.value+one.height.baseVal.value/2});
  return {pin:row.dataset.contact,gender:row.dataset.gender,wire:row.dataset.wireSide,
    label:row.querySelector('.contact-label').textContent,number:row.querySelector('.contact-number').textContent,
    stub:span('.contact-stub'),rod:span('.contact-pin'),cup:span('.contact-socket'),ring:span('.contact-point'),
    name:span('.contact-label'),numbered:span('.contact-number'),text:[...row.querySelectorAll('text')].map(one=>one.textContent).join(' '),
    ports:[...row.querySelectorAll('rect.socket')].map(port)};
}));
// What is selected, as the drawing records it: a path, or nothing.
export const selectedPath=page=>page.locator('#canvas').getAttribute('data-selected');
// Follow the node on one pin: select its part and click its row in the
// part's Pinout table.
export async function follow(page,port) {
  const part=port.slice(0,port.lastIndexOf(':'));
  await pick(page,part);
  await page.locator('#tab-bar .tab[data-tab="Pinout"]').click();
  // A part shows one face at a time, and one with sides lists the pins of
  // the side it is shown from: the port's row is on the face it is on.
  const row=page.locator(`#tab-panel tr[data-port-id="${port}"]`).first();
  if (!await row.isVisible()) {
    for (const face of await page.locator(FACE_CHOICES).all()) {
      await face.click();await ready(page);
      if (await row.isVisible()) break;
    }
  }
  await row.locator('td:first-child').click();await ready(page);
  // These callers follow the whole node beyond the first landing.
  await page.locator('#trace-open').click();
  await page.locator('#trace-close').click();await ready(page);
}

// Select a thing by the search at the browser's head, as a reader finds a
// part that is not on the sheet in front of them.
export async function pick(page,path) {
  await browse(page);
  await page.locator('#search').fill(path);
  await page.locator(`#results button[data-result-kind="instances"][data-result-id="${path}"]`).click();await ready(page);
}
// The sidebar's zones, in order, with what the tabs and the first table hold.
export const sidebar=page=>page.evaluate(()=>({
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

// Every selection has identity and tabs, and all but a module the view
// under them: a module's view is the main one. A board keeps it, its
// layout's pads being pins to follow. A part and a module have the same four tabs in the same order;
// anything else has the table of what it is made of, About and Findings. A
// tab with nothing in it is dimmed in its place.
export const PART_TABS=['Pinout','Channels','About','Findings'];

// --- The pinout -----------------------------------------------------------------
// The sidebar as wide as the reader drags it.
export const widen=(page,width)=>page.evaluate(width=>document.documentElement.style.setProperty('--sidebar-width',`${width}px`),width);
// The pinout as it reads: the table in the current lens, its
// shown columns, its groups and its rows, in order.
export const pinout=page=>page.evaluate(()=>{
  const shown=one=>getComputedStyle(one).display!=='none';
  return [...document.querySelectorAll('#tab-panel table[data-domain]')].map(table=>{
    const rows=body=>[...body.querySelectorAll('tr:is([data-port-id],[data-io])')].map(row=>row.dataset.portId||row.dataset.io);
    return {domain:table.dataset.domain,
      headings:[...table.querySelectorAll('thead th')].map(one=>one.textContent),
      columns:[...table.querySelectorAll('thead th')].filter(shown).map(one=>one.dataset.col),
      groups:[...table.querySelectorAll('tbody.group')].map(body=>{
        const bar=body.querySelector('tr.group-bar');
        return {key:body.dataset.group,title:bar.querySelector('.group-title').textContent,
          iface:bar.querySelector('.group-iface')?.textContent||null,signal:bar.querySelector('.sig')?.textContent||null,
          off:bar.classList.contains('off'),rows:rows(body)};
      }),
      loose:[...table.querySelectorAll('tbody:not(.group)')].flatMap(rows)};
  });
});
// A row of the pinout by its pin, as it reads.
export const pinRow=(page,port)=>page.locator(`#tab-panel tr[data-port-id="${port}"]`).first().evaluate(row=>({
  pin:row.querySelector('[data-col=pin]').textContent,
  signal:[...row.querySelectorAll('[data-col=signal] .sig')].map(one=>one.textContent),
  more:row.querySelector('[data-col=signal] .more')?.textContent||null,
  via:row.querySelector('[data-col=via] .via-mark')?.dataset.via||null,
  name:row.querySelector('[data-col=via] .via-name')?.textContent||null,
  to:row.querySelector('[data-col=to]').textContent,
  net:row.querySelector('[data-col=net]').textContent,
  note:row.querySelector('[data-col=note]').textContent,
  off:row.classList.contains('off'),highlight:row.classList.contains('highlight'),className:row.className}));

// About has three blocks, always, in one order: what the sheet states of
// this instance, the values it gives it, and what is true of every instance
// of its part, the datasheet last. A block with nothing keeps its place.
export const aboutBlocks=page=>page.locator('#tab-panel .doc-block').evaluateAll(blocks=>blocks.map(block=>({
  title:block.querySelector('h3').textContent,
  text:[...block.querySelectorAll('.doc-text')].map(one=>one.textContent),
  values:[...block.querySelectorAll('dl.facts dt')].map(one=>[one.textContent,one.nextElementSibling.textContent]),
  empty:!!block.querySelector('.doc-none'),
  last:block.lastElementChild.tagName+'.'+block.lastElementChild.className,
  words:block.textContent})));

// What the viewer's state is: selection, followed node, view, domain and
// scope. A click changes the one of these its row of the brief names.
export const state=page=>page.locator('#canvas').evaluate(canvas=>({selected:canvas.dataset.selected,
  followed:canvas.dataset.followed,view:canvas.dataset.view,domains:canvas.dataset.domains,scope:canvas.dataset.scope}));
export const sidebarText=page=>page.locator('#inspector').evaluate(node=>node.innerText);

// Two clicks on one place, as a reader double-clicks.
export async function doubleClick(page,selector) {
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
export const crumbs=page=>page.locator('#crumbs .crumb').allTextContents();

// The hover text of the first mark a selector finds: the title of the
// nearest group that has one, which is what a reader sees pointing at it.
export const hoverOf=(page,selector)=>page.evaluate(selector=>{
  for (let node=document.querySelector(`#canvas ${selector}`);node && node.id!=='canvas';node=node.parentNode) {
    const title=[...node.children].find(one=>one.tagName==='title');
    if (title) return title.textContent;
  }
  return null;
},selector);

// Drag a handle by a distance, as a reader drags an edge.
export async function drag(page,selector,dx,dy) {
  const edge=await page.locator(selector).boundingBox();
  const x=edge.x+edge.width/2, y=edge.y+Math.min(edge.height/2,200);
  await page.mouse.move(x,y);await page.mouse.down();
  await page.mouse.move(x+dx,y+dy,{steps:6});await page.mouse.up();
}

// W1 and W3 link three things each, so the harness draws them as places;
// their cores are still there to be clicked, on the line into a core's end
// and on the end's row of the cable's box.

// A module is one thing, and looks it from both sides: opened with nothing
// selected, the sidebar shows what selecting it from its parent shows.
// A net is named as read from the open sheet (CAB-1.analog.c1 from plant,
// analog.c1 inside CAB-1), so a row is compared by the net it is on and
// where it goes.
// The identity's four lines as they read, without the controls in them.
export const identityLines=page=>page.locator('#identity').evaluate(node=>[...node.children].map(one=>{
  const copy=one.cloneNode(true);copy.querySelectorAll('button').forEach(control=>control.remove());return copy.textContent;}));
export const sidebarWhole=page=>page.evaluate(()=>({
  // The control that opens a module in place is only where it is drawn on
  // the parent's sheet, so it is left out of what both sides show.
  identity:[...document.querySelectorAll('#identity > *')].map(one=>{
    const copy=one.cloneNode(true);copy.querySelector('.identity-frame')?.remove();return copy.textContent;}),
  tabs:[...document.querySelectorAll('#tab-bar .tab')].map(one=>[one.dataset.tab,one.querySelector('.tab-count')?.textContent||'']),
  rows:[...document.querySelectorAll('#tab-panel tbody tr')].map(one=>
    [one.dataset.io,one.dataset.net,one.querySelector('td[data-column="To"]')?.textContent]),
}));

// `pf watch` keeps what a reader says about the design, and starts a
// session on it. T3 Code is stood in for by a script that records how it was
// called, as the real one would be on a reader's machine.
export async function watching(dir,...args) {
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
export function commentedProject(name) {
  const dir=join(temp,name);mkdirSync(dir,{recursive:true});
  writeFileSync(join(dir,'plant.star'),'Child = Module("child.star")\nComponent("K1")\nChild(name = "C")\n');
  writeFileSync(join(dir,'child.star'),'Component("X1")\n');
  return dir;
}


export async function bom(page) {
  await page.locator('button[data-view-choice="bom"]').click();
  await page.waitForFunction(()=>{const c=document.getElementById('canvas');return c.dataset.render&&c.dataset.view==='bom';});
}
export const bomRows=page=>page.locator('.bom-table tbody tr[data-bom-row] .bom-title').allTextContents();
export const bomGroups=page=>page.locator('.bom-table tbody tr.bom-group th').allTextContents();

// --- Step 3: the sidebar and the drawings read connections ------------------
// The rows of the sidebar's tables, each as its cells' text and the links
// they hold.
export const tableRows=page=>page.locator('#tab-panel table tbody tr').evaluateAll(rows=>rows.map(row=>({
  port:row.dataset.portId||row.dataset.io||null, connection:row.dataset.connection||null, unbuilt:row.dataset.unbuilt==='true',
  cells:[...row.cells].map(cell=>cell.textContent),
  nets:[...row.querySelectorAll('[data-net]')].map(one=>one.dataset.net),
  links:[...row.querySelectorAll('[data-port],[data-select]')].map(one=>one.dataset.port||one.dataset.select)})));
export const headings=page=>page.locator('#tab-panel table thead').evaluateAll(heads=>heads.map(head=>
  [...head.querySelectorAll('th')].map(cell=>cell.textContent)));
// A part's faces are chosen by the chips in the drawing's corner, or, of a
// part with sides, by the side choices in the bar over it.
export const FACE_CHOICES='#picture-faces [data-face],#side-choices [data-face]';
// The side a part with sides is shown from, chosen in the bar.
export async function side(page,name) {
  await page.locator(`#side-choices [data-side="${name}"]`).click();await ready(page);
  assert.equal(await page.locator(`#side-choices [data-side="${name}"]`).getAttribute('aria-pressed'),'true');
}
// The face shown, and the switcher's faces.
export const faces=page=>page.evaluate(choices=>({
  tabs:[...document.querySelectorAll(choices)].map(one=>one.dataset.face),
  chosen:[...document.querySelectorAll(choices)].find(one=>one.matches('[aria-selected="true"],[aria-pressed="true"]'))?.dataset.face||null,
  pictures:document.querySelectorAll('#picture-frame svg').length,
  picture:document.querySelector('#picture-frame svg')?.dataset.face||null,
  tables:document.querySelectorAll('#tab-panel table').length,
  table:document.querySelector('#tab-panel table')?.dataset.face||null}),FACE_CHOICES);
export async function searchFor(page,text,kind,id) {
  await browse(page);await page.locator('#search').fill(text);
  await page.locator(`#results button[data-result-kind="${kind}"][data-result-id="${id}"]`).click();await ready(page);
}

// --- Feature 10: a cable is one box its conductors pass through -------------
// A cable's box on the sheet shown: its rows, top to bottom, and the lines
// that run in and out of each.
export const cableOf=(page,cable)=>page.evaluate(cable=>{
  const box=document.querySelector(`#canvas g[data-instance="cable:${cable}"]`);
  if (!box) return null;
  const rows=[...box.querySelectorAll('rect.cable-row-hit')].sort((a,b)=>a.y.baseVal.value-b.y.baseVal.value);
  const lines=id=>[...document.querySelectorAll(`#canvas g[data-edge-id][data-connections="${id}"]`)].map(one=>one.dataset.edgeId.slice(-2));
  return {head:[...box.querySelectorAll('.node-title,.node-subtitle')].map(one=>one.textContent),
    rows:rows.map(row=>({id:row.dataset.conductor,name:row.getAttribute('aria-label').split(' ').pop(),lines:lines(row.dataset.conductor).sort()})),
    twists:[...box.querySelectorAll('.cable-twist')].map(one=>one.dataset.pair),
    dashed:[...box.querySelectorAll('path.screen-row')].map(one=>one.getAttribute('stroke-dasharray'))};
},cable);


// The system's Layout is the interconnect drawing: the P&ID's parts with
// their symbols, the bodies, and one line per run pf-system derived.
export const layoutOf=async(name,scope='plant')=>{
  const {page,errors}=await open(name);
  if (scope!=='plant') await enter(page,scope);
  await view(page,'layout');
  return {page,errors,system:PF.index(JSON.parse(readFileSync(artifact(name,'design.json'),'utf8'))).systems.get(scope)};
};
// The centre of each drawn part, in drawing units, by path.
export const centres=(page,selector,key)=>page.locator(selector).evaluateAll((groups,key)=>Object.fromEntries(groups.map(g=>{
  const b=g.getBBox(), m=g.transform?.baseVal?.consolidate()?.matrix;
  const frame=g.querySelector('rect.box')?.getBBox() || b;
  return [g.dataset[key],[frame.x+(m?.e||0)+frame.width/2,frame.y+(m?.f||0)+frame.height/2]];
})),key);
export const near=(a,b,tolerance=1)=>Math.hypot(a[0]-b[0],a[1]-b[1])<=tolerance;

// Every leg of a bundle, and where its line ends: each line runs from the
// leg the bundle starts at to one other leg.
export const legsOf=(page,run)=>page.locator(`#canvas g[data-run="${run}"] path.carrier-casing`).evaluateAll(paths=>
  paths.flatMap(p=>[[p.dataset.leg,p.dataset.from],[p.dataset.legTo,p.dataset.to]]).filter(([leg])=>leg));

// A point on a drawn piece of the board, where a reader would aim: the
// middle of a pad, or a point along a track.
export async function boardPoint(page,selector) {
  const target=page.locator(selector).first();
  return target.evaluate(node=>{
    const length=node.getTotalLength?.() || 0, point=length && node.tagName==='path' && node.classList.contains('track')
      ? node.getPointAtLength(Math.min(length/2,length)) : null;
    if (!point) { const box=node.getBoundingClientRect(); return {x:box.left+box.width/2,y:box.top+box.height/2}; }
    const screen=new DOMPoint(point.x,point.y).matrixTransform(node.getScreenCTM());
    return {x:screen.x,y:screen.y};
  });
}
export const FC='plant/VEHICLE/AV-1/A1';

// The sidebar's view of a part on a board: its footprint alone and its
// model alone, drawn by what draws the main view's board and its 3D.
export const zoneTabs=page=>page.locator('#picture-tabs .picture-tab').evaluateAll(tabs=>tabs.map(tab=>
  [tab.dataset.view,tab.classList.contains('nil'),tab.getAttribute('aria-selected')]));
// What the frame holds: its drawing's boxes, each pad's port and number,
// and whatever text is in it that is not a pad's number.
export const zoneDrawing=page=>page.evaluate(()=>{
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

// --- The agent ------------------------------------------------------------------
// Served by `pf watch`, the page offers an agent three tools and runs the
// calls the server hands it. The relay here is a fake: it serves the page,
// keeps the tools it is offered, hands out calls one at a time and keeps
// the reader's changes the page sends.
export async function relay(name,{answer='relay',comments=null}={}) {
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
export const act=(agent,...steps)=>agent.call('act',{steps});
// The builds the suites open. Each is made the first time a suite asks for
// it (`artifact`, `open`), into that suite's own directory, so a suite run
// alone builds only what it opens. Builds compared with one another are made
// together, in the order they compare.
const ex=name=>join(root,'examples',name,'plant.star');
const make=(sheet,out,...args)=>execFileSync(pf,['build',sheet,'-o',join(temp,out),...args]);
// A copy of an example, changed, reads the project's libraries from where
// they are.
function copyOf(example,name) {
  const copy=join(temp,name);
  cpSync(join(root,'examples',example),copy,{recursive:true});
  const manifest=JSON.parse(readFileSync(join(root,'pathfinder.json'),'utf8'));
  for (const one of Object.keys(manifest.libraries||{})) manifest.libraries[one]=resolve(root,manifest.libraries[one]);
  writeFileSync(join(copy,'pathfinder.json'),JSON.stringify(manifest));
  return copy;
}
const BUILDS=[
  [['one'],()=>build('one')],
  [['two'],()=>build('two','--config','n_probes=2','--against',artifact('one','design.json'))],
  [['removed'],()=>build('removed','--against',artifact('two','design.json'))],
  [['harness'],()=>make(ex('harnessing'),'harness')],
  [['explicit'],()=>make(ex('stand-1'),'explicit')],
  [['cabinet-io'],()=>make(ex('cabinet-io'),'cabinet-io')],
  [['branched'],()=>make(ex('branched-harness'),'branched')],
  [['library'],()=>make(join(root,'pathfinder/tests/fixtures/library-module/plant.star'),'library')],
  [['placements','removed-placements','complete-placements'],()=>{
    make(ex('layout-placements'),'placements');
    make(ex('layout-placements'),'removed-placements','--config','include_cabinet=false','--against',artifact('placements','design.json'));
    // The completed review places the one part the example leaves out. Where
    // hardware sits is a file beside the sheet, so the variant is a copy of
    // the example with that file completed.
    const completed=copyOf('layout-placements','complete-source');
    const cabinetLayout=JSON.parse(readFileSync(join(completed,'cabinet.layout.json'),'utf8'));
    cabinetLayout.placements.UNPLACED={at:[225,200]};
    writeFileSync(join(completed,'cabinet.layout.json'),JSON.stringify(cabinetLayout));
    make(join(completed,'plant.star'),'complete-placements','--against',artifact('placements','design.json'));
  }],
  [['validation','validation-fixed','validation-removed'],()=>{
    const validation=ex('validation-review');
    make(validation,'validation');
    make(validation,'validation-fixed','--config','wrong_key=false','--against',artifact('validation','design.json'));
    make(validation,'validation-removed','--config','include_pair=false','--against',artifact('validation','design.json'));
    // A pair in the wrong key, the same pair after the key is fixed, and the
    // design with the pair taken out: what a mating check would report for each.
    const wrong=[matingFinding('fail',WRONG_KEY),unusedFinding];
    withFindings('validation',wrong);
    withFindings('validation-fixed',[matingFinding('pass','demo-4/plug/A and demo-4/receptacle/A state that they mate'),unusedFinding],wrong);
    withFindings('validation-removed',[unusedFinding],wrong);
  }],
  [['bom','bom-added','bom-removed','bom-respec'],()=>{
    const bom=ex('bom-review');
    make(bom,'bom');
    make(bom,'bom-added','--config','count=3','--against',artifact('bom','design.json'));
    make(bom,'bom-removed','--config','count=1','--against',artifact('bom','design.json'));
    make(bom,'bom-respec','--config','CAB-1/W-1.spec="0.75 mm2 copper"','--against',artifact('bom','design.json'));
  }],
  // The reference cabinet.
  [['panel'],()=>make(ex('explicit-panel'),'panel')],
  [['methalox'],()=>make(ex('methalox'),'methalox')],
  [['pump-station'],()=>make(ex('pump-station'),'pump-station')],
  // A small board laid out but for one connection, read back from its
  // KiCad file.
  [['board'],()=>make(join(root,'pathfinder/tests/fixtures/board/plant.star'),'board')],
  // The reference cabinet with one distribution block given clamp by clamp
  // rather than by one argument over both.
  [['panel-clamps'],()=>{
    const clamps=copyOf('explicit-panel','panel-clamps-source');
    const sheet=readFileSync(join(clamps,'cabinet.star'),'utf8');
    const stated='x1_p3 = PT_2_5("X1.P3", p = fused,';
    assert(sheet.includes(stated));
    writeFileSync(join(clamps,'cabinet.star'),sheet.replace(stated,'x1_p3 = PT_2_5("X1.P3", p1 = fused, p2 = fused,'));
    make(join(clamps,'plant.star'),'panel-clamps');
  }],
  // The same cabinet with no wiring policy: nothing derives its wires, so
  // its nets are stated and not built.
  [['panel-unwired'],()=>{
    const unwired=copyOf('explicit-panel','panel-unwired-source');
    const policy='Cabinet(name = "CAB-EX", wiring = Wiring, layout = Layout)';
    const cabinet=readFileSync(join(unwired,'cabinet.layout.star'),'utf8');
    assert(cabinet.includes(policy));
    // `Wired` sizes a net of a wiring policy, so it goes with the policy.
    const wired='Wired(psu_p, gauge = mm2(1.5))';
    assert(cabinet.includes(wired));
    writeFileSync(join(unwired,'cabinet.layout.star'),cabinet.replace(policy,'Cabinet(name = "CAB-EX", layout = Layout)').replace(wired,''));
    make(join(unwired,'plant.star'),'panel-unwired');
  }],
  // The same cabinet on a plate too narrow for its top rail: what the rail
  // holds runs past its end.
  [['panel-overfull'],()=>{
    const overfull=copyOf('explicit-panel','panel-overfull-source');
    const plate='plate = (mm(400), mm(600))';
    const cabinet=readFileSync(join(overfull,'cabinet.layout.star'),'utf8');
    assert(cabinet.includes(plate));
    writeFileSync(join(overfull,'cabinet.layout.star'),cabinet.replace(plate,'plate = (mm(300), mm(600))'));
    make(join(overfull,'plant.star'),'panel-overfull');
  }],
  // A 19-inch rack, and the same rack with one scope left off its shelf.
  [['rack'],()=>make(ex('rack-19'),'rack')],
  [['rack-off-shelf'],()=>{
    const off=copyOf('rack-19','rack-off-shelf-source');
    const elevation=readFileSync(join(off,'rack.layout.star'),'utf8');
    assert(elevation.includes('Stack(m3, m4)'));
    writeFileSync(join(off,'rack.layout.star'),elevation.replace('Stack(m3, m4)','Stack(m3)'));
    make(join(off,'plant.star'),'rack-off-shelf');
  }],
  // A cabinet of two blocks whose type names WAGO's model as its solid and
  // draws its two terminal points as a face, one whose solid is no model,
  // and a duct and end brackets that state their own models.
  [['solids'],()=>{
    const solids=join(temp,'solids-source');
    mkdirSync(solids,{recursive:true});
    cpSync(join(root,'pathfinder/tests/fixtures/step/2002-1204_HI.stp'),join(solids,'2002-1204.stp'));
    cpSync(join(root,'pathfinder/tests/fixtures/step/cd-40x60-120.stp'),join(solids,'duct.stp'));
    writeFileSync(join(solids,'broken.stp'),'ISO-10303-21;\nnot a model\n');
    writeFileSync(join(solids,'parts.star'),[
      'load("@pf/components.star", "ComponentType", "OnRail", "Solid")',
      'load("@pf/representations.star", "terminal_face")',
      'load("@pf/generics.star", "END_BRACKET", "FEED_THROUGH_TERMINAL_BLOCK", "WIRING_DUCT")',
      'Block = ComponentType("t.Block", parent = FEED_THROUGH_TERMINAL_BLOCK, pins = {"p": ["1", "2"]}, nets = [["1", "2"]],',
      '    part = Part(width = mm(5.2), height = mm(48.45)),',
      '    solid = Solid("2002-1204.stp", right = (0, 0, 1), up = (1, 0, 0), origin = (mm(-28.55), mm(0), mm(0))),',
      '    representations = [terminal_face("t.Block", ["1", "2"], (5.2, 48.45), columns = 1, radius = 2.6,',
      '        at = {"1": (2.6, 4.3), "2": (2.6, 44.15)})],',
      '    mount = OnRail(mm(24)))',
      'Broken = ComponentType("t.Broken", parent = FEED_THROUGH_TERMINAL_BLOCK, pins = {"p": "1"},',
      '    part = Part(width = mm(5.2), height = mm(48.45)),',
      '    solid = Solid("broken.stp"), mount = OnRail(mm(24)))',
      'DUCT = ComponentType("t.Duct", parent = WIRING_DUCT, part = Part(width = mm(40), depth = mm(60), solid = Solid("duct.stp")))',
      'END = ComponentType("t.End", parent = END_BRACKET, part = Part(width = mm(5.2), height = mm(48.45),',
      '    solid = Solid("2002-1204.stp", right = (0, 0, 1), up = (1, 0, 0), origin = (mm(-28.55), mm(0), mm(0)))))'].join('\n'));
    writeFileSync(join(solids,'cabinet.star'),'load("parts.star", "Block", "Broken")\nfeed = Net("FEED")\n'+
      'x1 = Block("X1", p = feed)\nx2 = Block("X2", p = feed)\nx3 = Broken("X3", p = feed)\n');
    writeFileSync(join(solids,'cabinet.layout.star'),'load("@pf/layout.star", "LayoutPolicy", "Panel", "Rail", "Row")\n'+
      'load("parts.star", "DUCT", "END")\n'+
      'Panel(Rail(Row(x1, x2, x3)))\nCabinet(name = "CAB", layout = LayoutPolicy(duct = DUCT, end = END))\n');
    make(join(solids,'cabinet.star'),'solids');
  }],
  [['junction'],()=>{
    writeFileSync(join(temp,'junction.star'),'signal = Net("signal")\n'+
      ['X1','X2','X3','X4'].map(name=>`Component("${name}", ports = {"1": signal})`).join('\n'));
    make(join(temp,'junction.star'),'junction');
  }],
];
const made=new Set();
function need(name) {
  const group=BUILDS.find(([names])=>names.includes(name));
  if (!group||made.has(group)) return;
  made.add(group);group[1]();
}
// The suite's directory and its browser. Run alone, a suite bundles the
// viewer first; `npm test` bundles it once for all of them.
export async function setUp() {
  if (!process.env.PF_VIEWER_BUILT) execFileSync(process.execPath,[fileURLToPath(new URL('../build.mjs',import.meta.url))]);
  temp=mkdtempSync(join(tmpdir(),'pf-browser-'));
  browser=await chromium.launch({headless:true, ...(process.env.PF_BROWSER ? {executablePath:process.env.PF_BROWSER} : {})});
}
export async function tearDown() {await browser?.close();if(temp)rmSync(temp,{recursive:true,force:true});}
