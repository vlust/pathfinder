import {after, before, test} from 'node:test';
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {browser, pf, setUp, tearDown, temp} from './browser.mjs';

before(setUp);
after(tearDown);

test('the explorer measures a placed model from its housing and filters missing drawings independently',async t=>{
  writeFileSync(join(temp,'pathfinder.json'),'{"libraries":{"parts":"."}}');
  writeFileSync(join(temp,'sample.stl'),`solid triangle
facet normal 0 0 1
outer loop
vertex -2 0 0
vertex 10 0 0
vertex 10 20 0
endloop
endfacet
endsolid triangle
`);
  writeFileSync(join(temp,'sample.star'),`load("@pf/components.star", "ComponentType", "Solid")
load("@pf/representations.star", "terminal_face")
load("@pf/generics.star", "RELAY")
face = terminal_face("test.contact", ["1"], (10, 20), label = "Front", at = {"1": (5, 10)}, radius = 1, source = "test")
Contact = ComponentType("acme.Contact", parent = RELAY, pins = ["1"], part = Part(manufacturer = "Acme", mpn = "C", width = mm(10), height = mm(20)), solid = Solid("sample.stl"), representations = [face])
Flat = ComponentType("acme.Flat", parent = RELAY, pins = ["1"], part = Part(manufacturer = "Acme", mpn = "F"), representations = [face])
Shell = ComponentType("acme.Shell", parent = RELAY, pins = ["1"], part = Part(manufacturer = "Acme", mpn = "S"), solid = Solid("sample.stl"))
Bare = ComponentType("acme.Bare", parent = RELAY, pins = ["1"], part = Part(manufacturer = "Acme", mpn = "B"))
`);
  const server=spawn(pf,['library','serve',temp,'--serve','127.0.0.1:0'],{env:{...process.env,TMPDIR:temp}});
  t.after(()=>server.kill());
  const url=await new Promise((resolve,reject)=>{
    let log='';
    server.stderr.on('data',data=>{
      log+=data;
      const match=log.match(/at (http:\/\/[^/]+\/)/);
      if (match) resolve(match[1]);
    });
    server.on('error',reject);
    server.on('exit',()=>reject(new Error(log)));
  });
  const page=await browser.newPage({viewport:{width:1360,height:840}});
  t.after(()=>page.close());
  page.setDefaultTimeout(5000);
  const catalogue=await (await page.request.get(url+'library.json')).json();
  assert.equal(catalogue.files[0]?.error,undefined);
  await page.emulateMedia({colorScheme:'light'});
  await page.goto(url+'#sample.star:Contact');
  await page.locator('#theme .theme-moon').waitFor();
  await page.emulateMedia({colorScheme:'dark'});
  await page.locator('#theme .theme-sun').waitFor();
  await page.getByLabel('Switch to light theme').click();
  await page.locator('#theme .theme-moon').waitFor();
  await page.getByRole('button',{name:'Layout',exact:true}).click();
  const pin=page.locator('.model-points .pin-region');
  await pin.hover();
  const coords=await page.locator('#measure').innerText();
  const [x,y]=coords.match(/[0-9.]+/g).map(Number);
  assert.ok(Math.abs(x-5)<0.05 && Math.abs(y-10)<0.05,coords);
  await page.locator('#layers').getByText('Model').click();
  assert.equal(await pin.isVisible(),false);
  assert.equal(await page.locator('.model-front').isVisible(),true);
  await page.locator('#layers').getByText('Face').click();
  assert.equal(await page.locator('.model-front').isVisible(),false);
  assert.equal(await page.locator('.pin-region:visible').count(),1);
  await page.locator('#zoom .fullscreen').click();
  await page.waitForFunction(()=>document.fullscreenElement?.id==='drawing-main');
  await page.locator('#fit').click();
  await page.getByLabel('Exit fullscreen').click();
  await page.waitForFunction(()=>!document.fullscreenElement);
  const source=page.getByRole('button',{name:'Source',exact:true});
  await source.click();
  await page.locator('#report .source-line').first().waitFor();
  await source.click();
  await page.locator('.model-front').waitFor();
  assert.equal(await page.locator('#availability option[value=projection]').getAttribute('label'),'Model front only (1)');
  await page.locator('#availability').selectOption('projection');
  assert.deepEqual(await page.locator('.type .name').allTextContents(),['Shell']);
  await page.locator('#availability').selectOption('model');
  assert.deepEqual(await page.locator('.type .name').allTextContents(),['Bare','Flat']);
  await page.locator('#availability').selectOption('layout');
  assert.deepEqual(await page.locator('.type .name').allTextContents(),['Bare']);
  // Missing drawings do not switch subsequent parts permanently to Source.
  await page.getByRole('button',{name:'Reset',exact:true}).click();
  await page.locator('.type').filter({hasText:'Bare'}).click();
  await page.locator('.pin-map').waitFor();
  await page.locator('.type').filter({hasText:'Contact'}).click();
  await page.locator('.model-front').waitFor();
  assert.match(await page.locator('#drawing-info').innerText(),/sample.stl/);
  assert.equal(await page.locator('#database,#state-counts').count(),0);
  await page.locator('#availability').selectOption('hasmodel');
  assert.deepEqual(await page.locator('.type .name').allTextContents(),['Contact','Shell']);
  await page.locator('#filter').fill('nothing-matches');
  await page.getByRole('button',{name:'Clear filters'}).click();
  assert.equal(await page.locator('.type[data-kind=component]').count(),4);
  await page.setViewportSize({width:830,height:760});
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth),830);
  // Multiple pictures of one entry survive the next catalogue generation.
  await page.getByRole('button',{name:'Pictures'}).click();
  assert.equal(new URL(page.url()).searchParams.get('view'),'pictures');
  const buffer=await page.screenshot();
  const image={name:'Terminal front.png',mimeType:'image/png',buffer};
  const upload={file:'sample.star',name:'Contact',filename:image.name,data:buffer.toString('base64')};
  assert.equal((await page.request.post(url+'pictures',{data:{...upload,name:'Unknown'}})).status(),404);
  assert.equal((await page.request.post(url+'pictures',{data:{...upload,filename:'../unsafe.png'}})).status(),400);
  assert.equal((await page.request.post(url+'pictures',{data:{...upload,data:'YWJj'}})).status(),415);
  assert.equal((await page.request.post(url+'pictures',{data:upload,headers:{Origin:'https://example.com'}})).status(),403);
  await page.locator('#picture-input').setInputFiles([image,image]);
  await page.locator('#canvas image').waitFor();
  await page.waitForFunction(()=>document.querySelector('#picture-choice').options.length===2);
  // Both previews appear before the background build publishes the catalogue.
  await t.waitFor(async()=>{
    const saved=await (await page.request.get(url+'library.json')).json();
    assert.equal(saved.pictures['sample.star:Contact']?.length,2);
  },{interval:200,timeout:30000});
  await page.reload();
  await page.locator('#canvas image').waitFor();
  assert.equal(await page.locator('#picture-choice option').count(),2);
  const original=await page.locator('#picture-original').getAttribute('href');
  assert.deepEqual(await (await page.request.get(url+original)).body(),buffer);
  await page.locator('#availability').selectOption('pictures');
  assert.deepEqual(await page.locator('.type .name').allTextContents(),['Contact']);
  await page.getByRole('button',{name:'Reset',exact:true}).click();
  await page.locator('.type').filter({hasText:'Bare'}).click();
  await page.getByText('No pictures attached').waitFor();
  assert.equal(await page.locator('#canvas image').count(),0);
});

test('numbered variants share drawings and can be found with the family folded',async t=>{
  writeFileSync(join(temp,'pathfinder.json'),'{"libraries":{"parts":"."}}');
  writeFileSync(join(temp,'series.star'),`load("@pf/components.star", "ComponentType")
load("@pf/representations.star", "terminal_face")
def ByNumber(name,mpn):
    """Select a socket."""
    return Component(name)
def catalogue_variants():
    face = terminal_face("test.socket", ["1"], (10, 20), label = "Front", at = {"1": (5, 10)}, radius = 1, source = "test")
    socket = ComponentType("acme.Socket", pins=["1"], representations=[face])
    return dict(factory="ByNumber", family="Sockets", profiles={"Small":socket(None,describe=True)},
        variants=[dict(id="acme.Socket_"+str(i),profile="Small",part={"mpn":"S/"+str(i),"kind":"connector"}) for i in range(25)])
`);
  const server=spawn(pf,['library','serve',temp,'--serve','127.0.0.1:0'],{env:{...process.env,TMPDIR:temp}});
  t.after(()=>server.kill());
  const url=await new Promise((resolve,reject)=>{
    let log='';
    server.stderr.on('data',data=>{
      log+=data;
      const match=log.match(/at (http:\/\/[^/]+\/)/);
      if (match) resolve(match[1]);
    });
    server.on('error',reject);
    server.on('exit',()=>reject(new Error(log)));
  });
  const page=await browser.newPage({viewport:{width:1360,height:840}});
  t.after(()=>page.close());
  page.setDefaultTimeout(5000);
  await page.goto(url+'#series.star:ByNumber');
  const group=page.locator('.variant-group').filter({hasText:'Sockets'});
  await group.waitFor();
  assert.equal(await group.getAttribute('aria-expanded'),'false');
  await group.click();
  assert.equal(await page.locator('.type[data-key^="series.star:Socket_"]').count(),25);
  await group.click();
  await page.locator('#filter').fill('S/17');
  await page.locator('.type[data-key="series.star:Socket_17"]').click();
  await page.getByRole('button',{name:'Layout',exact:true}).click();
  await page.locator('#canvas .pin-region').first().waitFor();
  await page.goto(url+'?q=Sockets#series.star:ByNumber');
  await group.waitFor();
  assert.equal(await page.locator('#filter').inputValue(),'Sockets');
  assert.equal(await group.getAttribute('aria-expanded'),'true');
  await page.locator('#filter').press('Enter');
  await page.waitForURL(/Socket_\d+$/);
});
