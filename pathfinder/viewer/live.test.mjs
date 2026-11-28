// The viewer as an operator screen: a real run of the methalox plant, its
// gateway, and the page it serves, driven as an operator drives it. Needs
// `pf` (PF_BIN, else the debug build), Rumoca (PF_RUMOCA, else `rumoca` on
// PATH) and a Chrome (PF_BROWSER). With PF_SHOTS set to a directory, the
// screens are saved there as they are reached, at twice the pixels.
import test, {before, after} from 'node:test';
import assert from 'node:assert/strict';
import {chromium} from 'playwright';
import {mkdtempSync, rmSync, existsSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join, delimiter} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {execFileSync, spawn} from 'node:child_process';

const root = fileURLToPath(new URL('../../', import.meta.url));
const pf = process.env.PF_BIN || join(root, 'pathfinder/target/debug/pf');
const shots = process.env.PF_SHOTS || null;
const rumoca = process.env.PF_RUMOCA ||
  (process.env.PATH || '').split(delimiter).map(dir => join(dir, 'rumoca')).find(existsSync);
const noRumoca = rumoca ? false : 'Rumoca not found (set PF_RUMOCA): the live screen needs a running plant';
if (noRumoca) console.warn(`SKIPPING the live screen tests: ${noRumoca}`);
let browser, temp;

before(async () => {
  browser = await chromium.launch(process.env.PF_BROWSER ? {executablePath: process.env.PF_BROWSER} : {});
  temp = mkdtempSync(join(tmpdir(), 'pf-live-'));
});
after(async () => { await browser?.close(); if (temp) rmSync(temp, {recursive: true, force: true}); });

// A run of `experiment`, attended, its gateway on a free port: the address
// is read from what `pf sim run` prints.
async function startRun(experiment, dir) {
  const path = experiment.startsWith('/') ? experiment : join(root, 'examples/methalox/sim', experiment);
  const child = spawn(pf, ['sim', 'run', path, '-o', join(temp, dir),
    '--serve', '127.0.0.1:0'], {env: {...process.env, PF_RUMOCA: rumoca}, stdio: ['ignore', 'pipe', 'pipe']});
  let out = '';
  child.stdout.on('data', chunk => { out += chunk; });
  child.stderr.on('data', chunk => { out += chunk; });
  const ended = new Promise(resolve => child.on('exit', resolve));
  const url = await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(`no operator screen in 120 s:\n${out}`)), 120000);
    const look = () => {
      const found = out.match(/operator screen: (http:\/\/\S+)/);
      if (found) { clearTimeout(timer); resolve(found[1]); } else setTimeout(look, 100);
    };
    child.on('exit', code => reject(new Error(`pf sim run ended (${code}):\n${out}`)));
    look();
  });
  return {child, url, ended, log: () => out};
}
async function page(url) {
  const one = await browser.newPage({viewport: {width: 1600, height: 1000}, deviceScaleFactor: shots ? 2 : 1});
  const errors = [], requests = [];
  one.on('pageerror', error => errors.push(error.message));
  one.on('request', request => requests.push(request.url()));
  await one.goto(url);
  await one.waitForFunction(() => document.getElementById('canvas').dataset.render);
  return {page: one, errors, requests};
}
const rendered = (page, scope) => page.waitForFunction(scope => {
  const canvas = document.getElementById('canvas');
  return canvas.dataset.render && (!scope || canvas.dataset.scope === scope);
}, scope);
async function enter(page, path) {
  const parts = path.split('/');
  for (let n = 2; n < parts.length; n++) {
    const toggle = page.locator(`#instances button[data-toggle="${parts.slice(0, n).join('/')}"]`);
    if (await toggle.count() && await toggle.getAttribute('aria-expanded') === 'false') await toggle.click();
  }
  await page.locator(`#instances button[data-instance="${path}"]`).dblclick();
  await rendered(page, path);
  if (await page.locator('button[data-domain-choice="fluidic"]').isEnabled())
    await page.locator('button[data-domain-choice="fluidic"]').click();
  await rendered(page, path);
  await page.locator('#fit').click();
}
// A part selected from the tree, whatever sheet is shown.
async function pickTree(page, path) {
  await page.locator(`#instances button[data-instance="${path}"]`).click();
  await page.waitForFunction(path => document.getElementById('canvas').dataset.selected === path, path);
}
const part = (page, path) => page.locator(`#canvas g[data-instance="${path}"] > rect.box`);
const busTime = page => page.evaluate(() => {
  const text = document.getElementById('live-time').textContent.match(/(\d+):(\d+\.\d)/);
  return text ? Number(text[1]) * 60 + Number(text[2]) : NaN;
});
const shoot = (page, name) => shots ? page.screenshot({path: join(shots, name)}) : null;

test('the vehicle is operated, filled, measured, paused and lost, from its screen', {skip: noRumoca, timeout: 300000}, async () => {
  const run = await startRun('operate.star', 'operate');
  let screen, errors = [];
  try {
    ({page: screen, errors} = await page(run.url));
    await screen.waitForFunction(() => document.documentElement.dataset.live === 'on');
    await enter(screen, 'plant/VEHICLE');
    // Bus time advances on the bar while nothing is touched.
    const t0 = await busTime(screen);
    await screen.waitForTimeout(1500);
    assert.ok(await busTime(screen) > t0 + .5, 'the bus clock advances on the screen');
    assert.equal(await screen.locator('#live-state').getAttribute('data-state'), 'live');
    // Every valve starts shut, drawn hollow, and reads back shut.
    const body = path => screen.locator(`#canvas g[data-instance="${path}"] [data-symbol-part="body"]`);
    assert.equal(await body('plant/VEHICLE/FV-101').getAttribute('data-live-state'), 'shut');
    const level = () => screen.evaluate(() =>
      Number(document.querySelector('#canvas g[data-instance="plant/VEHICLE/TK-101"] .live-level')?.getAttribute('height')));
    const before = await level();
    assert.ok(before >= 0, 'the tank is drawn with its level');
    await shoot(screen, '01-vehicle-idle.png');

    // Operate: a click on a valve commands it, pending until read back.
    await screen.locator('button[data-tool="operate"]').click();
    await part(screen, 'plant/VEHICLE/VV-102').click();
    await part(screen, 'plant/VEHICLE/FV-101').click();
    await screen.waitForFunction(() => ['pending', 'differs', 'agrees'].includes(
      document.querySelector('#canvas g[data-instance="plant/VEHICLE/FV-101"]').dataset.liveCommand));
    assert.ok(!(await screen.evaluate(() => document.getElementById('canvas').dataset.selected)),
      'a command is not a selection');
    await screen.waitForFunction(() => document.querySelector('#canvas g[data-instance="plant/VEHICLE/FV-101"]').dataset.liveCommand === 'agrees');
    await screen.waitForFunction(() => document.querySelector('#canvas g[data-instance="plant/VEHICLE/FV-101"] [data-symbol-part="body"]').dataset.liveState === 'open');
    // The skid valve is on the skid's sheet.
    await enter(screen, 'plant/STATION/SKID-1');
    await part(screen, 'plant/STATION/SKID-1/FV-301').click();
    await screen.waitForFunction(() => document.querySelector('#canvas g[data-instance="plant/STATION/SKID-1/FV-301"] [data-symbol-part="body"]').dataset.liveState === 'open');
    await screen.waitForFunction(() => /^[1-9]\d*\.\d{3} bar g$/.test(
      document.querySelector('#canvas g[data-instance="plant/STATION/SKID-1/PT-301"] .live-readout.reading').textContent));
    await enter(screen, 'plant/VEHICLE');
    // The tank fills on the drawing, and its transmitter reads.
    await screen.waitForFunction(before => Number(document.querySelector(
      '#canvas g[data-instance="plant/VEHICLE/TK-101"] .live-level').getAttribute('height')) > before + 3, before, {timeout: 30000});
    assert.match(await screen.locator('#canvas g[data-instance="plant/VEHICLE/PT-101"] .live-readout.reading').textContent(), /^\d+\.\d{3} bar g$/);
    await screen.waitForFunction(() => document.querySelector('#canvas g[data-edge-id="edge:plant/VEHICLE/connection:L-102"]').dataset.liveFlow !== 'none');

    // Measure: a probe on the fill line, its plot and its value.
    await screen.locator('button[data-tool="measure"]').click();
    await screen.locator('#canvas g[data-edge-id="edge:plant/VEHICLE/connection:L-102"] path.edge-hit').dispatchEvent('click');
    await screen.waitForFunction(() => document.getElementById('probes').open);
    await screen.waitForFunction(() => Number(document.querySelector('#probes .plot-line')?.dataset.points) > 20);
    assert.match(await screen.locator('#probes .probe-now').first().textContent(), /^◇ \d+\.\d{3} bar a$/);
    assert.ok(await screen.locator('#canvas .live-probe-mark[data-probe="1"]').count(), 'the probe is marked on the line');
    assert.equal(await screen.locator('#probes .probes-plot').getAttribute('data-units'), 'bar a|kg/s',
      'a pressure and a flow are two plots on one time axis');
    await screen.locator('#canvas g[data-instance="plant/VEHICLE/TK-101"] > rect.box').click();
    await screen.waitForTimeout(shots ? 30000 : 4000);
    await shoot(screen, '03-probe-plot.png');
    await screen.locator('#probes .probes-close').click();
    await shoot(screen, '02-vehicle-filling.png');

    // Selecting redraws the sheet; what is live is laid on it again.
    await screen.locator('button[data-tool="select"]').click();
    const ticket = await screen.evaluate(() => document.getElementById('canvas').dataset.render);
    await part(screen, 'plant/VEHICLE/FV-101').click();
    await screen.waitForFunction(ticket => {
      const canvas = document.getElementById('canvas');
      return canvas.dataset.render && canvas.dataset.render !== ticket && canvas.dataset.selected === 'plant/VEHICLE/FV-101';
    }, ticket);
    assert.equal(await body('plant/VEHICLE/FV-101').getAttribute('data-live-state'), 'open');
    assert.ok(await level() > before + 3, 'the level is drawn again after the redraw');
    assert.ok(await screen.locator('#canvas .live-probe-mark[data-probe="1"]').count(), 'the probe survives the redraw');
    // The live card: signals, controls, and the simulation's truth apart.
    assert.equal(await screen.locator('#tab-bar .tab[aria-selected="true"]').textContent(), 'Live');
    assert.equal(await screen.locator('#tab-panel [data-live-slot="sig/FV-101.actual"]').textContent(), 'OPEN');
    assert.match(await screen.locator('#tab-panel [data-live-slot="model/plant/VEHICLE/FV-101.m"]').textContent(), /^◇ /);
    await shoot(screen, '04-inspector-live-card.png');

    // Paused, the clock stands still.
    await screen.locator('#live-run').click();
    await screen.waitForFunction(() => document.getElementById('live-run').dataset.running === 'false');
    const paused = await busTime(screen);
    await screen.waitForTimeout(1500);
    assert.equal(await busTime(screen), paused, 'time stands still while paused');
    await screen.locator('#live-run').click();
    await screen.waitForFunction(() => document.getElementById('live-run').dataset.running === 'true');

    await enter(screen, 'plant/STATION/SKID-1');
    await shoot(screen, '05-skid.png');
    await enter(screen, 'plant/VEHICLE');
    await screen.locator('#theme').click();
    await screen.waitForTimeout(500);
    await shoot(screen, '06-light-theme.png');
    await screen.locator('#theme').click();

    // The run ends: the screen says its stream is gone, and keeps the last values.
    run.child.kill('SIGINT');
    await run.ended;
    await screen.waitForFunction(() => document.getElementById('live-state').dataset.state === 'lost', null, {timeout: 15000});
    assert.equal(await screen.locator('#live-state').textContent(), 'Stream lost');
    await shoot(screen, '08-stream-lost.png');
    assert.deepEqual(errors, []);
  } catch (error) {
    if (screen && shots) await screen.screenshot({path: join(shots, 'failed.png')});
    throw new Error(`${error.message}\npage errors: ${errors.join('\n')}`);
  } finally {
    run.child.kill('SIGINT');
  }
});

test('a control loop is listed, given a setpoint and enabled from the screen', {skip: noRumoca, timeout: 300000}, async () => {
  // The methalox plant's one loop with today's channels: its LOX vent
  // pulsed on the tank's pressure.
  writeFileSync(join(temp, 'control.star'), `loop("lox_vent", measure = "PT-101", drive = "VV-102",
    kp = -percent(10) / bar(0.1), ti = s(5), pulse = s(1), safe = True, setpoint = bar(1))
`);
  writeFileSync(join(temp, 'loops.star'), `experiment(plant = ${JSON.stringify(join(root, 'examples/methalox/plant.star'))},
    control = "control.star", pace = 2)
`);
  const run = await startRun(join(temp, 'loops.star'), 'loops');
  let screen, errors = [];
  try {
    ({page: screen, errors} = await page(run.url));
    await screen.waitForFunction(() => document.documentElement.dataset.live === 'on');
    // With nothing selected, the live card lists the loops.
    await screen.locator('#tab-bar .tab[data-tab="Live"]').click();
    await screen.locator('#live-loops').waitFor();
    const valueOf = slot => screen.locator(`#live-loops [data-live-slot="${slot}"]`).textContent();
    await screen.waitForFunction(() => document.querySelector('#live-loops [data-live-slot="ctl/lox_vent.state"]').textContent === 'off');
    assert.equal(await valueOf('ctl/lox_vent.setpoint'), '1.000 bar');
    assert.equal(await valueOf('ctl/lox_vent.enable'), 'MANUAL');
    assert.ok(await screen.locator('.live-who[data-participant="control"]').count(), 'the bar names the control participant');
    await screen.locator('#live-loops input[data-loop-entry="lox_vent"]').fill('0.8');
    await screen.locator('#live-loops button[data-loop-set="lox_vent"]').click();
    await screen.waitForFunction(() => document.querySelector('#live-loops [data-live-slot="ctl/lox_vent.setpoint"]').textContent === '0.800 bar');
    await screen.locator('#live-loops button[data-live-write="ctl/lox_vent.enable"][data-live-value="1"]').click();
    await screen.waitForFunction(() => ['on', 'limited'].includes(
      document.querySelector('#live-loops [data-live-slot="ctl/lox_vent.state"]').textContent));
    const listed = await screen.evaluate(() => fetch('live/loops').then(r => r.json()));
    assert.equal(listed.loops[0].fields.setpoint.value, 0.8);
    assert.equal(listed.loops[0].fields.enable.value, 1);
    await shoot(screen, '10-loops.png');
    assert.deepEqual(errors, []);
  } catch (error) {
    if (screen && shots) await screen.screenshot({path: join(shots, 'failed-loops.png')});
    throw new Error(`${error.message}\npage errors: ${errors.join('\n')}`);
  } finally {
    await screen?.close();
    run.child.kill('SIGINT');
    await run.ended;
  }
});

test('the hydraulic arm is driven, moved by hand and by its loops, and measured, from its screen', {skip: noRumoca, timeout: 400000}, async () => {
  const run = await startRun(join(root, 'pathfinder/crates/pf-sim/tests/hydraulic/sim/attended.star'), 'arm');
  let screen, errors = [];
  try {
    ({page: screen, errors} = await page(run.url));
    await screen.waitForFunction(() => document.documentElement.dataset.live === 'on');
    const slot = (name, scope = '#tab-panel') => screen.locator(`${scope} [data-live-slot="${name}"]`).first().textContent();
    const number = text => parseFloat(String(text).replace(/^◇ /, '').replace('+', ''));
    // The mechanism is the scope's Layout, drawn where the solve put it.
    await screen.locator('[data-view-choice="layout"]').click();
    await rendered(screen);
    assert.equal(await screen.locator('#canvas').getAttribute('data-provider'), 'mechanism');
    const rod = () => screen.locator('#canvas g[data-mech="plant/C-1"] line.mech-rod').evaluate(line => [line.getAttribute('x2'), line.getAttribute('y2')].join(','));
    const boom = () => screen.locator('#canvas g[data-mech="plant/BOOM"] polygon.mech-body-line').getAttribute('points');
    const still = {rod: await rod(), boom: await boom()};
    assert.ok(still.boom.split(' ').length >= 3, 'the boom is its frames joined in outline');
    const drawn = await screen.locator('#canvas g[data-mech="plant/BOOM"]').elementHandle();
    await shoot(screen, 'arm-01-mechanism.png');

    // The drive, from its live card: run on, and its reference a number in its range.
    await pickTree(screen, 'plant/U1');
    await screen.locator('#tab-bar .tab[data-tab="Live"]').click();
    await screen.locator('#tab-panel button[data-live-write="sig/U1.run.set"][data-live-value="1"]').click();
    const reference = screen.locator('#tab-panel input[data-live-entry="sig/U1.reference.set"]');
    assert.equal(await reference.getAttribute('min'), '0');
    assert.equal(await reference.getAttribute('max'), '1');
    assert.equal(await screen.locator('#tab-panel input.live-slider[data-live-follow="sig/U1.reference.set"]').count(), 1, 'a command over a range has a slider');
    // Nothing outside the range is sent.
    await reference.fill('3');
    await screen.locator('#tab-panel button[data-live-set="sig/U1.reference.set"]').click();
    await screen.waitForFunction(() => document.querySelector('#tab-panel [data-live-slot="sig/U1.reference.set"]')?.textContent === '1.00');
    await screen.waitForTimeout(4000);

    // Operate: a click on the boom's valve offers its command, not a toggle.
    await screen.locator('[data-view-choice="schematic"]').click(); await rendered(screen);
    await screen.locator('button[data-domain-choice="fluidic"]').click(); await rendered(screen);
    await screen.locator('button[data-tool="operate"]').click();
    await screen.locator('#canvas g[data-instance="plant/YV-1"] > rect.box').click();
    await screen.locator('#live-offer').waitFor();
    assert.equal(await screen.locator('#live-offer input[data-live-entry="sig/YV-1.set"]').getAttribute('min'), '-1');
    await screen.locator('#live-offer input[data-live-entry="sig/YV-1.set"]').fill('0.5');
    await screen.locator('#live-offer button[data-live-set="sig/YV-1.set"]').click();
    await screen.waitForFunction(() => document.querySelector('#live-offer [data-live-slot="sig/YV-1.set"]')?.textContent === '+0.50');
    // The spool's envelopes shift under its ports as it opens.
    await screen.waitForFunction(() => /translate\((1\d|2\d)/.test(document.querySelector('#canvas g[data-instance="plant/YV-1"] [data-symbol-part="spool"]')?.getAttribute('transform') || ''));
    await shoot(screen, 'arm-02-valve-commanded.png');
    await screen.keyboard.press('Escape');
    await screen.locator('button[data-tool="select"]').click();

    // The mechanism moves, the same drawing: the boom rises with the rod.
    await screen.locator('[data-view-choice="layout"]').click(); await rendered(screen);
    await screen.waitForFunction(still => document.querySelector('#canvas g[data-mech="plant/C-1"] line.mech-rod')?.getAttribute('x2') !== still.rod.split(',')[0], still, {timeout: 30000});
    assert.notEqual(await boom(), still.boom, 'the boom has moved');
    const before = number(await slot('model/plant/C-1.s', '#canvas'));
    await screen.waitForTimeout(1500);
    assert.ok(number(await slot('model/plant/C-1.s', '#canvas')) > before, 'and goes on moving while the valve is open');
    assert.equal(await screen.locator('#canvas g[data-mech="plant/BOOM"]').evaluate((node, kept) => node === kept, drawn), false,
      'a sheet drawn again for another view is new');
    await screen.evaluate(() => fetch('live/write', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({slot: 'sig/YV-1.set', value: 0})}));

    // A loop's setpoint moves the arm, and the loop owns the valve.
    await screen.locator('#components').click({position: {x: 5, y: 5}});
    await screen.locator('#tab-bar .tab[data-tab="Live"]').click();
    await screen.locator('#live-loops').waitFor();
    assert.equal(await screen.locator('#live-loops input[data-loop-entry="boom"]').getAttribute('max'), '400', 'a setpoint is bounded by what it measures');
    await screen.locator('#live-loops input[data-loop-entry="boom"]').fill('200');
    await screen.locator('#live-loops button[data-loop-set="boom"]').click();
    await screen.locator('#live-loops button[data-live-write="ctl/boom.enable"][data-live-value="1"]').click();
    await screen.waitForFunction(() => Math.abs(parseFloat(document.querySelector('#live-loops [data-live-slot="ctl/boom.measure"]').textContent) - 200) < 10, null, {timeout: 60000});
    assert.match(await screen.locator('#live-loops [data-live-reason="boom"]').textContent(), /in control/);
    assert.ok(await screen.locator('#live-loops svg[data-live-trend="boom"] path[data-trend="measure"]').getAttribute('d'), 'its trend is drawn');
    await shoot(screen, 'arm-03-loop.png');
    await pickTree(screen, 'plant/YV-1');
    await screen.locator('#tab-bar .tab[data-tab="Live"]').click();
    await screen.waitForFunction(() => document.querySelector('#tab-panel .live-owner[data-live-owner="sig/YV-1.set"]')?.textContent === 'Owned by loop boom');
    assert.equal(await screen.locator('#tab-panel button[data-live-set="sig/YV-1.set"]').isDisabled(), true, 'its manual command is shut');

    // A probe on a mount: where it is and what holds it.
    await screen.locator('[data-view-choice="layout"]').click(); await rendered(screen);
    await screen.locator('button[data-tool="measure"]').click();
    await screen.locator('#canvas g[data-mech="plant/BOOM"] circle[data-port-id="plant/BOOM:c1"]').dispatchEvent('click');
    await screen.waitForFunction(() => document.getElementById('probes').open);
    const reads = await screen.locator('#probes .probes-table tbody tr td:nth-child(2)').allTextContents();
    assert.deepEqual(reads, ['x', 'y', 'phi', 'fx in', 'fy in', 'tau in']);
    await screen.waitForFunction(() => /mm\|°\|kN\|N·m/.test(document.querySelector('#probes .probes-plot')?.dataset.units || ''));
    assert.ok(await screen.locator('#canvas .live-probe-mark[data-probe="1"]').count(), 'the probe is marked on the mount');
    await screen.locator('#probes .probes-close').click();
    await screen.locator('button[data-tool="select"]').click();

    // What the run leaves out, from the bar.
    await screen.locator('.live-depth-value').click();
    await screen.locator('#live-report').waitFor();
    assert.match(await screen.locator('#live-report').textContent(), /traced, not simulated/);
    assert.match(await screen.locator('#live-report').textContent(), /J1 angle 30\.00° · as the sheet draws it/);
    assert.deepEqual(errors, []);
  } catch (error) {
    if (screen && shots) await screen.screenshot({path: join(shots, 'failed-arm.png')});
    throw new Error(`${error.message}\npage errors: ${errors.join('\n')}`);
  } finally {
    await screen?.close();
    run.child.kill('SIGINT');
    await run.ended;
  }
});

test('the hydraulic arm example reads well from its screen: its stop, its mechanism, its symbols and its terminals', {skip: noRumoca, timeout: 400000}, async () => {
  const run = await startRun(join(root, 'examples/hydraulic-arm/sim/operate.star'), 'arm-example');
  let screen, errors = [];
  try {
    ({page: screen, errors} = await page(run.url));
    await screen.waitForFunction(() => document.documentElement.dataset.live === 'on');
    await screen.locator('#tab-bar .tab[data-tab="Live"]').click();
    // The emergency stop's NC contact rests closed: it reads released.
    await screen.waitForFunction(() => document.querySelector('#tab-panel [data-live-slot="sig/S1.actual"]')?.textContent === 'RELEASED');
    // The arm stands two levels down; the plant's card names it, and opens
    // its side view.
    await screen.locator('#tab-panel button[data-live-mechanism="plant/MACHINE/ARM-1"]').click();
    await screen.waitForFunction(() => document.getElementById('canvas').dataset.provider === 'mechanism');
    assert.equal(await screen.locator('#canvas').getAttribute('data-scope'), 'plant/MACHINE/ARM-1');
    // The power unit's P&ID: every part a symbol, the manifold's galleries
    // and the pump block the lines meeting.
    await enter(screen, 'plant/MACHINE/HPU-1');
    for (const tag of ['TK-1', 'P-1', 'RV-1', 'CV-1', 'AC-1', 'SAF-1', 'PT-1', 'YV-1', 'YV-2', 'F-1'])
      assert.equal(await screen.locator(`#canvas g[data-instance="plant/MACHINE/HPU-1/${tag}"] > g.symbol`).count(), 1, `${tag} is drawn as its symbol`);
    assert.equal(await screen.locator('#canvas g[data-instance="plant/MACHINE/HPU-1/MF-1"] > rect.box, #canvas g[data-instance="plant/MACHINE/HPU-1/MB-1"] > rect.box').count(), 0,
      'the blocks are drawn as their galleries');
    // The valves' electronics and the cylinders' measuring systems: a port
    // nothing reaches does not keep a part from its symbol.
    await screen.locator('button[data-domain-choice="electrical"]').click(); await rendered(screen);
    assert.equal(await screen.locator('#canvas g[data-instance="plant/MACHINE/HPU-1/YV-1"] > g.symbol').count(), 1);
    assert.equal(await screen.locator('#canvas g[data-instance="plant/MACHINE/HPU-1/PT-1"] > g.symbol').count(), 1);
    // A terminal with no symbol shows its channels.
    await screen.locator('#instances button[data-toggle="plant/CAB-1"]').click();
    await pickTree(screen, 'plant/CAB-1/K6');
    await screen.locator('#tab-bar .tab[data-tab="Live"]').click();
    assert.equal(await screen.locator('#tab-panel [data-live-slot="ch/plant/CAB-1/K6.out3.set"]').count(), 1, 'its channels are listed');
    // The stop pressed by hand, and released.
    await pickTree(screen, 'plant/CAB-1/S1');
    await screen.locator('#tab-bar .tab[data-tab="Live"]').click();
    await screen.locator('#tab-panel button[data-live-write="world/plant/CAB-1/S1.closed"]', {hasText: 'Keep pressed'}).click();
    await screen.waitForFunction(() => document.querySelector('#tab-panel [data-live-slot="sig/S1.actual"]')?.textContent === 'PRESSED');
    await screen.locator('#tab-panel button[data-live-write="world/plant/CAB-1/S1.closed"]', {hasText: 'Release'}).click();
    await screen.waitForFunction(() => document.querySelector('#tab-panel [data-live-slot="sig/S1.actual"]')?.textContent === 'RELEASED');
    // The report says what holds the pose in bar, not as a stroke.
    await screen.locator('.live-depth-value').click();
    await screen.locator('#live-report').waitFor();
    assert.match(await screen.locator('#live-report').textContent(), /C-1 \(ZT-1\) pA 23\.\d\d bar a · what holds the pose, by the statics/);
    assert.deepEqual(errors, []);
  } catch (error) {
    if (screen && shots) await screen.screenshot({path: join(shots, 'failed-arm-example.png')});
    throw new Error(`${error.message}\npage errors: ${errors.join('\n')}`);
  } finally {
    await screen?.close();
    run.child.kill('SIGINT');
    await run.ended;
  }
});

test('the page pf build writes, opened from a file, has nothing live and asks for nothing live', async () => {
  const out = join(temp, 'built');
  execFileSync(pf, ['build', join(root, 'examples/methalox/plant.star'), '-o', out], {encoding: 'utf8'});
  const {page: screen, errors, requests} = await page(pathToFileURL(join(out, 'index.html')).href);
  await enter(screen, 'plant/VEHICLE');
  await screen.waitForTimeout(500);
  assert.equal(await screen.evaluate(() => document.documentElement.dataset.live), undefined);
  assert.equal(await screen.locator('#live-bar, [data-region="run"]').count(), 0);
  assert.equal(await screen.locator('#canvas [data-live-added], #canvas [data-live-state]').count(), 0);
  assert.equal(await screen.locator('#tab-bar .tab[data-tab="Live"]').count(), 0);
  assert.deepEqual(requests.filter(url => url.includes('live/')), []);
  assert.deepEqual(errors, []);
});
