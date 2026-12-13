import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { MotionPlayer } from "./MotionPlayer";
import { Markdown } from "./Markdown";

const MEDIA = /\[\[(image|video|motion):([^\]]+)\]\]/g;

/** Text without picture/clip markers (for speaking aloud). */
export const withoutImages = (t: string) => t.replace(MEDIA, "").trim();

/** A chat message; [[image:file]] and [[video:file]] markers become pictures and clips from D:\ATLAS\media\images. */
export function MessageBody({ text }: { text: string }) {
  const out: React.ReactNode[] = [];
  let at = 0, i = 0;
  for (const m of text.matchAll(MEDIA)) {
    const before = text.slice(at, m.index).trim();
    if (before) out.push(<Markdown key={i++} text={before} />);
    out.push(m[1] === "motion" ? <MotionPlayer key={i++} id={m[2]} /> : <Media key={i++} kind={m[1] as "image" | "video"} file={m[2]} />);
    at = (m.index ?? 0) + m[0].length;
  }
  const rest = text.slice(at).trim();
  if (rest) out.push(<Markdown key={i++} text={rest} />);
  return <>{out}</>;
}

function Media({ kind, file }: { kind: "image" | "video"; file: string }) {
  const [url, setUrl] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let u: string | null = null;
    invoke<ArrayBuffer>("media_image", { file })
      .then((b) => { u = URL.createObjectURL(new Blob([b], { type: kind === "video" ? "video/mp4" : "image/png" })); setUrl(u) })
      .catch(() => setFailed(true));
    return () => { if (u) URL.revokeObjectURL(u) };
  }, [file, kind]);
  if (failed) return <div className="pic missing">{kind === "video" ? "Clip" : "Picture"} not found: {file}</div>;
  if (!url) return <div className="pic loading" />;
  return kind === "video"
    ? <video className="pic" src={url} controls loop autoPlay muted playsInline />
    : <img className="pic" src={url} alt={file.includes("look-") ? "Attached picture" : "Made by the Visual Design Office"} />;
}
