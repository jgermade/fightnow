// Plays the sound of the game, outside the thread of the page. The page sends a piece per frame,
// and the frames do not come evenly, so some of it always waits here.

const WAITING = 0.05; // seconds that should wait
const TOO_MUCH = 0.2; // more than this is a delay that would be heard
const MAX_CHANGE = 0.005; // how much faster or slower it can go to keep to WAITING

registerProcessor("player", class extends AudioWorkletProcessor {
  constructor({ processorOptions: { rate, channels } }) {
    super();
    this.rate = rate;
    this.samples = Array.from({ length: channels }, () => new Float32Array(rate)); // one second, used as rings
    this.end = 0; // where the next sample goes, from the start of all
    this.at = 0; // what is being played, with its fraction
    this.playing = false;
    this.levels = new Float32Array(channels); // of the last thing played
    this.port.onmessage = ({ data }) => {
      for (let i = 0; i < data.length; this.end++) {
        for (const ring of this.samples) ring[this.end % rate] = data[i++] / 32768;
      }
    };
  }

  process(_, [outputs]) {
    let waiting = this.end - this.at;
    const wanted = WAITING * this.rate;
    if (waiting > TOO_MUCH * this.rate) this.at = this.end - (waiting = wanted);
    if (!this.playing && waiting >= wanted) this.playing = true;
    const change = Math.max(-1, Math.min(1, (waiting - wanted) / wanted)) * MAX_CHANGE;
    const step = this.rate / sampleRate * (1 + change);
    for (let i = 0; i < outputs[0].length; i++) {
      // The game stopped, or it is late: fade out, and wait to have enough again.
      if (this.playing && this.end - this.at < 4) this.playing = false;
      if (this.playing) {
        const at = Math.floor(this.at), t = this.at - at;
        for (let n = 0; n < outputs.length; n++) {
          const ring = this.samples[n];
          const a = ring[at % this.rate], b = ring[(at + 1) % this.rate];
          const c = ring[(at + 2) % this.rate], d = ring[(at + 3) % this.rate];
          // A curve through b and c, with the slopes that a and d give.
          this.levels[n] = b + t / 2 * (c - a + t * (2 * a - 5 * b + 4 * c - d
            + t * (3 * (b - c) + d - a)));
        }
        this.at += step;
      } else {
        for (let n = 0; n < outputs.length; n++) this.levels[n] *= 0.99;
      }
      for (let n = 0; n < outputs.length; n++) outputs[n][i] = this.levels[n];
    }
    return true;
  }
});
