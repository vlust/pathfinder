// Capture component drawings and all four destinations at every module scope.
// node viewer/visual-review.mjs out/stand-1 out/component-review
import {chromium} from 'playwright';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {createRequire} from 'node:module';
import {fileURLToPath} from 'node:url';
const root=fileURLToPath(new URL('../../',import.meta.url)).replace(/\/$/,'');
const PF=createRequire(import.meta.url)(root+'/pathfinder/viewer/model.js');
const input=process.argv[2]||'out/stand-1';
const output=process.argv[3]||'out/component-review';mkdirSync(root+'/'+output,{recursive:true});
const design=JSON.parse(readFileSync(root+'/'+input+'/design.json'));const idx=PF.index(design);
const browser=await chromium.launch({headless:true, ...(process.env.PF_BROWSER ? {executablePath:process.env.PF_BROWSER} : {})});
const page=await browser.newPage({viewport:{width:1600,height:1000}});
const errors=[];page.on('pageerror',e=>errors.push(e.message));
const ready=()=>page.waitForFunction(()=>document.getElementById('canvas').dataset.render||
  /failed/.test(document.getElementById('layout-status').textContent));
// The domains are two independent toggles rather than one selector, so a
// capture names the set it wants and presses whichever buttons disagree.
async function setDomains(active){
  for(const domain of PF.DOMAINS){
    const toggle=page.locator(`button[data-domain-choice="${domain}"]`);
    if(await toggle.getAttribute('aria-pressed')===String(active.includes(domain))) continue;
    await toggle.click(); await ready();
  }
}
const captures=[],sheets=[],views=[];
await page.goto('file://'+root+'/'+input+'/index.html');await ready();
const styles=await page.locator('style').allTextContents();
for(const module of design.instances.filter(i=>i.kind==='module')) {
  await page.locator('[data-view-choice="connectivity"]').click();await ready();
  await page.locator('#search').fill(module.path);
  await page.locator(`#results button[data-result-id="${module.path}"]`).click();await ready();
  await page.locator(`#instances button[data-open-instance="${module.path}"]`).click();await ready();
  await page.locator('#search').fill('');
  const present=PF.instanceDomains(idx,module.path);
  const masks=present.length>1?[PF.DOMAINS,['fluidic'],['electrical']]:[present.length?present:PF.DOMAINS];
  for(const mask of masks) {
    const label=mask.length===PF.DOMAINS.length?'both-domains':mask.join('+');
    await setDomains(mask);await ready();
    const status=await page.locator('#layout-status').textContent();
    if(status.includes('failed')) {errors.push(status);continue;}
    const capture=await page.evaluate(()=>{
      const canvas=document.getElementById('canvas');
      const cards=[...canvas.querySelectorAll('g[data-instance]')].map(g=>{
        const b=g.getBBox();const clone=g.cloneNode(true);clone.removeAttribute('transform');
        return {id:g.dataset.instance,symbol:g.dataset.symbol,width:b.width+24,height:b.height+24,
          svg:`<svg xmlns="http://www.w3.org/2000/svg" viewBox="${b.x-12} ${b.y-12} ${b.width+24} ${b.height+24}" width="${b.width+24}" height="${b.height+24}">${clone.outerHTML}</svg>`};
      });
      const clone=canvas.cloneNode(true);clone.removeAttribute('id');clone.removeAttribute('style');
      return {cards,sheet:clone.outerHTML};
    });
    captures.push(...capture.cards.map(c=>({...c,scope:module.path,label})));
    sheets.push({scope:module.path,label,svg:capture.sheet});
  }
  // Keep the actual shell around each destination, including unavailable/empty
  // Assembly states and report filters. A report is never captured as stale SVG.
  for (const view of ['connectivity','assembly','bom','validation']) {
    await page.locator(`[data-view-choice="${view}"]`).click();await ready();
    await setDomains(PF.DOMAINS);await ready();
    const status=await page.locator('#layout-status').textContent();
    if(status.includes('failed'))errors.push(`${module.path} ${view}: ${status}`);
    for(const theme of ['light','dark']) {
      await page.locator('#theme').selectOption(theme);
      const file=`${module.path.replaceAll('/','_')}-${view}-${theme}`;
      await page.locator('main').screenshot({path:`${root}/${output}/${file}.png`});
      views.push({scope:module.path,view,theme,file,domains:[...PF.DOMAINS],
        provider:await page.locator('#canvas').getAttribute('data-provider')});
    }
    await page.locator('#theme').selectOption('light');
  }
}
const esc=s=>s.replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('"','&quot;');
const css=styles.join('\n')+'\nbody{display:block;padding:16px;background:var(--paper)} .review{display:grid;grid-template-columns:repeat(3,1fr);gap:16px} .card{border:1px solid var(--line);padding:12px;overflow:hidden} .card p{font-size:11px;overflow-wrap:anywhere}.card svg{max-width:100%;height:auto}';
const gallery=await browser.newPage({viewport:{width:1300,height:1000}});
for(let i=0;i<captures.length;i+=12) {
 const cards=captures.slice(i,i+12);
 const html=`<!doctype html><html data-theme="light"><style>${css}</style><body><div class="review">${cards.map(c=>`<div class="card"><p>${esc(c.id)} · ${esc(c.label)}</p>${c.svg}</div>`).join('')}</div></body></html>`;
 const file=`${root}/${output}/gallery-${String(i/12).padStart(2,'0')}`;
 writeFileSync(file+'.html',html);await gallery.setContent(html);await gallery.screenshot({path:file+'.png',fullPage:true});
}
for(const sheet of sheets) {
 const file=`${root}/${output}/${sheet.scope.replaceAll('/','_')}-${sheet.label}`;
 writeFileSync(file+'.svg',sheet.svg.replace('>','><style>'+styles.join('\n')+'</style>'));
 await gallery.setContent(`<html data-theme="light"><style>${styles.join('\n')} body{display:block;padding:24px} svg{width:100%;height:auto}</style><body>${sheet.svg}</body></html>`);
 await gallery.screenshot({path:file+'.png',fullPage:true});
}
const links = sheets.map(sheet=>{const file=sheet.scope.replaceAll('/','_')+'-'+sheet.label;return `<li><a href="${esc(file)}.svg">${esc(sheet.scope)} · ${esc(sheet.label)}</a> · <a href="${esc(file)}.png">image</a></li>`;}).join('');
const viewLinks=views.map(item=>`<li><a href="${item.file}.png">${esc(item.scope)} · ${item.view} · ${item.theme}</a></li>`).join('');
const galleries=Array.from({length:Math.ceil(captures.length/12)},(_,i)=>`<li><a href="gallery-${String(i).padStart(2,'0')}.html">Components ${i*12+1}–${Math.min(captures.length,i*12+12)}</a></li>`).join('');
writeFileSync(`${root}/${output}/index.html`,`<!doctype html><html data-theme="light"><meta charset="utf-8"><title>Component visual review</title><style>${css} body{max-width:1100px;margin:auto} h1{margin:20px 0}</style><body><h1>Component visual review</h1><p>${design.instances.length} instances · ${sheets.length} drawings · ${captures.length} component presentations · ${errors.length} rendering errors</p><h2>Views at every scope</h2><ul>${viewLinks}</ul><h2>Component gallery</h2><ul>${galleries}</ul><h2>Complete drawings</h2><ul>${links}</ul></body></html>`);
writeFileSync(`${root}/${output}/inventory.json`,JSON.stringify({errors,views,sheets:sheets.map(({scope,label})=>({scope,label})),components:captures.map(({svg,...rest})=>rest)},null,2));
console.log(JSON.stringify({errors,views:views.length,sheets:sheets.length,components:captures.length,galleries:Math.ceil(captures.length/12),output}));
await browser.close();
if(errors.length)process.exitCode=1;
