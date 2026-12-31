// Checks dist/engine as a launcher uses it, in Chromium. It needs Node.js with Playwright, and what tools/build_engine.sh leaves.
//
// Usage: node tools/check_engine.cjs [NAME=FILE...]    (for example: sfa3=roms/sfa3.zip key=roms/sfa3.key)
// Without files, only its errors are checked. With SHOTS=prefix, it writes pictures, which have graphics from the ROM.
const { chromium } = require("playwright");
const assert = require("node:assert");
const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");

const root = path.join(__dirname, "..", "dist", "engine");
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };
const files = Object.fromEntries(process.argv.slice(2).map(one => one.split("=")));

// The page around has the headers of a launcher whose engines have threads, and styles that must not reach the game.
const HOST = `<!doctype html><title>Launcher</title>
<style>button { display: none !important } #app { position: fixed; inset: 0 }</style><div id="app"></div>`;
const headers = { "cross-origin-opener-policy": "same-origin", "cross-origin-embedder-policy": "require-corp" };
const server = http.createServer((request, response) => {
  if (request.url === "/") return response.writeHead(200, { ...headers, "content-type": "text/html" }).end(HOST);
  const asked = new URL(request.url, "http://x").pathname;
  const file = asked.startsWith("/given/") ? files[asked.slice(7)] : path.join(root, path.normalize(asked));
  if (!file || !fs.existsSync(file)) return response.writeHead(404).end();
  response.writeHead(200, { ...headers, "content-type": types[path.extname(file)] ?? "application/octet-stream" });
  response.end(fs.readFileSync(file));
});

(async () => {
  await new Promise(done => server.listen(0, "127.0.0.1", done));
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1200, height: 700 } });
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  page.on("console", one => one.type() === "error" && errors.push(one.text()));
  const shot = async name => process.env.SHOTS && page.screenshot({ path: `${process.env.SHOTS}${name}.png` });

  /** Mounts the app as the launcher does. Returns the message of its error, if there is one. */
  const mount = (names, wrong = {}) => page.evaluate(async ([names, wrong]) => {
    const { mount } = await import("/fightnow/app/app.js");
    window.calls = [];
    const note = name => () => { window.calls.push(name); };
    const read = name => async () => new Uint8Array(await (await fetch(`/given/${name}`)).arrayBuffer());
    const host = {
      game: { slug: "fight", title: "Game" },
      storage: { namespace: "fight" },
      assets: Object.fromEntries([...names.map(name => [name, read(name)]),
        ...Object.entries(wrong).map(([name, text]) => [name, async () => new TextEncoder().encode(text)])]),
      locale: "es",
      input: { suspend: note("suspend"), resume: note("resume") },
      exit: note("exit"),
    };
    try { window.handle = await mount(document.getElementById("app"), host); } catch (error) { return error.message; }
    return null;
  }, [names, wrong]);
  const calls = () => page.evaluate(() => window.calls);

  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  assert.match(await mount([], { sf2: "nope" }), /^sf2: ./, "a wrong file is an error for the launcher");
  assert.deepStrictEqual(await calls(), ["suspend", "resume"]);
  assert.match(await mount([], { key: "nope" }), /no ROM set/);
  assert.match(await mount([], { key: "nope", sfa3: "nope" }), /key/);
  assert.strictEqual(await page.locator("iframe").count(), 0, "and nothing is left");

  const names = Object.keys(files), sets = names.filter(name => name !== "key");
  if (sets.length) {
    const asked = [];
    page.on("request", request => asked.push(request));
    const game = page.frameLocator("iframe");
    assert.strictEqual(await mount(names), null);
    assert.deepStrictEqual(await calls(), ["suspend"]);
    assert(!asked.some(request => request.isNavigationRequest() && request.url().startsWith("http")),
      "the frame does not go to any address: a launcher may have it all in a cache");
    assert(await game.locator("#canvas").isVisible());
    assert(!await game.locator("#welcome").isVisible(), "the files are not asked for");

    // The picture moves, and the keys reach the game without a click.
    const picture = () => game.locator("#canvas").evaluate(canvas => canvas.toDataURL());
    const first = await picture(), until = Date.now() + 15_000;
    while (await picture() === first) {
      assert(Date.now() < until, "the picture does not move");
      await page.waitForTimeout(200);
    }
    await shot("play");
    await page.keyboard.press("Escape");
    assert(await game.locator("#menu").isVisible());
    assert(await game.locator("#menu .leave").isVisible(), "there is a way out");
    assert.strictEqual(await game.locator("#change-game").isVisible(), sets.length > 1);
    await shot("menu");
    if (sets.length > 1) {
      await game.locator("#change-game").click();
      assert.strictEqual(await game.locator("#games-page .row").count(), sets.length, "none can be removed");
      await game.locator("#games-page .row").last().click();
      assert(!await game.locator("#menu").isVisible());
      await page.keyboard.press("Escape");
    }
    // What is chosen has its own place.
    await game.locator('[data-page="picture-page"]').click();
    await game.locator("label", { has: page.locator("#wide") }).click();
    const kept = await page.evaluate(() => Object.keys(localStorage));
    assert(kept.includes("fightnow/fight/wide") && kept.every(name => name.startsWith("fightnow/fight/")), `${kept}`);
    const folders = await page.evaluate(async () => {
      const names = [];
      for await (const name of (await navigator.storage.getDirectory()).keys()) names.push(name);
      return names;
    });
    assert.deepStrictEqual(folders, [], "the files are not copied");
    await page.keyboard.press("Escape");
    await game.locator("#menu .leave").click();
    assert.deepStrictEqual(await calls(), ["suspend", "exit"]);
    await page.evaluate(() => window.handle.unmount());
    assert.deepStrictEqual(await calls(), ["suspend", "exit", "resume"]);
    assert.strictEqual(await page.locator("iframe").count(), 0);

    // Again, with what was chosen.
    assert.strictEqual(await mount(names), null);
    assert.strictEqual(await game.locator("#canvas").evaluate(canvas => canvas.width), 512);
    await page.evaluate(() => window.handle.unmount());

    // Without the app, as any other program could do it.
    const heard = await page.evaluate(async names => {
      const { FightnowSDK } = await import("/fightnow/fightnow.sdk.js");
      const heard = [FightnowSDK.id], sdk = new FightnowSDK({ storage: { namespace: "other" } });
      for (const name of ["start", "pause", "resume", "exit"]) sdk.on(name, () => heard.push(name));
      const read = async name => new Uint8Array(await (await fetch(`/given/${name}`)).arrayBuffer());
      const assets = Object.fromEntries(await Promise.all(names.map(async name => [name, await read(name)])));
      const play = await sdk.assets(assets).mount(document.getElementById("app")).start();
      play.pause();
      play.resume();
      await play.destroy();
      return heard;
    }, names);
    assert.deepStrictEqual(heard, ["fightnow", "start", "pause", "resume", "exit"]);
  } else {
    console.log("SKIPPED: the games themselves, which need files");
  }
  assert.deepStrictEqual(errors, []);
  await browser.close();
  server.close();
  console.log("OK");
})().catch(error => { console.error(error); process.exit(1); });
