import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import * as PF from './src/model.ts';
import {pack} from './src/cross-section.ts';
import * as PFLayout from './src/layout.ts';
import * as PFSchematic from './src/schematic.ts';
import * as PFBom from './src/bom.ts';
import * as PFValidation from './src/validation.ts';
import * as PFBoardModule from './src/board.ts';
import * as PFSceneModule from './src/scene.ts';
const design=JSON.parse(readFileSync(new URL('../tests/fixtures/stand-1.json',import.meta.url)));
const idx=PF.index(design);
// A build written by hand, shaped as `pf build` writes it: the kernel's four
// records, the types table, and the derived section. Every instance gets the
// fields every instance record has.
function written({root='p',instances=[],ports=[],nets=[],connections=[],types={},derived={}}={}) {
  return {version:3,root,
    instances:instances.map(one=>({parent:null,attributes:{},io:{},aspects:{},...one})),
    ports,nets,connections,types,
    derived:{nodes:[],boundaries:[],conductors:[],mates:[],findings:[],...derived}};
}
// A board as pf-board reads one back, written by hand: four copper layers,
// a pad of each part on the front, a track between them on the front and
// one on the back, a via, an inner plane poured across the board, and a
// part on the back. Every pad, net and footprint names the node or the
// instance it is, as the reader resolves them.
const square=(x0,y0,x1,y1)=>[[x0,y0],[x1,y0],[x1,y1],[x0,y1]];
const pad=(number,at,node,port,{layers=['F.Cu','F.Mask'],size=[1,1],shape='rect',net=null}={})=>
  ({number,kind:'smd',shape,at,rotation:0,size,layers,plated:false,...(net?{net}:{}),port,node});
const BOARD={assembly:'b',file:'b.pcb/layout/b.kicad_pcb',thickness:1.6,
  layers:[['F.Cu','copper','front'],['In1.Cu','copper','inner'],['In2.Cu','copper','inner'],['B.Cu','copper','back'],
    ['F.SilkS','silkscreen','front'],['B.SilkS','silkscreen','back'],['F.Fab','fabrication','front'],['B.Fab','fabrication','back'],
    ['F.CrtYd','courtyard','front'],['B.CrtYd','courtyard','back'],['Edge.Cuts','edge','none']].map(([name,kind,side])=>({name,kind,side})),
  copper:['F.Cu','In1.Cu','In2.Cu','B.Cu'],
  outline:[{points:square(0,0,40,30),hole:false}],
  footprints:[
    {reference:'R7',value:'1k',library:'lib:R_0603',instance:'b/S/R1',at:[10,10],rotation:0,side:'front',graphics:[
      {layer:'F.Fab',width:.1,fill:false,shape:'polygon',points:square(9,9.5,11,10.5)},
      {layer:'F.SilkS',width:.12,fill:false,shape:'text',text:'R7',at:[10,8],rotation:180,height:1,width:1,horizontal:'left',vertical:'center'}],
    pads:[pad('1',[9.2,10],'node:b/net:A','b/S/R1:1',{net:'A'}),pad('2',[10.8,10],'node:b/net:B','b/S/R1:2',{net:'B'})]},
    {reference:'D3',value:'red',library:'lib:LED',instance:'b/D1',at:[20,10],rotation:90,side:'front',graphics:[],
    pads:[pad('1',[20,9.2],'node:b/net:B','b/D1:1',{net:'B'}),pad('2',[20,10.8],'node:b/net:GND','b/D1:2',{net:'GND'})]},
    {reference:'C2',value:'1u',library:'lib:C',instance:'b/C1',at:[30,20],rotation:0,side:'back',graphics:[],
    pads:[pad('1',[29.2,20],'node:b/net:B','b/C1:1',{net:'B',layers:['B.Cu','B.Mask']}),pad('2',[30.8,20],'node:b/net:GND','b/C1:2',{net:'GND',layers:['B.Cu','B.Mask']})]},
    {reference:'LOGO1',value:'',library:'lib:logo',at:[35,25],rotation:0,side:'front',graphics:[],pads:[]}],
  tracks:[{layer:'F.Cu',width:.25,net:'B',shape:'line',start:[10.8,10],end:[20,9.2]},
    {layer:'B.Cu',width:.25,net:'B',shape:'line',start:[25,15],end:[29.2,20]}],
  vias:[{at:[25,15],diameter:.6,drill:.3,layers:['F.Cu','B.Cu'],kind:'through',net:'B'}],
  zones:[{net:'GND',layers:['In1.Cu'],outline:[square(1,1,39,29)],fills:[{layer:'In1.Cu',points:square(1,1,39,29)}]},
    {layers:['F.Cu'],outline:[square(36,1,39,4)],fills:[],keepout:true}],
  graphics:[],
  nets:[{name:'A',node:'node:b/net:A'},{name:'B',node:'node:b/net:B'},{name:'GND',node:'node:b/net:GND'}]};
// The inverse of a 4 by 4 matrix, column-major, by its cofactors.
function invertOf(m) {
  const a=(r,c)=>m[c*4+r], out=new Array(16);
  const minor=(r,c)=>{
    const rows=[0,1,2,3].filter(i=>i!==r), cols=[0,1,2,3].filter(i=>i!==c), e=(i,j)=>a(rows[i],cols[j]);
    return e(0,0)*(e(1,1)*e(2,2)-e(1,2)*e(2,1))-e(0,1)*(e(1,0)*e(2,2)-e(1,2)*e(2,0))+e(0,2)*(e(1,0)*e(2,1)-e(1,1)*e(2,0));
  };
  let det=0;
  for (let c=0;c<4;c++) det+=a(0,c)*minor(0,c)*((c%2)?-1:1);
  for (let r=0;r<4;r++) for (let c=0;c<4;c++) out[r*4+c]=minor(r,c)*(((r+c)%2)?-1:1)/det;
  return out;
}
// A connection as a sheet states it: the net it builds, an end on a port
// at each side, and what builds it. With no derived record, each port end
// lands on its port.
const connection=(id,net,a,b,{by='conductor',owner='p',...rest}={})=>({id:`${owner}/connection:${id}`,owner,net,
  a:{port:a},b:{port:b},by,attributes:{},...rest});

test('opening a leaf preserves its own component and ports through domain filtering',()=>{
  const leaf = design.instances.find(one => one.kind === 'component' && idx.instancePorts.get(one.path)?.length);
  const before = PF.stable(design);
  const sheets = PF.instanceDomains(idx, leaf.path).map(domain => PF.projectSchematic(idx, leaf.path, domain));
  for (const projected of sheets) assert.deepEqual(projected.boxes.map(one => one.id), [leaf.path]);
  assert.deepEqual(sheets.flatMap(projected => [...projected.sockets.values()].flatMap(one => one.ports)).sort(),
    idx.instancePorts.get(leaf.path).map(one => one.id).sort(), 'every port is on the sheet of its domain');
  assert.equal(PF.stable(design), before);
});

test('Layout draws a cabinet panel, an empty one, and a board, laid out or not yet',()=>{
  const {capability} = PFLayout;
  const graph = written({instances:[{path:'p',kind:'module',aspects:{assembly:{kind:'cabinet'}}},
    {path:'p/X',parent:'p',kind:'component'}, {path:'p/M',parent:'p',kind:'component'}],
    derived:{arrangements:[{assembly:'p',placed:{'p/X':{at:[20,30],rotation:90}},unplaced:['p/M']}]}});
  const choose = () => {
    const current = PF.index(graph);
    return capability({merged:idx,snapshotFor:()=>current},'p');
  };
  // A cabinet's layout is the panel as built, drawn to scale; what it leaves
  // without a place is the build's own list.
  let result = choose();
  assert.equal(result.provider,'panel');
  assert.equal(result.availability,'partial');
  assert.equal(result.arranged.assembly,'p');
  graph.instances.splice(1);graph.derived.arrangements[0].placed={};delete graph.derived.arrangements[0].unplaced;
  assert.equal(choose().availability,'ready','explicit empty data is still available');
  // A board nobody has laid out is still a board: the view is offered and
  // says so. Once the build read its layout, that is what is drawn.
  graph.instances[0].aspects.assembly.kind='board';graph.derived.arrangements=[];
  result=choose();
  assert.equal(result.provider,'board');
  assert.equal(result.availability,'unavailable');
  assert.equal(result.board,undefined);
  graph.derived.boards=[{...BOARD,assembly:'p'}];
  result=choose();
  assert.equal(result.provider,'board');
  assert.equal(result.board.assembly,'p');
  assert.equal(result.availability,'ready');
  graph.derived.boards[0].ratsnest=[{node:'node:p/net:A',ports:['p/X:1','p/M:1'],from:[0,0],to:[1,1]}];
  assert.equal(choose().availability,'partial','a connection left to route is a layout not finished');
});

test('crossings dot where the arranger says a net branches and leave every other crossing plain',()=>{
  const {crossings} = PFSchematic;
  const edge = (id,nets) => ({id,nets,domain:'electrical'});
  const map = new Map([['a',edge('a',['shared'])],['b',edge('b',['other'])]]);
  const route = (id,points) => ({id,points});
  const horizontal = route('a',[{x:0,y:20},{x:80,y:20}]);
  const vertical = route('b',[{x:40,y:0},{x:40,y:40}]);
  let result = crossings([horizontal,vertical],map,[]);
  assert.equal(result.junctions.length,0,'separate nets only cross');
  assert.equal(result.paths.get(horizontal),'M0,20 L80,20','a crossing leaves both wires straight');
  const bend = route('a',[{x:0,y:20},{x:40,y:20},{x:40,y:60}]);
  assert.match(crossings([bend,vertical],map,[]).paths.get(bend),/L26,20 Q40,20 40,34/,'a corner is eased on a wide bend');
  result = crossings([bend],map,[{x:40,y:20,wire:'a'}]);
  assert.deepEqual(result.junctions.map(j=>[j.x,j.y,j.edge.id]),[[40,20,'a']],'the dot is the wire the arranger names');
  assert.equal(result.paths.get(bend),'M0,20 L40,20 L40,60','a corner on a junction turns square');
});

// A node is the derived node: every net a part's own net joins. The
// viewer follows one by clicking, so what it highlights is exactly this set.
test('a derived node spans cabinet, connectors, harness, terminals and field cable',()=>{
  const node=id=>idx.netNode.get(idx.ports.get(id).net);
  const probe=node('plant/TT-101:1');
  assert.equal(probe.id,node('plant/CAB-1/A_RTD:1').id,'probe wiring reaches the card');
  // A conductor is a connection, not a part with ports: the node holds the
  // ports of parts and nothing else.
  assert.equal(probe.ports.length,10);
  assert.equal(probe.nets.filter(net=>!idx.joins.has(net)).length,5,'five nets between parts');
  assert.equal(probe.nets.length,9,'and the nets inside the parts it runs through');
  const built=probe.nets.flatMap(net=>idx.netConnections.get(net)||[]).map(id=>idx.conductors.get(id));
  assert.deepEqual(built.filter(one=>one.by==='conductor').map(one=>one.designator).sort(),['W1/7','W101/1'],
    'the harness and the field cable each build one of its nets');
  assert.equal(built.filter(one=>one.by==='mate').length,1,'and the mated plug a third');
  assert.notEqual(node('plant/FV-201:a').id,node('plant/FV-201:b').id,'closed equipment is not continuity');
  assert.notEqual(node('plant/FV-201:a').id,node('plant/FV-201:A1').id,'domains never share a node');
  assert.equal(node('plant/PR-100:outlet').id,node('plant/FV-201:a').id,'a pipe builds the net between the ports at its ends');
});

test('a trace is drawn alone: its pins, in every module they stand in, joined as the node is',()=>{
  const node=idx.netNode.get(idx.ports.get('plant/TT-101:1').net);
  const connections=new Set(node.nets.flatMap(net=>idx.netConnections.get(net)||[]));
  const trace=PF.projectTrace(idx,{ports:new Set(node.ports),connections});
  // Only the hardware on the node, and of it only the pins on the node.
  assert.deepEqual([...trace.sockets.values()].flatMap(socket=>socket.ports).sort(),[...node.ports].sort());
  assert.deepEqual(trace.boxes.map(box=>box.id),[...new Set(node.ports.map(id=>idx.ports.get(id).instance))].sort());
  // Each part stands in a frame for every module it is in under the root,
  // nested as the modules are: a terminal inside its strip inside the cabinet.
  const frames=new Map(trace.frames.map(frame=>[frame.id,frame]));
  for (const box of trace.boxes) {
    const chain=[];
    for (let at=box.frame;at;at=frames.get(at).frame) chain.unshift(at);
    const modules=[];
    for (let at=idx.instances.get(box.id).parent;at!==design.root;at=idx.instances.get(at).parent) modules.unshift(at);
    assert.deepEqual(chain,modules,box.id);
  }
  assert.equal(frames.get('plant/CAB-1/X1').frame,'plant/CAB-1');
  // Every connection on the node is one line, labelled as a sheet labels
  // it; a wire names itself beside its line, and a mate's line says mated.
  const built=trace.edges.filter(edge=>edge.connections.length);
  assert.deepEqual(built.map(edge=>edge.connections[0]).sort(),[...connections].sort());
  assert.deepEqual(built.filter(edge=>!edge.quiet).map(edge=>edge.label).sort(),['W1/7','W101/1']);
  assert.equal(built.filter(edge=>edge.quiet).length,1,'the mated plug');
  // A net nothing builds is drawn as the net, and with the parts' own
  // nets the lines leave the node in one piece.
  const piece=new Map([...trace.sockets.keys()].map(id=>[id,id]));
  const find=id=>piece.get(id)===id?id:find(piece.get(id));
  const unite=(a,b)=>piece.set(find(a),find(b));
  for (const edge of trace.edges) unite(edge.a,edge.b);
  for (const net of idx.joins.keys()) if (node.nets.includes(net)) {
    const placed=idx.nets.get(net).ports.map(port=>[...trace.sockets.values()].find(socket=>socket.ports.includes(port)).id);
    for (const one of placed.slice(1)) unite(placed[0],one);
  }
  assert.equal(new Set([...trace.sockets.keys()].map(find)).size,1);
  assert(trace.edges.filter(edge=>!edge.connections.length).every(edge=>
    [edge.a,edge.b].every(id=>trace.sockets.get(id).nets.includes(edge.nets[0]))),'a net line joins two places on it');
  // A wire followed alone is its two ends and its one line, still framed
  // where it is.
  const wire=idx.conductors.get('plant/W-FIELD-1/connection:W1.7');
  const alone=PF.projectTrace(idx,{ports:new Set([...wire.a.lands,...wire.b.lands]),connections:new Set([wire.id])});
  assert.deepEqual(alone.edges.map(edge=>edge.label),['W1/7']);
  assert.deepEqual(alone.boxes.map(box=>[box.id,box.frame]),[['plant/JB-1/X2/7','plant/JB-1/X2'],['plant/W-FIELD-1/X1','plant/W-FIELD-1']]);
  assert.deepEqual(alone.frames.map(frame=>frame.id),['plant/JB-1','plant/JB-1/X2','plant/W-FIELD-1']);
});

test('every sheet draws one line per connection and one place per net, the overview included',()=>{
  const view=PF.project(idx,'plant');
  assert(view.boxes.some(b=>b.id==='plant/CAB-1'));
  assert(!view.boxes.some(b=>b.id==='plant/W101'),'a cable is no part with ports');
  assert(view.boxes.some(b=>b.id==='cable:plant/W101'),'it is a box its conductors pass through');
  for(const e of view.edges) assert(view.sockets.has(e.a)&&view.sockets.has(e.b));
  for(const sheet of ['plant','plant/CAB-1','plant/W-FIELD-1','plant/JB-1']) {
    const drawn=PF.project(idx,sheet);
    assert([...drawn.sockets.values()].every(s=>s.nets.length===1),`${sheet}: a drawn place is one net`);
    assert(drawn.edges.every(e=>e.connections.length<=1&&e.nets.length===1),`${sheet}: a line is one connection, or one net`);
    // Every connection between two places on the sheet is one line of its
    // own; one of a cable on this sheet is a line into the cable's box and
    // one out of it. A cable inside a closed box, a harness's own, is drawn
    // inside it, and its conductors leave the box as lines.
    const sides=new Map();
    for (const e of drawn.edges) for (const id of e.connections) sides.set(id,[...(sides.get(id)||[]),e.id]);
    for (const [id,lines] of sides) {
      const own=idx.conductors.get(id).cable, cable=own && idx.instances.get(own)?.parent===sheet;
      assert(cable ? lines.every(line=>/#[ab]$/.test(line)) && new Set(lines).size===lines.length : lines.length===1,
        `${sheet}: ${id} is drawn as ${lines}`);
    }
  }
  const harness=view.edges.filter(e=>[e.a,e.b].some(id=>view.sockets.get(id).box==='plant/W-FIELD-1'));
  assert.equal(harness.length,16,'the cabinet is mated to the harness by eight lines, and eight conductors leave it for their cable');
  assert.equal(harness.filter(e=>e.label==='mated').length,8);
  // Every field cable is a box its two conductors pass through, each on a
  // row of its own: in from the instrument, out to the junction box. The
  // lines need no label: the box names the cable, the row the conductor.
  for(const cable of ['plant/W101','plant/W102','plant/W103','plant/W104']) {
    const box=view.boxes.find(b=>b.id===`cable:${cable}`);
    assert.deepEqual(box.rows.map(row=>row.name),['1','2'],cable);
    const cores=view.edges.filter(e=>e.connections.some(id=>idx.conductors.get(id).cable===cable));
    assert.equal(cores.length,4,`${cable}: two lines for each of its two conductors`);
    assert(cores.every(e=>e.quiet && [e.a,e.b].some(id=>view.sockets.get(id).box===box.id)),`${cable}: every line ends on its box`);
    assert.equal(new Set(cores.flatMap(core=>[core.a,core.b])).size,8,`${cable}: each conductor has its own places`);
  }
  const pipe=view.edges.find(e=>e.connections.includes('plant/connection:L-001'));
  assert.deepEqual([pipe.label,pipe.domain],['L-001 · DN 6','fluidic']);
  // A net nothing builds is drawn as the net, by its name.
  assert(view.edges.some(e=>!e.connections.length&&e.label==='tank_pressure'));

  const cabinet=PF.project(idx,'plant/CAB-1');
  assert(cabinet.boxes.some(b=>b.boundary));
  assert(cabinet.boxes.some(b=>b.id==='plant/CAB-1/X1'),'a terminal strip is a place, not a connection');
  const connector=cabinet.boxes.find(b=>b.id==='plant/CAB-1/X10');
  assert.equal(connector.sockets.length,16,'a connector shows every port');
  assert(connector.sockets.every(s=>s.nets.length===1));

  const harnessView=PF.project(idx,'plant/W-FIELD-1');
  assert(!harnessView.boxes.some(b=>b.id==='plant/W-FIELD-1/W1'));
  const cores=harnessView.edges.filter(e=>e.connections.some(id=>idx.conductors.get(id).cable==='plant/W-FIELD-1/W1'));
  assert.equal(cores.length,16,'every conductor of the harness cable runs into its box and out again');
  assert.equal(harnessView.edges.length,24,'8 mated at the plug, 8 conductors into the cable and 8 out to the leads');
  assert(cores.filter(e=>e.id.endsWith('#b')).every(e=>e.b.startsWith('socket:@boundary:jb:')),'a flying lead ends on the io it names');
  assert.deepEqual(harnessView.boxes.filter(b=>!b.boundary).map(b=>b.id),['plant/W-FIELD-1/X1','cable:plant/W-FIELD-1/W1']);

  const junction=PF.project(idx,'plant/JB-1');
  assert(junction.boxes.some(b=>b.id==='plant/JB-1/X2'),'a strip wired only to the sheet edge stays a box');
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

test('identity uses authored metadata and never borrows a wrapper child type',()=>{
  assert.equal(PF.identity(idx.instances.get('plant/FV-201')).type,'Solenoid valve');
  // The strip is an assembly; with its presentation and its assembly
  // cleared, a wrapper module is a module, whatever its children are.
  const strip=structuredClone(idx.instances.get('plant/CAB-1/X1'));
  delete strip.aspects.presentation;
  assert.equal(PF.identity(strip).type,'Terminal strip');
  delete strip.aspects.assembly;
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

test('only a whole point-to-point electrical interface folds, and opening it restores the original edges',()=>{
  const module=(name,field,a,b)=>({path:`p/${name}`,parent:'p',kind:'module',
    io:{[`${field}.A`]:a,[`${field}.B`]:b},
    aspects:{'pf.io':{[field]:{type:'Pair',fields:[`${field}.A`,`${field}.B`]}}}});
  const graph=written({instances:[{path:'p',kind:'module'},module('M','out','a','b'),module('N','input','a','b')],
    nets:['a','b','c'].map(id=>({id,name:id,owner:'p',domain:'electrical',ports:[]}))});
  const project=(data,expanded)=>PF.projectSchematic(PF.index(data),'p','electrical',null,expanded);
  const original=structuredClone(graph);
  const folded=project(graph);
  assert.equal(folded.edges.length,1);
  assert.deepEqual(folded.edges[0].nets,['a','b']);
  assert.deepEqual([...folded.sockets.values()].map(s=>s.name),['out','input']);
  assert.equal(folded.hidden.edges,0,'only domain filtering counts as hidden');
  const open=project(graph,new Set([folded.edges[0].fold]));
  assert.deepEqual(open.edges,PF.project(PF.index(graph),'p').edges);
  assert.equal(open.sockets.size,4);
  assert.deepEqual(graph,original);
  for (const change of [
    data=>data.instances.push({path:'p/tap',kind:'module',parent:'p',io:{sense:'a'}}),
    data=>Object.assign(data.instances[2].io,{'input.A':'b','input.B':'a'}),
    data=>{data.instances[2].io['input.B']='c';},
    data=>{data.instances[2].aspects={};},
    data=>{data.instances[2].aspects['pf.io'].input.type='Other';},
    data=>{data.instances[1].io.extra='a';},
  ]) {
    const data=structuredClone(graph);
    change(data);
    assert.deepEqual(project(data).edges,PF.project(PF.index(data),'p').edges,String(change));
  }
});

test('domains filter ports and connections without changing identity or connectivity',()=>{
  const before=PF.stable(design);
  for(const domain of ['electrical','fluidic']) {
    const view=PF.projectSchematic(idx,'plant',domain);
    const valve=view.boxes.find(box=>box.id==='plant/FV-201');
    assert(valve);
    assert.deepEqual(valve.sockets.map(s=>s.name).sort(),domain==='electrical'?['A1','A2']:['a','b']);
    assert(view.edges.every(edge=>edge.domain===domain&&view.sockets.has(edge.a)&&view.sockets.has(edge.b)));
    assert(view.hidden.edges>0);
    assert(!view.boxes.some(box=>box.id==='plant/FRAME'),'a part with no port in this domain is not on its sheet');
    for(const socket of view.sockets.values()) assert(socket.nets.every(id=>idx.nets.get(id).domain===domain));
  }
  assert(!PF.projectSchematic(idx,'plant','fluidic').boxes.some(box=>box.id==='plant/CAB-1'));
  assert(PF.projectSchematic(idx,'plant','electrical').boxes.some(box=>box.id==='plant/CAB-1'));
  assert.equal(PF.stable(design),before);
  assert.equal(idx.netNode.get(idx.ports.get('plant/TT-101:1').net).ports.length,10,'a lens never changes a node');
});

test('each domain is a sheet of its own: its parts, its lines, and nothing written back',()=>{
  const before=PF.stable(design);
  const full=PF.project(idx,'plant');
  // The stand has no network: each domain it has a line in.
  for(const domain of PF.DOMAINS.filter(domain=>design.nets.some(net=>net.domain===domain))) {
    const one=PF.projectSchematic(idx,'plant',domain);
    assert(one.edges.length && one.edges.every(edge=>edge.domain===domain));
    assert(one.boxes.every(box=>box.sockets.length || PF.instanceDomains(idx,box.instance.path).includes(domain)),
      'a box is on the sheet of a domain it has a port in');
    assert.equal(one.hidden.boxes,full.boxes.length-one.boxes.length,'what is left out is counted, not forgotten');
  }
  assert.equal(PF.stable(design),before,'no sheet writes to the graph');
  assert.equal(idx.netNode.get(idx.ports.get('plant/TT-101:1').net).ports.length,10,
    'and no sheet changes a node');
  // Unknown or hostile domain names are not a third domain.
  assert.deepEqual([...PF.domainSet(['electrical','__proto__','plumbing'])],['electrical']);
  assert.deepEqual([...PF.domainSet(undefined)],[]);
});

// A module below the top with parts in both domains: a skid whose valve
// has a coil, beside a terminal and a tank.
test('each domain is arranged on its own at every level, not only the top one',()=>{
  const port=(id,net,domain)=>{const [instance,name]=id.split(':');return {id,instance,name,net,domain};};
  const graph=written({instances:[{path:'p',kind:'module'},
      {path:'p/SKID',parent:'p',kind:'module'},
      {path:'p/SKID/V',parent:'p/SKID',kind:'component'},
      {path:'p/SKID/X',parent:'p/SKID',kind:'component'},
      {path:'p/SKID/T',parent:'p/SKID',kind:'component'}],
    ports:[port('p/SKID/V:a','gas','fluidic'),port('p/SKID/V:b','fill','fluidic'),port('p/SKID/T:n','fill','fluidic'),
      port('p/SKID/V:A1','coil','electrical'),port('p/SKID/V:A2','return','electrical'),
      port('p/SKID/X:1','coil','electrical'),port('p/SKID/X:2','return','electrical')],
    nets:[['gas','fluidic'],['fill','fluidic'],['coil','electrical'],['return','electrical']]
      .map(([id,domain])=>({id,owner:'p/SKID',name:id,domain})),
    connections:[connection('L1','fill','p/SKID/V:b','p/SKID/T:n',{by:'pipe',owner:'p/SKID'}),
      connection('W1','coil','p/SKID/V:A1','p/SKID/X:1',{owner:'p/SKID'}),
      connection('W2','return','p/SKID/V:A2','p/SKID/X:2',{owner:'p/SKID'})]});
  const idx=PF.index(graph);
  const fluidic=PF.projectSchematic(idx,'p/SKID','fluidic'), electrical=PF.projectSchematic(idx,'p/SKID','electrical');
  assert.deepEqual(fluidic.boxes.map(box=>box.id).sort(),['p/SKID/T','p/SKID/V'],'the terminal is not on the P&ID');
  assert.deepEqual(electrical.boxes.map(box=>box.id).sort(),['p/SKID/V','p/SKID/X'],'the tank is not on the electrical sheet');
  assert.deepEqual(fluidic.edges.map(edge=>edge.connections[0]),['p/SKID/connection:L1']);
  assert.deepEqual(electrical.edges.map(edge=>edge.connections[0]).sort(),['p/SKID/connection:W1','p/SKID/connection:W2']);
});

// A module drawn open: a frame on its parent's sheet, its children inside.
// A rack holds a shelf drawn open, which holds a tray drawn open; a part on
// the rack's sheet is wired to a part in the tray.
function racked(shelf={draw:'frame'}, assembly=null) {
  const port=(id,net)=>{const [instance,name]=id.split(':');return {id,instance,name,net,domain:'electrical'};};
  return written({instances:[{path:'p',kind:'module'},
      {path:'p/RACK',parent:'p',kind:'module'},
      {path:'p/RACK/A',parent:'p/RACK',kind:'component'},
      {path:'p/RACK/SHELF',parent:'p/RACK',kind:'module',io:{x:'p/RACK/net:x'},
        aspects:{presentation:shelf,...(assembly?{assembly}:{})}},
      {path:'p/RACK/SHELF/TRAY',parent:'p/RACK/SHELF',kind:'module',aspects:{presentation:{draw:'frame'}}},
      {path:'p/RACK/SHELF/TRAY/B',parent:'p/RACK/SHELF/TRAY',kind:'component'}],
    ports:[port('p/RACK/A:1','p/RACK/net:x'),port('p/RACK/SHELF/TRAY/B:1','p/RACK/net:x')],
    nets:[{id:'p/RACK/net:x',owner:'p/RACK',name:'x',domain:'electrical'}],
    connections:[connection('W1','p/RACK/net:x','p/RACK/A:1','p/RACK/SHELF/TRAY/B:1',{owner:'p/RACK'})]});
}

test('a module drawn open is a frame on its parent sheet, and lines end on its children',()=>{
  const idx=PF.index(racked());
  const sheet=PF.projectSchematic(idx,'p/RACK','electrical');
  assert.deepEqual(sheet.frames.map(frame=>[frame.id,frame.frame]),
    [['p/RACK/SHELF',null],['p/RACK/SHELF/TRAY','p/RACK/SHELF']],'an open frame inside an open frame');
  assert.deepEqual(sheet.boxes.map(box=>[box.id,box.frame]),[['p/RACK/A',null],['p/RACK/SHELF/TRAY/B','p/RACK/SHELF/TRAY']]);
  const [edge]=sheet.edges;
  assert.deepEqual([sheet.sockets.get(edge.a).box,sheet.sockets.get(edge.b).box].sort(),['p/RACK/A','p/RACK/SHELF/TRAY/B'],
    'the line ends on the child\'s pin, not on the frame');
  // Closed by the reader, it is a box with its io, as any module.
  const closed=PF.projectSchematic(idx,'p/RACK','electrical',new Map([['p/RACK/SHELF',false]]));
  assert.deepEqual(closed.frames,[]);
  assert.deepEqual(closed.boxes.map(box=>box.id).sort(),['p/RACK/A','p/RACK/SHELF']);
  // The tray, closed inside its open shelf, is a box in the shelf's frame.
  const tray=PF.projectSchematic(idx,'p/RACK','electrical',new Map([['p/RACK/SHELF/TRAY',false]]));
  assert.deepEqual(tray.boxes.map(box=>[box.id,box.frame]),[['p/RACK/A',null],['p/RACK/SHELF/TRAY','p/RACK/SHELF']]);
});

// A cabinet whose sheet names two functions: a supply of G and F, and a
// door of S. W1 runs inside the supply, W2 from F to S across the two, and
// the cabinet's io `feed` lands on G.
function functioned() {
  const port=(id,net)=>{const [instance,name]=id.split(':');return {id,instance,name,net,domain:'electrical'};};
  return written({instances:[{path:'p',kind:'module'},
      {path:'p/CAB',parent:'p',kind:'module',io:{feed:'p/net:feed'},aspects:{functions:[
        {name:'Supply',parts:['p/CAB/G','p/CAB/F'],doc:'G makes it, F fuses it.'},{name:'Door',parts:['p/CAB/S']}]}},
      {path:'p/CAB/G',parent:'p/CAB',kind:'component'},{path:'p/CAB/F',parent:'p/CAB',kind:'component'},
      {path:'p/CAB/S',parent:'p/CAB',kind:'component'}],
    ports:[port('p/CAB/G:in','p/net:feed'),port('p/CAB/G:out','p/CAB/net:raw'),port('p/CAB/F:1','p/CAB/net:raw'),
      port('p/CAB/F:2','p/CAB/net:fused'),port('p/CAB/S:a','p/CAB/net:fused')],
    nets:[{id:'p/net:feed',owner:'p',name:'feed',domain:'electrical'},
      {id:'p/CAB/net:raw',owner:'p/CAB',name:'raw',domain:'electrical'},
      {id:'p/CAB/net:fused',owner:'p/CAB',name:'+24V-F',domain:'electrical'}],
    connections:[connection('W1','p/CAB/net:raw','p/CAB/G:out','p/CAB/F:1',{owner:'p/CAB'}),
      connection('W2','p/CAB/net:fused','p/CAB/F:2','p/CAB/S:a',{owner:'p/CAB'})]});
}

test('a function frames its parts, and a wire leaving it ends at a point that names where it goes on',()=>{
  const sheet=PF.projectSchematic(PF.index(functioned()),'p/CAB','electrical');
  assert.deepEqual(sheet.frames.map(frame=>[frame.id,frame.function.name,frame.function.doc]),
    [['function:p/CAB#0','Supply','G makes it, F fuses it.'],['function:p/CAB#1','Door',null]]);
  const at=id=>sheet.boxes.find(box=>box.id===id)?.frame;
  assert.deepEqual(['p/CAB/G','p/CAB/F','p/CAB/S'].map(at),['function:p/CAB#0','function:p/CAB#0','function:p/CAB#1']);
  const ends=edge=>[edge.a,edge.b].map(id=>sheet.sockets.get(id).box).sort();
  const lines=Object.fromEntries(sheet.edges.map(edge=>[edge.id,ends(edge)]));
  // W1 stays whole inside the supply; W2 is two halves, each ending at its
  // own frame's point, and both still select W2.
  assert.deepEqual(lines['edge:p/CAB/connection:W1'],['p/CAB/F','p/CAB/G']);
  const point=half=>sheet.boxes.find(box=>box.id===sheet.sockets.get(sheet.edges.find(edge=>edge.id===half).b).box);
  const a=point('edge:p/CAB/connection:W2@a'), b=point('edge:p/CAB/connection:W2@b');
  assert.equal(a.frame,'function:p/CAB#0');
  assert.equal(b.frame,'function:p/CAB#1');
  assert.deepEqual(a.to,[{kind:'function',name:'Door'}]);
  assert.deepEqual(b.to,[{kind:'function',name:'Supply'}]);
  assert.deepEqual(a.continuation,{conductor:'p/CAB/connection:W2',destination:'S:a'});
  assert.deepEqual(b.continuation,{conductor:'p/CAB/connection:W2',destination:'F:2'});
  assert.equal(b.sockets[0].name,'+24V-F');
  // The io lands inside the supply. A logical flag still names the io.
  const feed=sheet.boxes.find(box=>box.interruption && box.net==='p/net:feed');
  assert.deepEqual(feed.to,[{kind:'io',name:'feed'}]);
  assert.equal(feed.continuation,undefined);
  assert(!sheet.boxes.some(box=>box.boundary),'no io box is left with nothing on it');
  // A sheet without functions is drawn as before.
  const plain=functioned();plain.instances[1].aspects={};
  const whole=PF.projectSchematic(PF.index(plain),'p/CAB','electrical');
  assert(!whole.boxes.some(box=>box.interruption) && !whole.edges.some(edge=>edge.interrupted));
});

test('wires sharing a net get separate flags with local and off-sheet destinations',()=>{
  const data=functioned(), net='p/CAB/net:fused';
  data.instances[1].io.out=net;
  data.instances.push({path:'p/REMOTE',kind:'component',parent:'p',aspects:{},io:{},attributes:{}});
  data.ports.push({id:'p/REMOTE:1',instance:'p/REMOTE',name:'1',net,domain:'electrical'});
  data.connections.push(connection('W3',net,'p/REMOTE:1','p/CAB/F:2'));
  const sheet=PF.projectSchematic(PF.index(data),'p/CAB','electrical');
  const flags=sheet.boxes.filter(box=>box.frame==='function:p/CAB#0' && box.net===net && box.interruption);
  assert.deepEqual(flags.map(box=>box.continuation).sort((a,b)=>a.destination.localeCompare(b.destination)),[
    {conductor:'p/connection:W3',destination:'REMOTE:1'},
    {conductor:'p/CAB/connection:W2',destination:'S:a'},
  ]);
  for(const flag of flags) {
    const lines=sheet.edges.filter(edge=>edge.b===flag.sockets[0].id);
    assert.deepEqual(lines.map(edge=>edge.connections),[[flag.continuation.conductor]]);
  }
});

test('a cable and a jumper bar stand in the function of the parts they join, and one across two in neither',()=>{
  // The supply names G, X1 and X2; the door names S. Bar B is fitted into
  // X1 and X2, and nobody names it. Cable C runs from G to X1, inside the
  // supply; cable D from X2 to S, across the two.
  const port=(id,net,domain='electrical')=>{const [instance,name]=id.split(':');return {id,instance,name,net,domain};};
  const part=(name,type)=>({path:`p/CAB/${name}`,parent:'p/CAB',kind:'component',...(type?{type}:{})});
  const data=written({instances:[{path:'p',kind:'module'},
      {path:'p/CAB',parent:'p',kind:'module',aspects:{functions:[
        {name:'Supply',parts:['p/CAB/G','p/CAB/X1','p/CAB/X2']},{name:'Door',parts:['p/CAB/S']}]}},
      part('G'),part('X1','x.Block'),part('X2','x.Block'),part('S'),part('B','x.Bar'),
      {...part('C'),aspects:{part:{kind:'cable'}}},{...part('D'),aspects:{part:{kind:'cable'}}}],
    ports:[port('p/CAB/G:out','p/CAB/net:v'),port('p/CAB/X1:a','p/CAB/net:v'),port('p/CAB/X1:bridge','p/CAB/net:bar1'),
      port('p/CAB/X2:a','p/CAB/net:v'),port('p/CAB/X2:bridge','p/CAB/net:bar2'),
      port('p/CAB/B:p1','p/CAB/net:bar1'),port('p/CAB/B:p2','p/CAB/net:bar2'),port('p/CAB/S:a','p/CAB/net:v')],
    nets:['v','bar1','bar2'].map(name=>({id:`p/CAB/net:${name}`,owner:'p/CAB',name,domain:'electrical'})),
    connections:[connection('C.1','p/CAB/net:v','p/CAB/G:out','p/CAB/X1:a',{owner:'p/CAB',cable:'p/CAB/C',designator:'C/1'}),
      connection('D.1','p/CAB/net:v','p/CAB/X2:a','p/CAB/S:a',{owner:'p/CAB',cable:'p/CAB/D',designator:'D/1'})],
    types:{'x.Block':{construction:['bridge']},'x.Bar':{construction:['p1','p2']}}});
  const sheet=PF.projectSchematic(PF.index(data),'p/CAB','electrical');
  const at=id=>sheet.boxes.find(box=>box.id===id)?.frame;
  assert.equal(at('p/CAB/B'),'function:p/CAB#0','the bar stands with the terminals it is fitted into');
  assert.equal(at('cable:p/CAB/C'),'function:p/CAB#0','a cable inside one function is drawn in its frame');
  assert(sheet.boxes.some(box=>box.id==='cable:p/CAB/D') && !at('cable:p/CAB/D'),
    'a cable between two functions is the link between them');
  const ends=edge=>[edge.a,edge.b].map(id=>sheet.sockets.get(id).box).sort();
  assert(sheet.edges.filter(edge=>edge.connections[0]==='p/CAB/connection:C.1').every(edge=>!edge.interrupted),
    'the cable inside the supply is not cut at its frame');
  assert(sheet.edges.filter(edge=>edge.connections[0]==='p/CAB/connection:D.1').every(edge=>edge.interrupted),
    'the one across is cut at both frames');
  const flags=sheet.boxes.filter(box=>box.continuation?.conductor==='p/CAB/connection:D.1');
  assert.deepEqual(flags.map(box=>box.continuation.destination).sort(),['S:a','S:a','X2:a','X2:a'],
    'both sides of the cable row keep their own continuations');
  assert.deepEqual(sheet.edges.filter(edge=>edge.nets[0]==='p/CAB/net:bar1').map(ends),[['p/CAB/B','p/CAB/X1']]);
  // A bar the sheet names in another function stays where it is named.
  data.instances[1].aspects.functions[1].parts.push('p/CAB/B');
  assert.equal(PF.projectSchematic(PF.index(data),'p/CAB','electrical').boxes.find(box=>box.id==='p/CAB/B').frame,
    'function:p/CAB#1');
});

test('a module that states nothing is closed, and an assembly is drawn closed until the reader opens it',()=>{
  assert.equal(PF.drawnOpen(PF.index(racked({kind:'shelf'})),'p/RACK/SHELF'),false,'stating nothing is closed');
  const assembly=PF.index(racked({draw:'frame'},{kind:'cabinet'}));
  assert.equal(PF.drawnOpen(assembly,'p/RACK/SHELF'),false);
  assert.deepEqual(PF.projectSchematic(assembly,'p/RACK','electrical').frames,[]);
  assert.equal(PF.drawnOpen(assembly,'p/RACK/SHELF',new Map([['p/RACK/SHELF',true]])),true,'the reader may open it');
  assert.equal(PF.drawnOpen(PF.index(racked()),'p/RACK/SHELF/TRAY/B'),false,'a component is no frame');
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
  // Ports of a mating housing are a connector, reached at that housing.
  assert.equal(x10.kind,'connector');
  assert.equal(PF.boundaryName(x10),'X10.face');
  assert.deepEqual(x10.owners,['plant/CAB-1/X10']);
  // Every field is a port, whether or not anything outside lands on it.
  assert.deepEqual(x10.ports.map(c=>[c.field,c.port,c.wired]),
    [['p','plant/CAB-1/X10:face.1',true],['q','plant/CAB-1/X10:face.2',false]]);
  assert.deepEqual(PF.exposedPorts(x10).map(c=>c.label),['1','2']);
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
  // The junction box is reached at a terminal, and the harness's conductor
  // on that net starts at its plug's back: a conductor has no ports, so the
  // port outside is the plug's.
  const field = reach('plant/JB-1','field.fill_out');
  assert.deepEqual([field.inside,field.outside],[['plant/JB-1/X2/3:a'],['plant/W-FIELD-1/X1:back.3']]);
  // The harness sees the cabinet's connector from its own side of that net.
  assert.deepEqual(reach('plant/W-FIELD-1','cab.fill_out').inside,['plant/W-FIELD-1/X1:face.3']);
  assert.equal(design.derived.boundaries.filter(one=>one.module==='plant/CAB-1').length,8);
  assert.deepEqual(design.derived.boundaries.filter(one=>one.module==='plant'),[],'the root declares no io');
  // One pair, because two faces sit on the same nets.
  assert.deepEqual(idx.mates.map(mate=>mate.connectors),[['plant/CAB-1/X10','plant/W-FIELD-1/X1']]);
  // Inside the cabinet the io net is called what the cabinet calls it.
  assert.equal(PF.netName(idx,x10.net,'plant/CAB-1'),'x10.fill_out');
  // The plant made it, so it is called what the plant calls it.
  assert.equal(PF.netName(idx,x10.net,'plant'),'x10.fill_out');
});

// Kernel v2 has no declared access: where a module's io is reached is
// derived, and what kind of place that is follows from what is reached. The
// next two tests, and the harness-plug one near the end of this file, read
// that derived answer.
test('the stand resolves its real boundaries into the identities the drawing uses',()=>{
  // The reviewed build carries the kernel's derived boundaries, so these
  // ports are the design's own ports and none the viewer invented.
  const cabinet = PF.boundariesOf(idx,'plant/CAB-1');
  assert.equal(cabinet.length,1);
  assert.equal(PF.boundaryName(cabinet[0]),'X10.face');
  assert.equal(PF.accessKind(cabinet[0].kind),'Connector');
  assert.equal(cabinet[0].ports.length,8);
  for (const one of cabinet[0].ports) {
    const port = idx.ports.get(one.port);
    assert(port,`${one.port} is one of the design's own ports`);
    assert.equal(one.net,port.net,'and carries the net that port is actually on');
    assert.equal(one.instance,port.instance);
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
  const shared = new Set(PF.boundariesOf(idx,'plant/W-FIELD-1')[0].ports.map(c=>c.port));
  assert(!cabinet[0].ports.some(c=>shared.has(c.port)),
    'two halves on one net are still two pieces of hardware');
  // What has no io has no boundary.
  assert.deepEqual(PF.boundariesOf(idx,'plant'),[]);
  assert.deepEqual(PF.boundariesOf(idx,'plant/TT-101'),[]);
});

test('comparison keeps each snapshot resolved on its own instead of merging them',()=>{
  // X10 is replaced by X20 on the same io; Y stays and gains a port.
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
  assert.deepEqual(named(merged)['X10.face'].ports.map(c=>c.port),['plant/CAB-1/X10:face.1']);
  assert.equal(named(merged)['Y.face'].ports.length,2,
    'where both builds resolve it, the current answer is the one shown');
  assert.equal(named(PF.index(before))['Y.face'].ports.length,1,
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

test('a part in both domains is drawn on each sheet with that domain\'s symbol, and the domains stay apart',()=>{
  const before=PF.stable(design);
  for(const [domain,name] of [['electrical','pf.coil'],['fluidic','pf.valve.solenoid']]) {
    const box=PF.projectSchematic(idx,'plant',domain).boxes.find(b=>b.id==='plant/FV-201');
    assert(box.symbol.drawn);
    assert.equal(box.symbol.name,name);
    assert(box.sockets.length===2 && box.sockets.every(s=>s.domain===domain));
  }
  assert.equal(PF.stable(design),before);
  const node=id=>idx.netNode.get(idx.ports.get(id).net).id;
  assert.notEqual(node('plant/FV-201:a'),node('plant/FV-201:A1'),'one part never joins its domains');
  assert.notEqual(node('plant/FV-201:a'),node('plant/FV-201:b'));
});

// The symbols a build's types carry, by name.
const symbolsOf = data => new Map(Object.values(data.types||{}).flatMap(type=>Object.entries(type.symbols||{})));
// The stand is the reviewed example, so a component that still falls back to a
// labelled box there is a gap in the symbol library rather than a design choice.
test('every connected component in the stand is drawn as a schematic symbol',()=>{
  const drawn=box=>box.symbol?.drawn;
  for(const scope of ['plant','plant/TT-101']) for(const domain of PF.instanceDomains(idx,scope)) {
    for(const box of PF.projectSchematic(idx,scope,domain).boxes) {
      if(box.boundary||box.cable||box.instance?.kind!=='component'||!box.sockets.length) continue;
      assert(drawn(box),`${box.id} falls back to a labelled box`);
    }
  }
  const named=symbolsOf(design);
  for(const id of ['pf.regulator','pf.hand-valve','pf.supply','pf.vent','pf.transmitter','pf.loop.2wire','pf.rtd','pf.well'])
    assert(named.has(id),`${id} is missing from the library`);
  // The two field instruments are the same kind of thing and are drawn the same
  // way: one component, a signal drawing on the electrical sheet and a
  // process drawing on the P&ID.
  for(const [id,parts] of [['plant/TT-101',['pf.rtd','pf.well']],['plant/PT-101',['pf.loop.2wire','pf.transmitter']]]) {
    const names=['electrical','fluidic'].map(domain=>PF.projectSchematic(idx,'plant',domain).boxes.find(box=>box.id===id));
    assert(names.every(box=>box.instance.kind==='component'),`${id} is one component, not a wrapper around one`);
    assert.deepEqual(names.map(box=>box.symbol.name),parts);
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

test('missing or incomplete symbols retain every port with independent domain fallbacks',()=>{
  for(const failure of ['missing','incomplete']) {
    const data=structuredClone(design);
    if(failure==='missing') for(const type of Object.values(data.types)) delete type.symbols?.['pf.coil'];
    else data.instances.find(i=>i.path==='plant/FV-201').aspects.presentation.symbol.electrical.anchors={A1:'absent'};
    const index=PF.index(data);
    const electrical=PF.projectSchematic(index,'plant','electrical').boxes.find(b=>b.id==='plant/FV-201');
    assert(!electrical.symbol.drawn);
    assert.equal(electrical.symbol.missing,failure==='missing');
    assert.equal(electrical.sockets.length,2,'a part without its drawing keeps every port');
    assert(PF.projectSchematic(index,'plant','fluidic').boxes.find(b=>b.id==='plant/FV-201').symbol.drawn,
      'and the other domain keeps its own');
  }
  const plain=structuredClone(design);
  for(const type of Object.values(plain.types)) delete type.symbols;
  for(const instance of plain.instances) delete instance.aspects.presentation?.symbol;
  for(const domain of ['electrical','fluidic']) {
    const plainView=PF.projectSchematic(PF.index(plain),'plant',domain);
    assert(plainView.boxes.every(b=>!b.symbol));
    assert.equal(plainView.boxes.find(b=>b.id==='plant/FV-201').sockets.length,2);
  }
});

test('project symbols use explicit anchors and domain overrides without new topology',()=>{
  // A drawing named for a domain is the one that domain's sheet uses.
  const data=structuredClone(design), valve=data.instances.find(i=>i.path==='plant/HV-001');
  data.types[valve.type].symbols['project.actuator']={id:'project.actuator',width:80,height:40,draw:[{d:'M 0 20 H 80'}],anchors:{inlet:[0,20],outlet:[80,20]}};
  valve.aspects.presentation.symbol.fluidic={name:'project.actuator',anchors:{inlet:'a',outlet:'b'}};
  const idx2=PF.index(data);
  const box=PF.projectSchematic(idx2,'plant','fluidic').boxes.find(b=>b.id===valve.path);
  assert(box.symbol.drawn);
  assert.equal(box.symbol.name,'project.actuator');
  assert.deepEqual([...box.symbol.anchors.values()],['inlet','outlet']);
  assert.equal(PF.projectSchematic(PF.index(design),'plant','fluidic').boxes.find(b=>b.id===valve.path).symbol.name,
    'pf.hand-valve','without one, the default drawing');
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
  const electrical=PF.projectSchematic(idx,'plant/JB-1','electrical').boxes.filter(box=>box.boundary);
  assert.deepEqual(electrical.map(box=>box.field).sort(),['do','field','loop','rtd']);
  assert(electrical.every(box=>box.sockets.length));
  assert.deepEqual(PF.projectSchematic(idx,'plant/JB-1','fluidic').boxes.filter(box=>box.boundary),[],
    'a lens no port reaches draws no boundary box at all');
});

test("a part's own nets and anchors orient both ends without changing the projected graph",()=>{
  for(const scope of ['plant/CAB-1/X1','plant/W-FIELD-1/E1','plant/CAB-1/X10']) {
    const view=PF.projectSchematic(idx,scope,'electrical');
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

// Two cables on one circuit, joined at a feed-through terminal inside a cabinet.
function feedThrough() {
  const net='p/net:signal', terminal='p/CAB/X';
  const port=id=>{const [instance,name]=id.split(':');return {id,instance,name,net,domain:'electrical'};};
  const component=path=>({path,parent:'p',kind:'component'});
  return written({instances:[{path:'p',kind:'module'},component('p/A'),component('p/B'),
      component('p/C1'),component('p/C2'),{path:'p/CAB',parent:'p',kind:'module',io:{signal:net},aspects:{assembly:{kind:'cabinet'}}},
      {path:terminal,parent:'p/CAB',kind:'component'}],
    ports:['p/A:1','p/CAB/X:a','p/CAB/X:b','p/B:1'].map(port),
    nets:[{id:net,owner:'p',name:'signal',domain:'electrical'},
      {id:'p/CAB/X/net:through',owner:terminal,name:'through',domain:'electrical',ports:['p/CAB/X:a','p/CAB/X:b']}],
    connections:[connection('C1.1',net,'p/A:1','p/CAB/X:a',{cable:'p/C1',designator:'C1/1'}),
      connection('C2.1',net,'p/CAB/X:b','p/B:1',{cable:'p/C2',designator:'C2/1'})]});
}

test('closing a cabinet keeps both cable landings and the join inside the cabinet',async()=>{
  const idx=PF.index(feedThrough());
  for(const open of [false,true]) {
    const sheet=PF.projectSchematic(idx,'p','electrical',new Map([['p/CAB',open]]));
    const {layout,boxes}=await PFSchematic.arrange(idx,sheet,'p');
    const box=boxes.find(box=>box.id===(open?'p/CAB/X':'p/CAB'));
    assert.equal(sheet.edges.length,4,'each core has two ends, with no extra net line');
    const ends=box.sockets.map(s=>[s.physicalPorts,sheet.edges.find(e=>e.a===s.id||e.b===s.id)?.cable]);
    assert.deepEqual(ends,[[['p/CAB/X:a'],'p/C1'],[['p/CAB/X:b'],'p/C2']]);
    assert.deepEqual(box.joins.map(j=>[j.a.id,j.b.id]),[box.sockets.map(s=>s.id)]);
    assert.deepEqual(layout.junctions,[],'no splice outside the box');
    if(!open) assert.deepEqual(box.sockets.map(s=>[s.name,s.label]),[['signal','X:a'],['signal','X:b']]);
  }
});

test('hidden wiring joins its landings while external wires stay distinct',async()=>{
  const raw=feedThrough();
  raw.nets.pop();
  raw.connections.push(connection('W','p/net:signal','p/CAB/X:a','p/CAB/X:b',{owner:'p/CAB'}));
  const idx=PF.index(raw);
  const {boxes,edges}=await PFSchematic.arrange(idx,PF.projectSchematic(idx,'p','electrical'),'p');
  assert.equal(boxes.find(box=>box.id==='p/CAB').joins.length,1);
  assert.equal(edges.length,4,'the internal wire stays inside');
  const inside=PF.projectSchematic(idx,'p/CAB','electrical');
  assert.equal(inside.boxes.filter(box=>box.boundary).flatMap(box=>box.sockets).length,2,
    'each external core enters the sheet separately');
});

test('a shared circuit alone does not establish a physical join inside a cabinet',async()=>{
  const raw=feedThrough();
  raw.nets.pop();
  const idx=PF.index(raw);
  const {boxes}=await PFSchematic.arrange(idx,PF.projectSchematic(idx,'p','electrical'),'p');
  const box=boxes.find(box=>box.id==='p/CAB');
  assert.equal(box.sockets.length,2);
  assert.deepEqual(box.joins,[]);
});


test('physical endpoint labels resolve through wrappers without replacing circuit identity',()=>{
  const view=PF.projectSchematic(idx,'plant/CAB-1','electrical');
  const strip=view.boxes.find(b=>b.id==='plant/CAB-1/X1');
  const socket=strip.sockets.find(s=>s.name==='a.fill_out');
  assert.equal(socket.label,'3:a');
  assert.deepEqual(socket.physicalPorts,['plant/CAB-1/X1/3:a']);
  // The generic connector is one component: its sockets are its physical
  // pins. It carries no drawing of its own: the schematic draws a
  // connector as its contacts.
  const connector=view.boxes.find(b=>b.id==='plant/CAB-1/X10');
  assert(!connector.symbol?.drawn,'a generic connector brings no drawing of its own');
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
  // IEC 60204-1's dark blue for DC control and light blue for the neutral,
  // each its own colour beside blue, painted by its theme's ink.
  const blues=['DB','LB','BU'].map(code=>PF.wireColour(code));
  assert.equal(new Set(blues.map(one=>one.colours[0])).size,3);
  assert.deepEqual(PF.wireColour('WHDB').inks,['var(--wire-WH,#ffffff)','var(--wire-DB,#23379b)']);
  assert.equal(PF.wireColour('LB').label,'LB');
  for(const value of [null,{},'','BUX','url(https://example.com)']) assert.deepEqual(PF.wireColour(value).colours,[]);
});

test('a line takes the colour of the conductor it is, and a net nothing builds has none',()=>{
  // R and K are two conductors and T a terminal between them.
  const port=(component,name,net)=>({id:`${component}:${name}`,instance:component,name,net,domain:'electrical'});
  const idx=PF.index(written({instances:[{path:'p',kind:'module'},
      ...['A','T','B'].map(name=>({path:`p/${name}`,parent:'p',kind:'component'}))],
    ports:[port('p/A','1','b'),port('p/T','1','b'),port('p/T','2','c'),port('p/B','1','c'),port('p/B','2','d'),port('p/A','2','d')],
    nets:['b','c','d'].map(id=>({id,owner:'p',domain:'electrical',name:id})),
    connections:[connection('R','b','p/A:1','p/T:1',{designator:'R',attributes:{colour:'RD'}}),
      connection('K','c','p/T:2','p/B:1',{designator:'K',attributes:{colour:'BK'}}),
      connection('M','d','p/B:2','p/A:2',{by:'mate'})]}));
  const edge=(nets,connections=[])=>({nets,connections});
  assert.equal(PF.edgeColour(idx,edge(['b'],['p/connection:R'])).label,'RD');
  assert.equal(PF.edgeColour(idx,edge(['c'],['p/connection:K'])).label,'BK');
  assert.equal(PF.edgeColour(idx,edge(['d'],['p/connection:M'])).label,'Mated','two ports that touch are mated');
  // A net with nothing built on it is drawn as the net, and says so.
  const logical=PF.edgeColour(idx,edge(['b']));
  assert.equal(logical.logical,true);
  assert.match(logical.label,/nothing built/);
  assert.equal(PF.connectionLabel(idx,'p/connection:R'),'R · RD','a line is labelled with its designator and colour');
  assert.equal(PF.connectionLabel(idx,'p/connection:M'),'mated');
});

test('a pin is what is on it: its conductors in their colours, NotConnected(), or nothing; a contact is one pin from either side',()=>{
  // A plug's cavities, a mating side joined inside it to a wire side that
  // takes a conductor, and a terminal block whose two points both do.
  const port=(component,name)=>({id:`${component}:${name}`,instance:component,name,net:`${component}:${name}`,domain:'electrical'});
  const cavities=['1','2','3','4'];
  const idx=PF.index(written({instances:[{path:'p',kind:'module'},
      {path:'p/X',parent:'p',kind:'component',type:'x.Plug',aspects:{'pf.not_connected':['back.3']}},
      {path:'p/T',parent:'p',kind:'component',type:'x.Block'},
      {path:'p/B',parent:'p',kind:'component'}],
    ports:[...cavities.flatMap(n=>[port('p/X',`face.${n}`),port('p/X',`back.${n}`)]),port('p/T','1'),port('p/T','2'),
      port('p/B','1'),port('p/B','2'),port('p/B','3')],
    nets:[...cavities.map(n=>({id:`p/X:${n}`,owner:'p/X',domain:'electrical',name:n,ports:[`p/X:face.${n}`,`p/X:back.${n}`]})),
      {id:'p/T:1-2',owner:'p/T',domain:'electrical',name:'1',ports:['p/T:1','p/T:2']}],
    types:{'x.Plug':{landing:Object.fromEntries(cavities.map(n=>[`back.${n}`,{conductors:1}]))},
      'x.Block':{landing:{'1':{conductors:1},'2':{conductors:1}}}},
    connections:[connection('W1','n1','p/X:back.1','p/B:1',{designator:'W1',attributes:{colour:'RD'}}),
      connection('W2','n2','p/X:back.2','p/B:2',{designator:'W2',attributes:{colour:'WH'}}),
      connection('W3','n2','p/X:back.2','p/B:3',{designator:'W3',attributes:{colour:'GN/YE'}}),
      connection('W4','n4','p/T:1','p/B:1',{designator:'W4',attributes:{colour:'BU'}}),
      connection('M','n5','p/X:face.4','p/B:2',{by:'mate'})]}));
  const on=id=>{
    const one=PF.onPin(idx,idx.ports.get(id));
    return one.kind==='wired'?one.conductors.map(c=>`${c.id.split(':').pop()} ${c.colour.label}`):one.kind;
  };
  assert.deepEqual(on('p/X:back.1'),['W1 RD']);
  assert.deepEqual(on('p/X:face.1'),['W1 RD'],'the mating face shows the conductor landed at the back of its cavity');
  assert.deepEqual(on('p/X:face.2'),['W2 WH','W3 GN/YE'],'two conductors on one pin, in the order they land');
  assert.equal(on('p/X:back.3'),'not-connected');
  assert.equal(on('p/X:face.3'),'not-connected','a spare cavity is spare from either side');
  assert.equal(on('p/X:face.4'),'neutral','a mate is no conductor: nothing to colour');
  assert.deepEqual(on('p/T:1'),['W4 BU']);
  assert.equal(on('p/T:2'),'neutral','a terminal block\'s points are each their own pin');
  // A conductor of no stated colour leaves its pin neutral.
  const plain=PF.index(written({instances:[{path:'p',kind:'module'},{path:'p/T',parent:'p',kind:'component'},{path:'p/B',parent:'p',kind:'component'}],
    ports:[port('p/T','1'),port('p/B','1')],
    connections:[connection('W','n','p/T:1','p/B:1')]}));
  assert.equal(PF.onPin(plain,plain.ports.get('p/T:1')).kind,'neutral');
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
      {id:'c:1',check:'conductor-fit',outcome:'pass',subjects:['p/A/X1'],message:'fine'},
      {id:'c:2',check:'conductor-fit',outcome:'insufficient',subjects:['p/A/X1:back.1','p/A/W1/seg#0'],message:'unknown'},
      {id:'c:3',check:'conductor-fit',outcome:'not-applicable',subjects:['p/B'],message:'nothing'}]}}));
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
      {path:'p/C',parent:'p',kind:'module',aspects:{assembly:{kind:'cabinet'}}},
      {path:'p/C/K',parent:'p/C',kind:'component'}],
    ports:[end('p/H/X1','1','n1'),end('p/H/X2','1','n1'),end('p/H/X1','2','n2'),end('p/H/X2','2','n2')],
    nets:['n1','n2'].map(id=>({id,owner:'p/H',domain:'electrical',name:id})),
    connections:[connection('W1','n1','p/H/X1:1','p/H/X2:1',{owner:'p/H',designator:'W1',attributes:{colour:'RD'}}),
      connection('W2','n2','p/H/X1:2','p/H/X2:2',{owner:'p/H',designator:'W2',attributes:{colour:'RD'}})],
    derived:{harnesses:[{assembly:'p/H',
        nodes:{X1:{instance:'p/H/X1',at:[0,100]},X2:{instance:'p/H/X2',at:[600,100]},B1:{at:[300,100],label:'Breakout'}},
        segments:{S1:{from:'X1',to:'B1',length:300,carries:['p/H/connection:W1']},S2:{from:'B1',to:'X2',length:300,carries:['p/H/connection:W1']},
          S3:{from:'B1',to:'X2',carries:[]}},
        routes:[{conductors:['p/H/connection:W1'],from:'X1',to:'X2',segments:['S1','S2'],length:600}]}]}}));
  assert.equal(PF.loom(idx,'p'),null,'an assembly with no formboard has no loom');
  assert.equal(PF.loom(idx,'p/C'),null,'a cabinet is a panel, never a loom');
  const loom=PF.loom(idx,'p/H');
  assert.deepEqual(loom.points.map(p=>p.id),['p/H/X1','p/H/X2','B1']);
  assert.equal(loom.points.find(p=>p.kind==='branch').label,'Breakout');
  // A section reaches its endpoints and the connections routed along it; the
  // connections are the build's own, never new ones.
  const trunk=loom.sections.find(s=>s.id==='S1');
  assert.equal(trunk.from.id,'p/H/X1');
  assert.equal(trunk.to.id,'B1');
  assert.deepEqual(trunk.conductors.map(c=>c.id),['p/H/connection:W1']);
  assert.deepEqual(trunk.conductors[0].a.lands,['p/H/X1:1'],'a conductor reaches the ports its ends land on');
  assert.deepEqual(trunk.length,{value:300,unit:'mm'});
  assert.deepEqual(loom.carried.get('p/H/connection:W1'),['S1','S2']);
  // A run nobody measured states no length rather than borrowing one from the
  // drawing, and a conductor nobody routed is named rather than left out.
  assert.equal(loom.sections.find(s=>s.id==='S3').length,undefined);
  assert.deepEqual(loom.routed,['p/H/connection:W1']);
  assert.deepEqual(loom.unrouted,['p/H/connection:W2']);
  // Keep the author's coordinates, even when segment lengths differ.
  assert.deepEqual(loom.bounds,{minX:0,maxX:600,minY:100,maxY:100});
  assert.deepEqual(loom.points.find(p=>p.id==='p/H/X2').at,[600,100]);
});

// Open leads that leave a connector together, each as long as the others,
// are one run ending in a pigtail on the loom: the formboard does not draw
// each free end. A lead of another length keeps its own run.
test('same-length open leads from one point are one run ending in a pigtail',()=>{
  const ports=[1,2,3,4,5].map(n=>({id:`p/H/X1:${n}`,instance:'p/H/X1',name:String(n),net:`n${n}`,domain:'electrical'}));
  const leads=[1,2,3,4,5].map(n=>connection(`W${n}`,`n${n}`,`p/H/X1:${n}`,null,
    {owner:'p/H',designator:`W${n}`,attributes:{colour:'RD'},b:{io:`f${n}`}}));
  const nodes={X1:{instance:'p/H/X1',at:[0,0]}}, segments={};
  for (const n of [1,2,3,4,5]) {
    nodes[`W${n}`]={instance:`p/H/connection:W${n}`,at:[2000,(n-3)*100]};
    segments[`S${n}`]={from:'X1',to:`W${n}`,length:n===5?500:2000,carries:[`p/H/connection:W${n}`]};
  }
  const idx=PF.index(written({instances:[{path:'p',kind:'module'},
      {path:'p/H',parent:'p',kind:'module',aspects:{assembly:{kind:'harness'}}},
      {path:'p/H/X1',parent:'p/H',kind:'component'}],
    ports,nets:[1,2,3,4,5].map(n=>({id:`n${n}`,owner:'p/H',domain:'electrical',name:`n${n}`})),connections:leads,
    derived:{harnesses:[{assembly:'p/H',nodes,segments,routes:[]}]}}));
  const loom=PF.loom(idx,'p/H');
  // Four leads of 2 m are one run to one pigtail; the 0.5 m lead is its own.
  assert.deepEqual(loom.sections.map(s=>s.id).sort(),['S1+S2+S3+S4','S5']);
  const pigtail=loom.points.find(p=>p.kind==='pigtail');
  assert.deepEqual(pigtail.leads,[1,2,3,4].map(n=>`p/H/connection:W${n}`));
  assert.equal(pigtail.label,'4 leads · open');
  assert.deepEqual(loom.points.map(p=>p.id).sort(),['p/H/X1','p/H/connection:W5',pigtail.id].sort());
  const run=loom.sections.find(s=>s.id==='S1+S2+S3+S4');
  assert.equal(run.to,pigtail);
  assert.deepEqual(run.length,{value:2000,unit:'mm'});
  assert.deepEqual(run.carries,[1,2,3,4].map(n=>`p/H/connection:W${n}`));
  assert.deepEqual(loom.carried.get('p/H/connection:W2'),['S1+S2+S3+S4']);
});

test('a run carries cables, and a cable finds its route through its conductors',()=>{
  const end=(owner,name,net)=>({id:`${owner}:${name}`,instance:owner,name,net,domain:'electrical'});
  const idx=PF.index(written({instances:[{path:'p',kind:'module'},
      {path:'p/H',parent:'p',kind:'module',aspects:{assembly:{kind:'harness'}}},
      ...['X1','X2'].map(name=>({path:`p/H/${name}`,parent:'p/H',kind:'component'})),
      {path:'p/H/C',parent:'p/H',kind:'component',aspects:{part:{kind:'cable'}}}],
    ports:['1','2','3'].flatMap(n=>[end('p/H/X1',n,`n${n}`),end('p/H/X2',n,`n${n}`)]),
    nets:['n1','n2','n3'].map(id=>({id,owner:'p/H',domain:'electrical',name:id})),
    connections:[connection('C.1','n1','p/H/X1:1','p/H/X2:1',{owner:'p/H',cable:'p/H/C',designator:'C/1'}),
      connection('C.2','n2','p/H/X1:2','p/H/X2:2',{owner:'p/H',cable:'p/H/C',designator:'C/2'}),
      connection('W','n3','p/H/X1:3','p/H/X2:3',{owner:'p/H',designator:'W'})],
    derived:{harnesses:[{assembly:'p/H',nodes:{X1:{instance:'p/H/X1',at:[0,0]},X2:{instance:'p/H/X2',at:[600,0]},B1:{at:[300,0]}},
        segments:{S1:{from:'X1',to:'B1',length:300,carries:['p/H/connection:C.1','p/H/connection:C.2','p/H/connection:W']},
          S2:{from:'B1',to:'X2',length:200,carries:['p/H/connection:C.1','p/H/connection:C.2']}},
        routes:[{conductors:['p/H/connection:C.1','p/H/connection:C.2'],segments:['S1','S2']},
          {conductors:['p/H/connection:W'],segments:['S1']}]}]}}));
  assert.equal(PF.cableOf(idx,'p/H/connection:C.1'),'p/H/C','a conductor of a cable is its cable on a run');
  assert.equal(PF.cableOf(idx,'p/H/connection:W'),'p/H/connection:W','a loose conductor is itself');
  assert(PF.carries(idx,'p/H/C'),'a cable runs between places');
  assert(!PF.project(idx,'p/H').boxes.some(box=>box.id==='p/H/C'),'and is no box on a sheet');
  const loom=PF.loom(idx,'p/H');
  assert.deepEqual(loom.sections.map(s=>s.carries),[['p/H/C','p/H/connection:W'],['p/H/C']],
    'a run lists one cable once, not each of its conductors');
  assert.deepEqual(loom.sections[1].conductors.map(c=>c.id),['p/H/connection:C.1','p/H/connection:C.2'],
    'the conductors are still what is routed');
  assert.deepEqual(loom.carried.get('p/H/C'),['S1','S2'],'the cable takes the runs its conductors take');
  assert.deepEqual(loom.carried.get('p/H/connection:C.2'),['S1','S2']);
  assert.deepEqual(loom.routed,['p/H/connection:C.1','p/H/connection:C.2','p/H/connection:W']);
});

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
  assert.match(csv[0],/^"Assembly","Part","Supply","Specification","Quantity"/);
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

function validationFixture() {
  return written({instances:[{path:'p',kind:'module'},
    {path:'p/A',parent:'p',kind:'module'}, {path:'p/B',parent:'p',kind:'module'},
    {path:'p/A/X',parent:'p/A',kind:'component'}, {path:'p/A/unrelated',parent:'p/A',kind:'component'},
    {path:'p/B/Y',parent:'p/B',kind:'component'}],
    ports:[{id:'opaque-port',instance:'p/A/X',name:'1',net:'opaque-net',domain:'electrical'},
      {id:'other-port',instance:'p/B/Y',name:'1',net:'opaque-net',domain:'electrical'}],
    nets:[{id:'opaque-net',owner:'p',domain:'electrical',name:'escaped%2Ename'}],
    derived:{findings:[
      {id:'cross',check:'mating-interface',outcome:'fail',subjects:['opaque-port','other-port'],message:'Wrong key'},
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
test('Validation keeps planning advice separate and groups only the same missing cartridge',()=>{
  const graph=validationFixture(), base={subjects:['opaque-port'],outcome:'insufficient',message:'Missing cartridge'};
  graph.derived.findings=[
    {...base,id:'a',check:'power-fuse',cause:'cartridge:F1'},
    {...base,id:'b',check:'power-fuse-limit',cause:'cartridge:F1'},
    {...base,id:'c',check:'power-fuse',cause:'cartridge:F2'},
    {...base,id:'d',check:'power-output',outcome:'advisory',message:'Reserve exceeded'},
    {...base,id:'e',check:'power-output',outcome:'pass',message:'Within rating'},
  ];
  const data=PFValidation.report(PF.index(graph),null,'p');
  assert.equal(data.current.verdict.state,'advisory');
  assert.equal(data.current.verdict.fail,0);
  const attention=PFValidation.ordered(data,PF.DOMAINS,{outcome:'attention'});
  assert.deepEqual(attention.map(row=>row.id),['d','a','b','c']);
  assert.deepEqual(PFValidation.groups(attention)[0].batches.map(batch=>batch.list.map(row=>row.id)),[['d'],['a','b'],['c']]);
  assert.deepEqual(PFValidation.ordered(data,PF.DOMAINS,{query:'RESERVE'}).map(row=>row.id),['d']);
  const fixed=structuredClone(graph);
  fixed.derived.findings[3].outcome='pass';
  const review=PFValidation.report(PF.index(fixed),PF.index(graph),'p');
  assert.equal(review.rows.find(row=>row.id==='d').change,'resolved');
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
  assert.equal(equal.current.verdict.state,'fail');
});
test('Validation scopes diagnostics separately and resolves local route references in their own snapshots',()=>{
  const graph=validationFixture();
  graph.derived.harnesses=[{assembly:'p/A',nodes:{split:{at:[0,0]}},segments:{run:{from:'split',to:'split',carries:['p/A/X']}}}];
  graph.derived.diagnostics=[{level:'warning',at:'opaque-port',message:'Source warning'},
    {level:'error',at:'p/B/Y',message:'Graph error'}];
  const idx=PF.index(graph), ref=PF.subject(idx,{kind:'sections',id:'run',scope:'p/A'});
  assert.deepEqual(ref.owners,['p/A/X']);assert.equal(ref.resolved,true);
  assert.equal(PF.subject(idx,{kind:'sections',id:'run',scope:'p/B'}).resolved,false);
  assert.equal(PF.subject(idx,{kind:'branches',id:'split',scope:'p/A'}).resolved,true);
  const data=PFValidation.snapshot(idx,'p/A');
  assert.equal(data.diagnostics.length,1);assert.equal(data.diagnostics[0].level,'warning');
  assert.equal(data.verdict.state,'fail');
});


// The system's Layout draws the runs pf-system derived, one line or bundle
// per run and one end per leg, and groups nothing itself.
test('the lines the system Layout draws are the runs derived, one to one',()=>{
  const {capability, planOf} = PFLayout;
  const system = idx.systems.get('plant');
  assert(system, 'the build derived the system');
  assert.equal(capability({merged:idx,snapshotFor:()=>idx},'plant').system, system);
  const {lines, units} = planOf(idx, system);
  assert.deepEqual(lines.map(line=>line.run.id),system.runs.map(run=>run.id));
  for (const [n,line] of lines.entries()) {
    assert.equal(line.ends.length,system.runs[n].legs.length,line.run.id);
    assert.deepEqual(line.ends.map(end=>end.leg),system.runs[n].legs);
    // A run of two legs is one line between them; a bundle of more meets
    // at one point it splits at, which is laid out and not drawn.
    const legs=system.runs[n].legs.length;
    assert.equal(line.pairs.length,legs>2?legs:legs===2?1:0,line.run.id);
    assert.equal(units.has(`split:${line.run.id}`),legs>2);
  }
  assert(units.size>0);
});

// A cable lands on a symbol where the symbol states a cable anchor, and on
// its outline where it states none: no part needs a second footprint.
test('a symbol that states no cable anchor takes the cable on its outline',()=>{
  const {cablePoint} = PFLayout;
  const plain={id:'test.well',width:104,height:56,draw:[{d:'M 0 28 L 30 28'}],anchors:{well:[0,28]}};
  // The layout module runs in a context of its own, so its answers are compared as data.
  const data=value=>JSON.parse(JSON.stringify(value));
  assert.deepEqual(data(cablePoint(plain)),{at:[52,0],stated:false},'the middle of its outline\'s top edge');
  assert.deepEqual(data(cablePoint({...plain,cables:{coil:[60,0]}})),{at:[60,0],stated:true});
});

test('what a part is and which connectors mate come from the build',()=>{
  assert.equal(PF.identity(idx.instances.get('plant/JB-1/X2')).type,'Terminal strip');
  assert.equal(PF.identity(idx.instances.get('plant/W-FIELD-1/W1')).type,'Cable');
  assert.equal(PF.connectionKind(idx.connections.get('plant/W-FIELD-1/connection:W1.3')),'Conductor');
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
      {path:'p/EVIL',parent:'p',kind:'component',type:'hw.Evil',
        aspects:{presentation:{symbol:{default:{name:'hw.evil'}}}}},
    ],
    ports:[
      port('p/CAB/K3','+24 V','p/CAB/net:pc24'),port('p/CAB/K3','2','p/CAB/net:K3.2'),
      port('p/CAB/K3','4','p/CAB/net:K3.4'),port('p/CAB/K3','in','p/net:CAB.field.n'),
      port('p/CAB/X10','face.1','p/net:CAB.field.p'),port('p/CAB/X10','back.1','p/CAB/net:K3.2'),
      port('p/EVIL','1','p/net:CAB.field.p'),
    ],
    nets:[
      ...['CAB.field.p','CAB.field.n','s0','pe'].map(name=>({id:`p/net:${name}`,owner:'p',domain:'electrical',name})),
      ...['pc24','K3.2','K3.4'].map(name=>({id:`p/CAB/net:${name}`,owner:'p/CAB',domain:'electrical',name})),
      {id:'p/CAB/K3/net:supply',owner:'p/CAB/K3',domain:'electrical',name:'supply',
        ports:['p/CAB/K3:+24 V','p/CAB/K3:2','p/CAB/K3:4']},
      {id:'p/CAB/X10/net:1',owner:'p/CAB/X10',domain:'electrical',name:'1',ports:['p/CAB/X10:face.1','p/CAB/X10:back.1']},
    ],
    connections:[{id:'p/connection:W1',owner:'p',net:'p/net:CAB.field.p',a:{port:'p/CAB/X10:face.1'},b:{port:'p/EVIL:1'},
      by:'conductor',designator:'W1',type:'hw.Wire',attributes:{colour:'RD',length:{value:900,unit:'mm'}},aspects:{part:{kind:'wire'}}}],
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
        nets:['p/CAB/K3/net:supply','p/CAB/X10/net:1','p/CAB/net:K3.2','p/CAB/net:K3.4','p/CAB/net:pc24','p/net:CAB.field.p'],
        ports:['p/CAB/K3:+24 V','p/CAB/K3:2','p/CAB/K3:4','p/CAB/X10:back.1','p/CAB/X10:face.1','p/EVIL:1']},
        {id:'node:p/net:CAB.field.n',domain:'electrical',nets:['p/net:CAB.field.n'],ports:['p/CAB/K3:in']},
        {id:'node:p/net:pe',domain:'electrical',nets:['p/net:pe'],ports:[]},
        {id:'node:p/net:s0',domain:'electrical',nets:['p/net:s0'],ports:[]}],
      boundaries:[{module:'p/CAB',field:'field.p',net:'p/net:CAB.field.p',inside:['p/CAB/X10:face.1'],outside:['p/EVIL:1']}],
      conductors:[{id:'p/connection:W1',owner:'p',designator:'W1',by:'conductor',
        a:{name:'a',at:{port:'p/CAB/X10:face.1'},net:'p/net:CAB.field.p',lands:['p/CAB/X10:face.1']},
        b:{name:'b',at:{port:'p/EVIL:1'},net:'p/net:CAB.field.p',lands:['p/EVIL:1']},attributes:{colour:'RD',length:{value:900,unit:'mm'}}}],
      findings:[{id:'isolated:p/CAB#0',check:'isolated',outcome:'insufficient',subjects:['p/net:pe'],
        message:'no check engine present implements it',coverage:['p'],domains:['electrical']}],
      diagnostics:[{level:'warning',at:'cab.star:3:1-10',message:'pin 4 is spare'}],
    }});
}

test('a net a module is given at two io fields is one place on its box',()=>{
  const raw=build(), cab=raw.instances.find(one=>one.path==='p/CAB');
  cab.io={...cab.io,'again':'p/net:CAB.field.p'};
  const idx=PF.index(raw);
  // The module has two names for it, so it keeps the one its owner gave.
  assert.equal(PF.netName(idx,'p/net:CAB.field.p','p/CAB'),'CAB.field.p');
  assert.equal(PF.netName(idx,'p/net:s0','p/CAB'),'spare[0]');
  const on=sheet=>sheet.boxes.flatMap(box=>box.sockets.filter(socket=>socket.nets.includes('p/net:CAB.field.p')&&
    (box.id==='p/CAB'||box.boundary)).map(socket=>socket.name));
  // Outside, the wire lands on one place of the box; inside, it leaves at one.
  assert.deepEqual(on(PF.project(idx,'p')),['CAB.field.p']);
  assert.deepEqual(on(PF.project(idx,'p/CAB')),['CAB.field.p']);
});

test('a build is read as it is written, and nothing is reshaped on the way in',()=>{
  const raw=build(), before=PF.stable(raw), idx=PF.index(raw), at=path=>idx.instances.get(path);
  assert.equal(PF.stable(raw),before,'indexing never edits the build');

  // Every net is a net: the nets between parts, and a part's own nets, which
  // join its ports. One net of three ports is one junction.
  assert.equal(idx.nets.size,9);
  assert.deepEqual(PF.portsOn(idx,'p/net:CAB.field.p'),['p/CAB/X10:face.1','p/EVIL:1']);
  assert.deepEqual(PF.portsOn(idx,'p/CAB/K3/net:supply'),['p/CAB/K3:+24 V','p/CAB/K3:2','p/CAB/K3:4']);
  assert.deepEqual(idx.joins.get('p/CAB/K3/net:supply'),['p/CAB/net:pc24','p/CAB/net:K3.2','p/CAB/net:K3.4']);
  // What is built is the connections, each with its ends as the build
  // derived them.
  assert.deepEqual([...idx.conductors.keys()],['p/connection:W1']);
  assert.equal(idx.conductors.get('p/connection:W1').attributes.colour,'RD');
  assert.deepEqual(idx.atPort.get('p/EVIL:1'),[{id:'p/connection:W1',end:'b',other:'a'}],'a port knows what lands on it');
  // A node keeps its identity and every net it spans, inside parts too.
  const node=idx.netNode.get('p/net:CAB.field.p');
  assert.equal(node.id,'node:p/CAB/net:K3.2');
  assert.equal(idx.netNode.get('p/CAB/K3/net:supply'),node);
  assert.equal(node.ports.length,6);

  // A conductor is drawn as one line, labelled with its designator and
  // colour; a supply terminal and a connector are places.
  const view=PF.project(idx,'p');
  const wire=view.edges.find(edge=>edge.connections.includes('p/connection:W1'));
  assert.deepEqual([wire.label,wire.nets],['W1',['p/net:CAB.field.p']]);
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
  assert.deepEqual(PF.boundariesOf(idx,'p/CAB').map(access=>access.ports.map(c=>c.port)),[['p/CAB/X10:face.1']]);
  const [finding]=PF.findings(idx,'p');
  assert.deepEqual([finding.outcome,PF.findingInfo(idx,finding).subjects[0].kind],['insufficient','nets']);
  assert.equal(PF.verdict(PF.findings(idx,'p')).state,'insufficient');
  assert.equal(idx.diagnostics[0].message,'pin 4 is spare');
});

test('two builds compare record by record',()=>{
  const before=build(), after=build();
  after.connections.find(one=>one.id==='p/connection:W1').attributes.colour='BK';
  after.types['hw.Supply'].symbols['hw.supply'].draw=[{d:'M 0 0 L 1 1'}];
  after.nets=after.nets.filter(net=>net.id!=='p/CAB/X10/net:1');
  const changes=PF.compare(before,after);
  assert.equal(changes.connections.get('p/connection:W1'),'changed','a conductor carries its own colour');
  assert.equal(changes.instances.get('p/CAB/K3'),'changed','a redrawn symbol marks what uses it');
  assert.equal(changes.nets.get('p/CAB/X10/net:1'),'removed');
  assert.equal(changes.instances.get('p/CAB'),undefined);
  const merged=PF.index(PF.union(before,after));
  assert(merged.nets.has('p/CAB/X10/net:1'),'what was removed stays readable beside what replaced it');
  assert(merged.joins.has('p/CAB/X10/net:1'));
});

test('a conductor is drawn as a line, and a terminal between two of them is a place',()=>{
  const port=(instance,name,net)=>({id:`${instance}:${name}`,instance,name,domain:'electrical',net});
  const component=(path,aspects={},attributes={})=>({path,parent:path.slice(0,path.lastIndexOf('/')),kind:'component',aspects,attributes});
  const ferrule={kind:'ferrule',spec:'0.5 mm2'};
  const raw=written({
    instances:[{path:'p',kind:'module'},component('p/A'),component('p/K1'),component('p/C')],
    ports:[port('p/A','1','p/net:n1'),port('p/K1','a','p/net:n1'),port('p/K1','b','p/net:n2'),port('p/C','1','p/net:n2')],
    nets:[...['n1','n2'].map(name=>({id:`p/net:${name}`,owner:'p',domain:'electrical',name})),
      {id:'p/K1/net:a',owner:'p/K1',domain:'electrical',name:'a',ports:['p/K1:a','p/K1:b']}],
    // A conductor with ferrules crimped on is still one conductor: the
    // ferrules are terminations of its ends, with no port or net of their own.
    connections:[connection('W1','p/net:n1','p/A:1','p/K1:a',{designator:'W1',attributes:{colour:'RD'}}),
      connection('W2','p/net:n2','p/K1:b','p/C:1',{designator:'W2',attributes:{colour:'BU'},
        aspects:{terminations:{a:{form:'ferrule',parts:[ferrule]},b:{form:'ferrule',parts:[ferrule]}}}})]});
  const idx=PF.index(raw);
  const view=PF.project(idx,'p'), boxes=view.boxes.map(box=>box.id);
  assert.deepEqual(boxes,['p/A','p/K1','p/C'],'a terminal is a place, and a conductor is no box');
  const lead=view.edges.find(edge=>edge.connections.includes('p/connection:W2'));
  assert.deepEqual([lead.label,lead.nets],['W2',['p/net:n2']],'one line, between its two ends, labelled with its designator');
  assert(!view.boxes.some(box=>box.junction),'with no stop at a ferrule');
  assert.equal(PF.edgeColour(idx,lead).colours.length,1,'whose colour it is drawn in');
  assert.equal(view.edges.length,2,'and no net is drawn where a conductor builds it');
});

test('a part is written beside its symbol by the values its type names, else by its part number',()=>{
  const idx=PF.index(written({root:'b',types:{'pf.Resistor':{shown:['value','tolerance']},'pf.Capacitor':{shown:['value','voltage']},'x.Chip':{}},
    instances:[{path:'b',kind:'module',aspects:{assembly:{kind:'board'}}},
      {path:'b/R1',parent:'b',kind:'component',type:'pf.Resistor',attributes:{value:{value:14.7,unit:'kΩ'},tolerance:{value:1,unit:'%'}}},
      {path:'b/C1',parent:'b',kind:'component',type:'pf.Capacitor',attributes:{value:{value:100,unit:'nF'}}},
      {path:'b/U1',parent:'b',kind:'component',type:'x.Chip',aspects:{part:{mpn:'THVD1450DR'}},attributes:{}}],
    ports:[],nets:[]}));
  const value=path=>PF.valueOf(idx,idx.instances.get(path));
  assert.equal(value('b/R1'),'14.7 kΩ 1%','a percentage takes no space');
  assert.equal(value('b/C1'),'100 nF','a value not stated is left out');
  assert.equal(value('b/U1'),'THVD1450DR');
});

test('on a board every net is its copper, inside the board and in a module on it, and nowhere else',()=>{
  const idx=PF.index(written({root:'p',instances:[{path:'p',kind:'module'},
      {path:'p/B',parent:'p',kind:'module',aspects:{assembly:{kind:'board'}}},
      {path:'p/B/M',parent:'p/B',kind:'module'}],
    ports:[],nets:[{id:'p/B/net:n',owner:'p/B',domain:'electrical',name:'n'},{id:'p/net:io',owner:'p',domain:'electrical',name:'io'}]}));
  const edge={nets:['p/B/net:n'],connections:[]};
  assert.equal(PF.edgeColour(idx,edge,'p/B').copper,true);
  assert.equal(PF.edgeColour(idx,edge,'p/B/M').copper,true,'a module on the board');
  assert.equal(PF.edgeColour(idx,{nets:['p/net:io'],connections:[]},'p/B').copper,true,'its io, which the assembly around it owns');
  assert.equal(PF.edgeColour(idx,{nets:['p/net:io'],connections:[]},'p').logical,true,'outside the board nothing builds it');
  assert.equal(PF.edgeColour(idx,edge).logical,true,'no sheet, no board');
});

test('a symbol read from KiCad is drawable: its colour fills and its text, and nothing else',()=>{
  const ok={width:48,height:24,anchors:{'1':[0,12],'2':[48,12]},labels:false,
    draw:[{d:'M 0 12 L 48 12'},{d:'M 10 4 L 38 4 L 38 20 Z',fill:'#00ff00'}],
    text:[{text:'RE',at:[24,12],size:12,align:'start',valign:'middle',angle:90,kind:'name',bars:[[0,2]]}]};
  const drawn=def=>PF.presented({},{aspects:{presentation:{symbol:{default:{name:'kicad.X',definition:def}}}}}).symbols[0];
  assert.equal(drawn(ok)?.id,'kicad.X');
  assert.equal(drawn({...ok,draw:[{d:'M 0 0',fill:'url(#x)'}]}),null,'a fill is a colour, never a reference');
  assert.equal(drawn({...ok,draw:[{d:'M 0 0',fill:'#FF0000'}]}),null,'a colour is written #rrggbb');
  assert.equal(drawn({...ok,text:[{...ok.text[0],text:''}]}),null,'a word has its text');
  assert.equal(drawn({...ok,text:'RE'}),null,'text is a list of words');
});

test('a generic part\'s quantities read as they are written, and one value is one row',()=>{
  const part={kind:'resistor',package:'0603',value:{value:14.7,unit:'kΩ'},tolerance:{value:1,unit:'%'}};
  assert.deepEqual(PFBom.fields(part),[['kind','resistor'],['package','0603'],['tolerance','1 %'],['value','14.7 kΩ']]);
  const idx=PF.index(written({root:'b',instances:[{path:'b',kind:'module',aspects:{assembly:{kind:'board'}}},
    {path:'b/R1',parent:'b',kind:'component',aspects:{part},attributes:{}},
    {path:'b/R2',parent:'b',kind:'component',aspects:{part:{...part,value:{value:14.7,unit:'kΩ'}}},attributes:{}}],
    ports:[],nets:[]}));
  const data=PFBom.report(idx,null,'b');
  assert.equal(data.rows.length,1,'two parts of one value are one row');
  assert.equal(data.rows[0].current.quantity,2);
});

test('mounting hardware is billed where its layout places it, and a ferrule says where it ends up',()=>{
  const rail={kind:'din-rail',mpn:'0801733'}, bracket={kind:'end-bracket',mpn:'3022218'}, ferrule={kind:'ferrule',spec:'0.5 mm2'};
  const idx=PF.index(written({
    instances:[{path:'p',kind:'module',aspects:{assembly:{kind:'cabinet'}}},
      {path:'p/X1',parent:'p',kind:'component',aspects:{part:{kind:'block'}}}],
    ports:[{id:'p/X1:1',instance:'p/X1',name:'1',domain:'electrical',net:'p/net:n'}],
    nets:[{id:'p/net:n',owner:'p',domain:'electrical',name:'n'}],
    connections:[{id:'p/connection:W',owner:'p',net:'p/net:n',a:{port:'p/X1:1'},b:'free',by:'conductor',attributes:{}}],
    derived:{
      // Stated before the end was landed: no port named, and still one place it ends up.
      terminations:[{module:'p',form:'ferrule',ends:['p/connection:W#a'],parts:[ferrule],origin:'authored',assembly:'p'}],
      arrangements:[{assembly:'p',placed:{},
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
  assert.match(PFBom.csv(PFBom.report(idx,null,'p'),PFBom.ordered(PFBom.report(idx,null,'p'))).split('\r\n')[0],/"Mounted","Fitted"$/);
});

test('each domain names its things from the one table, and a domain it does not name says port and net',()=>{
  assert.deepEqual(PF.words('electrical'),{name:'Electrical',port:'pin',net:'net',built:'conductor'});
  assert.deepEqual(PF.words('fluidic'),{name:'Fluidic',port:'port',net:'line',built:'pipe'});
  // A third domain is one more row of the table; until it has one, it says
  // the general words.
  assert.deepEqual(PF.words('thermal'),{name:'Thermal',port:'port',net:'net',built:null});
  assert.equal(PF.words('__proto__').port,'port','no inherited property is a word');
});

test('a board is read by geometry: the copper nearest the side being read, else the part',()=>{
  const PFBoard=PFBoardModule;
  const model=PFBoard.prepare(BOARD);
  const front={shown:PFBoard.defaults(BOARD),side:'front'};
  // The inner plane waits to be asked for; the outer copper, the parts'
  // drawing, their names and the ratsnest are shown.
  assert.deepEqual([...front.shown].sort(),['B.Cu','F.Cu','fabrication','names','ratsnest']);
  // A pad is the port it is and the node its port is on.
  let found=PFBoard.hit(model,[9.2,10],front);
  assert.equal(found.kind,'pad');
  assert.equal(found.port,'b/S/R1:1');
  assert.equal(found.node,'node:b/net:A');
  assert.equal(found.instance,'b/S/R1');
  // A thin track is pointed at within the tolerance, by the node its net is.
  assert.equal(PFBoard.hit(model,[15.4,10.2],front),null,'0.25 mm wide is missed from half a millimetre off');
  found=PFBoard.hit(model,[15.4,10.2],{...front,tolerance:.5});
  assert.deepEqual([found.kind,found.layer,found.node],['track','F.Cu','node:b/net:B']);
  assert.equal(PFBoard.hit(model,[25,15],front).kind,'via');
  // The back's copper, read from the back.
  found=PFBoard.hit(model,[27,17.5],{...front,side:'back',tolerance:.2});
  assert.deepEqual([found.kind,found.layer],['track','B.Cu']);
  // A plane is copper only where it is shown; under a pad, the pad is what
  // is pointed at.
  assert.equal(PFBoard.hit(model,[5,25],front),null);
  const planes={...front,shown:new Set([...front.shown,'In1.Cu'])};
  assert.deepEqual(PFBoard.hit(model,[5,25],planes).node,'node:b/net:GND');
  assert.equal(PFBoard.hit(model,[9.2,10],planes).kind,'pad');
  // Inside a part's box and on no copper, the part.
  found=PFBoard.hit(model,[10,10.4],front);
  assert.deepEqual([found.kind,found.instance],['part','b/S/R1']);
  // A part is named by its path below the board, never by KiCad's reference.
  assert.deepEqual(model.parts.map(part=>part.name),['S/R1','D1','C1',null]);
  // Hiding a layer hides its copper from the pointer too.
  assert.equal(PFBoard.hit(model,[25,15],{...front,shown:new Set(['names'])}),null);
});

test('a board marks what is selected, turns over, and keeps its text upright',()=>{
  const PFBoard=PFBoardModule;
  // Selecting a module marks every part in it, a part marks itself, and
  // the board itself marks none: it is the sheet being read.
  assert.deepEqual([...PFBoard.selectedParts(BOARD,{kind:'instances',id:'b/S'})],[0]);
  assert.deepEqual([...PFBoard.selectedParts(BOARD,{kind:'instances',id:'b/D1'})],[1]);
  assert.deepEqual([...PFBoard.selectedParts(BOARD,{kind:'instances',id:'b'})],[]);
  const ports={ports:new Map([['b/C1:2',{instance:'b/C1'}]])};
  assert.deepEqual([...PFBoard.selectedParts(BOARD,{kind:'ports',id:'b/C1:2'},ports)],[2]);
  // Copper is drawn from the far side in: from the back, the front is far.
  assert.deepEqual(PFBoard.stack(BOARD,'front'),['B.Cu','In2.Cu','In1.Cu','F.Cu']);
  assert.deepEqual(PFBoard.stack(BOARD,'back'),['F.Cu','In1.Cu','In2.Cu','B.Cu']);
  assert.deepEqual(PFBoard.copperRole(BOARD,'In2.Cu'),{role:'inner',inner:1});
  // Text turned past a quarter is turned half round, its alignment swapped.
  const text=BOARD.footprints[0].graphics[1];
  assert.deepEqual(PFBoard.readable(text),{...text,rotation:360,horizontal:'right'});
  assert.equal(PFBoard.readable({...text,rotation:90}).rotation,90);
  // Mirrored text is upright as it is read, from the back.
  assert.equal(PFBoard.readable({...text,rotation:270,mirror:true}).rotation,270);
  // An arc is followed through its middle point, either way round.
  const arc=PFBoard.arcPoints({start:[1,0],mid:[0,1],end:[-1,0],centre:[0,0],radius:1});
  assert.ok(arc.some(([x,y])=>Math.abs(x)<1e-9&&Math.abs(y-1)<1e-9),'through the mid point');
  assert.ok(PFBoard.arcPoints({start:[1,0],mid:[0,-1],end:[-1,0],centre:[0,0],radius:1}).every(([,y])=>y<=1e-9));
  // What is under the pointer, in words: the node first.
  const said=PFBoard.describe(PFBoard.hit(PFBoard.prepare(BOARD),[9.2,10],{shown:PFBoard.defaults(BOARD)}),
    {netLabel:net=>`net ${net}`,nodeNet:node=>node.replace('node:',''),portName:port=>port.split(':')[1]});
  assert.deepEqual(said,{title:'net b/net:A',lines:['S/R1 · 1','F.Cu']});
});

test('a followed node is the node of a net the shell highlights, and a node is followed by its own net',()=>{
  const idx=PF.index(written({instances:[{path:'p',kind:'module'}],
    nets:[{id:'p/net:A',name:'A',owner:'p',ports:[]},{id:'p/S/net:a',name:'a',owner:'p/S',ports:[]}],
    derived:{nodes:[{id:'node:p/net:A',domain:'electrical',nets:['p/S/net:a','p/net:A'],ports:[]}]}}));
  assert.deepEqual([...PF.followedNodes(idx,{nets:new Set(['p/S/net:a'])})],['node:p/net:A']);
  assert.equal(PF.netOfNode(idx,'node:p/net:A'),'p/net:A','its own net, not merely its first');
  assert.equal(PF.netOfNode(idx,'node:p/net:missing'),null);
  assert.deepEqual([...idx.boards.keys()],[]);
});

test('the 3D camera fits the scene, looks down from the top and turns the board over for the bottom',()=>{
  const PFScene=PFSceneModule;
  const bounds=[[0,-30,-1.6],[40,0,5]];
  const near=(a,b)=>a.every((value,i)=>Math.abs(value-b[i])<1e-9);
  // From the top, the camera is over the board, the board's top edge up
  // the screen, as the Layout draws it from the front.
  const top=PFScene.fitCamera(bounds,1.5,PFScene.PRESETS.top), seen=PFScene.camera(top);
  assert.ok(near(PFScene.camera(top).forward,[0,0,-1]));
  assert.ok(near(seen.up,[0,1,0]));
  assert.ok(near(seen.right,[1,0,0]));
  // From the bottom it is turned over about the up-down axis: right is
  // left, as the Layout draws the back.
  const bottom=PFScene.camera(PFScene.fitCamera(bounds,1.5,PFScene.PRESETS.bottom));
  assert.ok(near(bottom.forward,[0,0,1]));
  assert.ok(near(bottom.up,[0,1,0]));
  assert.ok(near(bottom.right,[-1,0,0]));
  // The middle of the scene is in the middle of the screen, inside the view.
  const matrix=PFScene.viewProjection(top,1.5,25);
  const middle=PFScene.transformPoint(matrix,top.target);
  assert.ok(Math.abs(middle[0])<1e-9&&Math.abs(middle[1])<1e-9);
  for (const corner of [[0,-30,0],[40,0,0]]) {
    const [x,y,z]=PFScene.transformPoint(matrix,corner);
    assert.ok(Math.abs(x)<=1&&Math.abs(y)<=1&&z>-1&&z<1,'every corner is in view');
  }
  // Zooming about a point keeps that point where it is.
  const zoomed=PFScene.zoom(top,.5,.4,-.2,1.5);
  const at=PFScene.transformPoint(matrix,PFScene.transformPoint(invertOf(matrix),[.4,-.2,middle[2]]));
  assert.ok(Math.abs(at[0]-.4)<1e-6);
  const before=PFScene.transformPoint(invertOf(PFScene.viewProjection(top,1.5,25)),[.4,-.2,middle[2]]);
  const after=PFScene.transformPoint(PFScene.viewProjection(zoomed,1.5,25),before);
  assert.ok(Math.abs(after[0]-.4)<1e-6&&Math.abs(after[1]+.2)<1e-6,'the point under the pointer stays under it');
  // A turn never passes over the top.
  assert.equal(PFScene.orbit(top,0,1000).pitch,Math.PI/2);
});

test('a model is dimensioned along each direction it is seen across, off its outline, in mm',()=>{
  const PFScene=PFSceneModule;
  // A scope, 92 wide, 142 deep and 18.8 tall, seen from the front, above
  // and to the side, as the view first stands.
  const bounds=[[0,0,0],[92,142,18.8]], width=360, height=300;
  const view=PFScene.fitCamera(bounds,width/height);
  const matrix=PFScene.viewProjection(view,width/height,Math.hypot(92,142,18.8)/2);
  const dims=PFScene.measure({bounds,matrix,width,height});
  assert.deepEqual(dims.map(one=>[one.axis,one.text]),[[0,'92 mm'],[1,'142 mm'],[2,'18.8 mm']]);
  for (const one of dims) {
    // Text reads from the left or from below, never upside down.
    assert(one.angle>-90&&one.angle<=90,`${one.text} at ${one.angle}`);
    // Each line stands off the box, its witness lines reaching it.
    assert.equal(one.witness.length,2);
    assert(Math.hypot(one.to[0]-one.from[0],one.to[1]-one.from[1])>=12);
  }
  // Seen end on, from straight above, the height has no length to read.
  const top=PFScene.fitCamera(bounds,width/height,PFScene.PRESETS.top);
  const above=PFScene.measure({bounds,matrix:PFScene.viewProjection(top,width/height,90),width,height});
  assert.deepEqual(above.map(one=>one.text),['92 mm','142 mm']);
  // A short length keeps two decimals.
  const small=[[0,0,0],[9,9,1.55]];
  const close=PFScene.viewProjection(PFScene.fitCamera(small,width/height),width/height,6.5);
  assert.equal(PFScene.measure({bounds:small,matrix:close,width,height}).at(-1)?.text,'1.55 mm');
});

test('the 3D scene decodes what the build writes, picks by colour, and lights the trace',()=>{
  const PFScene=PFSceneModule;
  const floats=Buffer.from(new Float32Array([1.5,-2,3]).buffer).toString('base64');
  assert.deepEqual([...PFScene.decode(floats,Float32Array)],[1.5,-2,3]);
  assert.deepEqual([...PFScene.decode(Buffer.from(new Uint32Array([7,70000]).buffer).toString('base64'),Uint32Array)],[7,70000]);
  for (const id of [1,255,256,70000]) {
    const [r,g,b]=PFScene.idColour(id).map(value=>Math.round(value*255));
    assert.equal(PFScene.idOf(r,g,b),id);
  }
  const scene={items:[{kind:'body'},{kind:'copper',node:'node:A'},{kind:'copper',node:'node:B'},
    {kind:'part',instance:'b/S/R1'},{kind:'part',instance:'b/D1'}]};
  // At rest nothing steps back, and the selected part is marked; selecting
  // a module marks every part in it.
  let looks=PFScene.looks(scene,{selected:'b/S',within:PF.within});
  assert.deepEqual(looks.map(one=>[one.lit,one.marked,one.back]),
    [[false,false,0],[false,false,0],[false,false,0],[false,true,0],[false,false,0]]);
  // Following a node lights its copper and steps the rest back.
  looks=PFScene.looks(scene,{followed:new Set(['node:A']),selected:'b/D1',within:PF.within});
  assert.deepEqual(looks.map(one=>one.lit),[false,true,false,false,false]);
  assert.equal(looks[1].back,0);
  assert.ok(looks[2].back>looks[4].back&&looks[4].back>0,'the selected part steps back less');
  // A cube's line drawing is its twelve edges, whatever its faces' diagonals.
  const corner=i=>[i&1,(i>>1)&1,(i>>2)&1];
  const faces=[[0,1,3,2],[4,6,7,5],[0,4,5,1],[2,3,7,6],[0,2,6,4],[1,5,7,3]];
  const positions=[],indices=[];
  for (const face of faces) {
    const base=positions.length/3;
    for (const i of face) positions.push(...corner(i));
    indices.push(base,base+1,base+2,base,base+2,base+3);
  }
  assert.equal(PFScene.featureEdges(new Float32Array(positions),new Uint32Array(indices)).length/6,12);
});

// Signals as the build derives them: what a pin or a connection carries,
// which signals have a field on a node, everything a signal is carried on,
// and the channels of a part or of everything in a module.
test('a pin carries one signal, its node counts the others, and a signal is everything that carries it',()=>{
  const port=(instance,name,net)=>({id:`p/${instance}:${name}`,instance:`p/${instance}`,name,net,domain:'electrical'});
  const built=written({
    instances:[{path:'p/V1',kind:'component'},{path:'p/V2',kind:'component'},{path:'p/X',kind:'component'},
      {path:'p/M',kind:'module'},{path:'p/M/K',parent:'p/M',kind:'component'}],
    ports:[port('V1','out','p/net:V1.out'),port('V1','ret','p/net:V1.ret'),port('V2','out','p/net:V2.out'),
      port('V2','ret','p/net:V2.ret'),port('X','1','p/net:V1.ret'),port('X','2','p/net:V2.ret'),port('X','3','p/net:V1.out'),
      port('M/K','1','p/net:V1.out')],
    nets:['V1.out','V1.ret','V2.out','V2.ret'].map(name=>({id:`p/net:${name}`,owner:'p',name,domain:'electrical'})),
    connections:[{id:'p/connection:W1',owner:'p',by:'conductor',net:'p/net:V1.ret',a:{port:'p/V1:ret'},b:{port:'p/X:1'}},
      {id:'p/connection:W2',owner:'p',by:'conductor',net:'p/net:V2.ret',a:{port:'p/V2:ret'},b:{port:'p/X:2'}}],
    derived:{
      // One rail: both returns meet on it, through X.
      nodes:[{id:'node:out1',nets:['p/net:V1.out'],ports:[]},{id:'node:out2',nets:['p/net:V2.out'],ports:[]},
        {id:'node:rail',nets:['p/net:V1.ret','p/net:V2.ret'],ports:[]}],
      signals:[{id:'p/V1#coil',name:'V1',instance:'p/V1',parameter:'coil',interface:'Coil',
        fields:[{field:'out',port:'p/V1:out',node:'node:out1'},{field:'ret',port:'p/V1:ret',node:'node:rail'}],channel:'p/M/K#ch1'},
        {id:'p/V2#coil',name:'V2',instance:'p/V2',parameter:'coil',interface:'Coil',
        fields:[{field:'out',port:'p/V2:out',node:'node:out2'},{field:'ret',port:'p/V2:ret',node:'node:rail'}]}],
      channels:[{id:'p/M/K#ch1',instance:'p/M/K',name:'ch1',interface:'Coil',fields:[{field:'out',port:'p/M/K:1',node:'node:out1'}],signal:'p/V1#coil'},
        {id:'p/X#ch1',instance:'p/X',name:'ch1',interface:'Coil',fields:[{field:'out',port:'p/X:3',node:'node:out1'}]}],
      carried:{'p/V1:out':{signal:'p/V1#coil',field:'out'},'p/V1:ret':{signal:'p/V1#coil',field:'ret'},
        'p/X:1':{signal:'p/V1#coil',field:'ret'},'p/connection:W1':{signal:'p/V1#coil',field:'ret'},
        'p/X:3':{signal:'p/V1#coil',field:'out'},'p/M/K:1':{signal:'p/V1#coil',field:'out'},
        'p/V2:ret':{signal:'p/V2#coil',field:'ret'}}}});
  const index=PF.index(built);
  // What a pin carries, with its signal's record; nothing where it carries nothing.
  const one=PF.carriedBy(index,'p/X:1');
  assert.deepEqual([one.signal.name,one.field],['V1','ret']);
  assert.equal(PF.carriedBy(index,'p/X:2'),null);
  assert.equal(PF.carriedBy(index,'p/connection:W1').signal.id,'p/V1#coil');
  // The rail has both returns, each with the field it has there.
  assert.deepEqual(PF.signalsOnNode(index,'p/net:V2.ret').map(({signal,field})=>[signal.name,field]),[['V1','ret'],['V2','ret']]);
  assert.deepEqual(PF.signalsOnNode(index,'p/net:V1.out').map(({signal})=>signal.name),['V1']);
  // V1 is its pins and its wire; of the nets, the one whose every port
  // carries it, and not the rail's other net.
  const members=PF.signalMembers(index,'p/V1#coil');
  assert.deepEqual([...members.ports].sort(),['p/M/K:1','p/V1:out','p/V1:ret','p/X:1','p/X:3']);
  assert.deepEqual([...members.connections],['p/connection:W1']);
  assert.deepEqual([...members.nets].sort(),['p/net:V1.out','p/net:V1.ret']);
  // V2's return reaches X.2, which carries nothing: its pin is V2's, and
  // the net it shares with X.2 is not.
  assert.deepEqual([...PF.signalMembers(index,'p/V2#coil').ports],['p/V2:ret']);
  assert.deepEqual([...PF.signalMembers(index,'p/V2#coil').nets],[]);
  // A part's channels are its own; a module's, everything's inside it.
  assert.deepEqual(PF.channelsIn(index,'p/X').map(one=>one.id),['p/X#ch1']);
  assert.deepEqual(PF.channelsIn(index,'p/M').map(one=>one.id),['p/M/K#ch1']);
  assert.deepEqual(PF.channelsIn(index,'p').map(one=>one.id),['p/M/K#ch1','p/X#ch1']);
  // A mate puts two ports face to face, both ways.
  const mated=PF.index(written({derived:{mates:[{id:'mate:a+b',connectors:['p/A','p/B'],nets:[],faces:[],pairs:[['p/A:1','p/B:1']]}]}}));
  assert.equal(mated.matedTo.get('p/A:1'),'p/B:1');
  assert.equal(mated.matedTo.get('p/B:1'),'p/A:1');
  // A build without signals has none, and nothing carries anything.
  assert.equal(PF.carriedBy(idx,'anything'),null);
  assert.deepEqual(PF.channelsIn(idx,design.root),[]);
});

// A rack as pf-cabinet writes one: 10 U, a panel at U5 on the front with a
// rail and a part, a shelf at U2 with a stack of two, a device on the rear
// posts at U8, and a plate on the left side, its top 20 mm over the units.
test('a rack is one sheet: its elevations, sides and door side by side, each plate moved whole',()=>{
  const U=44.45, H=10*U;
  const rack={assembly:'p/R',units:10,depth:400,unplaced:['p/R/X9'],
    elevation:[
      {id:'front-U2',side:'front',at:2,units:1,part:{kind:'rack-shelf'},holes:[]},
      {id:'front-U5',side:'front',at:5,units:3,part:{kind:'rack-din-panel',designation:'DIN panel'},holes:[]},
      {id:'rear-U8',side:'rear',at:8,units:1,instance:'p/R/Q1',part:{kind:'pdu',width:{value:482.6,unit:'mm'},height:{value:43.66,unit:'mm'}},holes:[]}],
    plates:{
      'front-U5':{frame:{origin:[0,7*U,0],right:[1,0,0],down:[0,-1,0],out:[0,0,-1]},
        arrangement:{panel:{width:450,height:132.56},rails:{'front-U5/R1':{at:[25,80],length:400,profile:35,holds:['p/R/X1']}},
          ducts:{},items:[],placed:{'p/R/X1':{at:[40,80],width:5,height:50,rail:'front-U5/R1'}},
          estimates:[{conductor:'p/R/connection:W1',from:'p/R/X1',to:'p/R/X2',length:10,route:[[40,80],[40,20]],ducts:[]}]}},
      left:{frame:{origin:[0,H+20,600],right:[0,0,-1],down:[0,-1,0],out:[-1,0,0]},
        arrangement:{panel:{width:600,height:H+40},rails:{'left/R1':{at:[30,50],length:540,profile:35,holds:[]}},ducts:{},items:[],placed:{}}}},
    shelves:{'front-U2':{width:440,clear:100,stacks:[{left:0,parts:[
      {path:'p/R/M1',bottom:0,size:[140,20,90],at:[75,U+10,45]},{path:'p/R/M2',bottom:20,size:[140,20,90],at:[75,U+30,45]}]}]}},
    estimates:[]};
  const sheet=PF.rackSheet(rack);
  // Millimetres, to a thousandth.
  const near=(a,b,what)=>assert.deepEqual(JSON.parse(JSON.stringify(a,(k,v)=>typeof v==='number'?Math.round(v*1000)/1000:v)),
    JSON.parse(JSON.stringify(b,(k,v)=>typeof v==='number'?Math.round(v*1000)/1000:v)),what);
  assert.equal(sheet.rack,true);
  // The front, then the rear seen from the rear, then the left side.
  assert.deepEqual(sheet.sheets.map(one=>[one.id,one.x,one.units ?? null]),[['front',0,10],['rear',710,10],['left',1420,null]]);
  assert.equal(sheet.sheets[2].y,-20,'a side is centred on the units as the build centred it');
  // A plate keeps its own coordinates, moved to its top left corner: U5's
  // top is the top of U7, 3 U below the top of the rack.
  near(sheet.rails['front-U5/R1'].at,[25,3*U+80]);
  near(sheet.placed['p/R/X1'].at,[40,3*U+80]);
  near(sheet.estimates[0].route,[[40,3*U+80],[40,3*U+20]]);
  assert.deepEqual(sheet.rails['left/R1'].at,[1450,30]);
  // Each unit across its ears, labelled by its units; the rear's is
  // mirrored into the rear view, and the component it is stands in it.
  const unit=id=>sheet.units.find(one=>one.id===id);
  assert.equal(unit('front-U5').label,'U5–U7');
  near(unit('front-U5').at,[225,H-5.5*U]);
  assert.equal(unit('rear-U8').label,'U8');
  near(sheet.placed['p/R/Q1'],{at:[710+225,H-7.5*U],width:482.6,height:43.66});
  // What stands on a shelf, seen from the front, stacked from the bottom.
  near(sheet.placed['p/R/M2'],{at:[75,H-U-30],width:140,height:20});
  assert.deepEqual(sheet.unplaced,['p/R/X9']);
  // An index draws it as an arrangement.
  const one=PF.index(written({root:'p',instances:[{path:'p',kind:'module'},
    {path:'p/R',parent:'p',kind:'module',aspects:{assembly:{kind:'rack'}}}],derived:{racks:[rack]}}));
  assert.equal(one.arrangements.get('p/R').rack,true);
});

test('cross-section packing preserves size ratios, fits the bundle and has no overlaps',()=>{
  for (const sizes of [[1],[1,1],[3,3,1,1,1],Array.from({length:80},(_,i)=>1+(i%6)/2)]) {
    const discs=pack(sizes,x=>x);
    assert.deepEqual(discs,pack(sizes,x=>x));
    for (const [i,a] of discs.entries()) {
      assert(Math.hypot(a.x,a.y)+a.r<=1+1e-8);
      for (const b of discs.slice(i+1)) {
        assert(Math.hypot(a.x-b.x,a.y-b.y)>=a.r+b.r-1e-8);
        assert(Math.abs(a.r/b.r-a.item/b.item)<1e-8);
      }
    }
  }
});

test('a channel on another sheet follows the interface while a common supply stays at the edge',()=>{
  const design=written({
    instances:[
      {path:'p',kind:'module'},
      {path:'p/infrastructure',parent:'p',kind:'module'},
      {path:'p/infrastructure/K',parent:'p/infrastructure',kind:'component'},
      {path:'p/unrelated',parent:'p',kind:'component'},
      {path:'p/sense',parent:'p',kind:'module',io:{signal:'read',supply:'power'}},
      {path:'p/sense/X',parent:'p/sense',kind:'component'},
    ],
    nets:['read','other','power'].map(id=>({id,owner:'p',domain:'electrical',name:id,...(id==='power'?{class:'dc24v'}:{})})),
    ports:[['infrastructure/K','1','read'],['infrastructure/K','2','other'],['unrelated','L','power'],['sense/X','A','read'],['sense/X','B','power']].map(
      ([path,name,net])=>({id:'p/'+path+':'+name,instance:'p/'+path,name,net,domain:'electrical'})),
    derived:{channels:[{id:'p/infrastructure/K#input',instance:'p/infrastructure/K',name:'input',fields:[{port:'p/infrastructure/K:1'}]}]},
  });
  const project=()=>PF.projectSchematic(PF.index(design),'p/sense','electrical');
  const sheet=project();
  assert.deepEqual(sheet.boxes.map(b=>b.id).sort(),['@boundary:supply','p/infrastructure/K','p/sense/X']);
  assert.deepEqual(sheet.boxes.find(b=>b.shared).sockets.flatMap(s=>s.ports),['p/infrastructure/K:1']);
  for (const [input,pin] of [['1','3'],['2','4']]) {
    const id='p/infrastructure/K:'+pin;
    design.ports.push({id,instance:'p/infrastructure/K',name:pin,net:'power',domain:'electrical'});
    design.derived.channels.push({id:'p/infrastructure/K#ch'+input,instance:'p/infrastructure/K',name:'ch'+input,
      fields:[{port:'p/infrastructure/K:'+input},{port:id}]});
  }
  const supplied=project();
  assert.deepEqual(supplied.boxes.find(b=>b.shared).sockets.flatMap(s=>s.ports).sort(),['p/infrastructure/K:1','p/infrastructure/K:3']);
  assert(supplied.boxes.some(b=>b.id==='@boundary:supply'));
  // Giving the infrastructure its own product boundary stops the projection
  // at that product, even though its channel still exists in the index.
  design.instances[1].aspects={'pf.product':true};
  design.instances[1].io={reading:'read'};
  assert.deepEqual(project().boxes.map(b=>b.id).sort(),['@boundary:supply','p/infrastructure','p/sense/X']);
});
