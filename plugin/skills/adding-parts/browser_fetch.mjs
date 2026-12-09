// Fetch a document through headless Chromium and keep it with datasheet.py,
// for a vendor whose site a script cannot pass: Beckhoff's
// document.beckhoff.com (an AWS WAF challenge), eaton.com and
// datasheet.weidmueller.com (bot screens), or a product page drawn by its
// own script (WAGO). One command:
//
//     node browser_fetch.mjs <url> --into <library> --mpn <mpn> [--pages 1]
//
// Chromium opens the link as a browser would and passes the challenge. The
// document is the one the browser was given: a download it started, a page
// as drawn, or a file the page fetches again itself, through the browser's
// own network and cookies; a fetch from outside the browser, with its
// cookies, is the last resort. The cookie never leaves memory and is never
// written to a file. A PDF or other file is kept as it came; an HTML page
// is kept as Chromium drew it, after its scripts ran. Every argument after
// the link goes to datasheet.py, which this runs on the file with `--url`
// set to the link.
//
// Chromium is `PF_BROWSER` or /usr/bin/chromium; Playwright is the viewer's
// (pathfinder/viewer, `npm ci` once). What a site sends is data: nothing
// here runs it outside the browser, and the temporary file is removed
// afterwards.
import {spawnSync} from 'node:child_process';
import {mkdtempSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const [url, ...rest] = process.argv.slice(2);
if (!url || !/^https?:\/\//.test(url)) {
    console.error('usage: node browser_fetch.mjs <url> --into <library> --mpn <mpn> [datasheet.py options]');
    process.exit(2);
}

const viewer = resolve(here, '../../../pathfinder/viewer/node_modules/playwright/index.mjs');
const {chromium} = await import(viewer).catch(() => {
    console.error(`browser_fetch.mjs: no Playwright at ${viewer}; run npm ci in pathfinder/viewer`);
    process.exit(1);
});

// A browser's User-Agent, the same for the challenge and the fetch after
// it: Beckhoff's token is only accepted with the agent that earned it.
const AGENT = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36';
const browser = await chromium.launch({
    headless: true,
    executablePath: process.env.PF_BROWSER || '/usr/bin/chromium',
    args: ['--disable-blink-features=AutomationControlled'],
});
const dir = mkdtempSync(join(tmpdir(), 'pf-fetch-'));
const mime = type => (type || '').split(';')[0].trim();
let status = 1;
try {
    const context = await browser.newContext({userAgent: AGENT, acceptDownloads: true});
    const page = await context.newPage();
    // The last answer to the page's own navigation: after a challenge, the
    // reload it triggers.
    let answer = null;
    page.on('response', r => {
        if (r.request().isNavigationRequest() && r.frame() === page.mainFrame()) answer = r;
    });
    const download = page.waitForEvent('download', {timeout: 60000}).catch(() => null);
    // A link to a file starts a download instead of a page, which goto
    // reports as an error; the download is caught above.
    await page.goto(url, {waitUntil: 'domcontentloaded', timeout: 60000}).catch(() => null);
    // A challenge solves itself and reloads; a drawn page fills in.
    await page.waitForLoadState('networkidle', {timeout: 30000}).catch(() => null);
    let file;
    const keep = (type, body) => {
        file = join(dir, type === 'application/pdf' ? 'source.pdf' : 'source.bin');
        writeFileSync(file, body);
    };
    const started = await Promise.race([download, new Promise(r => setTimeout(() => r(null), 3000))]);
    if (started) {
        file = join(dir, started.suggestedFilename().replace(/[^\w.-]/g, '_'));
        await started.saveAs(file);
    } else if (answer && answer.status() === 200 && mime(answer.headers()['content-type']) === 'text/html') {
        file = join(dir, 'page.html');
        writeFileSync(file, await page.content());
    } else {
        // A file the browser showed: fetched again by the page itself, the
        // way its own scripts fetch, through the browser's network and
        // cookies. Chromium's PDF viewer keeps the navigation's own body.
        const link = answer && answer.status() === 200 ? answer.url() : url;
        const fetched = await page.evaluate(async link => {
            const r = await fetch(link, {credentials: 'include'});
            const bytes = new Uint8Array(await r.arrayBuffer());
            let text = '';
            for (let i = 0; i < bytes.length; i += 0x8000) {
                text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
            }
            return {status: r.status, type: r.headers.get('content-type'), data: btoa(text)};
        }, link).catch(error => ({status: 0, error: error.message.split('\n')[0]}));
        if (fetched.status === 200) {
            keep(mime(fetched.type), Buffer.from(fetched.data, 'base64'));
        } else {
            // The same link again, from the context that passed the challenge.
            const again = await context.request.get(url, {timeout: 120000});
            if (again.status() !== 200) {
                throw new Error(`${url} answered ${answer ? answer.status() : 'nothing'} to the browser, ` +
                    `${fetched.status || fetched.error} to the page and ${again.status()} to its context`);
            }
            keep(mime(again.headers()['content-type']), await again.body());
        }
    }
    await browser.close();
    const run = spawnSync('python3', ['-I', join(here, 'datasheet.py'), file, '--url', url, ...rest],
        {stdio: 'inherit'});
    status = run.status ?? 1;
} catch (error) {
    console.error(`browser_fetch.mjs: ${error.message.split('\n')[0]}`);
} finally {
    await browser.close().catch(() => null);
    rmSync(dir, {recursive: true, force: true});
}
process.exit(status);
