import {readFileSync} from "node:fs";
import {runInNewContext} from "node:vm";
import assert from "node:assert/strict";
import test from "node:test";

const app = readFileSync(new URL("app.js", import.meta.url), "utf8");
function design(name) {
  return {root: "plant", instances: [{path: `plant/${name}`, kind: "component"}],
    ports: [{id: `plant/${name}:1`, instance: `plant/${name}`, name: "1", domain: "electrical", net: "n"}],
    nets: [{id: "n"}], segments: [], nodes: [{id: "node:n"}]};
}
class Element {
  textContent = "";
  children = [];
  appendChild(child) { this.children.push(child); }
  replaceChildren() { this.children = []; }
}
function preview(protocol, responses = []) {
  const elements = Object.fromEntries(["design", "summary", "instances", "components"].map(id => [id, new Element()]));
  elements.design.textContent = JSON.stringify(design("first"));
  const timers = [];
  const requests = [];
  runInNewContext(app, {
    document: {getElementById: id => elements[id], createElement: () => new Element()},
    location: {protocol, href: `${protocol}//localhost/out/index.html`}, URL,
    setTimeout: callback => timers.push(callback),
    fetch: async (url, options) => {
      requests.push({url: url.href, options});
      const response = responses.shift();
      if (response instanceof Error) throw response;
      return response;
    },
  });
  return {elements, timers, requests, tick: () => timers.shift()()};
}

test("file previews render once without scheduling or fetching", () => {
  const page = preview("file:");
  assert.equal(page.elements.components.children.length, 1);
  assert.equal(page.timers.length, 0);
  assert.equal(page.requests.length, 0);
});

test("served previews replace changed data and leave identical data alone", async () => {
  const changed = design("<img onerror=alert(1)>");
  const page = preview("http:", [
    {ok: true, json: async () => design("first")},
    {ok: true, json: async () => changed},
  ]);
  const first = page.elements.components.children[0];
  await page.tick();
  assert.equal(page.elements.components.children[0], first);
  await page.tick();
  const current = page.elements.components.children[0];
  assert.notEqual(current, first);
  assert.equal(page.elements.components.children.length, 1);
  assert.equal(current.children[0].children[0].textContent, "<img onerror=alert(1)>");
  assert.equal(page.requests[0].url, "http://localhost/out/design.json");
  assert.equal(page.requests[0].options.cache, "no-store");
  assert.equal(page.timers.length, 1);
});

test("polling survives HTTP, parse, and network failures", async () => {
  const page = preview("https:", [
    {ok: false, status: 404},
    {ok: true, json: async () => { throw new SyntaxError("partial JSON"); }},
    new Error("server stopped"),
    {ok: true, json: async () => design("recovered")},
  ]);
  const first = page.elements.components.children[0];
  for (let i = 0; i < 3; i++) {
    await page.tick();
    assert.equal(page.elements.components.children[0], first);
    assert.equal(page.timers.length, 1);
  }
  await page.tick();
  assert.notEqual(page.elements.components.children[0], first);
});
