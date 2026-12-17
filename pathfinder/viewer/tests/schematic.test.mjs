// Comments and documentation, then how the schematic draws: conductors, symbols, tags, zoom and pan, labels, junctions, frames and wire colours.
import test, {before, after} from 'node:test';
import assert from 'node:assert/strict';
import {cpSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {execFileSync} from 'node:child_process';
import {setUp, tearDown, root, pf, browser, temp, build, artifact, theme, ready, clickRoute, open, browse, enter, view, domain, selectedPath, follow, pick, sidebar, aboutBlocks, state, hoverOf, drag, watching, commentedProject, faces, side, near, contacts, designOf} from './browser.mjs';

before(setUp);
after(tearDown);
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
    assert.equal(await page.locator('.source-comment,.source-clear').count(),0);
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

test('a whole mate is one hairline, and opens to selectable pins without losing the trace',async()=>{
  const {page,errors}=await open('methalox');
  await domain(page,'electrical');
  await enter(page,'plant/STATION');
  const links=page.locator('#canvas path.interface-link.mated-link');
  assert.equal(await links.count(),1,'the uplink to the umbilical');
  const station='#canvas [data-instance="plant/STATION/CAB-1"] [data-interface="umbilical"]';
  const toggle=page.locator(station);
  assert.equal(await toggle.getAttribute('aria-expanded'),'false');
  const group=page.locator('#canvas g[data-edge-id]').filter({has:page.locator('.edge-hit[aria-label*="umbilical"]')});
  const members=(await group.getAttribute('data-connections')).split(' ');
  assert.equal(members.length,6);
  const width=()=>links.first().evaluate(line=>parseFloat(getComputedStyle(line).strokeWidth)*line.getScreenCTM().a);
  assert(Math.abs(await width()-1)<0.01);
  const target=await toggle.boundingBox();
  await page.mouse.move(target.x+5,target.y+5);await page.mouse.wheel(0,-350);
  await page.waitForFunction(()=>parseFloat(document.getElementById('canvas').style.getPropertyValue('--sheet-zoom'))>1);
  assert(Math.abs(await width()-1)<0.01,'zooming keeps the collapsed line quiet');
  await clickRoute(page,'#canvas .edge-hit[aria-label*="umbilical"]');await ready(page);
  assert.equal(await selectedPath(page),'','the group never selects an arbitrary member');
  assert.equal(await links.count(),0);
  assert.equal(await toggle.getAttribute('aria-expanded'),'true');
  const member=id=>`#canvas g[data-connections="${id}"] .edge-hit`;
  for (const id of members) assert.equal(await page.locator(member(id)).count(),1);
  await clickRoute(page,member(members[3]));await ready(page);
  assert.equal(await selectedPath(page),'connections:'+members[3]);
  await toggle.press('Enter');await ready(page);
  assert.equal(await links.count(),1);
  assert.equal(await group.locator('path.interface-link.selected.highlight').count(),1);
  assert.equal(await selectedPath(page),'connections:'+members[3]);
  await toggle.click();await ready(page);
  assert.equal(await page.locator('#canvas path.mated-link.selected').count(),1);
  await enter(page,'plant');
  assert.equal(await page.locator('#canvas .interface-link').count(),0);
  const umbilical=page.locator('#canvas g[data-edge-id]:is([data-connections*="plant/W-UMB-1/"],[data-connections*="plant/connection:mate."])');
  assert.equal(await umbilical.count(),18,'six wires and both sets of contacts');
  assert.deepEqual(errors,[]);await page.close();
});

test('hover shortcuts follow the pin or wire under the pointer without a click',async()=>{
  const {page,errors}=await open('one');
  await domain(page,'electrical');
  const graph=await designOf(page), port='plant/TT-101:1';
  const node=graph.derived.nodes.find(n=>n.ports.includes(port));
  const wire=graph.derived.conductors.find(c=>[...c.a.lands,...c.b.lands].includes(port)).id;
  const count=async()=>Number(await page.locator('#canvas').getAttribute('data-highlighted'));
  const dialog=page.locator('#trace'), before=await state(page);
  await page.locator(`#canvas rect.socket[data-port-id="${port}"]`).hover({timeout:5000});
  assert.deepEqual(await state(page),before,'hover alone is passive');
  await page.keyboard.press('t');
  assert.equal(await dialog.isVisible(),false);
  assert.equal(await count(),node.ports.length);
  assert.equal(await selectedPath(page),before.selected);
  await page.keyboard.press('t');
  assert.equal(await count(),2);
  await page.keyboard.press('Escape');
  await clickRoute(page,`#canvas g[data-connections="${wire}"] .edge-hit`,{hover:true});
  await page.keyboard.press('Shift+t');
  assert.equal(await dialog.isVisible(),true);
  assert.equal(await count(),node.ports.length);
  await page.keyboard.press('Escape');
  await page.keyboard.press('t');
  assert.equal((await state(page)).followed,wire);
  assert.equal(await count(),2);
  assert.equal(await selectedPath(page),before.selected);
  // Off the drawing the original shortcut still works on the last highlight.
  await page.mouse.move(1,1);
  await page.keyboard.press('t');
  assert.equal(await count(),node.ports.length);
  assert.deepEqual(errors,[]);await page.close();
});

test('T toggles the full node in place and Shift+T opens the trace from a pin or wire',async()=>{
  const {page,errors}=await open('one');
  await domain(page,'electrical');
  const graph=await designOf(page), port='plant/TT-101:1';
  const node=graph.derived.nodes.find(n=>n.ports.includes(port));
  const wire=graph.derived.conductors.find(c=>[...c.a.lands,...c.b.lands].includes(port)).id;
  const lit=()=>page.locator('#canvas g[data-connections]:has(.edge.highlight)').evaluateAll(rows=>
    [...new Set(rows.map(r=>r.dataset.connections))]);
  const count=async()=>Number(await page.locator('#canvas').getAttribute('data-highlighted'));
  await page.locator(`#canvas rect.socket[data-port-id="${port}"]`).dispatchEvent('click');await ready(page);
  assert.deepEqual(await lit(),[wire]);
  assert.equal(await count(),2);
  const toggle=page.locator('#trace-toggle'), dialog=page.locator('#trace');
  assert.equal(await toggle.textContent(),'Highlight node');
  await toggle.click();
  assert.equal(await dialog.isVisible(),false);
  assert.equal(await count(),node.ports.length);
  assert.equal(await toggle.textContent(),'Direct only');
  await toggle.click();
  assert.deepEqual(await lit(),[wire]);
  assert.equal(await count(),2);
  await page.locator('#trace-open').click();
  assert.equal(await count(),node.ports.length);
  assert(node.ports.length>2);
  await page.locator('#trace-close').click();
  await page.locator(`#canvas g[data-connections="${wire}"] .edge-hit`).first().dispatchEvent('click');await ready(page);
  assert.deepEqual(await lit(),[wire]);
  assert.equal(await count(),2);
  await page.keyboard.press('t');
  assert.equal(await dialog.isVisible(),false);
  assert.equal(await count(),node.ports.length);
  assert.equal(await selectedPath(page),'connections:'+wire);
  await page.keyboard.press('t');
  assert.deepEqual(await lit(),[wire]);
  assert.equal((await state(page)).followed,wire);
  await page.keyboard.press('Shift+t');
  assert.equal(await dialog.isVisible(),true);
  assert.equal(await count(),node.ports.length);
  await page.keyboard.press('Escape');
  assert.equal(await dialog.isVisible(),false);
  assert.equal(await count(),node.ports.length,'closing the window keeps the highlight');
  await page.keyboard.press('t');
  assert.deepEqual(await lit(),[wire]);
  await page.keyboard.press('Escape');
  assert.equal(await count(),0);
  // On the unwired side of the terminal the pin follows just its local net.
  await enter(page,'plant/CAB-1');
  const logical='plant/CAB-1/A_RTD:1', net=graph.ports.find(p=>p.id===logical).net;
  await page.locator(`#canvas rect.socket[data-port-id="${logical}"]`).dispatchEvent('click');await ready(page);
  assert.equal(await count(),graph.ports.filter(p=>p.net===net).length);
  assert(await count()<node.ports.length);
  const direct=await count();
  await page.keyboard.press('t');
  assert.equal(await count(),node.ports.length);
  await page.keyboard.press('t');
  assert.equal(await count(),direct);
  await browse(page);
  await page.locator('#search').press('t');
  await page.locator('#search').press('Shift+T');
  assert.equal(await count(),direct);
  assert.equal(await page.locator('#search').inputValue(),'tT','typing in search leaves the trace closed');
  assert.equal(await page.locator('#trace').isVisible(),false);
  assert.deepEqual(errors,[]);await page.close();
});

test('drawings show individual conductors, and a click on a conductor selects it',async()=>{
  const {page,errors}=await open('one');
  const label=text=>page.locator('#canvas text.edge-label').filter({hasText:text}).first();
  await enter(page,'plant/W-FIELD-1');
  assert.equal(await page.locator('#canvas g[data-edge-id]').count(),24,'the mates in, and each conductor into its cable and out to the leads');
  assert.equal(await page.locator('#canvas text.edge-label').count(),0,'neither a mate nor a conductor is labelled: its look says what it is');
  assert.equal(await page.locator('#canvas g[data-instance="plant/W-FIELD-1/X1"] rect.socket').count(),16);
  // A conductor's row selects and highlights just that conductor.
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
  assert.equal(await page.locator('#canvas g[data-instance="@boundary:do"].on-trace').count(),0,
    'an unrelated boundary stays dim even though it belongs to the same module');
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
  // The strip X1 is a module from the hardware library, entered like any other.
  const scopes=['plant','plant/CAB-1','plant/CAB-1/X1','plant/W-FIELD-1'];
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
  // A generic connector is drawn as its contacts, each named by its pin.
  const connector=page.locator('#canvas g[data-instance="plant/CAB-1/X10"]');
  const named=await connector.locator('.contact-label').allTextContents();
  assert(named.includes('X10-3'),JSON.stringify(named));
  await strip.screenshot({path:join(root,'out/viewer-allocated-strip.png')});
  // A module's Connections are its io, never the pins of the blocks inside.
  await strip.locator('rect.box').click();await ready(page);
  assert.equal(await page.locator('#tab-panel tr[data-port-id]').count(),0);
  assert(await page.locator('#tab-panel tr[data-io]').count()>0);
  // The strip is a module from the hardware library, and is entered like any other.
  await enter(page,'plant/CAB-1/X1');
  assert((await page.locator('#canvas g[data-instance^="plant/CAB-1/X1/"]').count())>0);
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
      wire:point.dataset.flagConductor,destination:point.querySelector('.flag-destination')?.textContent,
      lines:point.querySelectorAll('text').length}));
    return {frames,lines,flags};
  });
  assert.deepEqual(drawn.frames.map(frame=>frame.name),
    ['Mains entry','24 V supply','Vehicle charging','Umbilical','Skid power','Skid loops','Controller','Operator door']);
  assert.match(drawn.frames[1].doc,/^G1 makes 24 V DC from the mains/);
  assert(drawn.lines.length);
  assert.deepEqual(drawn.lines.filter(line=>line.frames.length!==1).map(line=>line.id),[],'every line stays in one frame');
  // A wire spans two frames. Each half names the other end's physical port.
  const wire='plant/STATION/CAB-1/connection:W5';
  const halves=drawn.lines.filter(line=>line.id.startsWith(`edge:${wire}@`));
  assert.equal(halves.length,2);
  assert.notDeepEqual(halves[0].frames,halves[1].frames);
  const fused=drawn.flags.filter(flag=>flag.label==='+24V-F');
  assert(fused.length>=2);
  assert(fused.every(flag=>flag.wire ? flag.lines===2 && flag.destination : flag.lines===1),JSON.stringify(fused));
  assert(fused.some(flag=>/24 V supply/.test(flag.title)));
  const ends=fused.filter(flag=>flag.wire===wire);
  assert.equal(ends.length,2);
  const conductor=(await designOf(page)).derived.conductors.find(c=>c.id===wire);
  const destinations=[...conductor.a.lands,...conductor.b.lands].map(id=>id.slice('plant/STATION/CAB-1/'.length));
  assert.deepEqual(ends.map(flag=>flag.destination).sort(),destinations.sort());
  const flags=page.locator(`#canvas g[data-flag-conductor="${wire}"]`);
  const lit=()=>page.locator('#canvas g[data-connections]:has(.edge.highlight)').evaluateAll(rows=>
    [...new Set(rows.map(r=>r.dataset.connections))].sort());
  await flags.first().locator('.flag-destination').hover({timeout:5000});
  await page.keyboard.press('t');
  assert((await lit()).length>1);
  await page.keyboard.press('t');
  assert.deepEqual(await lit(),[wire]);
  await page.mouse.move(1,1);
  for(const [i,target] of ['.flag-destination','.net-tag-label'].entries()) {
    await flags.nth(i).locator(target).dispatchEvent('click');await ready(page);
    assert.deepEqual(await lit(),[wire]);
    assert.equal(await flags.evaluateAll(nodes=>nodes.filter(n=>n.classList.contains('highlight')).length),2);
    assert.equal(await page.locator('#canvas g.interruption.highlight').count(),2);
    await page.keyboard.press('t');await ready(page);
    assert.equal(await page.locator('#trace').isVisible(),false);
    assert((await lit()).length>1);
    await page.keyboard.press('Shift+t');
    await page.locator('#trace-close').click();await ready(page);
    await page.keyboard.press('t');
    assert.deepEqual(await lit(),[wire]);
  }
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
      // A comb branches as a unit. Independent conductors on the same
      // circuit can cross without making that crossing a splice.
      const nets=group.dataset.bridge?[`bridge:${group.dataset.bridge}`]:
        group.querySelector('.wire-paint')?[group.dataset.edgeId]:group.dataset.nets.split(' ');
      return {id:group.dataset.edgeId,nets,points,eased};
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
  for (const scope of ['plant/STATION/CAB-1','plant/VEHICLE/LOX monitoring/Pressure','plant']) {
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
  // requirements. The third needs load current and cable resistance.
  // Beside them is what the cabinet's layout concluded,
  // what the generic field devices' pins state (nothing), the eight
  // field-cable ends there, which nothing says how to finish, and the ten
  // generics placed whose part is not chosen yet.
  const {page,errors}=await open('cabinet-io');
  assert.equal(await page.locator('#count-fail').getAttribute('aria-label'),'0 failed');
  assert.equal(await page.locator('#count-insufficient').getAttribute('aria-label'),'27 insufficient');
  await view(page,'validation');
  assert.equal(await page.locator('[data-region="sidebar"]').isVisible(),true,'the sidebar keeps its place');
  assert.deepEqual(await page.locator('[data-finding-row]').filter({hasText:'voltage-drop'}).locator('.validation-outcome').allTextContents(),
    ['Incomplete']);
  const text=await page.locator('#report').innerText();
  assert.match(text,/plant\/W103 voltage-drop needs current in A, resistance_per_km in ohms per core/);
  assert(!text.includes('every subject is at most 5000 mm'));
  await page.getByLabel('Outcome',{exact:true}).selectOption('all');await ready(page);
  const all=await page.locator('#report').innerText();
  assert.match(all,/every subject is at most 5000 mm/);
  assert.match(all,/no two subjects are connected/);
  await page.locator('.review-batch button').filter({hasText:'Wire terminations'}).first().click();await ready(page);
  assert.match(await page.locator('#report').innerText(),/plant\/connection:W101\.1#a lands on plant\/TT-101:1 and nothing says how it is finished/);
  // A finding expands in the report; the things it is about select there.
  await page.locator('[data-finding-row]').filter({hasText:'voltage-drop'}).locator('button').click();await ready(page);
  assert.equal(await page.locator('.validation-detail-row').count(),1);
  await page.locator('#report [data-finding-subject="plant/W103"]').first().click();await ready(page);
  assert.equal(await selectedPath(page),'plant/W103');
  assert.equal(await page.locator('#canvas').getAttribute('data-view'),'validation','selecting never changes the view');
  // Inside the cabinet nothing was stated, and its wires were derived.
  await enter(page,'plant/CAB-IO');
  await page.locator('.review-counts .pass').click();await ready(page);
  await page.locator('.review-batch button').filter({hasText:'Conductor fit'}).click();await ready(page);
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
  // The sides are chosen in the bar over the frame, each by its name.
  assert.deepEqual(await page.locator('#side-choices .side-choice').allTextContents(),['Mating face','Wire entry']);
  const region=id=>page.locator(`#picture .pin-region[data-port="${id}"]`);
  assert.match(await region('3').getAttribute('class'),/highlight/);
  assert.doesNotMatch(await region('1').getAttribute('class'),/highlight/);
  const at=async id=>Number(await region(id).getAttribute('cx'));
  const mating=await at('3');
  await side(page,'wire-entry');
  // The other side of one part: the shape moves, the port does not.
  assert.notEqual(await at('3'),mating);
  assert.match(await region('3').getAttribute('class'),/highlight/);
  // The schematic marks the same port.
  assert.match(await page.locator('#canvas rect.socket[data-port-id="plant/DATA-LINK/X1:3"]').getAttribute('class'),/highlight/);
  // The reader keeps the side they chose while reading other parts.
  await pick(page,'plant/DATA-LINK/W1');await pick(page,'plant/DATA-LINK/X1');
  assert.equal(await page.locator('#side-choices .side-choice[aria-pressed=true]').textContent(),'Wire entry');
  assert.deepEqual(errors,[]);await page.close();
});

test('a connector is drawn as its contacts: the wire in on a stub under its name, and the contact, a pin\'s circle or a socket\'s cup',async()=>{
  const {page,errors}=await open('methalox');
  await enter(page,'plant');await domain(page,'electrical');
  const design=await designOf(page);
  const widthOf=path=>page.locator(`#canvas g[data-instance="${path}"] rect.box`).first().evaluate(one=>one.width.baseVal.value);
  // The station's insert X1 has pins, the vehicle's plug P1 sockets.
  for (const [path,gender,name] of [['plant/W-UMB-1/X1','male','X1'],['plant/W-UMB-1/P1','female','P1']]) {
    const rows=await contacts(page,path), width=await widthOf(path);
    const mating=design.instances.find(one=>one.path===path).aspects.mating;
    const faces=[...mating.cavities];
    // One row per contact, in the contacts' order, at the card's pitch.
    assert.deepEqual(rows.map(one=>one.pin),faces.sort((a,b)=>a.localeCompare(b,undefined,{numeric:true})),path);
    rows.slice(1).forEach((row,i)=>assert.equal(Math.round(row.ports[0].y-rows[i].ports[0].y),24,`${path} ${row.pin}`));
    for (const row of rows) {
      const said=JSON.stringify(row);
      assert.equal(row.gender,gender,said);
      assert.equal(row.label,`${name}-${row.pin}`,said);
      // Its name is its one text, and says nothing of sides: the symbol
      // says which side is which by itself.
      assert.equal(row.text,row.label,said);
      assert.doesNotMatch(row.text,/face|back/,said);
      // The contact is one mark at the stub's end: a pin a circle, a
      // socket a cup, never both, and no other circle on the row.
      const mark=gender==='male'?row.rod:row.cup;
      assert.equal(gender==='male'?row.cup:row.rod,null,said);
      assert.equal(row.ring,null,said);
      assert(row.stub.from<1 && Math.abs(row.stub.to-mark.from)<1,said);
      if (gender==='male') assert(Math.abs(mark.to-mark.from-7)<1.5,said);
      else assert(Math.abs(mark.to-mark.from-5)<1.5,said);
      assert(Math.abs(mark.y-row.ports[0].y)<.5,said);
      // What mates with it meets it at the row's far edge, right at the mark.
      assert(Math.abs(mark.to-width)<1.5,`${said} ${width}`);
      // The name stands over the stub.
      assert(row.name.y<row.ports[0].y && row.name.to<=row.stub.to+.5,said);
    }
  }
  const pin=await page.locator('#canvas g[data-instance="plant/W-UMB-1/X1"] path.contact-pin').first().evaluate(one=>parseFloat(getComputedStyle(one).strokeWidth));
  const stub=await page.locator('#canvas g[data-instance="plant/W-UMB-1/X1"] path.contact-stub').first().evaluate(one=>parseFloat(getComputedStyle(one).strokeWidth));
  assert(pin>stub,`a pin's circle is drawn heavier than its stub: ${pin} and ${stub}`);
  // A contact can be picked from either half. Its name lights with the pin.
  const [first]=(await contacts(page,'plant/W-UMB-1/P1')).filter(row=>row.ports.length===2);
  await page.locator(`#canvas rect.socket[data-port-id="${first.ports[0].port}"]`).dispatchEvent('click');await ready(page);
  const lit=page.locator('#canvas g[data-instance="plant/W-UMB-1/P1"] g.contact.highlight');
  assert.deepEqual(await lit.evaluateAll(rows=>rows.map(one=>one.dataset.contact)),[first.pin]);
  assert.match(await lit.locator('.contact-label').getAttribute('class'),/highlight/);
  await page.locator('#canvas g[data-instance="plant/W-UMB-1/X1"]').screenshot({path:join(root,'out/viewer-connector-male.png')});
  await page.locator('#canvas g[data-instance="plant/W-UMB-1/P1"]').screenshot({path:join(root,'out/viewer-connector-female.png')});
  // A connector that states no gender has no mark: its stub runs the
  // whole row, to where it mates.
  const housing=await open('harness');
  await enter(housing.page,'plant/MATED-PAIR');
  const width=await housing.page.locator('#canvas g[data-instance="plant/MATED-PAIR/X1"] rect.box').first().evaluate(one=>one.width.baseVal.value);
  for (const row of await contacts(housing.page,'plant/MATED-PAIR/X1')) {
    assert.equal(row.gender,'unstated');
    assert.equal(row.rod,null);assert.equal(row.cup,null);assert.equal(row.ring,null);
    assert(Math.abs(row.stub.to-width)<1,JSON.stringify(row));
  }
  assert.deepEqual(errors,[]);assert.deepEqual(housing.errors,[]);
  await page.close();await housing.page.close();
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

test('every picture pf render takes of a sheet is cut from one drawing of it',async()=>{
  const {page,errors}=await open('rack');
  // Each shot shown twice, as pf render shows it again once the page is
  // sized to it; the canvas's ticket is the drawing it was cut from.
  const drawn=await page.evaluate(async()=>{
    const {shots}=window.pfRender.plan({views:['schematic']});
    const seen=[];
    for (const shot of shots) for (const _ of [1,2]) {
      await window.pfRender.show(shot);
      seen.push([`${shot.scope} ${shot.domain}`,document.getElementById('canvas').dataset.render]);
    }
    return seen;
  });
  const sheets=new Map();
  for (const [sheet,ticket] of drawn) sheets.set(sheet,new Set([...(sheets.get(sheet)||[]),ticket]));
  assert.ok(drawn.length>sheets.size*2,'a sheet has blocks');
  for (const [sheet,tickets] of sheets) assert.equal(tickets.size,1,`${sheet} was drawn ${tickets.size} times`);
  assert.deepEqual(errors,[]);await page.close();
});
