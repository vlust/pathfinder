import {chromium} from 'playwright';
import {pathToFileURL} from 'node:url';
const url=pathToFileURL(process.argv[2]).href;
const out=process.argv[3];
const steps=JSON.parse(process.argv[4]||'[]');
const browser=await chromium.launch({headless:true});
const page=await browser.newPage({viewport:{width:1600,height:1000}});
const errors=[];page.on('pageerror',e=>errors.push(e.message));
page.on('console',m=>{if(m.type()==='error')errors.push('console: '+m.text());});
const ready=()=>page.waitForFunction(()=>document.getElementById('canvas').dataset.render);
// Domains are two independent toggles, so a step names the set it wants.
async function setDomains(active){
  for(const domain of ['electrical','fluidic']){
    const toggle=page.locator(`button[data-domain-choice="${domain}"]`);
    if(await toggle.getAttribute('aria-pressed')===String(active.includes(domain))) continue;
    await toggle.click(); await ready();
  }
}
await page.goto(url); await ready();
for(const step of steps){
  if(step.enter){ await page.locator(`#instances button[data-open-instance="${step.enter}"]`).click().catch(async()=>{
      await page.evaluate(()=>{}); });
    await page.waitForFunction(id=>document.getElementById('canvas').dataset.scope===id,step.enter); await ready(); }
  if(step.view){ await page.locator(`button[data-view-choice="${step.view}"]`).click();
    await page.waitForFunction(n=>document.getElementById('canvas').dataset.view===n,step.view); await ready(); }
  if(step.domains){ await setDomains(step.domains); }
  if(step.select){ await page.locator(`#instances button[data-instance="${step.select}"]`).click(); await ready(); }
  if(step.theme){ await page.selectOption('#theme',step.theme); }
}
if(process.env.FIT) await page.locator('#fit').click();
await page.waitForTimeout(200);
const target=process.env.SHOT;
if(target){
  const el=page.locator(target).first();
  await el.evaluate(node=>node.scrollIntoView({block:'center',inline:'center'}));
  await page.waitForTimeout(150);
  const box=await el.boundingBox();
  const pad=Number(process.env.PAD||60);
  await page.screenshot({path:out,clip:{x:Math.max(0,box.x-pad),y:Math.max(0,box.y-pad),width:box.width+2*pad,height:box.height+2*pad}});
} else await page.locator('#components').screenshot({path:out});
console.log('drawing:',await page.evaluate(()=>document.getElementById('canvas').dataset.scope),
  '| status:',await page.evaluate(()=>document.getElementById('layout-status').textContent));
console.log('symbols:',await page.locator('#canvas g[data-symbol]:not([data-symbol=""])').count());
if(errors.length) console.log('ERRORS',errors);
await browser.close();
