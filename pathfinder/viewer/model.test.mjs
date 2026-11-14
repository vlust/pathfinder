import test from 'node:test';
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
const require=createRequire(import.meta.url);
const PF=require('./model.js');
const ELK=require('./elk.bundled.js');
const design=JSON.parse(readFileSync(new URL('../tests/fixtures/stand-1.json',import.meta.url)));
const idx=PF.index(design);
// A build written by hand, shaped as `pf build` writes it: the kernel's three
// records, the types table, and the derived section. Every instance gets the
// fields every instance record has.
function written({root='p',instances=[],ports=[],nets=[],types={},derived={}}={}) {
  return {version:2,root,
    instances:instances.map(one=>({parent:null,attributes:{},io:{},aspects:{},...one})),
    ports,nets,types,
    derived:{nodes:[],boundaries:[],conductors:[],mates:[],findings:[],...derived}};
}
// A conductor as the build derives it: both ends resolved to the nets they sit on.
const conductor=(instance,a,b,attributes={})=>({instance,
  a:{name:'a',net:a,lands:[]},b:{name:'b',net:b,lands:[]},attributes});

test('opening a leaf preserves its own component and ports through domain filtering',()=>{
  const leaf = design.instances.find(one => one.kind === 'component' && idx.instancePorts.get(one.path)?.length);
  const before = PF.stable(design);
  const projected = PF.projectSchematic(idx, leaf.path, PF.DOMAINS);
  assert.deepEqual(projected.boxes.map(one => one.id), [leaf.path]);
  assert.deepEqual([...projected.sockets.values()].flatMap(one => one.ports).sort(),
    idx.instancePorts.get(leaf.path).map(one => one.id).sort());
  assert.equal(PF.projectSchematic(idx, leaf.path, []).boxes.length, 0);
  assert.equal(PF.stable(design), before);
});

test('Layout distinguishes placement data, route data, an empty layout and missing board geometry',()=>{
  const context = {PFUI:{localName: path => path.split('/').at(-1)}, PF, ELK, module:{exports:{}}};
  runInNewContext(readFileSync(new URL('./layout.js',import.meta.url),'utf8'),context);
  const {capability} = context.module.exports;
  const graph = written({instances:[{path:'p',kind:'module',aspects:{assembly:{kind:'cabinet'}}},
    {path:'p/X',parent:'p',kind:'component'}, {path:'p/M',parent:'p',kind:'component'}],
    derived:{arrangements:[{assembly:'p',measured:false,placed:{'p/X':{at:[-20,30],rotation:90}}}]}});
  const choose = () => {
    const current = PF.index(graph);
    return capability({merged:idx,snapshotFor:()=>current},'p');
  };
  // A layout in millimetres is the panel as built, drawn to scale; what it
  // leaves without a place is the build's own list.
  graph.derived.arrangements[0].measured=true;graph.derived.arrangements[0].unplaced=['p/M'];
  let result = choose();
  assert.equal(result.provider,'panel');
  assert.equal(result.availability,'partial');
  assert.equal(result.arranged.assembly,'p');
  graph.derived.arrangements[0].measured=false;delete graph.derived.arrangements[0].unplaced;
  result = choose();
  assert.equal(result.provider,'placements');
  assert.equal(result.availability,'partial');
  assert.deepEqual(Array.from(result.unplaced,one=>one.path),['p/M']);
  assert.equal(result.loom.points[0].rotation,90);
  graph.instances.push({path:'p/M/A',parent:'p/M',kind:'component'},
    {path:'p/M/B',parent:'p/M',kind:'component'});
  graph.derived.arrangements[0].placed['p/M/A']={at:[80,0]};
  assert.deepEqual(Array.from(choose().unplaced,one=>one.path),['p/M/B'],
    'placing one child of a module does not silently place its siblings');
  graph.instances[0].aspects.assembly.kind='harness';
  assert.equal(choose().provider,'loom');
  graph.instances[0].aspects.assembly.kind='cabinet';
  graph.instances.splice(1);graph.derived.arrangements[0].placed={};
  assert.equal(choose().availability,'ready','explicit empty data is still available');
  graph.instances[0].aspects.assembly.kind='board';graph.derived.arrangements=[];
  result=choose();
  assert.equal(result.availability,'unavailable');
  assert.match(result.reason,/Board layout not available/);
});

test('crossings mark authored joins with dots and leave every other crossing plain',()=>{
  const context = {PFUI:{cachedLayout:()=>null}, PF, ELK, module:{exports:{}}};
  runInNewContext(readFileSync(new URL('./schematic.js',import.meta.url),'utf8'),context);
  const {crossings} = context.module.exports;
  const edge = (id,nets) => ({id,nets,domain:'electrical',count:1});
  const a = edge('a',['shared']), b = edge('b',['other']);
  const route = (id,points) => ({id,sections:[{startPoint:points[0],bendPoints:points.slice(1,-1),endPoint:points.at(-1)}]});
  const horizontal = route('a',[{x:0,y:20},{x:80,y:20}]);
  const vertical = route('b',[{x:40,y:0},{x:40,y:40}]);
  const map = new Map([['a',a],['b',b]]);
  let result = crossings([horizontal,vertical],map);
  assert.equal(result.junctions.length,0,'separate nets only cross');
  assert.equal(result.paths.get(horizontal.sections[0]),'M0,20 L80,20','a crossing leaves both wires straight');
  assert.equal(result.bridges,undefined,'nothing jumps');
  b.nets = ['shared'];
  result = crossings([horizontal,vertical],map);
  assert.equal(result.junctions.length,1);
  assert.deepEqual([result.junctions[0].x,result.junctions[0].y],[40,20]);
  const branch = route('b',[{x:0,y:20},{x:40,y:20},{x:40,y:40}]);
  assert.equal(crossings([horizontal,branch],map).junctions.length,1,'shared trunk gets a dot at the branch');
  b.bundle = 'multi';
  assert.equal(crossings([horizontal,vertical],map).junctions.length,0,'a bundle is not one joined conductor');
  b.bundle = null; b.nets = ['other'];
  const bend = route('a',[{x:0,y:20},{x:40,y:20},{x:40,y:60}]);
  assert.match(crossings([bend,vertical],map).paths.get(bend.sections[0]),/L32,20 Q40,20 40,28/,'a corner is eased');
});

// A potential is the derived node: every net a part's own net joins. The
// viewer follows one by clicking, so what it highlights is exactly this set.
test('derived potentials span cabinet, contacts, harness, terminals, and field cable',()=>{
  const node=id=>idx.netNode.get(idx.ports.get(id).net);
  const probe=node('plant/TT-101:1');
  assert.equal(probe.id,node('plant/CAB-1/A_RTD:1').id,'probe wiring reaches the card');
  // A ferrule is how a core's end is finished, not a part with pins: the
  // core lands on the junction-box terminal itself.
  assert.equal(probe.ports.length,14);
  assert.equal(probe.nets.filter(net=>!idx.joins.has(net)).length,7,'seven nets between parts');
  assert.equal(probe.nets.length,13,'and the nets inside the parts it runs through');
  assert(probe.ports.includes('plant/W-FIELD-1/W1/7:b')&&probe.ports.includes('plant/JB-1/X2/7:a'));
  assert.notEqual(node('plant/FV-201:a').id,node('plant/FV-201:b').id,'closed equipment is not continuity');
  assert.notEqual(node('plant/FV-201:a').id,node('plant/FV-201:A1').id,'domains never share a potential');
  assert.equal(node('plant/PR-100:outlet').id,node('plant/FV-201:a').id,'a tube joins the ports at its ends');
});

test('drawings unfold conductors inside a product and bundle only where a connection leaves one',()=>{
  const view=PF.project(idx,'plant');
  assert(view.boxes.some(b=>b.id==='plant/CAB-1'));
  assert(!view.boxes.some(b=>b.id==='plant/W101'),'a cable linking exactly two things folds into a connection');
  assert(!view.boxes.some(b=>b.id==='plant/L-001'));
  for(const e of view.edges) assert(view.sockets.has(e.a)&&view.sockets.has(e.b));
  const harness=view.edges.filter(e=>e.bundle==='Field' && e.count===8);
  assert.equal(harness.length,2,'cabinet and junction box each reach the harness as one bundled connection');
  assert.deepEqual([harness[0].count,harness[0].bundle],[8,'Field']);
  // Every field cable lands on component pins at both ends, so each is drawn
  // wire by wire and named after the interface field it carries. A bundle is
  // re-formed only where a connection reaches a product drawn elsewhere, as the
  // harness above does. The probe is drawn no differently from the transmitter.
  for(const carrier of ['plant/W101','plant/W102','plant/W103','plant/W104']) {
    const wires=view.edges.filter(e=>e.carrier===carrier);
    assert.equal(wires.length,2,`${carrier} draws both of its wires`);
    assert(wires.every(e=>e.count===1&&e.label.startsWith(carrier.split('/')[1]+' · ')));
    for (const wire of wires) for (const id of [wire.a,wire.b])
      assert.equal(view.sockets.get(id).nets.length,1,`${carrier}: separate conductors never share a bundled pin`);
    assert.equal(new Set(wires.flatMap(wire=>[wire.a,wire.b])).size,4,`${carrier}: each of the two wires has its own endpoints`);
  }
  const tube=view.edges.find(e=>e.carrier==='plant/L-001');
  assert.deepEqual([tube.label,tube.count,tube.domain],['L-001',1,'fluidic']);

  const cabinet=PF.project(idx,'plant/CAB-1');
  assert(cabinet.boxes.some(b=>b.boundary));
  assert(cabinet.boxes.some(b=>b.id==='plant/CAB-1/X1'),'a terminal strip is a place, not a connection');
  assert(cabinet.edges.every(e=>e.count===1),'cabinet wiring is drawn conductor by conductor');
  assert(cabinet.edges.every(e=>!e.bundle&&!/wires/.test(e.label)),'individual wires never carry an interface name');
  // A connector's physical pin (`face.7`) names no circuit, so every wire
  // reaching one is named after its net; on either side of a terminal the two
  // wires keep their own names at one potential.
  for (const name of ['x10.rtd1_p','back.rtd1_p','card.rtd1_p'])
    assert.equal(cabinet.edges.filter(e=>e.label===name).length,1,name);
  assert(!cabinet.edges.some(e=>/^face\.|^back\.\d/.test(e.label)),'contacts that disagree fall back to the net name rather than a pin');
  const connector=cabinet.boxes.find(b=>b.id==='plant/CAB-1/X10');
  assert.equal(connector.sockets.length,16,'a connector shows every contact');
  assert(connector.sockets.every(s=>s.nets.length===1));

  const harnessView=PF.project(idx,'plant/W-FIELD-1');
  assert(!harnessView.boxes.some(b=>b.id==='plant/W-FIELD-1/W1'));
  const cores=harnessView.edges.filter(e=>e.carrier==='plant/W-FIELD-1/W1');
  assert.equal(cores.length,8,'every core of the harness cable is its own line');
  assert(cores.every(e=>e.count===1&&e.label.startsWith('W1 · ')));
  assert.equal(harnessView.edges.length,16,'8 leads in, 8 cores out to the leads');
  assert(cores.every(e=>e.b.startsWith('socket:@boundary:jb:')),'each core is itself a lead: its crimped end is a termination, not a place');
  assert.deepEqual(harnessView.boxes.filter(b=>!b.boundary).map(b=>b.id),['plant/W-FIELD-1/X1']);
  const cableSheet=PF.project(idx,'plant/W101');
  // A cable is a module of cores. Drawn on its own, folding every core away
  // would leave only the sheet's edges, so its cores stay boxes.
  assert.deepEqual(cableSheet.boxes.filter(b=>!b.boundary).map(b=>b.id),['plant/W101/1','plant/W101/2']);
  assert(!cableSheet.boxes.some(b=>b.boundary&&!b.sockets.length),'an unused io group is not drawn as an empty box');

  const junction=PF.project(idx,'plant/JB-1');
  assert(junction.boxes.some(b=>b.id==='plant/JB-1/X2'),'a strip wired only to the sheet edge stays a box');
  assert(junction.edges.every(e=>e.count===1));
});

test('a connection lists the physical conductors it carries',()=>{
  const view=PF.project(idx,'plant');
  const rows=view.edges.filter(e=>e.carrier==='plant/W101').flatMap(edge=>PF.conductors(idx,edge));
  assert.deepEqual(rows.map(r=>r.name).sort(),['n','p']);
  assert.equal(rows[0].kind,'core');
  assert.equal(rows[0].attrs.gauge.unit,'mm2');
  assert(rows[0].attrs.colour);
  assert(rows.every(r=>r.nets.length===2&&r.nets.every(net=>idx.nets.has(net))));
  const bundleOnly=view.edges.find(e=>e.bundle==='Field' && e.count===8);
  const bundled=PF.conductors(idx,bundleOnly);
  assert.equal(bundled.length,8,'a bundle without physical carriers lists its nets');
  assert(bundled.every(r=>r.conductor===null&&r.nets.length===1));
  assert(bundled.some(r=>r.name.endsWith('rtd1_p')));
});

test('diff preserves removed records and compares object data independent of key order',()=>{
  const after=structuredClone(design);
  const victim=after.instances.find(i=>i.path==='plant/FRAME');
  after.instances=after.instances.filter(i=>i!==victim);
  after.instances.find(i=>i.path==='plant/PT-101').attributes.tag='changed';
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
  data.instances.find(i=>i.path==='plant/FRAME').aspects.part.mpn='FRAME-123';
  assert(PF.search(PF.index(data),'frame-123').some(x=>x.id==='plant/FRAME'));
  assert(PF.search(idx,'tt-101').some(x=>x.id==='plant/TT-101'));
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
  // A wrapper module with its presentation cleared is a module, whatever its
  // children are.
  const strip=structuredClone(idx.instances.get('plant/CAB-1/X1'));
  delete strip.aspects.presentation;
  assert.equal(PF.identity(strip).type,'Module');
  strip.aspects.presentation={kind:'connector',purpose:'Male field connector'};
  assert.deepEqual(PF.identity(strip),{type:'Connector',purpose:'Male field connector'});
  // A generic connector is a component and says what it is through its part.
  assert.deepEqual(PF.identity(idx.instances.get('plant/W-FIELD-1/X1')),{type:'Connector',purpose:'male mating connector'});
  assert.equal(PF.identity({kind:'component',aspects:{presentation:{kind:4,purpose:[]}}}).type,'Component');
  assert.equal(PF.identity({kind:'module',aspects:{assembly:{kind:'board'}}}).type,'PCB');
});

test('legacy authored domains seed initialization without assembly-based resets',()=>{
  const data=structuredClone(design), root=data.instances.find(i=>i.path==='plant');
  delete root.aspects.presentation;
  assert.deepEqual([...PF.initialDomains(PF.index(data),'plant')],PF.DOMAINS);
  root.aspects.presentation={lens:'fluidic'};
  assert.deepEqual([...PF.initialDomains(PF.index(data),'plant')],['fluidic']);
  root.aspects.presentation.lens='__proto__';root.aspects.assembly.kind='board';
  assert.deepEqual([...PF.initialDomains(PF.index(data),'plant')],PF.DOMAINS);
});

test('domains filter contacts and connections without changing identity or connectivity',()=>{
  const before=PF.stable(design);
  for(const domain of ['electrical','fluidic']) {
    const view=PF.projectSchematic(idx,'plant',[domain]);
    const valve=view.boxes.find(box=>box.id==='plant/FV-201');
    assert(valve);
    assert.deepEqual(valve.sockets.map(s=>s.name).sort(),domain==='electrical'?['A1','A2']:['a','b']);
    assert(view.edges.every(edge=>edge.domain===domain&&view.sockets.has(edge.a)&&view.sockets.has(edge.b)));
    assert(view.hidden.edges>0);
    assert(view.boxes.some(box=>box.id==='plant/FRAME'),'unconnected physical context is retained');
    for(const socket of view.sockets.values()) assert(socket.nets.every(id=>idx.nets.get(id).domain===domain));
  }
  assert(!PF.projectSchematic(idx,'plant',['fluidic']).boxes.some(box=>box.id==='plant/CAB-1'));
  assert(PF.projectSchematic(idx,'plant',['electrical']).boxes.some(box=>box.id==='plant/CAB-1'));
  assert.equal(PF.stable(design),before);
  assert.equal(idx.netNode.get(idx.ports.get('plant/TT-101:1').net).ports.length,14,'a lens never changes a potential');
});

test('a domain set filters presentation only, and all four states are meaningful',()=>{
  const before=PF.stable(design);
  const both=PF.projectSchematic(idx,'plant',PF.DOMAINS);
  assert.deepEqual(both.hidden,{boxes:0,edges:0},'both domains hide nothing');
  assert.deepEqual(PF.stable(PF.projectSchematic(idx,'plant',PF.DOMAINS).boxes.map(b=>b.id)),
    PF.stable(both.boxes.map(b=>b.id)),'an authored lens is read as the domain set it meant');
  for(const domain of PF.DOMAINS) {
    const one=PF.projectSchematic(idx,'plant',[domain]);
    assert.deepEqual(PF.stable(one.boxes.map(b=>b.id)),PF.stable(PF.projectSchematic(idx,'plant',[domain]).boxes.map(b=>b.id)));
    assert(one.edges.every(edge=>edge.domain===domain));
    assert(one.boxes.length<both.boxes.length || one.edges.length<both.edges.length);
  }
  // Neither domain is a state of its own: the connections go and the objects
  // the graph classifies in neither domain stay, so the sheet is not a lie.
  const neither=PF.projectSchematic(idx,'plant',[]);
  assert.deepEqual(neither.edges,[],'no domain, no connections');
  assert.equal(neither.sockets.size,0,'and no contacts to click');
  assert(neither.boxes.some(box=>box.id==='plant/FRAME'),'physical context with no connections remains');
  assert(neither.boxes.every(box=>!PF.instanceDomains(idx,box.instance.path).length),
    'everything left is classified in neither domain');
  assert.equal(neither.hidden.boxes,both.boxes.length-neither.boxes.length,'what is hidden is counted, not forgotten');
  assert.equal(PF.stable(design),before,'no filter writes to the graph');
  assert.equal(idx.netNode.get(idx.ports.get('plant/TT-101:1').net).ports.length,14,
    'and no filter changes a potential');
  // Unknown or hostile domain names are not a third domain.
  assert.deepEqual([...PF.domainSet(['electrical','__proto__','plumbing'])],['electrical']);
  assert.deepEqual([...PF.domainSet(undefined)],[]);
});

test('a design opens on both domains unless its author named one',()=>{
  assert.deepEqual([...PF.initialDomains(idx,'plant')],PF.DOMAINS,'no declaration is not a preference');
  const data=structuredClone(design), root=data.instances.find(i=>i.path==='plant');
  root.aspects.presentation={lens:'fluidic'};
  assert.deepEqual([...PF.initialDomains(PF.index(data),'plant')],['fluidic']);
  root.aspects.presentation.lens='__proto__';
  assert.deepEqual([...PF.initialDomains(PF.index(data),'plant')],PF.DOMAINS);
  // An assembly kind says where hardware lives. It seeded a lens once; it is
  // not a standing instruction about which domains a reader may see.
  root.aspects.presentation={};
  root.aspects.assembly.kind='cabinet';
  assert.deepEqual([...PF.initialDomains(PF.index(data),'plant')],PF.DOMAINS);
});

// Where a module's io is reached is derived by the build: the ports on each
// side of the net. What kind of place that is, and what to call it, the
// viewer reads from what those ports belong to. These tests are about that
// reading, and about two builds never being resolved against each other.
const reached = ({io={}, housings=['plant/CAB-1/X10'], ports=[], boundaries=[]}) => {
  const port=(path,net)=>{const [instance,name]=path.split(':');return {id:path,instance,name,net,domain:'electrical'};};
  const nets=[...new Set([...Object.values(io),...ports.map(([,net])=>net)])];
  return written({root:'plant',instances:[{path:'plant',kind:'module'},
      {path:'plant/CAB-1',parent:'plant',kind:'module',io},
      ...housings.map(path=>({path,parent:'plant/CAB-1',kind:'component',aspects:{mating:{face:['face']}}})),
      {path:'plant/CAB-1/K1',parent:'plant/CAB-1',kind:'component'},
      {path:'plant/W',parent:'plant',kind:'component'}],
    ports:ports.map(([path,net])=>port(path,net)),
    nets:nets.map(id=>({id,owner:'plant',domain:'electrical',name:id})),
    derived:{boundaries}});
};
const reach = (field,net,inside,outside=[]) => ({module:'plant/CAB-1',field,net,inside,outside});
const twoWays = () => reached({io:{'x10.p':'n1','x10.q':'n2','spare.p':'n4'},
  ports:[['plant/CAB-1/X10:face.1','n1'],['plant/CAB-1/X10:face.2','n2'],['plant/W:1','n1']],
  boundaries:[reach('x10.p','n1',['plant/CAB-1/X10:face.1'],['plant/W:1']),
    reach('x10.q','n2',['plant/CAB-1/X10:face.2']),reach('spare.p','n4',[])]});

test('boundary access is indexed by its own identity and by the module it belongs to',()=>{
  const idx = PF.index(twoWays());
  assert.equal(idx.boundaries.size,2);
  assert.deepEqual(PF.boundariesOf(idx,'plant/CAB-1').map(a=>a.io),['spare','x10']);
  assert.deepEqual(PF.boundariesOf(idx,'plant'),[],'a boundary belongs to one module only');
  const x10 = PF.boundariesOf(idx,'plant/CAB-1').find(a=>a.io==='x10');
  assert.equal(idx.boundaries.get(x10.id),x10);
  // Contacts of a mating housing are a connector, reached at that housing.
  assert.equal(x10.kind,'connector');
  assert.equal(PF.boundaryName(x10),'X10.face');
  assert.deepEqual(x10.owners,['plant/CAB-1/X10']);
  // Every field is a contact, whether or not anything outside lands on it.
  assert.deepEqual(x10.contacts.map(c=>[c.field,c.port,c.wired]),
    [['p','plant/CAB-1/X10:face.1',true],['q','plant/CAB-1/X10:face.2',false]]);
  assert.deepEqual(PF.exposedContacts(x10).map(c=>c.label),['1','2']);
  // An io nothing inside reaches is still a way in, named by the io itself.
  const spare = PF.boundariesOf(idx,'plant/CAB-1').find(a=>a.io==='spare');
  assert.equal(spare.kind,'interface');
  assert.equal(PF.boundaryName(spare),'CAB-1.spare');
  assert.equal(PF.accessKind(spare.kind),'Interface');
  assert.equal(PF.accessKind('entry'),'Entry');
});

test('a build carries where each io is reached and which connectors mate, derived and never declared',()=>{
  // Nothing in the sheets says where the cabinet's io is reached. The build
  // derives it: the ports on that net inside the module, and those outside.
  const reach = (module,field) => design.derived.boundaries.find(one=>one.module===module && one.field===field);
  const x10 = reach('plant/CAB-1','x10.fill_out');
  assert.deepEqual(x10.inside,['plant/CAB-1/X10:face.3']);
  assert.deepEqual(x10.outside,['plant/W-FIELD-1/X1:face.3']);
  assert.equal(idx.ports.get(x10.inside[0]).net,x10.net,'a boundary names the net its ports are actually on');
  // The junction box is reached at a terminal, and the harness lands a
  // core on it, its ferrule a termination rather than a pin: the same
  // derivation, with no entry or re-export rule.
  const field = reach('plant/JB-1','field.fill_out');
  assert.deepEqual([field.inside,field.outside],[['plant/JB-1/X2/3:a'],['plant/W-FIELD-1/W1/3:b']]);
  // The harness sees the cabinet's connector from its own side of that net.
  assert.deepEqual(reach('plant/W-FIELD-1','cab.fill_out').inside,['plant/W-FIELD-1/X1:face.3']);
  assert.equal(design.derived.boundaries.filter(one=>one.module==='plant/CAB-1').length,8);
  assert.deepEqual(design.derived.boundaries.filter(one=>one.module==='plant'),[],'the root declares no io');
  // One pair, because two faces sit on the same nets.
  assert.deepEqual(idx.mates.map(mate=>mate.connectors),[['plant/CAB-1/X10','plant/W-FIELD-1/X1']]);
  // Inside the cabinet the io net is called what the cabinet calls it.
  assert.equal(PF.netName(idx,x10.net,'plant/CAB-1'),'x10.fill_out');
  assert.equal(PF.netName(idx,x10.net,'plant'),'CAB-1.x10.fill_out');
});

// Kernel v2 has no declared access: where a module's io is reached is
// derived, and what kind of place that is follows from what is reached. The
// next two tests, and the harness-plug one near the end of this file, read
// that derived answer.
test('the stand resolves its real boundaries into the identities the drawing uses',()=>{
  // The reviewed build carries the kernel's derived boundaries, so these
  // contacts are the design's own ports and none the viewer invented.
  const cabinet = PF.boundariesOf(idx,'plant/CAB-1');
  assert.equal(cabinet.length,1);
  assert.equal(PF.boundaryName(cabinet[0]),'X10.face');
  assert.equal(PF.accessKind(cabinet[0].kind),'Connector');
  assert.equal(cabinet[0].contacts.length,8);
  for (const contact of cabinet[0].contacts) {
    const port = idx.ports.get(contact.port);
    assert(port,`${contact.port} is one of the design's own ports`);
    assert.equal(contact.net,port.net,'and carries the net that port is actually on');
    assert.equal(contact.instance,port.instance);
  }
  // An entry is how the box is reached; the terminals are what is behind it,
  // and they belong to eight separate blocks rather than one invented object.
  // The box is reached from the field side and from the instruments' side;
  // every io something outside lands on is a way in.
  const ways = PF.boundariesOf(idx,'plant/JB-1');
  assert.deepEqual(ways.map(way=>way.io),['do','field','loop','rtd']);
  const junction = ways.find(way=>way.io==='field');
  assert.equal(junction.kind,'entry');
  assert.equal(junction.termination,'terminals');
  assert.equal(junction.owners.length,8);
  assert(junction.owners.every(path=>idx.instances.has(path)));
  // The harness reaches the cabinet and the box by different physical means,
  // and neither access claims the two halves mate.
  assert.deepEqual(PF.boundariesOf(idx,'plant/W-FIELD-1').map(a=>a.kind),['connector','leads']);
  const shared = new Set(PF.boundariesOf(idx,'plant/W-FIELD-1')[0].contacts.map(c=>c.port));
  assert(!cabinet[0].contacts.some(c=>shared.has(c.port)),
    'two halves on one net are still two pieces of hardware');
  // What has no io has no boundary.
  assert.deepEqual(PF.boundariesOf(idx,'plant'),[]);
  assert.deepEqual(PF.boundariesOf(idx,'plant/TT-101'),[]);
});

test('the physical projection makes carriers connections and keeps their membership',()=>{
  const plan = PF.interconnect(idx,'plant');
  const carrier = name => plan.carriers.find(one=>one.id === `plant/${name}`);
  const body = name => plan.bodies.find(one=>one.id === `plant/${name}`);
  // A harness is a body in the drawing that answers connectivity and a bundle
  // in the one that answers assembly. That difference is the whole point.
  assert(carrier('W-FIELD-1'),'the harness is a carrier here');
  assert(!body('W-FIELD-1'));
  assert(PF.project(idx,'plant').boxes.some(box=>box.id === 'plant/W-FIELD-1'),
    'and connectivity still draws it as the object it is');
  assert(body('CAB-1') && body('JB-1'),'the cabinets are places, not connections');
  assert.equal(carrier('W-FIELD-1').kind,'harness');
  assert.equal(carrier('W101').kind,'cable');
  assert.equal(carrier('L-001').kind,'cable','a tube is a connection too');

  // Each end lands where a declaration on both sides names the same nets.
  const ends = carrier('W-FIELD-1').ends;
  assert.equal(ends.length,2);
  assert.deepEqual(ends.map(end=>end.at),['plant/CAB-1','plant/JB-1']);
  assert.deepEqual(ends.map(end=>PF.boundaryName(idx.boundaries.get(end.atAccess))),['X10.face','X2.a']);
  assert.deepEqual(ends.map(end=>PF.boundaryName(end.access)),['X1.face','W-FIELD-1.jb'],
    'and the carrier keeps its own end as well as the one it reaches');
  // What lands on a boundary is recorded from both sides, and says nothing
  // about whether the two housings mate.
  const facing = plan.facing.get(idx.boundaries.get(ends[0].atAccess).id);
  assert.deepEqual(facing.map(one=>one.carrier),['plant/W-FIELD-1']);

  // Membership is the carrier's own subtree, not everything on its potentials.
  const members = carrier('W-FIELD-1').members;
  assert.equal(members.conductors.length,8);
  assert([...members.ports].every(id=>PF.within(idx.ports.get(id).instance,'plant/W-FIELD-1')));
  const cabinetPort = idx.design.ports.find(port=>PF.within(port.instance,'plant/CAB-1'));
  assert(!members.ports.has(cabinetPort.id),
    'a shared potential does not pull the cabinet into the harness');
  // A cable's shield returns inside itself and is not a place the cable goes.
  assert.deepEqual(carrier('W101').ends.map(end=>end.at),['plant/TT-101','plant/JB-1']);
});


test('comparison keeps each snapshot resolved on its own instead of merging them',()=>{
  // X10 is replaced by X20 on the same io; Y stays and gains a contact.
  const before = reached({io:{'x10.p':'n1','other.p':'n3'},housings:['plant/CAB-1/X10','plant/CAB-1/Y'],
    ports:[['plant/CAB-1/X10:face.1','n1'],['plant/CAB-1/Y:face.1','n3']],
    boundaries:[reach('x10.p','n1',['plant/CAB-1/X10:face.1']),reach('other.p','n3',['plant/CAB-1/Y:face.1'])]});
  const after = reached({io:{'x10.p':'n1','other.p':'n3','other.q':'n5'},housings:['plant/CAB-1/X20','plant/CAB-1/Y'],
    ports:[['plant/CAB-1/X20:face.1','n1'],['plant/CAB-1/Y:face.1','n3'],['plant/CAB-1/Y:face.2','n5']],
    boundaries:[reach('x10.p','n1',['plant/CAB-1/X20:face.1']),reach('other.p','n3',['plant/CAB-1/Y:face.1']),
      reach('other.q','n5',['plant/CAB-1/Y:face.2'])]});
  const merged = PF.index(PF.union(before,after));
  const named = idx => Object.fromEntries([...idx.boundaries.values()].map(a=>[PF.boundaryName(a),a]));
  assert.deepEqual(Object.keys(named(merged)).sort(),['X10.face','X20.face','Y.face']);
  // A removed connector resolves to its own old ports rather than borrowing
  // the ports of whatever now stands in its place.
  assert.deepEqual(named(merged)['X10.face'].contacts.map(c=>c.port),['plant/CAB-1/X10:face.1']);
  assert.equal(named(merged)['Y.face'].contacts.length,2,
    'where both builds resolve it, the current answer is the one shown');
  assert.equal(named(PF.index(before))['Y.face'].contacts.length,1,
    'and each build keeps its own membership independently');
});

test('authored documentation reaches the graph as plain paragraphs',()=>{
  const valve=idx.instances.get('plant/FV-201'),harness=idx.instances.get('plant/W-FIELD-1');
  assert.match(PF.doc(idx,valve),/^Normally closed solenoid valve/);
  assert.equal(PF.paragraphs(PF.doc(idx,valve)).length,2);
  assert.match(PF.paragraphs(PF.doc(idx,valve))[1],/A1 and A2 are the 24 V coil\. The\ntwo domains/,'authored line breaks survive');
  assert.equal(PF.paragraphs(PF.doc(idx,harness)).length,2);
  assert.deepEqual(PF.paragraphs(PF.doc(idx,idx.instances.get('plant/HV-001'))),[],'undocumented objects render nothing');
  assert.deepEqual(PF.paragraphs('one\n\n  \n two \n\nthree'),['one',' two ','three']);
});

test('documentation-only edits are distinguishable from connectivity changes',()=>{
  // Documentation belongs to the type. Rewriting it marks every instance of
  // that type as changed, and changes no field of their records.
  const after=structuredClone(design), valve=after.instances.find(i=>i.path==='plant/FV-201');
  after.types[valve.type].doc='Rewritten description.';
  assert.equal(PF.compare(design,after).instances.get('plant/FV-201'),'changed');
  assert.deepEqual(PF.changedKeys(idx.instances.get('plant/FV-201'),valve),[]);
  assert.notEqual(PF.presented(design,valve).doc,PF.presented(after,valve).doc);
  valve.attributes={...valve.attributes,tag:'FV-202'};
  assert.deepEqual(PF.changedKeys(idx.instances.get('plant/FV-201'),valve),['attributes']);
  assert.deepEqual(PF.changedKeys(valve,structuredClone(valve)),[]);
});

test('domain symbols share identity but keep geometry, bindings, and connectivity independent',()=>{
  const before=PF.stable(design);
  const overview=PF.projectSchematic(idx,'plant',PF.DOMAINS);
  const box=overview.boxes.find(b=>b.id==='plant/FV-201');
  assert(box.symbol.grouped);
  assert.deepEqual(box.symbol.parts.map(p=>[p.domain,p.symbol.name]),[['electrical','pf.coil'],['fluidic','pf.valve']]);
  assert.equal(box.symbol.anchors.size,4);
  for(const lens of ['fluidic','electrical']) {
    const pure=PF.projectSchematic(idx,'plant',[lens]).boxes.find(b=>b.id===box.id);
    const domain=lens;
    assert(pure.symbol.drawn);
    assert(!pure.symbol.grouped);
    assert.deepEqual(pure.symbol.def,box.symbol.parts.find(p=>p.domain===domain).def);
    assert(pure.sockets.every(s=>s.domain===domain));
  }
  assert.equal(PF.stable(design),before);
  const node=id=>idx.netNode.get(idx.ports.get(id).net).id;
  assert.notEqual(node('plant/FV-201:a'),node('plant/FV-201:A1'),'shared geometry never joins domains');
  assert.notEqual(node('plant/FV-201:a'),node('plant/FV-201:b'));
});

// The symbols a build's types carry, by name.
const symbolsOf = data => new Map(Object.values(data.types||{}).flatMap(type=>Object.entries(type.symbols||{})));
// The stand is the reviewed example, so a component that still falls back to a
// labelled box there is a gap in the symbol library rather than a design choice.
test('every connected component in the stand is drawn as a schematic symbol',()=>{
  const drawn=box=>box.symbol && (box.symbol.grouped
    ? box.symbol.parts.every(part=>part.symbol?.drawn) : box.symbol.drawn);
  for(const scope of ['plant','plant/TT-101']) {
    for(const box of PF.projectSchematic(idx,scope,PF.DOMAINS).boxes) {
      if(box.boundary||box.instance?.kind!=='component'||!box.sockets.length) continue;
      assert(drawn(box),`${box.id} falls back to a labelled box`);
    }
  }
  const named=symbolsOf(design);
  for(const id of ['pf.regulator','pf.hand-valve','pf.supply','pf.vent','pf.transmitter','pf.loop.2wire','pf.rtd','pf.well'])
    assert(named.has(id),`${id} is missing from the library`);
  // The two field instruments are the same kind of thing and are drawn the same
  // way: one component, one grouped drawing, a process lane and a signal lane.
  const boxes=PF.projectSchematic(idx,'plant',PF.DOMAINS).boxes;
  for(const [id,parts] of [['plant/TT-101',['pf.rtd','pf.well']],['plant/PT-101',['pf.loop.2wire','pf.transmitter']]]) {
    const box=boxes.find(box=>box.id===id);
    assert.equal(box.instance.kind,'component',`${id} is one component, not a wrapper around one`);
    assert.deepEqual(box.symbol.parts.map(part=>part.symbol.name),parts);
  }
});

test('every symbol places its anchors on its own border',()=>{
  for(const [id,def] of symbolsOf(design)) {
    assert(def.width>0&&def.height>0,`${id} has no size`);
    for(const [name,[x,y]] of Object.entries(def.anchors)) {
      assert(x===0||y===0||x===def.width||y===def.height,`${id} anchor ${name} is not on the border`);
      assert(x>=0&&y>=0&&x<=def.width&&y<=def.height,`${id} anchor ${name} is outside the symbol`);
    }
  }
});

test('missing or incomplete symbols retain every contact with independent domain fallbacks',()=>{
  for(const failure of ['missing','incomplete']) {
    const data=structuredClone(design);
    if(failure==='missing') for(const type of Object.values(data.types)) delete type.symbols?.['pf.coil'];
    else data.instances.find(i=>i.path==='plant/FV-201').aspects.presentation.symbol.electrical.anchors={A1:'absent'};
    const index=PF.index(data);
    const box=PF.projectSchematic(index,'plant',PF.DOMAINS).boxes.find(b=>b.id==='plant/FV-201');
    assert(box.symbol.grouped);
    assert.equal(box.sockets.length,4);
    assert.equal(box.symbol.anchors.size,4);
    const [electrical,fluidic]=box.symbol.parts;
    assert(!electrical.symbol.drawn);
    assert.equal(electrical.symbol.missing,failure==='missing');
    assert(fluidic.symbol.drawn);
    const pure=PF.projectSchematic(index,'plant',['electrical']).boxes.find(b=>b.id===box.id);
    assert(!pure.symbol.drawn);
    assert.equal(pure.sockets.length,2);
  }
  const plain=structuredClone(design);
  for(const type of Object.values(plain.types)) delete type.symbols;
  for(const instance of plain.instances) delete instance.aspects.presentation?.symbol;
  const plainView=PF.projectSchematic(PF.index(plain),'plant',PF.DOMAINS);
  assert(plainView.boxes.every(b=>!b.symbol || b.symbol.parts.every(p=>!p.symbol)));
  assert.equal(plainView.boxes.find(b=>b.id==='plant/FV-201').symbol.anchors.size,4);
});

test('project symbols use explicit anchors and lens overrides without new topology',()=>{
  // The overview is the one lens whose name is not a connection domain, so it
  // is where a drawing can differ from the one its own domain sheet uses.
  const data=structuredClone(design), valve=data.instances.find(i=>i.path==='plant/HV-001');
  data.types[valve.type].symbols['project.actuator']={id:'project.actuator',width:80,height:40,draw:[{d:'M 0 20 H 80'}],anchors:{inlet:[0,20],outlet:[80,20]}};
  valve.aspects.presentation.symbol.overview={name:'project.actuator',anchors:{inlet:'a',outlet:'b'}};
  const idx2=PF.index(data);
  const box=PF.projectSchematic(idx2,'plant',PF.DOMAINS).boxes.find(b=>b.id===valve.path);
  assert(box.symbol.drawn);
  assert.equal(box.symbol.name,'project.actuator');
  assert.deepEqual([...box.symbol.anchors.values()],['inlet','outlet']);
  assert.equal(PF.projectSchematic(idx2,'plant',['fluidic']).boxes.find(b=>b.id===valve.path).symbol.name,
    'pf.hand-valve','a domain sheet keeps its own drawing');
  assert.equal(data.ports.length,design.ports.length);
});

test('symbol geometry changes mark users and removed objects retain their previous drawing',()=>{
  const before=structuredClone(design),after=structuredClone(design);
  for(const type of Object.values(after.types)) if(type.symbols?.['pf.coil']) type.symbols['pf.coil'].draw=[{d:'M 0 24 H 96'}];
  after.instances=after.instances.filter(i=>i.path!=='plant/VV-202');
  const changes=PF.compare(before,after);
  assert.equal(changes.instances.get('plant/FV-201'),'changed');
  assert.equal(changes.instances.get('plant/VV-202'),'removed');
  assert(!changes.instances.has('plant/TK-100'));
  const merged=PF.index(PF.union(before,after));
  const current=PF.symbolFor(merged,merged.instances.get('plant/FV-201'),'electrical');
  const previous=PF.symbolFor(merged,merged.instances.get('plant/VV-202'),'electrical');
  assert.deepEqual(current.def.draw,[{d:'M 0 24 H 96'}]);
  assert.deepEqual(previous.def.draw,PF.symbolFor(idx,idx.instances.get('plant/VV-202'),'electrical').def.draw,
    'removed hardware keeps the drawing it had');
  assert.equal(PF.stable(before),PF.stable(design));
});

test('domain filtering removes empty boundary boxes and keeps the matching parent connection',()=>{
  // The junction box leaves its sheet on four separate electrical circuits.
  const electrical=PF.projectSchematic(idx,'plant/JB-1',['electrical']).boxes.filter(box=>box.boundary);
  assert.deepEqual(electrical.map(box=>box.field).sort(),['do','field','loop','rtd']);
  assert(electrical.every(box=>box.sockets.length));
  assert.deepEqual(PF.projectSchematic(idx,'plant/JB-1',['fluidic']).boxes.filter(box=>box.boundary),[],
    'a lens no contact reaches draws no boundary box at all');
});

test("a part's own nets and anchors orient both ends without changing the projected graph",()=>{
  for(const scope of ['plant/W101','plant/W-FIELD-1/W1','plant/CAB-1/X1','plant/W-FIELD-1/E1','plant/CAB-1/X10']) {
    const view=PF.projectSchematic(idx,scope,['electrical']);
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

test('physical endpoint labels resolve through wrappers without replacing circuit identity',()=>{
  const view=PF.projectSchematic(idx,'plant/CAB-1',['electrical']);
  const strip=view.boxes.find(b=>b.id==='plant/CAB-1/X1');
  const socket=strip.sockets.find(s=>s.name==='a.fill_out');
  assert.equal(socket.label,'3:a');
  assert.deepEqual(socket.physicalPorts,['plant/CAB-1/X1/3:a']);
  // The generic connector is one component: its sockets are its physical pins
  // and they bind its own symbol.
  const connector=view.boxes.find(b=>b.id==='plant/CAB-1/X10');
  assert(connector.symbol.drawn,'physical pin names bind the connector symbol');
  assert(connector.sockets.some(s=>s.name==='back.3'));
  assert(view.edges.some(e=>e.label==='back.fill_out'),'a wire to a physical pin keeps its net name');
  const ambiguous=structuredClone(design);
  ambiguous.ports.push({...idx.ports.get('plant/CAB-1/X1/3:a'),id:'plant/CAB-1/X1/3:extra',name:'extra'});
  const projected=PF.project(PF.index(ambiguous),'plant/CAB-1');
  const fanout=projected.boxes.find(b=>b.id===strip.id).sockets.find(s=>s.name==='a.fill_out');
  assert.equal(fanout.label,undefined,'a fan-out must not be labelled as one arbitrary pin');
  assert.equal(fanout.physicalPorts.length,2);
});

test('wire colours preserve stripe order and reject unknown metadata safely',()=>{
  assert.deepEqual(PF.wireColour('WHBU').colours,['#ffffff','#2469d8']);
  assert.deepEqual(PF.wireColour('BU/WH').colours,['#2469d8','#ffffff']);
  assert.equal(PF.wireColour('GN/YE').colours.length,2);
  for(const value of [null,{},'','BUX','url(https://example.com)']) assert.deepEqual(PF.wireColour(value).colours,[]);
});

test('conductor colour follows the conductor, never transitive potentials or bundles',()=>{
  // R and K are wires and T is a terminal between them. Each conductor's ends
  // sit on the nets an edge is drawn between.
  const port=(component,name,net)=>({id:`${component}:${name}`,instance:component,name,net,domain:'electrical'});
  const idx=PF.index(written({instances:[{path:'p',kind:'module'},
      ...['R','T','K'].map(name=>({path:`p/${name}`,parent:'p',kind:'component'}))],
    ports:[port('p/R','1','a'),port('p/R','2','b'),port('p/T','1','b'),port('p/T','2','c'),port('p/K','1','c'),port('p/K','2','d')],
    nets:['a','b','c','d'].map(id=>({id,owner:'p',domain:'electrical',name:id})),
    derived:{conductors:[conductor('p/R','a','b',{colour:'RD'}),conductor('p/K','c','d',{colour:'BK'})]}}));
  const edge=(nets,conductors=[])=>({nets,conductors,count:1});
  assert.equal(PF.edgeColour(idx,edge(['a'])).label,'RD');
  assert.equal(PF.edgeColour(idx,edge(['d'])).label,'BK');
  assert.deepEqual(PF.edgeColour(idx,edge(['b','c'])).colours,[],'a terminal between two wires is neither colour');
  assert.equal(PF.edgeColour(idx,edge(['b'],['p/R'])).label,'RD','a conductor drawn as itself is its own colour');
  assert.deepEqual(PF.edgeColour(idx,{...edge(['a'],['p/R']),count:2}).colours,[]);
  // A connection with no conductor behind it is continuity the design states,
  // not a wire whose colour was left out, and it says so.
  const logical=PF.edgeColour(idx,edge(['missing']));
  assert.equal(logical.logical,true);
  assert.match(logical.label,/no conductor authored/);
  assert(!PF.edgeColour(idx,edge(['b','c'])).logical,'an adjacent conductor is still a conductor');
});

test('physical views come from the type, in authored order, and report a missing one',()=>{
  const face=(id,label)=>({id,kind:'mating-face',label,units:'mm',width:10,height:10,draw:[{d:'M 0 0 L 10 10'}]});
  const idx=PF.index(written({instances:[{path:'p',kind:'module'},
      {path:'p/X1',parent:'p',kind:'component',type:'x.Plug',
        aspects:{presentation:{representations:['face.mating','face.entry','face.gone']}}}],
    types:{'x.Plug':{representations:{'face.entry':face('face.entry','Wire entry'),'face.mating':face('face.mating','Mating face')}}}}));
  // Authored order, not the order the type happens to store definitions in.
  assert.deepEqual(PF.views(idx,'p/X1').map(v=>v.id),['face.mating','face.entry','face.gone']);
  assert.equal(PF.views(idx,'p/X1')[0].label,'Mating face');
  assert.equal(PF.views(idx,'p/X1')[2].missing,true);
  assert.deepEqual(PF.views(idx,'p'),[]);
});

test('redrawing a face marks the components that use it, not every component',()=>{
  const base=d=>written({instances:[{path:'p',kind:'module'},
      {path:'p/X1',parent:'p',kind:'component',type:'x.Plug',aspects:{presentation:{representations:['face']}}},
      {path:'p/X2',parent:'p',kind:'component',type:'x.Plug'}],
    types:{'x.Plug':{representations:{face:{id:'face',kind:'mating-face',label:'Mating face',units:'mm',width:10,height:10,draw:[{d}]}}}}});
  const changes=PF.compare(base('M 0 0 L 10 0'),base('M 0 0 L 10 10'));
  assert.equal(changes.instances.get('p/X1'),'changed');
  assert.equal(changes.instances.get('p/X2'),undefined);
  assert.equal(PF.views(PF.index(PF.union(base('M 0 0 L 10 0'),base('M 0 0 L 10 10'))),'p/X1')[0].missing,undefined,
    'both builds together still resolve the face');
});

test('findings reach the hardware they are about, and an open question is never a pass',()=>{
  const idx=PF.index(written({instances:[{path:'p',kind:'module'},
      {path:'p/A',parent:'p',kind:'module'},{path:'p/A/X1',parent:'p/A',kind:'component'},{path:'p/B',parent:'p',kind:'module'}],
    ports:[{id:'p/A/X1:back.1',instance:'p/A/X1',name:'back.1',net:'n',domain:'electrical'}],
    nets:[{id:'n',owner:'p/A',domain:'electrical',name:'n'}],
    derived:{findings:[
      {id:'c:1',check:'contact-wire',outcome:'pass',subjects:['p/A/X1'],message:'fine'},
      {id:'c:2',check:'contact-wire',outcome:'insufficient',subjects:['p/A/X1:back.1','p/A/W1/seg#0'],message:'unknown'},
      {id:'c:3',check:'contact-wire',outcome:'not-applicable',subjects:['p/B'],message:'nothing'}]}}));
  // Actual indexed ports establish ownership; ID spelling is not evidence.
  assert.deepEqual(PF.findings(idx,'p/A/X1').map(f=>f.id),['c:1','c:2']);
  assert.deepEqual(PF.findings(idx,'p/A').map(f=>f.id),['c:1','c:2']);
  assert.deepEqual(PF.findings(idx,'p').map(f=>f.id),['c:1','c:2','c:3']);
  assert.deepEqual(PF.findings(idx,'p/B').map(f=>f.id),['c:3']);
  // One unresolved check outweighs any number of passes.
  assert.equal(PF.verdict(PF.findings(idx,'p')).state,'insufficient');
  assert.equal(PF.verdict(PF.findings(idx,'p/A/X1')).state,'insufficient');
  assert.equal(PF.verdict([{outcome:'pass'},{outcome:'not-applicable'}]).state,'pass');
  assert.equal(PF.verdict([{outcome:'pass'},{outcome:'fail'},{outcome:'insufficient'}]).state,'fail');
  assert.equal(PF.verdict([]).state,'none');
});

// A loom is a drawing of the formboard the build read and routed. It adds no
// instances, ports, or conductors of its own: every one it names comes from
// the same records the schematic is drawn from.
test('a loom projects the formboard onto the hardware the schematic already has',()=>{
  const end=(owner,name,net)=>({id:`${owner}:${name}`,instance:owner,name,net,domain:'electrical'});
  const idx=PF.index(written({instances:[{path:'p',kind:'module'},
      {path:'p/H',parent:'p',kind:'module',aspects:{assembly:{kind:'harness'}}},
      ...['X1','X2'].map(name=>({path:`p/H/${name}`,parent:'p/H',kind:'component'})),
      ...['W1','W2'].map(name=>({path:`p/H/${name}`,parent:'p/H',kind:'component',aspects:{conductor:{a:'A',b:'B'}}})),
      {path:'p/C',parent:'p',kind:'module',aspects:{assembly:{kind:'cabinet'}}},
      {path:'p/C/K',parent:'p/C',kind:'component'}],
    ports:[end('p/H/W1','A','n1'),end('p/H/W1','B','n2'),end('p/H/W2','A','n3'),end('p/H/W2','B','n4')],
    nets:['n1','n2','n3','n4'].map(id=>({id,owner:'p/H',domain:'electrical',name:id})),
    derived:{conductors:[conductor('p/H/W1','n1','n2',{colour:'RD'}),conductor('p/H/W2','n3','n4',{colour:'RD'})],
      harnesses:[{assembly:'p/H',
        nodes:{X1:{instance:'p/H/X1',at:[0,100]},X2:{instance:'p/H/X2',at:[600,100]},B1:{at:[300,100],label:'Breakout'}},
        segments:{S1:{from:'X1',to:'B1',length:300,carries:['p/H/W1']},S2:{from:'B1',to:'X2',length:300,carries:['p/H/W1']},
          S3:{from:'B1',to:'X2',carries:[]}},
        routes:[{carrier:'p/H/W1',conductors:['p/H/W1'],from:'X1',to:'X2',segments:['S1','S2'],length:600}]}],
      arrangements:[{assembly:'p/C',measured:false,placed:{'p/C/K':{at:[0,0],rotation:180}}}]}}));
  assert.equal(PF.loom(idx,'p'),null,'an assembly with no formboard or arrangement has no loom');
  const loom=PF.loom(idx,'p/H');
  assert.deepEqual(loom.points.map(p=>p.id),['p/H/X1','p/H/X2','B1']);
  assert.equal(loom.points.find(p=>p.kind==='branch').label,'Breakout');
  assert.equal(PF.loom(idx,'p/C').points[0].rotation,180,'orientation is drawing data');
  // A section reaches its endpoints and the conductors routed along it; the
  // conductors are the build's own, never new ones.
  const trunk=loom.sections.find(s=>s.id==='S1');
  assert.equal(trunk.from.id,'p/H/X1');
  assert.equal(trunk.to.id,'B1');
  assert.deepEqual(trunk.conductors.map(c=>c.instance),['p/H/W1']);
  assert.deepEqual([trunk.conductors[0].a.net,trunk.conductors[0].b.net],['n1','n2'],'a conductor reaches the nets its ends sit on');
  assert.deepEqual(trunk.length,{value:300,unit:'mm'});
  assert.deepEqual(loom.carried.get('p/H/W1'),['S1','S2']);
  // A run nobody measured states no length rather than borrowing one from the
  // drawing, and hardware nobody routed is named rather than left out.
  assert.equal(loom.sections.find(s=>s.id==='S3').length,undefined);
  assert.deepEqual(loom.routed,['p/H/W1']);
  assert.deepEqual(loom.unrouted,['p/H/W2']);
  assert.deepEqual(loom.bounds,{minX:0,maxX:600,minY:100,maxY:100});
});

test('a run carries cables, and a cable finds its route through its cores',()=>{
  const end=(owner,name,net)=>({id:`${owner}:${name}`,instance:owner,name,net,domain:'electrical'});
  const core=path=>({path,parent:path.slice(0,path.lastIndexOf('/')),kind:'component',aspects:{conductor:{a:'a',b:'b'}}});
  const idx=PF.index(written({instances:[{path:'p',kind:'module'},
      {path:'p/H',parent:'p',kind:'module',aspects:{assembly:{kind:'harness'}}},
      ...['X1','X2'].map(name=>({path:`p/H/${name}`,parent:'p/H',kind:'component'})),
      {path:'p/H/C',parent:'p/H',kind:'module',aspects:{part:{kind:'cable'}}},core('p/H/C/1'),core('p/H/C/2'),core('p/H/W')],
    ports:[end('p/H/C/1','a','n1'),end('p/H/C/1','b','n2'),end('p/H/C/2','a','n3'),end('p/H/C/2','b','n4'),
      end('p/H/W','a','n5'),end('p/H/W','b','n6')],
    nets:['n1','n2','n3','n4','n5','n6'].map(id=>({id,owner:'p/H',domain:'electrical',name:id})),
    derived:{conductors:[conductor('p/H/C/1','n1','n2'),conductor('p/H/C/2','n3','n4'),conductor('p/H/W','n5','n6')],
      harnesses:[{assembly:'p/H',nodes:{X1:{instance:'p/H/X1',at:[0,0]},X2:{instance:'p/H/X2',at:[600,0]},B1:{at:[300,0]}},
        segments:{S1:{from:'X1',to:'B1',length:300,carries:['p/H/C/1','p/H/C/2','p/H/W']},
          S2:{from:'B1',to:'X2',length:200,carries:['p/H/C/1','p/H/C/2']}},
        routes:[{conductors:['p/H/C/1','p/H/C/2'],segments:['S1','S2']},{conductors:['p/H/W'],segments:['S1']}]}]}}));
  assert.equal(PF.cableOf(idx,'p/H/C/1','p/H'),'p/H/C','a core is its cable on a run');
  assert.equal(PF.cableOf(idx,'p/H/W','p/H'),'p/H/W','a loose wire is itself');
  assert.equal(PF.cableOf(idx,'p/H/C/1','p/H/C'),'p/H/C/1','and inside the cable a core is a core');
  const loom=PF.loom(idx,'p/H');
  assert.deepEqual(loom.sections.map(s=>s.carries),[['p/H/C','p/H/W'],['p/H/C']],
    'a run lists one cable once, not each of its cores');
  assert.deepEqual(loom.sections[1].conductors.map(c=>c.instance),['p/H/C/1','p/H/C/2'],'the cores are still what is routed');
  assert.deepEqual(loom.carried.get('p/H/C'),['S1','S2'],'the cable takes the runs its cores take');
  assert.deepEqual(loom.carried.get('p/H/C/2'),['S1','S2']);
  assert.deepEqual(loom.routed,['p/H/C/1','p/H/C/2','p/H/W']);
});

test('a wire to a flying lead runs nowhere on the assembly sheet',()=>{
  const context = {PFUI:{localName: path => path.split('/').at(-1)}, PF, ELK, module:{exports:{}}};
  runInNewContext(readFileSync(new URL('./layout.js',import.meta.url),'utf8'),context);
  const {capability} = context.module.exports;
  const port=(instance,name,net)=>({id:`${instance}:${name}`,instance,name,net,domain:'electrical'});
  const graph=written({instances:[{path:'p',kind:'module',aspects:{assembly:{kind:'harness'}}},
      {path:'p/X',parent:'p',kind:'component',aspects:{mating:{}}},
      {path:'p/W',parent:'p',kind:'component',aspects:{conductor:{a:'a',b:'b'}}}],
    ports:[port('p/X','1','p/net:x'),port('p/W','a','p/net:x'),port('p/W','b','p/net:lead')],
    nets:[{id:'p/net:x',owner:'p',domain:'electrical',name:'x'},{id:'p/net:lead',owner:'p',domain:'electrical',name:'lead'},
      {id:'p/W/net:a',owner:'p/W',domain:'electrical',name:'a',ports:['p/W:a','p/W:b']}],
    derived:{conductors:[conductor('p/W','p/net:x','p/net:lead')]}});
  const choose=()=>{const current=PF.index(graph);return capability({merged:current,snapshotFor:()=>current},'p');};
  let result=choose();
  assert.equal(PF.interconnect(PF.index(graph),'p').carriers.length,0,'one end on the sheet is no run');
  assert.equal(result.provider,'none','a sheet of boxes with nothing between them is not offered');
  assert.match(result.reason,/nothing it contains declares how it is connected/);
  graph.instances.push({path:'p/Y',parent:'p',kind:'component',aspects:{mating:{}}});
  graph.ports.push(port('p/Y','1','p/net:lead'));
  result=choose();
  assert.equal(result.provider,'interconnections','a wire between two things here is drawn between them');
  assert.deepEqual(result.plan.carriers.map(c=>c.id),['p/W']);
});

const PFBom=require('./bom.js');
// A bill of materials answers what hardware a scope contains. It counts the
// Part records actually written into the graph and nothing else: no endpoint
// proxy, no logical bundle, and no purchased item invented for an assembly
// nobody gave a part number to.
const bomGraph=()=>{
  const part=(kind,more={})=>({part:{kind,...more}});
  const component=(path,aspects={},attributes={})=>({path,parent:path.slice(0,path.lastIndexOf('/')),kind:'component',aspects,attributes});
  const port=(instance,name,net,domain='electrical')=>({id:`${instance}:${name}`,instance,name,net,domain});
  return written({instances:[
    {path:'p',kind:'module',aspects:{assembly:{kind:'skid'}}},
    component('p/FRAME',part('frame')),
    component('p/SPARE'),
    // An assembly may carry its own recorded part. It is grouped under itself
    // rather than under its parent, exactly as `pf bom` groups it.
    {path:'p/CAB',parent:'p',kind:'module',aspects:{assembly:{kind:'cabinet'},...part('enclosure')}},
    component('p/CAB/X1',part('connector'),{tag:'X1'}),
    component('p/CAB/X2',part('connector'),{tag:'FIELD'}),
    component('p/CAB/V1',part('valve',{specification:'dual'})),
    component('p/CAB/FT',part('transmitter')),
    component('p/CAB/BOLT',part('bolt')),
    {path:'p/CAB/W',parent:'p/CAB',kind:'module',aspects:{assembly:{kind:'harness'}}},
    component('p/CAB/W/W1',{...part('wire',{specification:'0.5'}),conductor:{a:'A',b:'B'}},{length:{value:100,unit:'mm'}}),
    component('p/CAB/W/W2',part('wire',{specification:'0.5'})),
    component('p/CAB/W/W3',part('wire',{specification:'1.0'})),
    component('p/CAB/W/SLEEVE',part('sleeve'),{length:{value:30,unit:'mm'}})],
  ports:[port('p/CAB/X1','1','n1'),port('p/CAB/X2','1','n1'),port('p/CAB/V1','E','n1'),
    port('p/CAB/V1','F','n2','fluidic'),port('p/CAB/FT','F','n2','fluidic'),
    // W1's two ends land on one net; its own net still names which end is which.
    port('p/CAB/W/W1','A','n3'),port('p/CAB/W/W1','B','n3')],
  nets:[{id:'n1',owner:'p/CAB',domain:'electrical',name:'n1'},{id:'n2',owner:'p/CAB',domain:'fluidic',name:'n2'},
    {id:'n3',owner:'p/CAB/W',domain:'electrical',name:'n3'},
    {id:'p/CAB/W/W1/net:A',owner:'p/CAB/W/W1',domain:'electrical',name:'A',ports:['p/CAB/W/W1:A','p/CAB/W/W1:B']}]});
};
const bomRow=(data,assembly,kind)=>data.rows.find(row=>row.assembly===assembly&&row.part.kind===kind);
const bomNames=data=>data.rows.flatMap(row=>row.items.map(item=>item.path.split("/").at(-1))).sort();

test('a scoped BOM counts recorded parts once, groups by full metadata, and keeps unknown lengths unknown',()=>{
  const graph=bomGraph(), before=PF.stable(graph), idx=PF.index(graph);
  const all=PFBom.snapshot(idx,"p");
  assert.equal(all.fullCount,11,"eleven instances carry a Part; SPARE and the harness itself do not");
  assert.equal(all.count,all.fullCount,"nothing is filtered out with both domains enabled");
  assert.deepEqual(all.rows.map(row=>`${row.assembly}:${row.part.kind}=${row.quantity}`).sort(),
    ["p/CAB/W:sleeve=1","p/CAB/W:wire=1","p/CAB/W:wire=2","p/CAB:bolt=1","p/CAB:connector=2",
     "p/CAB:enclosure=1","p/CAB:transmitter=1","p/CAB:valve=1","p:frame=1"]);
  // Two cuts of the same stock are one row; a different specification is not.
  const stock=all.rows.filter(row=>row.part.kind==="wire");
  assert.deepEqual(stock.map(row=>row.part.specification).sort(),["0.5","1.0"]);
  const cuts=stock.find(row=>row.part.specification==="0.5");
  assert.deepEqual(cuts.instances,["p/CAB/W/W1","p/CAB/W/W2"]);
  assert.equal(cuts.total_length,null,"one unmeasured cut leaves the total unknown rather than short");
  assert.deepEqual(cuts.known_length,{value:100,unit:"mm"});
  assert.equal(cuts.missing_lengths,1);
  assert.deepEqual(bomRow(all,"p/CAB/W","sleeve").total_length,{value:30,unit:"mm"},
    "a length recorded as a plain property counts like a declared attribute");
  // Identity is the scope, the owning assembly and the part, so it survives
  // filtering and rebuilding rather than naming a position in a list.
  const ids=new Set(all.rows.map(row=>row.id));
  assert.equal(ids.size,all.rows.length);
  const shuffled=bomGraph();shuffled.instances.reverse();
  assert.deepEqual(new Set(PFBom.snapshot(PF.index(shuffled),"p").rows.map(row=>row.id)),ids,
    "reordering the graph records does not change any row identity");
  assert.equal(PF.stable(graph),before,"reading a BOM never touches the graph");
});

test('BOM scope is inclusive of nested assemblies and still answers for a single leaf',()=>{
  const idx=PF.index(bomGraph());
  assert.equal(PFBom.snapshot(idx,"p/CAB").fullCount,10,"a cabinet counts its own part and everything nested in it");
  assert.deepEqual([...new Set(PFBom.snapshot(idx,"p/CAB/W").rows.map(row=>row.assembly))],["p/CAB/W"],
    "entering the harness keeps all of its own material under it");
  assert.equal(PFBom.snapshot(idx,"p/CAB/W").fullCount,4);
  assert.deepEqual(PFBom.snapshot(idx,"p/CAB/X1").rows.map(row=>`${row.assembly}:${row.part.kind}=${row.quantity}`),
    ["p/CAB:connector=1"],
    "a leaf answers with its own part rather than disappearing, still owned by the assembly it is installed in");
  assert.equal(PFBom.snapshot(idx,"p/SPARE").fullCount,0,"a component with no Part records nothing, which is not an error");
  // A row identity belongs to the scope that asked for it, so the same hardware
  // read from the root and from the cabinet are never confused for each other.
  assert.notEqual(bomRow(PFBom.snapshot(idx,"p"),"p/CAB","bolt").id,
    bomRow(PFBom.snapshot(idx,"p/CAB"),"p/CAB","bolt").id);
});

test('BOM domain relevance is per instance, keeps unclassified material, and never changes quantities',()=>{
  const idx=PF.index(bomGraph());
  const shown=domains=>bomNames(PFBom.snapshot(idx,"p",domains));
  // W2 is an uncut length of stock with no port and no conductor. Nothing in
  // the graph classifies it, so it is unclassified material and stays visible,
  // even though the row it shares with W1 is otherwise electrical. Relevance is
  // decided per instance before grouping, never inferred from a name or a row.
  const unclassified=["BOLT","FRAME","SLEEVE","W2","W3"];
  assert.deepEqual(shown([]),unclassified,"with no domain selected only unclassified material remains");
  assert.deepEqual(shown(["electrical"]),[...unclassified,"CAB","V1","W1","X1","X2"].sort());
  assert.deepEqual(shown(["fluidic"]),[...unclassified,"CAB","FT","V1"].sort(),
    "a dual-domain valve appears once under either of its domains, never twice");
  assert.deepEqual(shown(["electrical","fluidic"]),[...unclassified,"CAB","FT","V1","W1","X1","X2"].sort());
  // A containing assembly's own part takes the domains of what it contains, so
  // an enclosure full of electrical and fluidic hardware answers to both.
  assert.deepEqual(bomRow(PFBom.snapshot(idx,"p"),"p/CAB","enclosure").items[0].domains,["electrical","fluidic"]);
  const fluidic=PFBom.snapshot(idx,"p",["fluidic"]);
  assert.equal(fluidic.fullCount,11,"the full-scope total is reported beside the filtered rows");
  assert.equal(fluidic.count,8);
  assert.equal(fluidic.neutralCount,5);
  assert.equal(bomRow(fluidic,"p/CAB/W","wire").quantity,1,"the electrical cut is filtered out; its unclassified twin is not");
  const before=PF.stable(idx.design);
  for (const set of [[],["electrical"],["fluidic"],["electrical","fluidic"]]) PFBom.snapshot(idx,"p",set);
  assert.equal(PF.stable(idx.design),before,"filtering is presentation and mutates no record");
});

test('a BOM comparison keeps each snapshot to its own membership, quantities and lengths',()=>{
  const previous=bomGraph(), current=bomGraph();
  current.instances=current.instances.filter(one=>!["p/CAB/X2","p/CAB/BOLT"].includes(one.path));
  current.instances.find(one=>one.path==="p/CAB/W/W2").attributes={length:{value:70,unit:"mm"}};
  current.instances.push({path:"p/CAB/SPARE-X",parent:"p/CAB",kind:"component",attributes:{},io:{},aspects:{part:{kind:"connector"}}});
  const data=PFBom.report(PF.index(current),PF.index(previous),"p");
  assert.equal(data.comparison,true);
  const row=kind=>data.rows.find(one=>one.assembly==="p/CAB"&&one.part.kind===kind);
  assert.deepEqual(row("connector").current.instances,["p/CAB/SPARE-X","p/CAB/X1"]);
  assert.deepEqual(row("connector").previous.instances,["p/CAB/X1","p/CAB/X2"],
    "the previous quantity is the previous snapshot's own membership, never a union");
  assert.equal(row("connector").delta,0);
  assert.equal(row("connector").changed,true,"the same count of different hardware is still a change");
  // Removed hardware keeps its own row instead of being summed into the current
  // build, so the current quantity stays the truth about what exists now.
  assert.equal(row("bolt").current.quantity,0);
  assert.equal(row("bolt").previous.quantity,1);
  assert.equal(row("bolt").delta,-1);
  const cuts=data.rows.find(one=>one.assembly==="p/CAB/W"&&one.part.specification==="0.5");
  assert.deepEqual(cuts.current.total_length,{value:170,unit:"mm"},"measuring the last cut completes the total");
  assert.equal(cuts.previous.total_length,null);
  assert.equal(cuts.lengthDelta,null,"no delta is invented against an unknown previous total");
  assert.equal(row("valve").changed,false);
  assert.deepEqual(PFBom.ordered(data,{},true).map(one=>`${one.assembly}:${one.part.kind}`),
    ["p/CAB:bolt","p/CAB:connector","p/CAB/W:wire"],"hiding unchanged rows leaves exactly the rows that differ");
  assert.equal(PFBom.report(PF.index(previous),PF.index(previous),"p").rows.every(one=>!one.changed&&!one.delta),true,
    "a build compared with itself reports no change at all");
});

test('BOM ordering and CSV export describe exactly the rows the table shows',()=>{
  const idx=PF.index(bomGraph()), data=PFBom.report(idx,null,"p");
  assert.equal(data.comparison,false);
  const names=state=>PFBom.ordered(data,state).map(one=>`${one.assembly}:${one.part.kind}`);
  assert.deepEqual(names({sort:"part"}),
    ["p:frame","p/CAB:bolt","p/CAB:connector","p/CAB:enclosure","p/CAB:transmitter","p/CAB:valve",
     "p/CAB/W:sleeve","p/CAB/W:wire","p/CAB/W:wire"],
    "rows stay grouped by their assembly whatever the sort within it is");
  const cabinet=state=>PFBom.ordered(data,state).filter(one=>one.assembly==="p/CAB").map(one=>one.part.kind);
  assert.equal(cabinet({sort:"quantity",descending:true})[0],"connector");
  assert.equal(cabinet({sort:"quantity"}).at(-1),"connector");
  assert.deepEqual(PFBom.ordered(data,{sort:"length"}).filter(one=>one.assembly==="p/CAB/W")
    .map(one=>one.current.total_length?.value??null),[30,null,null],
    "an unknown total sorts last instead of counting as zero");
  const rows=PFBom.ordered(data,{sort:"part"}), csv=PFBom.csv(data,rows).split("\r\n");
  assert.equal(csv.length,rows.length+2,"one header, one row each, and a trailing newline");
  assert.match(csv[0],/^"Assembly","Part","Specification","Quantity"/);
  assert(!csv[0].includes("Previous quantity"),"a single build exports no comparison columns");
  const wire=csv.find(line=>line.includes('""specification"":""0.5""'));
  assert.match(wire,/"2","","100","1","electrical; unclassified","p\/CAB\/W\/W1; p\/CAB\/W\/W2","W1; W2"/,
    "quantity, unknown total, known subtotal, missing count, both domains and the source instances");
  assert.equal(csv.filter(line=>line.startsWith('"p/CAB","connector"')).length,1);
  assert(csv.every(line=>!/^[=+\-@]/.test(line)),"every exported cell is quoted, so no cell can become a formula");
});

test('a BOM row states what is ordered, not the catalogue prose that came with it',()=>{
  const part={kind:'cable',manufacturer:'Belden',mpn:'9842',spec:{cores:4},
    datasheet:'https://example.com/9842.pdf',doc:'Two pairs, screened.\n\nThe drain lies against the foil.'};
  const graph=written({instances:[{path:'p',kind:'module',aspects:{assembly:{kind:'harness'}}},
    ...['W1','W2'].map(name=>({path:`p/${name}`,parent:'p',kind:'module',aspects:{part}}))]});
  const data=PFBom.report(PF.index(graph),null,'p');
  assert.equal(data.rows.length,1,'one catalogue part is one row');
  const csv=PFBom.csv(data,data.rows).split('\r\n');
  assert.match(csv[1],/""mpn"":""9842""/);
  assert.doesNotMatch(csv[1],/drain lies|datasheet/,'the prose and the link describe the part and do not specify it');
  assert.equal(data.rows[0].part.doc,part.doc,'the record itself is unchanged');
});

const PFValidation=require('./validation.js');
function validationFixture() {
  return written({instances:[{path:'p',kind:'module'},
    {path:'p/A',parent:'p',kind:'module'}, {path:'p/B',parent:'p',kind:'module'},
    {path:'p/A/X',parent:'p/A',kind:'component'}, {path:'p/A/unrelated',parent:'p/A',kind:'component'},
    {path:'p/B/Y',parent:'p/B',kind:'component'}],
    ports:[{id:'opaque-contact',instance:'p/A/X',name:'1',net:'opaque-net',domain:'electrical'},
      {id:'other-contact',instance:'p/B/Y',name:'1',net:'opaque-net',domain:'electrical'}],
    nets:[{id:'opaque-net',owner:'p',domain:'electrical',name:'escaped%2Ename'}],
    derived:{findings:[
      {id:'cross',check:'mating-interface',outcome:'fail',subjects:['opaque-contact','other-contact'],message:'Wrong key'},
      {id:'assembly',check:'layout',outcome:'insufficient',subjects:['p/A'],coverage:['p/A/X'],domains:['electrical'],message:'Length missing'},
      {id:'neutral',check:'mechanical',outcome:'pass',subjects:['p/B'],domains:[],message:'Recorded'},
      {id:'unknown',check:'old-rule',outcome:'not-applicable',subjects:['looks/like/p/A:not-real'],message:'Old reference'}]}});
}
test('Validation uses indexed subjects and explicit coverage, with no prefix guessing or sibling leakage',()=>{
  const graph=validationFixture(), idx=PF.index(graph), frozen=PF.stable(graph);
  assert.deepEqual(PF.findings(idx,'p/A/X').map(f=>f.id),['cross','assembly']);
  assert.deepEqual(PF.findings(idx,'p/A/unrelated'),[]);
  assert.deepEqual(PF.findings(idx,'p/B/Y').map(f=>f.id),['cross']);
  assert.equal(PF.findings(idx,'p').filter(f=>f.id==='cross').length,1);
  const net=PF.subject(idx,'opaque-net');
  assert.deepEqual(net.owners,['p','p/A/X','p/B/Y']);
  assert.deepEqual(net.domains,['electrical']);
  assert.equal(PF.subject(idx,'looks/like/p/A:not-real').resolved,false);
  assert.equal(PF.verdict(PF.findings(idx,'p/A/unrelated')).state,'none');
  assert.equal(PF.verdict([{outcome:'not-applicable'}]).state,'not-applicable');
  assert.equal(PF.stable(graph),frozen);
});
test('Validation filters never narrow full-scope verdicts, retain neutral checks and export exactly visible rows',()=>{
  const idx=PF.index(validationFixture()), data=PFValidation.report(idx,null,'p');
  assert.equal(data.current.verdict.state,'fail');
  for(const domains of [[],['fluidic']]) {
    const rows=PFValidation.ordered(data,domains,{outcome:'pass'});
    assert.deepEqual(rows.map(r=>r.id),['neutral']);
    const exported=JSON.parse(PFValidation.exported(data,rows,{state:'failed',error:'Invalid source'}));
    assert.equal(exported.current.state,'fail');
    assert.equal(exported.freshness.state,'failed');
    assert.deepEqual(exported.findings.map(r=>r.id),['neutral']);
  }
  assert.equal(PFValidation.ordered(data,['electrical']).length,4);
});
test('Validation comparisons distinguish resolved, removed, changed and new without unioning verdicts',()=>{
  const before=validationFixture(), after=structuredClone(before), found=after.derived;
  found.findings=found.findings.filter(f=>!['assembly','unknown'].includes(f.id));
  found.findings[0].outcome='pass';found.findings[0].message='Correct key';
  found.findings[1].message='Updated evidence';
  found.findings.push({id:'new',check:'new-rule',outcome:'not-applicable',subjects:['p/B'],message:'Not applicable'});
  const data=PFValidation.report(PF.index(after),PF.index(before),'p');
  assert.equal(data.current.verdict.state,'pass');assert.equal(data.previous.verdict.state,'fail');
  assert.deepEqual(Object.fromEntries(data.rows.map(r=>[r.id,r.change])),
    {cross:'resolved',assembly:'removed',neutral:'changed',unknown:'removed',new:'new'});
  assert.equal(data.rows.find(r=>r.id==='assembly').current,null);
  const equal=PFValidation.report(PF.index(before),PF.index(before),'p');
  assert.deepEqual(PFValidation.ordered(equal,PF.DOMAINS,{},true),[]);
  assert.equal(equal.current.verdict.state,'fail');
});
test('Validation scopes diagnostics separately and resolves local route references in their own snapshots',()=>{
  const graph=validationFixture();
  graph.derived.harnesses=[{assembly:'p/A',nodes:{split:{at:[0,0]}},segments:{run:{from:'split',to:'split',carries:['p/A/X']}}}];
  graph.derived.diagnostics=[{level:'warning',at:'opaque-contact',message:'Source warning'},
    {level:'error',at:'p/B/Y',message:'Graph error'}];
  const idx=PF.index(graph), ref=PF.subject(idx,{kind:'sections',id:'run',scope:'p/A'});
  assert.deepEqual(ref.owners,['p/A/X']);assert.equal(ref.resolved,true);
  assert.equal(PF.subject(idx,{kind:'sections',id:'run',scope:'p/B'}).resolved,false);
  assert.equal(PF.subject(idx,{kind:'branches',id:'split',scope:'p/A'}).resolved,true);
  const data=PFValidation.snapshot(idx,'p/A');
  assert.equal(data.diagnostics.length,1);assert.equal(data.diagnostics[0].level,'warning');
  assert.equal(data.verdict.state,'fail');
});


test('all harness plugs land when several ends reach the same enclosure',()=>{
  const graph = structuredClone(design);
  // Split the cabinet's connector io, and the harness's, into two io of four
  // fields each. Both harness plugs still land on CAB-1, through different
  // accesses.
  for (const [module,io] of [['plant/CAB-1','x10'],['plant/W-FIELD-1','cab']]) {
    const fields = graph.derived.boundaries.filter(one=>one.module===module && one.field.startsWith(io+'.'));
    for (const one of fields.slice(4)) one.field = one.field.replace(io+'.',io+'-second.');
  }
  const plan = PF.interconnect(PF.index(graph),'plant');
  const harness = plan.carriers.find(c=>c.id==='plant/W-FIELD-1');
  const plugs = harness.ends.filter(e=>e.access?.kind==='connector');
  assert.equal(plugs.length,2);
  assert(plugs.every(e=>e.at==='plant/CAB-1' && e.atAccess),
    'resolving the first plug must not consume the enclosure for later plugs');
  assert.equal(new Set(plugs.map(e=>e.atAccess)).size,2);
  for (const plug of plugs) {
    assert(plan.facing.get(plug.atAccess).some(f=>f.end.id===plug.id));
    assert(harness.runs.some(run=>run.ends.includes(plug.id)));
  }
  assert(!harness.ends.some(e=>e.undeclared && e.at==='plant/CAB-1'));
});

test('two bodies whose connectors the build derived to mate are a pair on their parent sheet',()=>{
  // A and B each own a housing on the link; C owns one on the same potential.
  // Only A/X and B/X are a derived mate, so only they are plugged together.
  const body=(name,role)=>[{path:`p/${name}`,parent:'p',kind:'module',io:{'face.c1':'n1'}},
    {path:`p/${name}/X`,parent:`p/${name}`,kind:'component',aspects:{mating:{face:['face.1'],...(role?{role}:{})}}}];
  const graph=(mates)=>written({instances:[{path:'p',kind:'module'},...body('A','plug'),...body('B','receptacle'),...body('C')],
    ports:['A','B','C'].map(name=>({id:`p/${name}/X:face.1`,instance:`p/${name}/X`,name:'face.1',net:'n1',domain:'electrical'})),
    nets:[{id:'n1',owner:'p',domain:'electrical',name:'link.c1'}],
    derived:{mates,boundaries:['A','B','C'].map(name=>({module:`p/${name}`,field:'face.c1',net:'n1',
      inside:[`p/${name}/X:face.1`],outside:['A','B','C'].filter(one=>one!==name).map(one=>`p/${one}/X:face.1`)}))}});
  const mate={id:'mate:p/A/X+p/B/X',connectors:['p/A/X','p/B/X'],nets:['n1'],faces:[['p/A/X:face.1'],['p/B/X:face.1']]};
  const idx=PF.index(graph([mate])), plan=PF.interconnect(idx,'p');
  assert.equal(plan.carriers.length,0,'nothing runs between them');
  assert.equal(plan.mates.length,1);
  const [a,b]=plan.mates[0].ends;
  assert.deepEqual([a.body,b.body],['p/A','p/B']);
  assert.deepEqual([a.role,b.role],['plug','receptacle'],'which half is the plug is the housing\'s own word');
  assert.equal(a.access,plan.bodies.find(one=>one.id==='p/A').access[0],'each end is the access the body draws');
  assert(PF.mated(idx,a.access,b.access));
  assert(!plan.mates.some(one=>one.ends.some(end=>end.body==='p/C')),'a shared potential is not a mate');
  // Without the derived mate the same three housings on one potential are
  // three bodies and nothing plugged together.
  assert.deepEqual(PF.interconnect(PF.index(graph([])),'p').mates,[]);
  // Two housings in one body are not two bodies plugged together.
  const inside=graph([{...mate,connectors:['p/A/X','p/A/Y']}]);
  inside.instances.push({path:'p/A/Y',parent:'p/A',kind:'component',attributes:{},io:{},aspects:{mating:{face:['face.1']}}});
  inside.instances.find(one=>one.path==='p/A').io['other.c1']='n2';
  inside.nets.push({id:'n2',owner:'p',domain:'electrical',name:'other.c1'});
  inside.ports.push({id:'p/A/Y:face.1',instance:'p/A/Y',name:'face.1',net:'n2',domain:'electrical'});
  inside.derived.boundaries.push({module:'p/A',field:'other.c1',net:'n2',inside:['p/A/Y:face.1'],outside:[]});
  const within=PF.interconnect(PF.index(inside),'p');
  assert.equal(within.bodies.find(one=>one.id==='p/A').access.length,2);
  assert.deepEqual(within.mates,[]);
  // The sheet joins a pair whose bodies mate with nothing else. B plugged into
  // both A and C is a mate the sheet cannot arrange yet, and counts as such.
  const context={PFUI:{localName:path=>path.split('/').at(-1)},PF,ELK,module:{exports:{}}};
  runInNewContext(readFileSync(new URL('./layout.js',import.meta.url),'utf8'),context);
  const {pairUp}=context.module.exports, none=()=>[];
  const paired=pairUp(plan,none);
  assert.equal(JSON.stringify(paired.pairs.map(pair=>pair.bodies)),JSON.stringify([['p/A','p/B']]));
  assert.equal(paired.unjoined,0);
  assert.deepEqual([a,b].map(end=>paired.joined.get(end.access.id)).map(one=>[one.outside,one.plug]),
    [[true,true],[false,false]],'the plug stands out across the gap');
  const chain=PF.interconnect(PF.index(graph([mate,{...mate,id:'mate:p/B/X+p/C/X',connectors:['p/B/X','p/C/X']}])),'p');
  const crowded=pairUp(chain,none);
  assert.equal(crowded.pairs.length,0);assert.equal(crowded.unjoined,2);
  // A housing a carrier also lands on is a route's end, not a pair's face.
  assert.equal(pairUp(plan,access=>access===a.access?[{end:{}}]:[]).unjoined,1);
});

test('what a part is and which connectors mate come from the build',()=>{
  assert.equal(PF.identity(idx.instances.get('plant/JB-1/X2')).type,'Terminal strip');
  assert.equal(PF.identity(idx.instances.get('plant/W-FIELD-1/W1')).type,'Cable');
  assert.equal(PF.identity(idx.instances.get('plant/W-FIELD-1/W1/3')).type,'Core');
  // Two accesses mate when the build derived a pair between what is behind them.
  const cabinet={kind:'connector',owners:['plant/CAB-1/X10']};
  assert.equal(PF.mated(idx,cabinet,{kind:'connector',owners:['plant/W-FIELD-1/X1']}),true,'the derived pair mates');
  assert.equal(PF.mated(idx,cabinet,{kind:'leads',owners:['plant/W-FIELD-1/E1/3']}),false,'lead ends mate with nothing');
  // Two connectors the build derived no pair for do not mate, whatever they are called.
  assert.equal(PF.mated(idx,{kind:'connector',owners:['a']},{kind:'connector',owners:['b']}),false);
});

function build() {
  const port=(instance,name,net,domain='electrical')=>({id:`${instance}:${name}`,instance,name,domain,net});
  return written({
    instances:[
      {path:'p',kind:'module',type:'plant.star',aspects:{assembly:{kind:'skid',name:'S-1'}}},
      {path:'p/CAB',parent:'p',kind:'module',type:'cab.star',
        io:{'field.p':'p/net:CAB.field.p','field.n':'p/net:CAB.field.n','spare[0]':'p/net:s0','pe':'p/net:pe'},
        attributes:{rows:2},
        aspects:{assembly:{kind:'cabinet'},'pf.io':{field:{type:'Loop'},spare:{type:'array(Net, 1)'},pe:{type:'Net',optional:true}},
          presentation:{kind:'control cabinet',lens:'electrical'},requirements:[{check:'isolated',at:['p/net:pe']}]}},
      {path:'p/CAB/K3',parent:'p/CAB',kind:'component',type:'hw.Supply',attributes:{tag:'K-3',rating:24},
        provenance:{rating:{origin:'derived',tool:'pf-cabinet'}},
        aspects:{part:{kind:'supply-terminal',mpn:'S-5'},'acme.cooling':{fan:true},
          presentation:{purpose:'Loop supply',symbol:{default:{name:'hw.supply',anchors:{a:'2'}}},representations:['hw.face','hw.bad']}}},
      {path:'p/CAB/X10',parent:'p/CAB',kind:'component',type:'pf.Connector',
        aspects:{mating:{face:['face.1']},presentation:{symbol:{default:{name:'pf.row',
          definition:{id:'pf.row',width:10,height:10,draw:[{d:'M 0 5 H 10'}],anchors:{face1:[0,5],back1:[10,5]}}}}}}},
      {path:'p/W1',parent:'p',kind:'component',type:'hw.Wire',attributes:{colour:'RD',length:{value:900,unit:'mm'}},
        aspects:{part:{kind:'wire'},conductor:{a:'a',b:'b'}}},
      {path:'p/EVIL',parent:'p',kind:'component',type:'hw.Evil',
        aspects:{presentation:{symbol:{default:{name:'hw.evil'}}}}},
    ],
    ports:[
      port('p/CAB/K3','+24 V','p/CAB/net:pc24'),port('p/CAB/K3','2','p/CAB/net:K3.2'),
      port('p/CAB/K3','4','p/CAB/net:K3.4'),port('p/CAB/K3','in','p/net:CAB.field.n'),
      port('p/CAB/X10','face.1','p/net:CAB.field.p'),port('p/CAB/X10','back.1','p/CAB/net:K3.2'),
      port('p/W1','a','p/net:CAB.field.p'),port('p/W1','b','p/net:far'),
      port('p/EVIL','1','p/net:far'),
    ],
    nets:[
      ...['CAB.field.p','CAB.field.n','s0','pe','far'].map(name=>({id:`p/net:${name}`,owner:'p',domain:'electrical',name})),
      ...['pc24','K3.2','K3.4'].map(name=>({id:`p/CAB/net:${name}`,owner:'p/CAB',domain:'electrical',name})),
      {id:'p/CAB/K3/net:supply',owner:'p/CAB/K3',domain:'electrical',name:'supply',
        ports:['p/CAB/K3:+24 V','p/CAB/K3:2','p/CAB/K3:4']},
      {id:'p/CAB/X10/net:1',owner:'p/CAB/X10',domain:'electrical',name:'1',ports:['p/CAB/X10:face.1','p/CAB/X10:back.1']},
      {id:'p/W1/net:a',owner:'p/W1',domain:'electrical',name:'a',ports:['p/W1:a','p/W1:b']},
    ],
    types:{
      'cab.star':{doc:'The control cabinet.'},
      'hw.Supply':{pins:{'2':{domain:'electrical'}},attributes:{rating:{type:'int'}},datasheet:'https://example.com/s5',doc:'A supply terminal.',
        symbols:{'hw.supply':{id:'hw.supply',width:20,height:20,draw:[{d:'M 0 10 L 20 10',fill:'surface'}],anchors:{a:[0,10]}}},
        representations:{'hw.face':{id:'hw.face',kind:'wire-entry',label:'Face',units:'mm',width:5,height:5,draw:[{d:'M 0 0 L 5 5'}]},
          'hw.bad':{id:'hw.bad',kind:'wire-entry',label:'Bad',units:'mm',width:5,height:5,draw:[{d:'M 0 0"/><script>alert(1)</script>'}]}}},
      'hw.Evil':{symbols:{'hw.evil':{id:'hw.evil',width:5,height:5,draw:[{d:'M 0 0 L 5 5'},{d:'javascript:alert(1)'}],anchors:{}}}},
    },
    derived:{
      nodes:[{id:'node:p/CAB/net:K3.2',domain:'electrical',
        nets:['p/CAB/K3/net:supply','p/CAB/X10/net:1','p/CAB/net:K3.2','p/CAB/net:K3.4','p/CAB/net:pc24','p/W1/net:a','p/net:CAB.field.p','p/net:far'],
        ports:['p/CAB/K3:+24 V','p/CAB/K3:2','p/CAB/K3:4','p/CAB/X10:back.1','p/CAB/X10:face.1','p/EVIL:1','p/W1:a','p/W1:b']},
        {id:'node:p/net:CAB.field.n',domain:'electrical',nets:['p/net:CAB.field.n'],ports:['p/CAB/K3:in']},
        {id:'node:p/net:pe',domain:'electrical',nets:['p/net:pe'],ports:[]},
        {id:'node:p/net:s0',domain:'electrical',nets:['p/net:s0'],ports:[]}],
      boundaries:[{module:'p/CAB',field:'field.p',net:'p/net:CAB.field.p',inside:['p/CAB/X10:face.1'],outside:['p/W1:a']}],
      conductors:[{instance:'p/W1',a:{name:'a',net:'p/net:CAB.field.p',lands:['p/CAB/X10:face.1']},
        b:{name:'b',net:'p/net:far',lands:['p/EVIL:1']},attributes:{colour:'RD',length:{value:900,unit:'mm'}}}],
      findings:[{id:'isolated:p/CAB#0',check:'isolated',outcome:'insufficient',subjects:['p/net:pe'],
        message:'no check engine present implements it',coverage:['p'],domains:['electrical']}],
      diagnostics:[{level:'warning',at:'cab.star:3:1-10',message:'pin 4 is spare'}],
    }});
}

test('a build is read as it is written, and nothing is reshaped on the way in',()=>{
  const raw=build(), before=PF.stable(raw), idx=PF.index(raw), at=path=>idx.instances.get(path);
  assert.equal(PF.stable(raw),before,'indexing never edits the build');

  // Every net is a net: the nets between parts, and a part's own nets, which
  // join its pins. One net of three pins is one junction.
  assert.equal(idx.nets.size,11);
  assert.deepEqual(PF.portsOn(idx,'p/net:CAB.field.p'),['p/CAB/X10:face.1','p/W1:a']);
  assert.deepEqual(PF.portsOn(idx,'p/CAB/K3/net:supply'),['p/CAB/K3:+24 V','p/CAB/K3:2','p/CAB/K3:4']);
  assert.deepEqual(idx.joins.get('p/CAB/K3/net:supply'),['p/CAB/net:pc24','p/CAB/net:K3.2','p/CAB/net:K3.4']);
  // What runs somewhere is what the build derived as a conductor.
  assert.deepEqual([...idx.conductors.keys()],['p/W1']);
  assert.equal(idx.conductors.get('p/W1').attributes.colour,'RD');
  // A node keeps its identity and every net it spans, inside parts too.
  const node=idx.netNode.get('p/net:far');
  assert.equal(node.id,'node:p/CAB/net:K3.2');
  assert.equal(idx.netNode.get('p/CAB/K3/net:supply'),node);
  assert.equal(node.ports.length,8);

  // A wire is drawn as the connection it is; a supply terminal and a
  // connector are places.
  const view=PF.project(idx,'p');
  assert(!view.boxes.some(box=>box.id==='p/W1'),'so the wire is drawn as the connection it is');
  const wire=view.edges.find(edge=>edge.carrier==='p/W1');
  assert.deepEqual([wire.label,wire.conductors],['W1',['p/W1']]);
  assert.deepEqual(PF.project(idx,'p/CAB').boxes.filter(box=>!box.boundary).map(box=>box.id),['p/CAB/K3','p/CAB/X10']);

  // Aspects, attributes and the type record are read where they are.
  const k3=at('p/CAB/K3'), cab=at('p/CAB');
  assert.deepEqual([k3.attributes.tag,k3.aspects.part.mpn,PF.doc(idx,k3),PF.sourceOf(idx,'p/CAB/K3')],
    ['K-3','S-5','A supply terminal.','cab.star']);
  assert.deepEqual([PF.doc(idx,cab),PF.sourceOf(idx,'p/CAB')],['The control cabinet.','cab.star']);
  assert.deepEqual([...PF.initialDomains(idx,'p/CAB')],['electrical']);
  assert.equal(PF.identity(cab).type,'Control cabinet');
  assert.equal(PF.identity(at('p')).type,'Skid');
  assert.deepEqual(PF.search(idx,'k-3').map(found=>found.id),['p/CAB/K3']);
  assert.deepEqual(PF.search(idx,'supply').map(found=>found.id),['p/CAB/K3'],'a part\'s own net is found through the part');

  // A flat io names one net per field, and a field is named as recorded.
  assert.deepEqual(PF.ioNets(cab,'field').sort(),['p/net:CAB.field.n','p/net:CAB.field.p']);
  assert.equal(PF.netName(idx,'p/net:CAB.field.p','p/CAB'),'field.p');
  assert.equal(PF.netName(idx,'p/net:s0','p/CAB'),'spare[0]');
  assert.equal(PF.netName(idx,'p/net:CAB.field.p','p'),'CAB.field.p');
  assert.deepEqual(PF.project(idx,'p/CAB').boxes.filter(box=>box.boundary).map(box=>box.field),['field']);

  // A type carries its drawings once; one made for a single instance comes
  // with that instance.
  assert.deepEqual(PF.symbolFor(idx,k3,'electrical').bindings,{a:'2'});
  assert.equal(PF.symbolFor(idx,k3,'electrical').def.width,20);
  assert.equal(PF.symbolFor(idx,at('p/CAB/X10'),'electrical').def.width,10);
  assert.deepEqual(PF.views(idx,'p/CAB/K3').map(view=>[view.id,!!view.missing]),[['hw.face',false],['hw.bad',true]]);
  // Path data is drawing data or it is not drawn: nothing else reaches the page.
  const evil=PF.symbolFor(idx,at('p/EVIL'),'electrical');
  assert.equal(evil.def,null);
  assert.equal(PF.placeSymbol(evil,[{id:'s',name:'1'}]).missing,true,'and the part falls back to a labelled box');

  // What was derived is read, not recomputed.
  assert.deepEqual(PF.boundariesOf(idx,'p/CAB').map(access=>access.contacts.map(c=>c.port)),[['p/CAB/X10:face.1']]);
  const [finding]=PF.findings(idx,'p');
  assert.deepEqual([finding.outcome,PF.findingInfo(idx,finding).subjects[0].kind],['insufficient','nets']);
  assert.equal(PF.verdict(PF.findings(idx,'p')).state,'insufficient');
  assert.equal(idx.diagnostics[0].message,'pin 4 is spare');
});

test('two builds compare record by record',()=>{
  const before=build(), after=build();
  after.instances.find(one=>one.path==='p/W1').attributes.colour='BK';
  after.types['hw.Supply'].symbols['hw.supply'].draw=[{d:'M 0 0 L 1 1'}];
  after.nets=after.nets.filter(net=>net.id!=='p/CAB/X10/net:1');
  const changes=PF.compare(before,after);
  assert.equal(changes.instances.get('p/W1'),'changed','a wire carries its own colour');
  assert.equal(changes.instances.get('p/CAB/K3'),'changed','a redrawn symbol marks what uses it');
  assert.equal(changes.nets.get('p/CAB/X10/net:1'),'removed');
  assert.equal(changes.instances.get('p/CAB'),undefined);
  const merged=PF.index(PF.union(before,after));
  assert(merged.nets.has('p/CAB/X10/net:1'),'what was removed stays readable beside what replaced it');
  assert(merged.joins.has('p/CAB/X10/net:1'));
});

test('a conductor is drawn as a line or component, and a terminal is not',()=>{
  const port=(instance,name,net)=>({id:`${instance}:${name}`,instance,name,domain:'electrical',net});
  const two=(path,a,b)=>({id:`${path}/net:${a}`,owner:path,domain:'electrical',name:a,ports:[`${path}:${a}`,`${path}:${b}`]});
  const component=(path,aspects={},attributes={})=>({path,parent:path.slice(0,path.lastIndexOf('/')),kind:'component',aspects,attributes});
  const ends={a:'a',b:'b'};
  const ferrule={kind:'ferrule',spec:'0.5 mm2'};
  const raw=written({
    instances:[{path:'p',kind:'module'},
      component('p/A'),component('p/B'),component('p/C'),
      component('p/K1'),
      component('p/W1',{conductor:ends},{colour:'RD'}),
      component('p/W2',{conductor:ends},{colour:'BU'})],
    ports:[port('p/A','1','p/net:n1'),port('p/B','1','p/net:n2'),port('p/B','2','p/net:n3'),port('p/C','1','p/net:n4'),
      port('p/C','2','p/net:n6'),
      port('p/W1','a','p/net:n1'),port('p/W1','b','p/net:n2'),
      port('p/K1','a','p/net:n5'),port('p/K1','b','p/net:n6'),port('p/A','2','p/net:n5'),
      port('p/W2','a','p/net:n3'),port('p/W2','b','p/net:n4')],
    nets:[...['n1','n2','n3','n4','n5','n6'].map(name=>({id:`p/net:${name}`,owner:'p',domain:'electrical',name})),
      ...['p/W1','p/K1','p/W2'].map(path=>two(path,'a','b'))],
    // A wire with ferrules crimped on is still one conductor: the ferrules
    // are terminations of its ends, with no pin or net of their own.
    derived:{conductors:[conductor('p/W1','p/net:n1','p/net:n2',{colour:'RD'}),
      conductor('p/W2','p/net:n3','p/net:n4',{colour:'BU'})],
      terminations:['a','b'].map(end=>({module:'p',form:'ferrule',ends:[`p/W2:${end}`],parts:[ferrule],origin:'authored',assembly:'p'}))}});
  const idx=PF.index(raw);
  assert.deepEqual(['p/W1','p/K1','p/W2'].map(path=>PF.carries(idx,path)),[true,false,true],
    'what conducts is what says it does');
  const view=PF.project(idx,'p'), boxes=view.boxes.map(box=>box.id);
  assert(!boxes.includes('p/W1'),'a wire is a line');
  assert(boxes.includes('p/K1'),'a terminal between the same two things is still a place');
  assert(!boxes.includes('p/W2'),'a wire with its ferrules is one line too');
  const lead=view.edges.find(edge=>edge.carrier==='p/W2');
  assert.deepEqual([lead.count,lead.conductors,lead.nets],[1,['p/W2'],['p/net:n3','p/net:n4']],
    'between its two ends, as the one conductor it is');
  assert(!view.boxes.some(box=>box.junction),'with no stop at a ferrule');
  assert.equal(PF.edgeColour(idx,lead).colours.length,1,'whose colour it is drawn in');
  // What the author says about the drawing still wins over what the thing is.
  raw.instances.find(i=>i.path==='p/W1').aspects.presentation={draw:'box'};
  assert(PF.project(PF.index(raw),'p').boxes.some(box=>box.id==='p/W1'));
});

// A condition in words, and whether it holds as fitted: a coil is off, a
// state is what the instance says.
test('a condition reads in words and holds as built the way the part was fitted',()=>{
  assert.equal(PF.conditionText({energised:['A1','A2']}),'energised');
  assert.equal(PF.conditionText({not:{energised:['A1','A2']}}),'not energised');
  assert.equal(PF.conditionText({all:[{state:'open'},{not:{state:'locked'}}]}),'open and not locked');
  const idx=PF.index(written({instances:[{path:'p',kind:'module'},
      {path:'p/HV',parent:'p',kind:'component',type:'t.Valve',attributes:{open:false}}],
    ports:[{id:'p/HV:a',instance:'p/HV',name:'a',net:'p/net:x',domain:'fluidic'},{id:'p/HV:b',instance:'p/HV',name:'b',net:'p/net:y',domain:'fluidic'}],
    nets:[{id:'p/net:x',owner:'p',domain:'fluidic',name:'x'},{id:'p/net:y',owner:'p',domain:'fluidic',name:'y'},
      {id:'p/HV/net:seat',owner:'p/HV',domain:'fluidic',name:'seat',ports:['p/HV:a','p/HV:b'],when:{state:'open'}}],
    types:{'t.Valve':{pins:{a:{},b:{}},states:['open']}}}));
  assert.equal(PF.asBuilt(idx,'p/HV',{state:'open'}),false);
  assert.equal(PF.asBuilt(idx,'p/HV',{energised:['a','b']}),false);
  const [seat]=PF.conditionalNets(idx,'p/HV');
  assert.deepEqual([seat.name,seat.pins,seat.text,seat.built],['seat',['a','b'],'open',false]);
  // The seat joins nothing always: its pins are no node.
  assert(!idx.joined.has('p/HV:a'));
});

test('mounting hardware is billed where its layout places it, and a ferrule says where it ends up',()=>{
  const rail={kind:'din-rail',mpn:'0801733'}, bracket={kind:'end-bracket',mpn:'3022218'}, ferrule={kind:'ferrule',spec:'0.5 mm2'};
  const idx=PF.index(written({
    instances:[{path:'p',kind:'module',aspects:{assembly:{kind:'cabinet'}}},
      {path:'p/X1',parent:'p',kind:'component',aspects:{part:{kind:'block'}}},
      {path:'p/W',parent:'p',kind:'component',aspects:{conductor:{a:'a',b:'b'}}}],
    ports:[{id:'p/X1:1',instance:'p/X1',name:'1',domain:'electrical',net:'p/net:n'},
      {id:'p/W:a',instance:'p/W',name:'a',domain:'electrical',net:'p/net:n'},
      {id:'p/W:b',instance:'p/W',name:'b',domain:'electrical',net:'p/net:m'}],
    nets:[{id:'p/net:n',owner:'p',domain:'electrical',name:'n'},{id:'p/net:m',owner:'p',domain:'electrical',name:'m'},
      {id:'p/W/net:a',owner:'p/W',domain:'electrical',name:'a',ports:['p/W:a','p/W:b']}],
    derived:{
      conductors:[{instance:'p/W',a:{name:'a',net:'p/net:n',lands:['p/X1:1']},b:{name:'b',net:'p/net:m',lands:[]},attributes:{}}],
      // Stated before the end was landed: no contact named, and still one place it ends up.
      terminations:[{module:'p',form:'ferrule',ends:['p/W:a'],parts:[ferrule],origin:'authored',assembly:'p'}],
      arrangements:[{assembly:'p',measured:true,placed:{},
        rails:{R1:{at:[0,0],length:300,profile:35,holds:['R1.1'],part:rail},R2:{at:[0,100],length:200,profile:35,holds:[],part:rail}},
        items:[{id:'R1.1',part:bracket,rail:'R1',offset:0,at:[4.75,0]}]}]}}));
  const data=PFBom.snapshot(idx,'p');
  const row=mpn=>data.rows.find(one=>one.part.mpn===mpn);
  assert.equal(row('0801733').quantity,2);
  assert.deepEqual(row('0801733').total_length,{value:500,unit:'mm'},'rails are bought by the cut');
  assert.equal(row('0801733').mounting,true);
  assert.deepEqual(row('3022218').items.map(item=>`${item.mounting.label} ${item.mounting.where}`),['R1.1 on rail R1 at 0 mm']);
  assert.equal(data.count,1,'mounting hardware is no instance');
  assert.equal(data.mountingCount,3);
  const finished=data.rows.find(one=>one.termination);
  assert.equal(finished.items[0].termination.fittedAt,'p/X1:1');
  assert.match(PFBom.csv(PFBom.report(idx,null,'p'),PFBom.ordered(PFBom.report(idx,null,'p'))).split('\r\n')[0],/"Mounted"$/);
});
