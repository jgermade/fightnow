// The app of the engine, as a launcher mounts it (`EngineApp` of @wasm-gaming/engine-specs). The game has its own menu, so there
// is little to do: to give it the files that there are, and to leave.

import { FightnowSDK } from "../fightnow.sdk.js";

export async function mount(target, host) {
  const sdk = new FightnowSDK()
    .assets(host.assets)
    .storage({ namespace: host.storage.namespace })
    .mount(target)
    .on("leave", () => host.exit());
  // The gamepads are for the menu of the game too.
  host.input.suspend();
  try {
    const play = await sdk.start();
    return {
      async unmount() {
        await play.destroy();
        host.input.resume();
      },
    };
  } catch (error) {
    host.input.resume();
    throw error;
  }
}
