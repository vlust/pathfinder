import test from 'node:test';
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import {readFileSync} from 'node:fs';
const require=createRequire(import.meta.url);
const PF=require('./model.js');
const ELK=require('./elk.bundled.js');
const design=JSON.parse(readFileSync(new URL('../tests/fixtures/stand-1.json',import.meta.url)));
const idx=PF.index(design);

test('trace crosses cabinet, contacts, harness, terminals, and field cable',()=>{
  const route=PF.trace(idx,'plant/TT-101/TT:1','plant/CAB-1/A_RTD:ch1.p');
  assert.equal(route.error,undefined);
  assert.equal(route.segments.length,7,'probe cable, terminal, harness cable, crimp, connector, connector, terminal');
  assert.equal(route.ports.length,16);
  assert.equal(route.steps[0].id,'plant/TT-101/TT:1');
  assert.equal(route.steps.at(-1).id,'plant/CAB-1/A_RTD:ch1.p');
  route.segments.forEach((id,i)=>{
    const segment=idx.segments.get(id);
    assert.deepEqual(new Set([segment.a,segment.b]),new Set([route.nets[i],route.nets[i+1]]));
  });
  const reverse=PF.trace(idx,'plant/CAB-1/A_RTD:ch1.p','plant/TT-101/TT:1');
  assert.deepEqual(reverse.segments,[...route.segments].reverse());
});

test('trace respects branches, isolated nets, domain boundaries, and closed equipment',()=>{
  assert.match(PF.trace(idx,'plant/FV-201:a','plant/FV-201:b').error,/No unconditional/);
  assert.match(PF.trace(idx,'plant/FV-201:a','plant/FV-201:A1').error,/different domains/);
  assert.match(PF.trace(idx,'missing','plant/FV-201:a').error,/exist/);
  assert.deepEqual(PF.trace(idx,'plant/TT-101/TT:1','plant/TT-101/TT:1').segments,[]);
  const tube=PF.trace(idx,'plant/PR-100:outlet','plant/FV-201:a');
  assert.equal(tube.segments.length,1);
});

test('drawings unfold conductors inside a product and bundle only where a connection leaves one',()=>{
  const view=PF.project(idx,'plant');
  assert(view.boxes.some(b=>b.id==='plant/CAB-1'));
  assert(!view.boxes.some(b=>b.id==='plant/W101'),'a cable linking exactly two things folds into a connection');
  assert(!view.boxes.some(b=>b.id==='plant/L-001'));
  for(const e of view.edges) assert(view.sockets.has(e.a)&&view.sockets.has(e.b));
  const harness=view.edges.filter(e=>e.label==='Field · 8 wires');
  assert.equal(harness.length,2,'cabinet and junction box each reach the harness as one bundled connection');
  assert.deepEqual([harness[0].conductors,harness[0].bundle],[8,'Field']);
  const cable=view.edges.find(e=>e.carrier==='plant/W101');
  assert.deepEqual([cable.label,cable.conductors,cable.bundle],['W101 · 2 wires',2,'Rtd2Wire']);
  const tube=view.edges.find(e=>e.carrier==='plant/L-001');
  assert.deepEqual([tube.label,tube.conductors,tube.domain],['L-001',1,'fluidic']);

  const cabinet=PF.project(idx,'plant/CAB-1');
  assert(cabinet.boxes.some(b=>b.boundary));
  assert(cabinet.boxes.some(b=>b.id==='plant/CAB-1/X1'),'a terminal strip is a place, not a connection');
  assert(cabinet.edges.every(e=>e.conductors===1),'cabinet wiring is drawn conductor by conductor');
  assert(cabinet.edges.every(e=>!e.bundle&&!/wires/.test(e.label)),'individual wires never carry an interface name');
  assert.equal(cabinet.edges.filter(e=>e.label==='rtd1_p').length,2,'the lead at the sheet edge and the wire from connector to strip');
  assert(cabinet.edges.some(e=>e.label==='card.rtd1_p'),'contacts that disagree fall back to the net name rather than a pin letter');
  const connector=cabinet.boxes.find(b=>b.id==='plant/CAB-1/X10');
  assert.equal(connector.sockets.length,16,'a connector shows every contact');
  assert(connector.sockets.every(s=>s.nets.length===1));

  const harnessView=PF.project(idx,'plant/W-FIELD-1');
  assert(!harnessView.boxes.some(b=>b.id==='plant/W-FIELD-1/W1'));
  const cores=harnessView.edges.filter(e=>e.carrier==='plant/W-FIELD-1/W1');
  assert.equal(cores.length,8,'every core of the harness cable is its own line');
  assert(cores.every(e=>e.conductors===1&&e.label.startsWith('W1 · ')));
  assert.equal(harnessView.edges.length,24,'8 leads in, 8 cores, 8 crimped ends out');
  assert(harnessView.boxes.some(b=>b.id==='plant/W-FIELD-1/E1'),'lead ends are a declared place, not a line');
  const cableSheet=PF.project(idx,'plant/W101');
  assert(cableSheet.boxes.some(b=>b.id==='plant/W101/W'),'a drawing never folds its only child away');
  assert(!cableSheet.boxes.some(b=>b.boundary&&!b.sockets.length),'an unused io group is not drawn as an empty box');

  const junction=PF.project(idx,'plant/JB-1');
  assert(junction.boxes.some(b=>b.id==='plant/JB-1/X2'),'a strip wired only to the sheet edge stays a box');
  assert(junction.edges.every(e=>e.conductors===1));
});

test('a connection lists the physical conductors it carries',()=>{
  const view=PF.project(idx,'plant');
  const cable=view.edges.find(e=>e.carrier==='plant/W101');
  const rows=PF.conductors(idx,cable);
  assert.deepEqual(rows.map(r=>r.name).sort(),['n','p']);
  assert.equal(rows[0].kind,'core');
  assert.equal(rows[0].attrs.gauge.unit,'mm2');
  assert(rows[0].attrs.colour);
  assert(rows.every(r=>r.nets.length===2&&r.nets.every(net=>idx.nets.has(net))));
  const bundleOnly=view.edges.find(e=>e.label==='Field · 8 wires');
  const bundled=PF.conductors(idx,bundleOnly);
  assert.equal(bundled.length,8,'a bundle without physical carriers lists its nets');
  assert(bundled.every(r=>r.segment===null&&r.nets.length===1));
  assert(bundled.some(r=>r.name.endsWith('rtd1_p')));
});

test('diff preserves removed records and compares object data independent of key order',()=>{
  const after=structuredClone(design);
  const victim=after.instances.find(i=>i.path==='plant/FRAME');
  after.instances=after.instances.filter(i=>i!==victim);
  after.instances.find(i=>i.path==='plant/PT-101').tag='changed';
  after.instances.push({...victim,path:'plant/NEW'});
  const diff=PF.compare(design,after);
  assert.equal(diff.instances.get('plant/FRAME'),'removed');
  assert.equal(diff.instances.get('plant/NEW'),'added');
  assert.equal(diff.instances.get('plant/PT-101'),'changed');
  assert(PF.union(design,after).instances.some(i=>i.path==='plant/FRAME'));
  assert.equal(PF.stable({a:1,b:2}),PF.stable({b:2,a:1}));
  assert.equal(PF.compare(null,after).instances.size,0);
});

test('search finds instance names, tags, part numbers, and named nets',()=>{
  const data=structuredClone(design);
  data.instances.find(i=>i.path==='plant/FRAME').part.mpn='FRAME-123';
  assert(PF.search(PF.index(data),'frame-123').some(x=>x.id==='plant/FRAME'));
  assert(PF.search(idx,'tt-101').some(x=>x.id==='plant/TT-101/TT'));
  assert(PF.search(idx,'tank_pressure').some(x=>x.kind==='nets'));
  assert.deepEqual(PF.search(idx,'  '),[]);
});

test('vendored ELK routes projected edges without network access',async()=>{
  const view=PF.project(idx,'plant');
  const graph={id:'root',layoutOptions:{'elk.algorithm':'layered'},
    children:view.boxes.map(box=>({id:box.id,width:220,height:150,ports:box.sockets.map(s=>({id:s.id,width:6,height:6}))})),
    edges:view.edges.map(e=>({id:e.id,sources:[e.a],targets:[e.b]}))};
  const result=await new ELK().layout(graph);
  assert(result.width>0&&result.height>0);
  assert(result.edges.every(e=>e.sections?.length));
});

test('identity uses authored metadata and never borrows a wrapper child type',()=>{
  assert.equal(PF.identity(idx.instances.get('plant/FV-201')).type,'Solenoid valve');
  const connector=structuredClone(idx.instances.get('plant/W-FIELD-1/X1'));
  connector.properties={};
  assert.equal(PF.identity(connector).type,'Module');
  connector.properties.viewer={kind:'connector',purpose:'Male field connector'};
  assert.deepEqual(PF.identity(connector),{type:'Connector',purpose:'Male field connector'});
  assert.equal(PF.identity({kind:'component',properties:{viewer:{kind:4,purpose:[]}}}).type,'Component');
  assert.equal(PF.identity({kind:'module',assembly:{kind:'Board'}}).type,'PCB');
});

test('lens defaults distinguish assembly context from connection domains',()=>{
  assert.equal(PF.defaultLens(idx,'plant'),'overview','a skid is not automatically fluidic');
  assert.equal(PF.defaultLens(idx,'plant/CAB-1'),'cabinet');
  assert.equal(PF.defaultLens(idx,'plant/W-FIELD-1'),'harness');
  assert.equal(PF.defaultLens(idx,'plant/TT-101'),'overview','mixed modules retain both domains');
  const data=structuredClone(design), root=data.instances.find(i=>i.path==='plant');
  root.properties.viewer={lens:'fluidic'};
  assert.equal(PF.defaultLens(PF.index(data),'plant'),'fluidic');
  root.properties.viewer.lens='__proto__';
  assert.equal(PF.defaultLens(PF.index(data),'plant'),'overview');
  root.assembly.kind='Board';
  assert.equal(PF.defaultLens(PF.index(data),'plant'),'pcb');
});

test('lenses filter contacts and connections without changing identity or connectivity',()=>{
  const before=PF.stable(design);
  for(const domain of ['electrical','fluidic']) {
    const view=PF.projectLens(idx,'plant',domain);
    const valve=view.boxes.find(box=>box.id==='plant/FV-201');
    assert(valve);
    assert.deepEqual(valve.sockets.map(s=>s.name).sort(),domain==='electrical'?['A1','A2']:['a','b']);
    assert(view.edges.every(edge=>edge.domain===domain&&view.sockets.has(edge.a)&&view.sockets.has(edge.b)));
    assert(view.hidden.edges>0);
    assert(view.boxes.some(box=>box.id==='plant/FRAME'),'unconnected physical context is retained');
    for(const socket of view.sockets.values()) assert(socket.nets.every(id=>idx.nets.get(id).domain===domain));
  }
  assert(!PF.projectLens(idx,'plant','fluidic').boxes.some(box=>box.id==='plant/CAB-1'));
  assert(PF.projectLens(idx,'plant','electrical').boxes.some(box=>box.id==='plant/CAB-1'));
  assert.equal(PF.stable(design),before);
  assert.equal(PF.trace(idx,'plant/TT-101/TT:1','plant/CAB-1/A_RTD:ch1.p').ports.length,16);
  assert.match(PF.trace(idx,'plant/FV-201:a','plant/FV-201:b').error,/No unconditional/);
});

test('authored documentation reaches the graph as plain paragraphs',()=>{
  const valve=idx.instances.get('plant/FV-201'),harness=idx.instances.get('plant/W-FIELD-1');
  assert.match(valve.doc,/^Normally closed fill valve/);
  assert.equal(PF.paragraphs(valve.doc).length,2);
  assert.match(PF.paragraphs(valve.doc)[1],/A1 and A2 are the 24 V coil\. The\ntwo domains/,'authored line breaks survive');
  assert.equal(PF.paragraphs(harness.doc).length,2);
  assert.deepEqual(PF.paragraphs(idx.instances.get('plant/HV-001').doc),[],'undocumented objects render nothing');
  assert.deepEqual(PF.paragraphs('one\n\n  \n two \n\nthree'),['one',' two ','three']);
});

test('documentation-only edits are distinguishable from connectivity changes',()=>{
  const before=structuredClone(idx.instances.get('plant/FV-201'));
  const after=structuredClone(before);after.doc='Rewritten description.';
  assert.deepEqual(PF.changedKeys(before,after),['doc']);
  after.tag='FV-202';
  assert.deepEqual(PF.changedKeys(before,after),['doc','tag']);
  assert.deepEqual(PF.changedKeys(before,structuredClone(before)),[]);
  const documented=structuredClone(before);delete documented.doc;
  assert.deepEqual(PF.changedKeys(documented,before),['doc'],'adding documentation is a documentation change');
});
