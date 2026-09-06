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
  assert.equal(route.segments.length,8);
  assert.equal(route.ports.length,18);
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

test('projection folds cables and tubes into edges but retains collapsed assemblies and bundle sockets',()=>{
  const view=PF.project(idx,'plant');
  assert(view.boxes.some(b=>b.id==='plant/CAB-1'));
  assert(!view.boxes.some(b=>b.id==='plant/W101'));
  assert(!view.boxes.some(b=>b.id==='plant/L-001'));
  assert(view.edges.some(e=>e.label.includes('W101')&&e.segments.length===2&&e.bundle==='Rtd2Wire'));
  assert(view.edges.some(e=>e.domain==='fluidic'&&e.label==='L-001'));
  const cabinet=PF.project(idx,'plant/CAB-1');
  assert(cabinet.boxes.some(b=>b.boundary));
  assert(cabinet.boxes.some(b=>b.id==='plant/CAB-1/A_RTD'));
  assert(cabinet.edges.some(e=>e.segments.some(s=>s.includes('X1-rtd1_p'))));
  for(const e of view.edges) assert(view.sockets.has(e.a)&&view.sockets.has(e.b));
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
