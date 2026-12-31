// The games as an engine for other programs, with the contract of @wasm-gaming/engine-specs:
//
//   const play = await new FightnowSDK()
//     .assets({ sfa3: () => readZip(), key: () => readKey() })
//     .storage({ namespace: "sfa3" })
//     .mount(document.querySelector("#stage"))
//     .start();
//   play.pause(); play.resume(); await play.destroy();
//
// It is the same page as in the web, menu included, in a frame of its own: neither its styles and keys reach the program
// around, nor the other way.

import { EnginePlayBase, EngineSDKBase } from "./engine-specs.js";

const ID = "fightnow";
const set = name => ({ allowedTypes: [".zip"], description: `The ROM set of ${name}`, live: false });
/** The ROM sets, and which of them is played first if there are several. All of them are optional, but there has to be one. */
const SETS = {
  sf2: set("Street Fighter II: The World Warrior"),
  sf2ce: set("Street Fighter II: Champion Edition"),
  ssf2: set("Super Street Fighter II"),
  sfa3: set("Street Fighter Alpha 3"),
};
const SPEC = {
  config: {},
  options: {},
  assets: {
    ...SETS,
    key: { allowedTypes: [".key"], description: "The key of an encrypted set, if it is not in its file", live: false },
  },
  storage: {
    namespace: { default: "default", description: "What the names of its settings start with, after fightnow/", live: false },
  },
};

async function readFile(name, asset) {
  const value = typeof asset === "function" ? await asset() : asset;
  if (value instanceof Uint8Array) return value;
  if (value instanceof ArrayBuffer) return new Uint8Array(value);
  throw new TypeError(`fightnow: assets({ ${name} }) takes the bytes of a file, or a function that returns them`);
}

/** The files that there are, the keys first because the sets need them. */
async function readFiles(assets) {
  const given = ["key", ...Object.keys(SETS)].filter(name => assets[name]?.value != null);
  if (!given.some(name => name in SETS)) {
    throw new TypeError(`fightnow: there is no ROM set: assets() takes at least one of ${Object.keys(SETS).join(", ")}`);
  }
  return Promise.all(given.map(async name => ({ name, data: await readFile(name, assets[name].value) })));
}

/** The page, to be put in a frame without going to any address: so it also works without network. */
async function readPage() {
  const address = new URL("index.html", import.meta.url);
  const response = await fetch(address);
  if (!response.ok) throw new Error(`fightnow: cannot load the engine (${response.status})`);
  // The addresses of the page are from its folder.
  return (await response.text()).replace("<meta charset", found => `<base href="${new URL(".", address).href}">${found}`);
}

export class FightnowPlay extends EnginePlayBase {
  #target = null;
  #frame = null;
  /** What the page lets do, once it is ready. */
  #page = null;

  constructor(init, events) { super(SPEC, init, events); }

  async mounted(target) {
    // A frame that is moved begins again.
    const wasOpen = this.#frame !== null;
    if (wasOpen) await this.close();
    this.#target = target;
    if (wasOpen) await this.open();
  }

  async open() {
    if (!this.#target) throw new Error("fightnow: mount() it before start()");
    await this.close();
    const [assets, { namespace }] = [await this.assets(), await this.storage()];
    const [files, page] = await Promise.all([readFiles(assets), readPage()]);

    const frame = document.createElement("iframe");
    frame.title = "fightnow";
    frame.allow = "autoplay; fullscreen; gamepad";
    frame.style.cssText = "position: absolute; inset: 0; width: 100%; height: 100%; border: 0;";
    this.#frame = frame;
    try {
      this.#page = await new Promise((ready, failed) => {
        frame.fightnowHost = {
          folder: `${ID}/${namespace.value}`,
          files,
          ready,
          failed: message => failed(new Error(message)),
          leave: () => this.emit("leave"),
        };
        frame.srcdoc = page;
        this.#target.append(frame);
        // Before there is anything in it: later it would take the place of what the menu has chosen.
        frame.focus();
      });
    } catch (error) {
      await this.close();
      throw error;
    }
  }

  /** Opens the menu of the game, which stops it. */
  pause() {
    if (!this.#page || this.#page.isPaused()) return;
    this.#page.pause();
    this.emit("pause", { owner: "host" });
  }

  resume() {
    if (!this.#page?.isPaused()) return;
    this.#page.resume();
    this.emit("resume", { owner: "host" });
  }

  async close() {
    const [frame, page] = [this.#frame, this.#page];
    this.#frame = null;
    this.#page = null;
    page?.end();
    frame?.remove();
  }
}

/** It also emits `leave`, when the player chooses it in the menu. */
export class FightnowSDK extends EngineSDKBase {
  static id = ID;
  static version = "0.0.0-dev";
  static displayName = "fightnow";

  createPlay(init, events) { return new FightnowPlay(init, events); }
}

export default FightnowSDK;
