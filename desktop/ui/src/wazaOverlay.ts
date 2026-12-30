import { invoke } from "@tauri-apps/api/core";
import { WazaEngine } from "../../../waza/src/engine.ts";
import { unpack } from "../../../waza/src/archive.ts";
import {
  decodeFrames,
  decodeAudio,
  release,
  type Frames,
} from "../../../waza/src/media.ts";
import dragon from "../../../waza/packs/dragon.json?raw";

type Scene = {
  source: [number, number];
  target: [number, number];
  width: number;
  height: number;
  muted: boolean;
  scale: number;
  volume: number;
  reduced: boolean;
};

let engine: WazaEngine | undefined;
let frames: Frames | undefined;
let ended = false;
function finish(ok: boolean) {
  if (ended) return;
  ended = true;
  if (engine) engine.onFrame = undefined;
  try {
    engine?.dispose();
    release(frames);
  } finally {
    void invoke("waza_end", { ok }).catch(() => {});
  }
}
async function start() {
  const bytes = await invoke<ArrayBuffer>("waza_data");
  const asset = bytes.byteLength ? unpack(new Uint8Array(bytes)) : undefined;
  if (asset) frames = await decodeFrames(asset.media);
  const audio = await decodeAudio(asset?.media.sound);
  const canvas = document.querySelector("canvas")!;
  const s = await invoke<Scene>("waza_show");
  // Coordinates and canvas pixels share the same physical space, even across DPI changes.
  canvas.width = s.width;
  canvas.height = s.height;
  engine = new WazaEngine(canvas, dragon, {
    source: { x: s.source[0], y: s.source[1] },
    target: { x: s.target[0], y: s.target[1] },
  });
  if (asset)
    engine.load(asset.text, { frames, audio, offset: asset.media.offset });
  engine.scale = s.scale;
  if (s.reduced) {
    engine.seek(Math.min(350, engine.duration));
    await invoke("waza_frame", { audio: false, offset: null });
    window.setTimeout(() => finish(true), 800);
    return;
  }
  engine.setVolume(s.muted ? 0 : (s.volume ?? 30) / 100);
  let first = true;
  engine.onFrame = (time, playing) => {
    if (playing && first) {
      first = false;
      const at = engine?.scheduledSound;
      void invoke("waza_frame", {
        audio: at !== undefined,
        offset: at === undefined ? null : performance.now() - at,
      }).catch(() => finish(false));
    }
    if (!playing) finish(time === engine?.duration);
  };
  engine.play();
}
window.addEventListener("pagehide", () => finish(false));
window.addEventListener("error", () => finish(false));
void start().catch(() => finish(false));
