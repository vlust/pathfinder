// Capture component drawings and all four destinations at every module scope.
// node viewer/visual-review.mjs out/stand-1 out/component-review
import {chromium} from 'playwright';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
const root=fileURLToPath(new URL('../../',import.meta.url)).replace(/\/$/,'');
const PF=await import('./src/model.ts');
const input=process.argv[2]||'out/stand-1';
const output=process.argv[3]||'out/component-review';mkdirSync(root+'/'+output,{recursive:true});
const design=JSON.parse(readFileSync(root+'/'+input+'/design.json'));const idx=PF.index(design);
const browser=await chromium.launch({headless:true, ...(process.env.PF_BROWSER ? {executablePath:process.env.PF_BROWSER} : {})});
const page=await browser.newPage({viewport:{width:1600,height:1000}});
const errors=[];page.on('pageerror',e=>errors.push(e.message));
const ready=()=>page.waitForFunction(()=>document.getElementById('canvas').dataset.render);
// The schematic shows one domain; the switch is there where a scope has both.
async function setDomain(domain){
  const choice=page.locator(`button[data-domain-choice="${domain}"]`);
  if(await choice.isVisible() && await choice.getAttribute('aria-pressed')!=='true'){await choice.click();await ready();}
}
// Entering a module from the tree, with the branches above it opened first.
async function open(path){
  if(await page.locator('#browser').isHidden()) await page.locator('#scope-button').click();
  const parts=path.split('/');
  for(let n=2;n<parts.length;n++){
    const toggle=page.locator(`#instances button[data-toggle="${parts.slice(0,n).join('/')}"]`);
    if(await toggle.count() && await toggle.getAttribute('aria-expanded')==='false') await toggle.click();
  }
  await page.locator(`#instances button[data-instance="${path}"]`).click();
  await page.waitForFunction(path=>{const c=document.getElementById('canvas');return c.dataset.render&&c.dataset.scope===path;},path);
  await page.mouse.move(800,990);await page.keyboard.press("Escape");
}
const captures=[],sheets=[],views=[];
await page.goto('file://'+root+'/'+input+'/index.html');await ready();
const styles=await page.locator('style').allTextContents();
for(const module of design.instances.filter(i=>i.kind==='module')) {
  await page.locator('[data-view-choice="schematic"]').click();await ready();
  await open(module.path);
  const present=PF.instanceDomains(idx,module.path);
  for(const domain of present.length?present:['electrical']) {
    const label=domain;
    await setDomain(domain);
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
  // Keep the actual shell around each view this scope offers. A report is
  // never captured as stale SVG.
  for (const view of ['schematic','layout','bom','validation']) {
    const choice=page.locator(`[data-view-choice="${view}"]`);
    if(!await choice.count() || await choice.isDisabled()) continue;
    await page.locator(`[data-view-choice="${view}"]`).click();await ready();
    for(const theme of ['light','dark']) {
      // The theme is one button that switches to the other theme.
      if (await page.evaluate(()=>document.documentElement.dataset.theme)!==theme) await page.locator('#theme').click();
      const file=`${module.path.replaceAll('/','_')}-${view}-${theme}`;
      await page.locator('main').screenshot({path:`${root}/${output}/${file}.png`});
      views.push({scope:module.path,view,theme,file,
        provider:await page.locator('#canvas').getAttribute('data-provider')});
    }
    if (await page.evaluate(()=>document.documentElement.dataset.theme)!=='light') await page.locator('#theme').click();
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
