// Pictures and clips you attach to a message (Owner, 8 Dec). The app shrinks pictures and takes
// frames from clips itself, so ATLAS's eyes (Gemma 4 12B) get small JPEGs and nothing extra is installed.

export type Attachment = { clip: boolean; name: string; frames: string[] };

const MAX_PICTURES = 8;
const CLIP_FRAMES = 6;

function toJpeg(src: CanvasImageSource, w: number, h: number, max: number): string {
  const s = Math.min(1, max / Math.max(w, h, 1));
  const c = document.createElement("canvas");
  c.width = Math.max(1, Math.round(w * s)); c.height = Math.max(1, Math.round(h * s));
  c.getContext("2d")!.drawImage(src, 0, 0, c.width, c.height);
  return c.toDataURL("image/jpeg", 0.85);
}

async function readPicture(f: File): Promise<string> {
  const bmp = await createImageBitmap(f);
  try { return toJpeg(bmp, bmp.width, bmp.height, 1024) } finally { bmp.close() }
}

/** Evenly spaced frames from a clip, in time order. */
async function readClipFrames(f: File): Promise<string[]> {
  const url = URL.createObjectURL(f);
  const v = document.createElement("video");
  v.muted = true; v.preload = "auto"; v.src = url;
  try {
    await new Promise<void>((ok, bad) => { v.onloadeddata = () => ok(); v.onerror = () => bad(new Error("ATLAS can't open this type of video (MP4 works best)")) });
    const d = Number.isFinite(v.duration) && v.duration > 0 ? v.duration : 1;
    const out: string[] = [];
    for (let i = 0; i < CLIP_FRAMES; i++) {
      await new Promise<void>((ok, bad) => { v.onseeked = () => ok(); v.onerror = () => bad(new Error("Couldn't read the video")); v.currentTime = d * (i + 0.5) / CLIP_FRAMES });
      out.push(toJpeg(v, v.videoWidth, v.videoHeight, 768));
    }
    return out;
  } finally { v.removeAttribute("src"); v.load(); URL.revokeObjectURL(url) }
}

/** One clip, or up to 8 pictures. */
export async function readAttachment(files: File[]): Promise<Attachment> {
  const clip = files.find((f) => f.type.startsWith("video/"));
  if (clip) return { clip: true, name: clip.name, frames: await readClipFrames(clip) };
  const pics = files.filter((f) => f.type.startsWith("image/")).slice(0, MAX_PICTURES);
  if (!pics.length) throw new Error("Attach a picture or a video");
  return { clip: false, name: pics.map((p) => p.name).join(", "), frames: await Promise.all(pics.map(readPicture)) };
}
