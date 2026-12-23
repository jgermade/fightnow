// Plays the sound of the game, outside the thread of the page. The page sends a piece per frame,
// and the frames do not come evenly, so some of it always waits here.

const WAITING = 0.05; // seconds that should wait
const TOO_MUCH = 0.2; // more than this is a delay that would be heard
const MAX_CHANGE = 0.005; // how much faster or slower it can go to keep to WAITING

registerProcessor("player", class extends AudioWorkletProcessor {
  constructor({ processorOptions: { rate } }) {
    super();
    this.rate = rate;
    this.samples = new Float32Array(rate); // one second, used as a ring
    this.end = 0; // where the next sample goes, from the start of all
    this.at = 0; // what is being played, with its fraction
    this.playing = false;
    this.level = 0; // of the last thing played
    this.port.onmessage = ({ data }) => {
      for (const sample of data) this.samples[this.end++ % rate] = sample / 32768;
    };
  }

  process(_, [[output]]) {
    let waiting = this.end - this.at;
    const wanted = WAITING * this.rate;
    if (waiting > TOO_MUCH * this.rate) this.at = this.end - (waiting = wanted);
    if (!this.playing && waiting >= wanted) this.playing = true;
    const change = Math.max(-1, Math.min(1, (waiting - wanted) / wanted)) * MAX_CHANGE;
    const step = this.rate / sampleRate * (1 + change);
    for (let i = 0; i < output.length; i++) {
      // The game stopped, or it is late: fade out, and wait to have enough again.
      if (this.playing && this.end - this.at < 4) this.playing = false;
      if (this.playing) {
        const at = Math.floor(this.at), t = this.at - at;
        const [a, b, c, d] = [0, 1, 2, 3].map(next => this.samples[(at + next) % this.rate]);
        // A curve through b and c, with the slopes that a and d give.
        this.level = b + t / 2 * (c - a + t * (2 * a - 5 * b + 4 * c - d
          + t * (3 * (b - c) + d - a)));
        this.at += step;
      } else {
        this.level *= 0.99;
      }
      output[i] = this.level;
    }
    return true;
  }
});
