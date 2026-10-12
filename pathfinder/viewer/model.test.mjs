import test from 'node:test';
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
const require=createRequire(import.meta.url);
const PF=require('./model.js');
const ELK=require('./elk.bundled.js');
const design=PF.read(JSON.parse(readFileSync(new URL('../tests/fixtures/stand-1.json',import.meta.url))));
const idx=PF.index(design);

test('opening a leaf preserves its own component and ports through domain filtering',()=>{
  const leaf = design.instances.find(one => one.kind === 'component' && idx.instancePorts.get(one.path)?.length);
  const before = PF.stable(design);
  const projected = PF.projectConnectivity(idx, leaf.path, PF.DOMAINS);
  assert.deepEqual(projected.boxes.map(one => one.id), [leaf.path]);
  assert.deepEqual([...projected.sockets.values()].flatMap(one => one.ports).sort(),
    idx.instancePorts.get(leaf.path).map(one => one.id).sort());
  assert.equal(PF.projectConnectivity(idx, leaf.path, []).boxes.length, 0);
  assert.equal(PF.stable(design), before);
});

test('Assembly distinguishes placement data, route data, an empty layout and missing board geometry',()=>{
  const context = {PFUI:{localName: path => path.split('/').at(-1)}, PF, ELK, module:{exports:{}}};
  runInNewContext(readFileSync(new URL('./assembly.js',import.meta.url),'utf8'),context);
  const {capability} = context.module.exports;
  const graph = {root:'p', instances:[{path:'p',kind:'module',assembly:{kind:'Cabinet'},
    layout:{units:'mm',placements:[{instance:'p/X',at:[-20,30],rotation:90}]}},
    {path:'p/X',parent:'p',kind:'component'}, {path:'p/M',parent:'p',kind:'component'}],
    ports:[],nets:[],links:[],nodes:[],bundles:[],faces:[]};
  const choose = () => {
    const current = PF.index(graph);
    return capability({merged:idx,snapshotFor:()=>current},'p');
  };
  let result = choose();
  assert.equal(result.provider,'placements');
  assert.equal(result.availability,'partial');
  assert.deepEqual(Array.from(result.unplaced,one=>one.path),['p/M']);
  assert.equal(result.loom.points[0].rotation,90);
  graph.instances.push({path:'p/M/A',parent:'p/M',kind:'component'},
    {path:'p/M/B',parent:'p/M',kind:'component'});
  graph.instances[0].layout.placements.push({instance:'p/M/A',at:[80,0]});
  assert.deepEqual(Array.from(choose().unplaced,one=>one.path),['p/M/B'],
    'placing one child of a module does not silently place its siblings');
  graph.instances[0].assembly.kind='Harness';
  assert.equal(choose().provider,'loom');
  graph.instances[0].assembly.kind='Cabinet';
  graph.instances.splice(1);graph.instances[0].layout.placements=[];
  assert.equal(choose().availability,'ready','explicit empty data is still available');
  graph.instances[0].assembly.kind='Board';delete graph.instances[0].layout;
  result=choose();
  assert.equal(result.availability,'unavailable');
  assert.match(result.reason,/Board layout not available/);
});

test('crossings mark authored joins with dots and leave every other crossing plain',()=>{
  const context = {PFUI:{cachedLayout:()=>null}, PF, ELK, module:{exports:{}}};
  runInNewContext(readFileSync(new URL('./schematic.js',import.meta.url),'utf8'),context);
  const {crossings} = context.module.exports;
  const edge = (id,nets) => ({id,nets,domain:'electrical',conductors:1});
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

// A potential is the derived node: every net a physical link joins. The
// viewer follows one by clicking, so what it highlights is exactly this set.
test('derived potentials span cabinet, contacts, harness, terminals, and field cable',()=>{
  const node=id=>idx.netNode.get(idx.ports.get(id).net);
  const probe=node('plant/TT-101:1');
  assert.equal(probe.id,node('plant/CAB-1/A_RTD:1').id,'probe wiring reaches the card');
  assert.equal(probe.ports.length,16);
  assert.equal(probe.nets.length,8);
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
  const harness=view.edges.filter(e=>e.bundle==='Field' && e.conductors===8);
  assert.equal(harness.length,2,'cabinet and junction box each reach the harness as one bundled connection');
  assert.deepEqual([harness[0].conductors,harness[0].bundle],[8,'Field']);
  // Every field cable lands on component pins at both ends, so each is drawn
  // wire by wire and named after the interface field it carries. A bundle is
  // re-formed only where a connection reaches a product drawn elsewhere, as the
  // harness above does. The probe is drawn no differently from the transmitter.
  for(const carrier of ['plant/W101','plant/W102','plant/W103','plant/W104']) {
    const wires=view.edges.filter(e=>e.carrier===carrier);
    assert.equal(wires.length,2,`${carrier} draws both of its wires`);
    assert(wires.every(e=>e.conductors===1&&e.label.startsWith(carrier.split('/')[1]+' · ')));
    for (const wire of wires) for (const id of [wire.a,wire.b])
      assert.equal(view.sockets.get(id).nets.length,1,`${carrier}: separate conductors never share a bundled pin`);
    assert.equal(new Set(wires.flatMap(wire=>[wire.a,wire.b])).size,4,`${carrier}: each of the two wires has its own endpoints`);
  }
  const tube=view.edges.find(e=>e.carrier==='plant/L-001');
  assert.deepEqual([tube.label,tube.conductors,tube.domain],['L-001',1,'fluidic']);

  const cabinet=PF.project(idx,'plant/CAB-1');
  assert(cabinet.boxes.some(b=>b.boundary));
  assert(cabinet.boxes.some(b=>b.id==='plant/CAB-1/X1'),'a terminal strip is a place, not a connection');
  assert(cabinet.edges.every(e=>e.conductors===1),'cabinet wiring is drawn conductor by conductor');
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
  assert(cores.every(e=>e.conductors===1&&e.label.startsWith('W1 · ')));
  assert.equal(harnessView.edges.length,24,'8 leads in, 8 cores, 8 crimped ends out');
  assert(harnessView.boxes.some(b=>b.id==='plant/W-FIELD-1/E1'),'lead ends are a declared place, not a line');
  const cableSheet=PF.project(idx,'plant/W101');
  // A cable is a module of cores. Drawn on its own, folding every core away
  // would leave only the sheet's edges, so its cores stay boxes.
  assert.deepEqual(cableSheet.boxes.filter(b=>!b.boundary).map(b=>b.id),['plant/W101/1','plant/W101/2']);
  assert(!cableSheet.boxes.some(b=>b.boundary&&!b.sockets.length),'an unused io group is not drawn as an empty box');

  const junction=PF.project(idx,'plant/JB-1');
  assert(junction.boxes.some(b=>b.id==='plant/JB-1/X2'),'a strip wired only to the sheet edge stays a box');
  assert(junction.edges.every(e=>e.conductors===1));
});

test('a connection lists the physical conductors it carries',()=>{
  const view=PF.project(idx,'plant');
  const rows=view.edges.filter(e=>e.carrier==='plant/W101').flatMap(edge=>PF.conductors(idx,edge));
  assert.deepEqual(rows.map(r=>r.name).sort(),['n','p']);
  assert.equal(rows[0].kind,'core');
  assert.equal(rows[0].attrs.gauge.unit,'mm2');
  assert(rows[0].attrs.colour);
  assert(rows.every(r=>r.nets.length===2&&r.nets.every(net=>idx.nets.has(net))));
  const bundleOnly=view.edges.find(e=>e.bundle==='Field' && e.conductors===8);
  const bundled=PF.conductors(idx,bundleOnly);
  assert.equal(bundled.length,8,'a bundle without physical carriers lists its nets');
  assert(bundled.every(r=>r.link===null&&r.nets.length===1));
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
  const leads=structuredClone(idx.instances.get('plant/W-FIELD-1/E1'));
  delete leads.presentation;
  assert.equal(PF.identity(leads).type,'Module');
  leads.presentation={kind:'connector',purpose:'Male field connector'};
  assert.deepEqual(PF.identity(leads),{type:'Connector',purpose:'Male field connector'});
  // A generic connector is a component and says what it is through its part.
  assert.deepEqual(PF.identity(idx.instances.get('plant/W-FIELD-1/X1')),{type:'Connector',purpose:'male mating connector'});
  assert.equal(PF.identity({kind:'component',presentation:{kind:4,purpose:[]}}).type,'Component');
  assert.equal(PF.identity({kind:'module',assembly:{kind:'Board'}}).type,'PCB');
});

test('legacy authored domains seed initialization without assembly-based resets',()=>{
  const data=structuredClone(design), root=data.instances.find(i=>i.path==='plant');
  delete root.presentation;
  assert.deepEqual([...PF.initialDomains(PF.index(data),'plant')],PF.DOMAINS);
  root.presentation={lens:'fluidic'};
  assert.deepEqual([...PF.initialDomains(PF.index(data),'plant')],['fluidic']);
  root.presentation.lens='__proto__';root.assembly.kind='Board';
  assert.deepEqual([...PF.initialDomains(PF.index(data),'plant')],PF.DOMAINS);
});

test('domains filter contacts and connections without changing identity or connectivity',()=>{
  const before=PF.stable(design);
  for(const domain of ['electrical','fluidic']) {
    const view=PF.projectConnectivity(idx,'plant',[domain]);
    const valve=view.boxes.find(box=>box.id==='plant/FV-201');
    assert(valve);
    assert.deepEqual(valve.sockets.map(s=>s.name).sort(),domain==='electrical'?['A1','A2']:['a','b']);
    assert(view.edges.every(edge=>edge.domain===domain&&view.sockets.has(edge.a)&&view.sockets.has(edge.b)));
    assert(view.hidden.edges>0);
    assert(view.boxes.some(box=>box.id==='plant/FRAME'),'unconnected physical context is retained');
    for(const socket of view.sockets.values()) assert(socket.nets.every(id=>idx.nets.get(id).domain===domain));
  }
  assert(!PF.projectConnectivity(idx,'plant',['fluidic']).boxes.some(box=>box.id==='plant/CAB-1'));
  assert(PF.projectConnectivity(idx,'plant',['electrical']).boxes.some(box=>box.id==='plant/CAB-1'));
  assert.equal(PF.stable(design),before);
  assert.equal(idx.netNode.get(idx.ports.get('plant/TT-101:1').net).ports.length,16,'a lens never changes a potential');
});

test('a domain set filters presentation only, and all four states are meaningful',()=>{
  const before=PF.stable(design);
  const both=PF.projectConnectivity(idx,'plant',PF.DOMAINS);
  assert.deepEqual(both.hidden,{boxes:0,edges:0},'both domains hide nothing');
  assert.deepEqual(PF.stable(PF.projectConnectivity(idx,'plant',PF.DOMAINS).boxes.map(b=>b.id)),
    PF.stable(both.boxes.map(b=>b.id)),'an authored lens is read as the domain set it meant');
  for(const domain of PF.DOMAINS) {
    const one=PF.projectConnectivity(idx,'plant',[domain]);
    assert.deepEqual(PF.stable(one.boxes.map(b=>b.id)),PF.stable(PF.projectConnectivity(idx,'plant',[domain]).boxes.map(b=>b.id)));
    assert(one.edges.every(edge=>edge.domain===domain));
    assert(one.boxes.length<both.boxes.length || one.edges.length<both.edges.length);
  }
  // Neither domain is a state of its own: the connections go and the objects
  // the graph classifies in neither domain stay, so the sheet is not a lie.
  const neither=PF.projectConnectivity(idx,'plant',[]);
  assert.deepEqual(neither.edges,[],'no domain, no connections');
  assert.equal(neither.sockets.size,0,'and no contacts to click');
  assert(neither.boxes.some(box=>box.id==='plant/FRAME'),'physical context with no connections remains');
  assert(neither.boxes.every(box=>!PF.instanceDomains(idx,box.instance.path).length),
    'everything left is classified in neither domain');
  assert.equal(neither.hidden.boxes,both.boxes.length-neither.boxes.length,'what is hidden is counted, not forgotten');
  assert.equal(PF.stable(design),before,'no filter writes to the graph');
  assert.equal(idx.netNode.get(idx.ports.get('plant/TT-101:1').net).ports.length,16,
    'and no filter changes a potential');
  // Unknown or hostile domain names are not a third domain.
  assert.deepEqual([...PF.domainSet(['electrical','__proto__','plumbing'])],['electrical']);
  assert.deepEqual([...PF.domainSet(undefined)],[]);
});

test('a design opens on both domains unless its author named one',()=>{
  assert.deepEqual([...PF.initialDomains(idx,'plant')],PF.DOMAINS,'no declaration is not a preference');
  const data=structuredClone(design), root=data.instances.find(i=>i.path==='plant');
  root.presentation={lens:'fluidic'};
  assert.deepEqual([...PF.initialDomains(PF.index(data),'plant')],['fluidic']);
  root.presentation.lens='__proto__';
  assert.deepEqual([...PF.initialDomains(PF.index(data),'plant')],PF.DOMAINS);
  // An assembly kind says where hardware lives. It seeded a lens once; it is
  // not a standing instruction about which domains a reader may see.
  root.presentation={};
  root.assembly.kind='Cabinet';
  assert.deepEqual([...PF.initialDomains(PF.index(data),'plant')],PF.DOMAINS);
});

// The boundary read model is resolved by the graph, because the browser cannot
// run the resolver. These tests are about reading it honestly: an unknown
// shape is not half-read, and two snapshots are never resolved against each
// other.
const boundaryDesign = (version, access, extra = {}) => ({
  version: 1, root: 'plant',
  instances: [{path:'plant',parent:null,module:'m',kind:'module',io:{}},
    {path:'plant/CAB-1',parent:'plant',module:'m',kind:'module',io:{}}],
  ports: [], nets: [], bundles: [], links: [], nodes: [], faces: [], diagnostics: [],
  boundaries: {version, access}, ...extra,
});
const access = (id, over = {}) => ({id, scope:'plant/CAB-1', io:'x10', kind:'connector',
  endpoint:{instance:'plant/CAB-1/X10', name:'face'}, termination:'connector',
  owners:['plant/CAB-1/X10/X'],
  contacts:[{label:'1',field:'p',net:'n1',port:'p1',instance:'plant/CAB-1/X10/X',wired:true},
    {label:'2',net:'n2',port:'p2',instance:'plant/CAB-1/X10/X',wired:false}], ...over});

test('boundary access is indexed by its own identity and by the module it belongs to',()=>{
  const idx = PF.index(boundaryDesign(PF.BOUNDARY_VERSION,[access('a'),access('b',{io:'other'})]));
  assert.equal(idx.boundaries.size,2);
  assert.deepEqual(PF.boundariesOf(idx,'plant/CAB-1').map(a=>a.id),['a','b']);
  assert.deepEqual(PF.boundariesOf(idx,'plant'),[],'a boundary belongs to one module only');
  assert.equal(PF.boundaryName(idx.boundaries.get('a')),'X10.face');
  assert.equal(PF.accessKind('entry'),'Entry');
  // The contact this access does not carry stays in the group and out of the
  // exposed set: a two-way connector is not a one-way one.
  assert.deepEqual(PF.exposedContacts(idx.boundaries.get('a')).map(c=>c.label),['1']);
  assert.equal(idx.boundaries.get('a').contacts.length,2);
  // A generic access is named by its interface, never by a connector nobody
  // declared.
  const generic = PF.index(boundaryDesign(PF.BOUNDARY_VERSION,
    [access('g',{endpoint:undefined,termination:undefined,owners:[]})]));
  assert.equal(PF.boundaryName(generic.boundaries.get('g')),'x10');
});

test('a build carries where each io is reached and which connectors mate, derived and never declared',()=>{
  // Nothing in the sheets says where the cabinet's io is reached. The build
  // derives it: the ports on that net inside the module, and those outside.
  const reach = (module,field) => idx.reach.find(one=>one.module===module && one.field===field);
  const x10 = reach('plant/CAB-1','x10.fill_out');
  assert.deepEqual(x10.inside,['plant/CAB-1/X10:face.3']);
  assert.deepEqual(x10.outside,['plant/W-FIELD-1/X1:face.3']);
  assert.equal(idx.ports.get(x10.inside[0]).net,x10.net,'a boundary names the net its ports are actually on');
  // The junction box is reached at a terminal, and the harness lands a
  // ferrule on it: the same derivation, with no entry or re-export rule.
  const field = reach('plant/JB-1','field.fill_out');
  assert.deepEqual([field.inside,field.outside],[['plant/JB-1/X2/3:a'],['plant/W-FIELD-1/E1/3:lead']]);
  // The harness sees the cabinet's connector from its own side of that net.
  assert.deepEqual(reach('plant/W-FIELD-1','cab.fill_out').inside,['plant/W-FIELD-1/X1:face.3']);
  assert.equal(idx.reach.filter(one=>one.module==='plant/CAB-1').length,8);
  assert.deepEqual(idx.reach.filter(one=>one.module==='plant'),[],'the root declares no io');
  // One pair, because two faces sit on the same nets.
  assert.deepEqual(idx.mates.map(mate=>mate.connectors),[['plant/CAB-1/X10','plant/W-FIELD-1/X1']]);
  // Inside the cabinet the io net is called what the cabinet calls it.
  assert.equal(PF.netName(idx,x10.net,'plant/CAB-1'),'x10.fill_out');
  assert.equal(PF.netName(idx,x10.net,'plant'),'CAB-1.x10.fill_out');
});

// The next two tests, and the harness-plug one near the end of this file,
// read declared boundary access, which kernel v2 no longer has: a boundary
// is derived, and the Assembly drawing that turns one into a connector on a
// wall returns with the layout crates (docs/v2/plan.md, step 9). They are
// kept as written and skipped until then.
test.skip('the stand resolves its real boundaries into the identities the drawing uses',()=>{
  // The reviewed graph carries the resolver's own answer, so these are the
  // contacts the viewer shows rather than ones it worked out for itself.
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
  const junction = PF.boundariesOf(idx,'plant/JB-1')[0];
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
  // Nothing is a boundary that was not declared one.
  assert.deepEqual(PF.boundariesOf(idx,'plant'),[]);
  assert.deepEqual(PF.boundariesOf(idx,'plant/TT-101'),[]);
});

test.skip('the physical projection makes carriers connections and keeps their membership',()=>{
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
  assert.deepEqual(ends.map(end=>PF.boundaryName(end.access)),['X1.face','E1.b'],
    'and the carrier keeps its own end as well as the one it reaches');
  // What lands on a boundary is recorded from both sides, and says nothing
  // about whether the two housings mate.
  const facing = plan.facing.get(idx.boundaries.get(ends[0].atAccess).id);
  assert.deepEqual(facing.map(one=>one.carrier),['plant/W-FIELD-1']);

  // Membership is the carrier's own subtree, not everything on its potentials.
  const members = carrier('W-FIELD-1').members;
  assert.equal(members.conductors,8);
  assert([...members.ports].every(id=>PF.within(idx.ports.get(id).instance,'plant/W-FIELD-1')));
  const cabinetPort = idx.design.ports.find(port=>PF.within(port.instance,'plant/CAB-1'));
  assert(!members.ports.has(cabinetPort.id),
    'a shared potential does not pull the cabinet into the harness');
  // A cable's shield returns inside itself and is not a place the cable goes.
  assert.deepEqual(carrier('W101').ends.map(end=>end.at),['plant/TT-101','plant/JB-1']);
});

test('a read model the viewer does not know is read as no boundaries at all',()=>{
  for (const version of [0, PF.BOUNDARY_VERSION + 1, undefined]) {
    const idx = PF.index(boundaryDesign(version,[access('a')]));
    assert.equal(idx.boundaries.size,0,`version ${version} is not read in halves`);
  }
  const legacy = PF.index(boundaryDesign(PF.BOUNDARY_VERSION,[],{boundaries:undefined}));
  assert.equal(legacy.boundaries.size,0,'a graph saved before boundaries existed still loads');
});

test('comparison keeps each snapshot resolved on its own instead of merging them',()=>{
  const before = boundaryDesign(PF.BOUNDARY_VERSION,
    [access('kept',{contacts:[{label:'1',field:'p',net:'old',port:'old-port',wired:true}]}),
     access('removed')]);
  const after = boundaryDesign(PF.BOUNDARY_VERSION,
    [access('kept',{contacts:[{label:'1',field:'p',net:'new',port:'new-port',wired:true}]}),
     access('added')]);
  const merged = PF.index(PF.union(before,after));
  assert.deepEqual([...merged.boundaries.keys()].sort(),['added','kept','removed']);
  // A removed connector resolves to its own old ports rather than borrowing
  // the ports of whatever now stands in its place.
  assert.equal(merged.boundaries.get('removed').contacts[0].port,'p1');
  assert.equal(merged.boundaries.get('kept').contacts[0].port,'new-port',
    'where both snapshots resolve it, the current answer is the one shown');
  assert.equal(PF.index(before).boundaries.get('kept').contacts[0].port,'old-port',
    'and each snapshot keeps its own membership independently');
  // Two shapes that were never comparable are not spliced together.
  const stale = PF.union(boundaryDesign(PF.BOUNDARY_VERSION - 1,[access('gone')]),after);
  assert.deepEqual([...PF.index(stale).boundaries.keys()].sort(),['added','kept']);
});

test('authored documentation reaches the graph as plain paragraphs',()=>{
  const valve=idx.instances.get('plant/FV-201'),harness=idx.instances.get('plant/W-FIELD-1');
  assert.match(valve.doc,/^Normally closed solenoid valve/);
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
  const overview=PF.projectConnectivity(idx,'plant',PF.DOMAINS);
  const box=overview.boxes.find(b=>b.id==='plant/FV-201');
  assert(box.symbol.grouped);
  assert.deepEqual(box.symbol.parts.map(p=>[p.domain,p.symbol.name]),[['electrical','pf.coil'],['fluidic','pf.valve']]);
  assert.equal(box.symbol.anchors.size,4);
  for(const lens of ['fluidic','electrical']) {
    const pure=PF.projectConnectivity(idx,'plant',[lens]).boxes.find(b=>b.id===box.id);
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

// The stand is the reviewed example, so a component that still falls back to a
// labelled box there is a gap in the symbol library rather than a design choice.
test('every connected component in the stand is drawn as a schematic symbol',()=>{
  const drawn=box=>box.symbol && (box.symbol.grouped
    ? box.symbol.parts.every(part=>part.symbol?.drawn) : box.symbol.drawn);
  for(const scope of ['plant','plant/TT-101']) {
    for(const box of PF.projectConnectivity(idx,scope,PF.DOMAINS).boxes) {
      if(box.boundary||box.instance?.kind!=='component'||!box.sockets.length) continue;
      assert(drawn(box),`${box.id} falls back to a labelled box`);
    }
  }
  const named=new Set(idx.design.symbols.map(s=>s.id));
  for(const id of ['pf.regulator','pf.hand-valve','pf.supply','pf.vent','pf.transmitter','pf.loop.2wire','pf.rtd','pf.well'])
    assert(named.has(id),`${id} is missing from the library`);
  // The two field instruments are the same kind of thing and are drawn the same
  // way: one component, one grouped drawing, a process lane and a signal lane.
  const boxes=PF.projectConnectivity(idx,'plant',PF.DOMAINS).boxes;
  for(const [id,parts] of [['plant/TT-101',['pf.rtd','pf.well']],['plant/PT-101',['pf.loop.2wire','pf.transmitter']]]) {
    const box=boxes.find(box=>box.id===id);
    assert.equal(box.instance.kind,'component',`${id} is one component, not a wrapper around one`);
    assert.deepEqual(box.symbol.parts.map(part=>part.symbol.name),parts);
  }
});

// An anchor says where a connection reaches the drawing, so it has to sit on
// the drawing's edge: a contact placed inside the shape would cover it.
test('every symbol places its anchors on its own border',()=>{
  for(const def of idx.design.symbols) {
    assert(def.width>0&&def.height>0,`${def.id} has no size`);
    for(const [name,[x,y]] of Object.entries(def.anchors)) {
      assert(x===0||y===0||x===def.width||y===def.height,`${def.id} anchor ${name} is not on the border`);
      assert(x>=0&&y>=0&&x<=def.width&&y<=def.height,`${def.id} anchor ${name} is outside the symbol`);
    }
  }
});

test('missing or incomplete symbols retain every contact with independent domain fallbacks',()=>{
  for(const failure of ['missing','incomplete']) {
    const data=structuredClone(design);
    if(failure==='missing') data.symbols=data.symbols.filter(s=>s.id!=='pf.coil');
    else data.instances.find(i=>i.path==='plant/FV-201').symbol.electrical.anchors={A1:'absent'};
    const index=PF.index(data);
    const box=PF.projectConnectivity(index,'plant',PF.DOMAINS).boxes.find(b=>b.id==='plant/FV-201');
    assert(box.symbol.grouped);
    assert.equal(box.sockets.length,4);
    assert.equal(box.symbol.anchors.size,4);
    const [electrical,fluidic]=box.symbol.parts;
    assert(!electrical.symbol.drawn);
    assert.equal(electrical.symbol.missing,failure==='missing');
    assert(fluidic.symbol.drawn);
    const pure=PF.projectConnectivity(index,'plant',['electrical']).boxes.find(b=>b.id===box.id);
    assert(!pure.symbol.drawn);
    assert.equal(pure.sockets.length,2);
  }
  const legacy=structuredClone(design);
  delete legacy.symbols;
  for(const instance of legacy.instances) delete instance.symbol;
  const legacyView=PF.projectConnectivity(PF.index(legacy),'plant',PF.DOMAINS);
  assert(legacyView.boxes.every(b=>!b.symbol || b.symbol.parts.every(p=>!p.symbol)));
  assert.equal(legacyView.boxes.find(b=>b.id==='plant/FV-201').symbol.anchors.size,4);
});

test('project symbols use explicit anchors and lens overrides without new topology',()=>{
  // The overview is the one lens whose name is not a connection domain, so it
  // is where a drawing can differ from the one its own domain sheet uses.
  const data=structuredClone(design), valve=data.instances.find(i=>i.path==='plant/HV-001');
  data.symbols.push({id:'project.actuator',width:80,height:40,draw:[{d:'M 0 20 H 80'}],anchors:{inlet:[0,20],outlet:[80,20]}});
  valve.symbol.overview={name:'project.actuator',anchors:{inlet:'a',outlet:'b'}};
  const idx2=PF.index(data);
  const box=PF.projectConnectivity(idx2,'plant',PF.DOMAINS).boxes.find(b=>b.id===valve.path);
  assert(box.symbol.drawn);
  assert.equal(box.symbol.name,'project.actuator');
  assert.deepEqual([...box.symbol.anchors.values()],['inlet','outlet']);
  assert.equal(PF.projectConnectivity(idx2,'plant',['fluidic']).boxes.find(b=>b.id===valve.path).symbol.name,
    'pf.hand-valve','a domain sheet keeps its own drawing');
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
  // The junction box leaves its sheet on four separate electrical circuits.
  const electrical=PF.projectConnectivity(idx,'plant/JB-1',['electrical']).boxes.filter(box=>box.boundary);
  assert.deepEqual(electrical.map(box=>box.field).sort(),['do','field','loop','rtd']);
  assert(electrical.every(box=>box.sockets.length));
  assert.deepEqual(PF.projectConnectivity(idx,'plant/JB-1',['fluidic']).boxes.filter(box=>box.boundary),[],
    'a lens no contact reaches draws no boundary box at all');
});

test('through-links and anchors orient both ends without changing the projected graph',()=>{
  for(const scope of ['plant/W101','plant/W-FIELD-1/W1','plant/CAB-1/X1','plant/W-FIELD-1/E1','plant/CAB-1/X10']) {
    const view=PF.projectConnectivity(idx,scope,['electrical']);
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
  const view=PF.projectConnectivity(idx,'plant/CAB-1',['electrical']);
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

test('conductor colour follows physical links, never transitive potentials or bundles',()=>{
  // Each link joins two ports of its own component; the nets are what those
  // ports sit on, which is what an edge is drawn between.
  const link=(id,component,a,b,role,attrs={})=>({id,component,a:`${component}:${a}`,b:`${component}:${b}`,role,kind:role==='contact'?'terminal':'wire',attrs});
  const port=(component,name,net)=>({id:`${component}:${name}`,instance:component,name,net,domain:'electrical'});
  const idx=PF.index({instances:[],nets:[],bundles:[],nodes:[],faces:[],
    ports:[port('R','1','a'),port('R','2','b'),port('T','1','b'),port('T','2','c'),port('K','1','c'),port('K','2','d')],
    links:[link('red','R','1','2','conductor',{colour:'RD'}),link('terminal','T','1','2','contact'),
      link('black','K','1','2','conductor',{colour:'BK'})]});
  const edge=(nets,ids=[])=>({nets,links:ids,conductors:1});
  assert.equal(PF.edgeColour(idx,edge(['a'])).label,'RD');
  assert.equal(PF.edgeColour(idx,edge(['d'])).label,'BK');
  assert.deepEqual(PF.edgeColour(idx,edge(['b','c'])).colours,[]);
  assert.deepEqual(PF.edgeColour(idx,edge(['b','c'],['terminal'])).colours,[]);
  assert.deepEqual(PF.edgeColour(idx,{...edge(['a'],['red']),conductors:2}).colours,[]);
  // A connection with no conductor behind it is continuity the design states,
  // not a wire whose colour was left out, and it says so.
  const logical=PF.edgeColour(idx,edge(['missing']));
  assert.equal(logical.logical,true);
  assert.match(logical.label,/no conductor authored/);
  assert(!PF.edgeColour(idx,edge(['b','c'])).logical,'an adjacent conductor is still a conductor');
});

test('physical views come from the type, in authored order, and report a missing one',()=>{
  const design={version:1,root:"p",instances:[
      {path:"p",parent:null,module:"p.star",kind:"module"},
      {path:"p/X1",parent:"p",module:"p.star",kind:"component",
        representations:["face.mating","face.entry","face.gone"]}],
    ports:[],nets:[],bundles:[],links:[],nodes:[],faces:[],diagnostics:[],
    representations:[
      {id:"face.entry",kind:"wire-entry",label:"Wire entry",units:"mm",width:10,height:10,draw:[]},
      {id:"face.mating",kind:"mating-face",label:"Mating face",units:"mm",width:10,height:10,draw:[]}]};
  const idx=PF.index(design);
  // Authored order, not the order the graph happens to store definitions in.
  assert.deepEqual(PF.views(idx,"p/X1").map(v=>v.id),["face.mating","face.entry","face.gone"]);
  assert.equal(PF.views(idx,"p/X1")[0].label,"Mating face");
  assert.equal(PF.views(idx,"p/X1")[2].missing,true);
  assert.deepEqual(PF.views(idx,"p"),[]);
});

test('redrawing a face marks the components that use it, not every component',()=>{
  const base=(d)=>({version:1,root:"p",instances:[
      {path:"p",parent:null,module:"p.star",kind:"module"},
      {path:"p/X1",parent:"p",module:"p.star",kind:"component",representations:["face"]},
      {path:"p/X2",parent:"p",module:"p.star",kind:"component"}],
    ports:[],nets:[],bundles:[],links:[],nodes:[],faces:[],diagnostics:[],
    representations:[{id:"face",kind:"mating-face",label:"Mating face",units:"mm",width:10,height:10,draw:[{d}]}]});
  const changes=PF.compare(base("M 0 0 L 10 0"),base("M 0 0 L 10 10"));
  assert.equal(changes.instances.get("p/X1"),"changed");
  assert.equal(changes.instances.get("p/X2"),undefined);
  // Both snapshots stay resolvable, so a removed component still has a face.
  assert.equal(PF.union(base("M 0 0 L 10 0"),base("M 0 0 L 10 10")).representations.length,1);
});

test('findings reach the hardware they are about, and an open question is never a pass',()=>{
  const design={version:1,root:"p",instances:[
      {path:"p",parent:null,module:"p.star",kind:"module"},
      {path:"p/A",parent:"p",module:"p.star",kind:"module"},
      {path:"p/A/X1",parent:"p/A",module:"p.star",kind:"component"},
      {path:"p/B",parent:"p",module:"p.star",kind:"module"}],
    ports:[],nets:[],bundles:[],links:[],nodes:[],faces:[],diagnostics:[],
    findings:[
      {id:"c:1",check:"contact-wire",outcome:"pass",at:["p/A/X1"],message:"fine"},
      {id:"c:2",check:"contact-wire",outcome:"insufficient",at:["p/A/X1:back.1","p/A/W1/seg#0"],message:"unknown"},
      {id:"c:3",check:"contact-wire",outcome:"not-applicable",at:["p/B"],message:"nothing"}]};
  design.ports.push({id:"p/A/X1:back.1",instance:"p/A/X1",net:"n",domain:"electrical"});
  const idx=PF.index(design);
  // Actual indexed ports establish ownership; ID spelling is not evidence.
  assert.deepEqual(PF.findings(idx,"p/A/X1").map(f=>f.id),["c:1","c:2"]);
  assert.deepEqual(PF.findings(idx,"p/A").map(f=>f.id),["c:1","c:2"]);
  assert.deepEqual(PF.findings(idx,"p").map(f=>f.id),["c:1","c:2","c:3"]);
  assert.deepEqual(PF.findings(idx,"p/B").map(f=>f.id),["c:3"]);
  // One unresolved check outweighs any number of passes.
  assert.equal(PF.verdict(PF.findings(idx,"p")).state,"insufficient");
  assert.equal(PF.verdict(PF.findings(idx,"p/A/X1")).state,"insufficient");
  assert.equal(PF.verdict([{outcome:"pass"},{outcome:"not-applicable"}]).state,"pass");
  assert.equal(PF.verdict([{outcome:"pass"},{outcome:"fail"},{outcome:"insufficient"}]).state,"fail");
  assert.equal(PF.verdict([]).state,"none");
});

// A loom is a projection of the layout an assembly already carries. It adds no
// instances, ports, or conductors of its own: every one it names comes from
// the same records the schematic is drawn from.
test('a loom projects the authored layout onto the hardware the schematic already has',()=>{
  const wire=(id,owner)=>({id:`${owner}/link#${id}`,component:owner,a:`${owner}:A`,b:`${owner}:B`,role:"conductor",kind:"core",attrs:{colour:"RD"}});
  const end=(owner,name,net)=>({id:`${owner}:${name}`,instance:owner,name,net,domain:"electrical"});
  const design={version:1,root:"p",instances:[
      {path:"p",parent:null,module:"p.star",kind:"module"},
      {path:"p/H",parent:"p",module:"h.star",kind:"module",assembly:{kind:"Harness"},layout:{
        units:"mm",
        placements:[{instance:"p/H/X1",at:[0,100]},{instance:"p/H/X2",at:[600,100],rotation:180}],
        branches:[{id:"B1",at:[300,100],label:"Breakout"}],
        sections:[
          {id:"S1",a:"p/H/X1",b:"B1",length:{value:300,unit:"mm"},carries:["p/H/W1"]},
          {id:"S2",a:"B1",b:"p/H/X2",length:{value:300,unit:"mm"},carries:["p/H/W1"]},
          {id:"S3",a:"B1",b:"p/H/X2",carries:[]}]}},
      {path:"p/H/X1",parent:"p/H",module:"c.star",kind:"component"},
      {path:"p/H/X2",parent:"p/H",module:"c.star",kind:"component"},
      {path:"p/H/W1",parent:"p/H",module:"w.star",kind:"component"},
      {path:"p/H/W2",parent:"p/H",module:"w.star",kind:"component"}],
    ports:[end("p/H/W1","A","n1"),end("p/H/W1","B","n2"),end("p/H/W2","A","n3"),end("p/H/W2","B","n4")],
    nets:[],bundles:[],nodes:[],faces:[],diagnostics:[],
    links:[wire(0,"p/H/W1"),wire(0,"p/H/W2")]};
  const idx=PF.index(design);
  assert.equal(PF.loom(idx,"p"),null,"an assembly with no layout has no loom");
  const loom=PF.loom(idx,"p/H");
  assert.deepEqual(loom.points.map(p=>p.id),["p/H/X1","p/H/X2","B1"]);
  assert.equal(loom.points.find(p=>p.kind==="branch").label,"Breakout");
  assert.equal(loom.points.find(p=>p.id==="p/H/X2").rotation,180,"orientation is drawing data");
  // A section reaches its endpoints and the conductors of what it carries; the
  // conductors are the cable's own links, never new ones.
  const trunk=loom.sections.find(s=>s.id==="S1");
  assert.equal(trunk.from.id,"p/H/X1");
  assert.equal(trunk.to.id,"B1");
  assert.deepEqual(trunk.conductors.map(c=>c.link.id),["p/H/W1/link#0"]);
  assert.deepEqual(trunk.conductors[0].nets,["n1","n2"],"a conductor reaches the nets its own ports sit on");
  assert.deepEqual(loom.carried.get("p/H/W1"),["S1","S2"]);
  // A run nobody measured states no length rather than borrowing one from the
  // drawing, and hardware nobody routed is named rather than left out.
  assert.equal(loom.sections.find(s=>s.id==="S3").length,undefined);
  assert.deepEqual(loom.routed,["p/H/W1"]);
  assert.deepEqual(loom.unrouted,["p/H/W2"]);
  assert.deepEqual(loom.bounds,{minX:0,maxX:600,minY:100,maxY:100});
});

const PFBom=require('./bom.js');
// A bill of materials answers what hardware a scope contains. It counts the
// Part records actually written into the graph and nothing else: no endpoint
// proxy, no logical bundle, and no purchased item invented for an assembly
// nobody gave a part number to.
const bomGraph=()=>({version:1,root:"p",
  instances:[
    {path:"p",parent:null,module:"p.star",kind:"module",assembly:{kind:"Skid"}},
    {path:"p/FRAME",parent:"p",module:"f.star",kind:"component",part:{kind:"frame"}},
    {path:"p/SPARE",parent:"p",module:"f.star",kind:"component"},
    // An assembly may carry its own recorded part. It is grouped under itself
    // rather than under its parent, exactly as `pf bom` groups it.
    {path:"p/CAB",parent:"p",module:"c.star",kind:"module",assembly:{kind:"Cabinet"},part:{kind:"enclosure"}},
    {path:"p/CAB/X1",parent:"p/CAB",module:"x.star",kind:"component",part:{kind:"connector"},tag:"X1"},
    {path:"p/CAB/X2",parent:"p/CAB",module:"x.star",kind:"component",part:{kind:"connector"},tag:"FIELD"},
    {path:"p/CAB/V1",parent:"p/CAB",module:"v.star",kind:"component",part:{kind:"valve",specification:"dual"}},
    {path:"p/CAB/FT",parent:"p/CAB",module:"t.star",kind:"component",part:{kind:"transmitter"}},
    {path:"p/CAB/BOLT",parent:"p/CAB",module:"b.star",kind:"component",part:{kind:"bolt"}},
    {path:"p/CAB/W",parent:"p/CAB",module:"w.star",kind:"module",assembly:{kind:"Harness"}},
    {path:"p/CAB/W/W1",parent:"p/CAB/W",module:"s.star",kind:"component",
      part:{kind:"wire",specification:"0.5"},attributes:{length:{value:100,unit:"mm"}}},
    {path:"p/CAB/W/W2",parent:"p/CAB/W",module:"s.star",kind:"component",part:{kind:"wire",specification:"0.5"}},
    {path:"p/CAB/W/W3",parent:"p/CAB/W",module:"s.star",kind:"component",part:{kind:"wire",specification:"1.0"}},
    {path:"p/CAB/W/SLEEVE",parent:"p/CAB/W",module:"s.star",kind:"component",
      part:{kind:"sleeve"},attributes:{length:{value:30,unit:"mm"}}}],
  ports:[{id:"p/CAB/X1:1",instance:"p/CAB/X1",net:"n1",domain:"electrical"},
    {id:"p/CAB/X2:1",instance:"p/CAB/X2",net:"n1",domain:"electrical"},
    {id:"p/CAB/V1:E",instance:"p/CAB/V1",net:"n1",domain:"electrical"},
    {id:"p/CAB/V1:F",instance:"p/CAB/V1",net:"n2",domain:"fluidic"},
    {id:"p/CAB/FT:F",instance:"p/CAB/FT",net:"n2",domain:"fluidic"},
    // W1's two ends land on one net; the link still names which end is which.
    {id:"p/CAB/W/W1:A",instance:"p/CAB/W/W1",net:"n3",domain:"electrical"},
    {id:"p/CAB/W/W1:B",instance:"p/CAB/W/W1",net:"n3",domain:"electrical"}],
  nets:[{id:"n1",domain:"electrical"},{id:"n2",domain:"fluidic"},{id:"n3",domain:"electrical"}],
  links:[{id:"p/CAB/W/W1/link#0",component:"p/CAB/W/W1",a:"p/CAB/W/W1:A",b:"p/CAB/W/W1:B",role:"conductor",kind:"core"}],
  nodes:[],bundles:[],faces:[],diagnostics:[]});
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
  current.instances.push({path:"p/CAB/SPARE-X",parent:"p/CAB",module:"x.star",kind:"component",part:{kind:"connector"}});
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

const PFValidation=require('./validation.js');
function validationFixture() {
  return {root:'p',instances:[{path:'p',kind:'module'},
    {path:'p/A',parent:'p',kind:'module'}, {path:'p/B',parent:'p',kind:'module'},
    {path:'p/A/X',parent:'p/A',kind:'component'}, {path:'p/A/unrelated',parent:'p/A',kind:'component'},
    {path:'p/B/Y',parent:'p/B',kind:'component'}],
    ports:[{id:'opaque-contact',instance:'p/A/X',net:'opaque-net',domain:'electrical'},
      {id:'other-contact',instance:'p/B/Y',net:'opaque-net',domain:'electrical'}],
    nets:[{id:'opaque-net',owner:'p',domain:'electrical',ports:['opaque-contact','other-contact']}],
    bundles:[{id:'bundle:escaped%2Ename',fields:{a:'opaque-net'}}],links:[],nodes:[],faces:[],
    diagnostics:[], findings:[
      {id:'cross',check:'mating-interface',outcome:'fail',at:['opaque-contact','other-contact'],message:'Wrong key'},
      {id:'assembly',check:'layout',outcome:'insufficient',at:['p/A'],coverage:['p/A/X'],domains:['electrical'],message:'Length missing'},
      {id:'neutral',check:'mechanical',outcome:'pass',at:['p/B'],domains:[],message:'Recorded'},
      {id:'unknown',check:'old-rule',outcome:'not-applicable',at:['looks/like/p/A:not-real'],message:'Old reference'}]};
}
test('Validation uses indexed subjects and explicit coverage, with no prefix guessing or sibling leakage',()=>{
  const graph=validationFixture(), idx=PF.index(graph), frozen=PF.stable(graph);
  assert.deepEqual(PF.findings(idx,'p/A/X').map(f=>f.id),['cross','assembly']);
  assert.deepEqual(PF.findings(idx,'p/A/unrelated'),[]);
  assert.deepEqual(PF.findings(idx,'p/B/Y').map(f=>f.id),['cross']);
  assert.equal(PF.findings(idx,'p').filter(f=>f.id==='cross').length,1);
  const bundle=PF.subject(idx,'bundle:escaped%2Ename');
  assert.deepEqual(bundle.owners,['p','p/A/X','p/B/Y']);
  assert.deepEqual(bundle.domains,['electrical']);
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
  const before=validationFixture(), after=structuredClone(before);
  after.findings=after.findings.filter(f=>!['assembly','unknown'].includes(f.id));
  after.findings[0].outcome='pass';after.findings[0].message='Correct key';
  after.findings[1].message='Updated evidence';
  after.findings.push({id:'new',check:'new-rule',outcome:'not-applicable',at:['p/B'],message:'Not applicable'});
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
  graph.instances[1].layout={sections:[{id:'run',carries:['p/A/X']}],branches:[{id:'split'}]};
  graph.diagnostics=[{level:'warning',at:'opaque-contact',message:'Source warning'},
    {level:'error',at:'p/B/Y',message:'Graph error'}];
  const idx=PF.index(graph), ref=PF.subject(idx,{kind:'sections',id:'run',scope:'p/A'});
  assert.deepEqual(ref.owners,['p/A/X']);assert.equal(ref.resolved,true);
  assert.equal(PF.subject(idx,{kind:'sections',id:'run',scope:'p/B'}).resolved,false);
  const data=PFValidation.snapshot(idx,'p/A');
  assert.equal(data.diagnostics.length,1);assert.equal(data.diagnostics[0].level,'warning');
  assert.equal(data.verdict.state,'fail');
});


// Skipped with the Assembly drawing; see the note above the boundary tests.
test.skip('all harness plugs land when several ends reach the same enclosure',()=>{
  const graph = JSON.parse(JSON.stringify(design));
  // Split each existing cabinet-side access into two disjoint contact groups.
  // Both harness plugs still terminate on CAB-1, through different accesses.
  for (const scope of ['plant/CAB-1','plant/W-FIELD-1']) {
    const original = graph.boundaries.access.find(a=>a.scope===scope && a.kind==='connector');
    const second = {...original,id:original.id+'-second',io:original.io+'-second',
      contacts:original.contacts.slice(4)};
    original.contacts = original.contacts.slice(0,4);
    graph.boundaries.access.push(second);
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
    assert(harness.links.some(link=>link.ends.includes(plug.id)));
  }
  assert(!harness.ends.some(e=>e.undeclared && e.at==='plant/CAB-1'));
});

test('the read model answers what the records alone would leave to inference',()=>{
  assert.equal(idx.read?.version,PF.READ_VERSION,'the reviewed build carries its derived read model');
  assert.equal(PF.identity(idx.instances.get('plant/JB-1/X2')).type,'Terminal strip');
  assert.equal(PF.identity(idx.instances.get('plant/W-FIELD-1/W1')).type,'Cable');
  assert.equal(PF.identity(idx.instances.get('plant/W-FIELD-1/W1/3')).type,'Core');
  // Two accesses mate when the build derived a pair between what is behind them.
  const cabinet={kind:'connector',owners:['plant/CAB-1/X10']};
  assert.equal(PF.mated(idx,cabinet,{kind:'connector',owners:['plant/W-FIELD-1/X1']}),true,'the derived pair mates');
  assert.equal(PF.mated(idx,cabinet,{kind:'leads',owners:['plant/W-FIELD-1/E1/3']}),false,'lead ends mate with nothing');
  // Without a read model a viewer can only see two declared connectors.
  const bare=structuredClone(design);delete bare.read;
  const plain=PF.index(bare);
  assert.equal(plain.read,null);
  assert.equal(PF.mated(plain,{kind:'connector'},{kind:'connector'}),true);
  assert.equal(PF.mated(plain,{kind:'connector'},{kind:'leads'}),false);
  assert.deepEqual(PF.instanceDomains(plain,'plant'),PF.instanceDomains(idx,'plant'),
    'the derived domains agree with what the records say');
});

// A build as `pf build` writes it: the kernel's three records, the types
// table, and a derived section. Small enough to read whole.
function build() {
  const port=(instance,name,net,domain='electrical')=>({id:`${instance}:${name}`,instance,name,domain,net});
  return {version:2,root:'p',
    instances:[
      {path:'p',parent:null,kind:'module',type:'plant.star',aspects:{assembly:{kind:'skid',name:'S-1'}}},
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
        aspects:{part:{kind:'wire'},presentation:{draw:'connection'}}},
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
      mates:[],
      findings:[{id:'isolated:p/CAB#0',check:'isolated',outcome:'insufficient',subjects:['p/net:pe'],
        message:'no check engine present implements it',coverage:['p'],domains:['electrical']}],
      diagnostics:[{level:'warning',at:'cab.star:3:1-10',message:'pin 4 is spare'}],
    }};
}

test('a build is read as records the drawings use, and a read model is left as it is',()=>{
  const raw=build(), before=PF.stable(raw), model=PF.read(raw);
  assert.equal(PF.stable(raw),before,'reading never edits the build');
  assert.equal(PF.read(model),model,'a read model is not read twice');
  assert.equal(PF.read(null),null);
  assert.deepEqual(PF.kinds.filter(kind=>!Array.isArray(model[kind])),[],'every kind the drawings index is there');
  const idx=PF.index(model), at=path=>idx.instances.get(path);

  // Nets between parts stay nets, and say which ports are on them.
  assert.equal(idx.nets.size,8);
  assert.deepEqual(idx.nets.get('p/net:CAB.field.p').ports,['p/CAB/X10:face.1','p/W1:a']);
  // A component's own net is the links between its ports. One net of three
  // points is one junction: its first point reaching each of the others.
  assert.deepEqual(model.links.filter(l=>l.component==='p/CAB/K3').map(l=>[l.id,l.a,l.b,l.role]),[
    ['p/CAB/K3/net:supply#1','p/CAB/K3:+24 V','p/CAB/K3:2','contact'],
    ['p/CAB/K3/net:supply#2','p/CAB/K3:+24 V','p/CAB/K3:4','contact']]);
  // Whether a net is material that runs somewhere is what the presentation
  // says; the kernel has no such word.
  const wire=idx.links.get('p/W1/net:a');
  assert.deepEqual([wire.role,wire.kind,wire.attrs.colour],['conductor','wire','RD']);
  assert.deepEqual(PF.linkNets(idx,wire),['p/net:CAB.field.p','p/net:far']);
  assert.deepEqual(idx.links.get('p/CAB/X10/net:1').attrs,{},'a contact has no colour of its own');
  // A node keeps its identity and lists the nets between parts.
  const node=idx.netNode.get('p/net:far');
  assert.equal(node.id,'node:p/CAB/net:K3.2');
  assert.deepEqual(node.nets,['p/CAB/net:K3.2','p/CAB/net:K3.4','p/CAB/net:pc24','p/net:CAB.field.p','p/net:far']);
  assert.equal(node.ports.length,8);

  // Made only of conducting material, or a place: a wire is the first, a
  // terminal with a pin on no net of its own and a connector are the second.
  assert.deepEqual(['p/W1','p/CAB/K3','p/CAB/X10','p/EVIL'].map(path=>at(path).edge),[true,false,false,false]);
  const view=PF.project(idx,'p');
  assert(!view.boxes.some(box=>box.id==='p/W1'),'so the wire is drawn as the connection it is');
  assert.equal(view.edges.find(edge=>edge.carrier==='p/W1').label,'W1');

  // Aspects, attributes and the type record land where the panels read them.
  const k3=at('p/CAB/K3');
  assert.deepEqual([k3.tag,k3.part.mpn,k3.doc,k3.module],['K-3','S-5','A supply terminal.','cab.star']);
  assert.deepEqual(k3.type,{name:'hw.Supply',schema:{rating:{type:'int'}},datasheet:'https://example.com/s5'});
  assert.deepEqual(k3.presentation,{purpose:'Loop supply'});
  assert.deepEqual(k3.extensions,{'acme.cooling':{fan:true}});
  assert.deepEqual(k3.provenance,{rating:{origin:'derived',tool:'pf-cabinet'}});
  const cab=at('p/CAB');
  assert.deepEqual([cab.assembly.kind,cab.doc,cab.module,cab.presentation.lens],['Cabinet','The control cabinet.','cab.star','electrical']);
  assert.deepEqual(at('p').assembly,{kind:'Skid',attrs:{name:'S-1'}});
  assert.deepEqual([...PF.initialDomains(idx,'p/CAB')],['electrical']);
  assert.equal(PF.identity(cab).type,'Control cabinet');
  assert.deepEqual(PF.search(idx,'k-3').map(found=>found.id),['p/CAB/K3']);

  // A flat io is read back in the shape it was declared in.
  assert.deepEqual(cab.io,{field:'bundle:p/CAB:field',pe:'p/net:pe',spare:['p/net:s0']});
  assert.deepEqual(idx.bundles.get('bundle:p/CAB:field'),
    {id:'bundle:p/CAB:field',interface:'Loop',fields:{p:'p/net:CAB.field.p',n:'p/net:CAB.field.n'}});
  assert.deepEqual(PF.bindingNets(idx,cab.io.field).sort(),['p/net:CAB.field.n','p/net:CAB.field.p']);
  assert.equal(PF.netName(idx,'p/net:CAB.field.p','p/CAB'),'field.p');
  assert.equal(PF.netName(idx,'p/net:s0','p/CAB'),'spare[0]');
  assert.equal(PF.netName(idx,'p/net:CAB.field.p','p'),'CAB.field.p');
  const inside=PF.project(idx,'p/CAB');
  assert.deepEqual(inside.boxes.filter(box=>box.boundary).map(box=>box.field),['field']);

  // A type carries its drawings once; one made for a single instance comes
  // with that instance.
  assert.deepEqual(model.symbols.map(symbol=>symbol.id),['hw.supply','pf.row']);
  assert.deepEqual(PF.symbolFor(idx,k3,'electrical').bindings,{a:'2'});
  assert.equal(PF.symbolFor(idx,at('p/CAB/X10'),'electrical').def.width,10);
  assert.deepEqual(PF.views(idx,'p/CAB/K3').map(view=>[view.id,!!view.missing]),[['hw.face',false],['hw.bad',true]]);
  // Path data is drawing data or it is not drawn: nothing else reaches the page.
  const evil=PF.symbolFor(idx,at('p/EVIL'),'electrical');
  assert.equal(evil.def,null);
  assert.equal(PF.placeSymbol(evil,[{id:'s',name:'1'}]).missing,true,'and the part falls back to a labelled box');

  // What was derived is carried, not recomputed.
  assert.deepEqual(idx.reach[0].inside,['p/CAB/X10:face.1']);
  const [finding]=PF.findings(idx,'p');
  assert.deepEqual([finding.outcome,PF.findingInfo(idx,finding).subjects[0].kind],['insufficient','nets']);
  assert.equal(PF.verdict(PF.findings(idx,'p')).state,'insufficient');
  assert.equal(model.diagnostics[0].message,'pin 4 is spare');
});

test('two builds compare record by record after both are read',()=>{
  const before=PF.read(build()), next=build();
  next.instances.find(one=>one.path==='p/W1').attributes.colour='BK';
  next.types['hw.Supply'].symbols['hw.supply'].draw=[{d:'M 0 0 L 1 1'}];
  next.nets=next.nets.filter(net=>net.id!=='p/CAB/X10/net:1');
  const after=PF.read(next), changes=PF.compare(before,after);
  assert.equal(changes.instances.get('p/W1'),'changed');
  assert.equal(changes.links.get('p/W1/net:a'),'changed','a wire carries its own colour');
  assert.equal(changes.instances.get('p/CAB/K3'),'changed','a redrawn symbol marks what uses it');
  assert.equal(changes.links.get('p/CAB/X10/net:1'),'removed');
  assert.equal(changes.instances.get('p/CAB'),undefined);
  const merged=PF.index(PF.union(before,after));
  assert(merged.links.has('p/CAB/X10/net:1'),'what was removed stays readable beside what replaced it');
});
