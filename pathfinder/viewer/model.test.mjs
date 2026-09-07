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

test('domain symbols share identity but keep geometry, bindings, and connectivity independent',()=>{
  const before=PF.stable(design);
  const overview=PF.projectLens(idx,'plant','overview');
  const box=overview.boxes.find(b=>b.id==='plant/FV-201');
  assert(box.symbol.grouped);
  assert.deepEqual(box.symbol.parts.map(p=>[p.domain,p.symbol.name]),[['electrical','pf.coil'],['fluidic','pf.valve']]);
  assert.equal(box.symbol.anchors.size,4);
  for(const lens of ['fluidic','electrical','harness','cabinet','pcb']) {
    const pure=PF.projectLens(idx,'plant',lens).boxes.find(b=>b.id===box.id);
    const domain=PF.lenses[lens].domain;
    assert(pure.symbol.drawn);
    assert(!pure.symbol.grouped);
    assert.deepEqual(pure.symbol.def,box.symbol.parts.find(p=>p.domain===domain).def);
    assert(pure.sockets.every(s=>s.domain===domain));
  }
  assert.equal(PF.stable(design),before);
  assert.match(PF.trace(idx,'plant/FV-201:a','plant/FV-201:A1').error,/different domains/);
  assert.match(PF.trace(idx,'plant/FV-201:a','plant/FV-201:b').error,/No unconditional/);
});

test('missing or incomplete symbols retain every contact with independent domain fallbacks',()=>{
  for(const failure of ['missing','incomplete']) {
    const data=structuredClone(design);
    if(failure==='missing') data.symbols=data.symbols.filter(s=>s.id!=='pf.coil');
    else data.instances.find(i=>i.path==='plant/FV-201').symbol.electrical.anchors={A1:'absent'};
    const index=PF.index(data);
    const box=PF.projectLens(index,'plant','overview').boxes.find(b=>b.id==='plant/FV-201');
    assert(box.symbol.grouped);
    assert.equal(box.sockets.length,4);
    assert.equal(box.symbol.anchors.size,4);
    const [electrical,fluidic]=box.symbol.parts;
    assert(!electrical.symbol.drawn);
    assert.equal(electrical.symbol.missing,failure==='missing');
    assert(fluidic.symbol.drawn);
    const pure=PF.projectLens(index,'plant','electrical').boxes.find(b=>b.id===box.id);
    assert(!pure.symbol.drawn);
    assert.equal(pure.sockets.length,2);
  }
  const legacy=structuredClone(design);
  delete legacy.symbols;
  for(const instance of legacy.instances) delete instance.symbol;
  const legacyView=PF.projectLens(PF.index(legacy),'plant','overview');
  assert(legacyView.boxes.every(b=>!b.symbol || b.symbol.parts.every(p=>!p.symbol)));
  assert.equal(legacyView.boxes.find(b=>b.id==='plant/FV-201').symbol.anchors.size,4);
});

test('project symbols use explicit anchors and lens overrides without new topology',()=>{
  const data=structuredClone(design), valve=data.instances.find(i=>i.path==='plant/FV-201');
  data.symbols.push({id:'project.actuator',width:80,height:40,draw:[{d:'M 0 20 H 80'}],anchors:{positive:[0,20],negative:[80,20]}});
  valve.symbol.pcb={name:'project.actuator',anchors:{positive:'A1',negative:'A2'}};
  const box=PF.projectLens(PF.index(data),'plant','pcb').boxes.find(b=>b.id===valve.path);
  assert(box.symbol.drawn);
  assert.equal(box.symbol.name,'project.actuator');
  assert.deepEqual([...box.symbol.anchors.values()],['positive','negative']);
  assert.equal(data.ports.length,design.ports.length);
});

test('symbol geometry changes mark users and removed objects retain their previous drawing',()=>{
  const before=structuredClone(design),after=structuredClone(design);
  after.symbols.find(s=>s.id==='pf.coil').draw=[{d:'M 0 24 H 96'}];
  after.instances=after.instances.filter(i=>i.path!=='plant/VV-202');
  const changes=PF.compare(before,after);
  assert.equal(changes.instances.get('plant/FV-201'),'changed');
  assert.equal(changes.instances.get('plant/VV-202'),'removed');
  assert(!changes.instances.has('plant/TK-100'));
  const merged=PF.index(PF.union(before,after));
  const current=PF.symbolFor(merged,merged.instances.get('plant/FV-201'),'electrical');
  const previous=PF.symbolFor(merged,merged.instances.get('plant/VV-202'),'electrical');
  assert.deepEqual(current.def.draw,[{d:'M 0 24 H 96'}]);
  assert.deepEqual(previous.def.draw,idx.symbols.get('pf.coil').draw);
  assert.notEqual(current.name,previous.name);
  assert.equal(PF.stable(before),PF.stable(design));
});

test('domain filtering removes empty boundary boxes and keeps the matching parent connection',()=>{
  for(const [lens,field] of [['fluidic','well'],['electrical','rtd']]) {
    const view=PF.projectLens(idx,'plant/TT-101',lens);
    assert.deepEqual(view.boxes.filter(b=>b.boundary).map(b=>b.field),[field]);
    assert(view.boxes.filter(b=>b.boundary).every(b=>b.sockets.length));
  }
});

test('through-segments and anchors orient both ends without changing the projected graph',()=>{
  for(const scope of ['plant/W101','plant/W-FIELD-1/W1','plant/CAB-1/X1','plant/W-FIELD-1/E1','plant/CAB-1/X10']) {
    const view=PF.projectLens(idx,scope,'electrical');
    const original=PF.stable(design);
    const sides=PF.presentationSides(idx,view.boxes,view.edges,view.sockets);
    for(const box of view.boxes.filter(b=>!b.boundary)) {
      assert(box.sockets.some(s=>sides.get(s.id)==='WEST'),scope);
      assert(box.sockets.some(s=>sides.get(s.id)==='EAST'),scope);
    }
    for(const edge of view.edges) assert.notEqual(sides.get(edge.a),sides.get(edge.b),scope);
    assert.equal(PF.stable(design),original);
  }
});
