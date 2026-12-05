import { createRoot } from "react-dom/client";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import "./styles.css";

/** What the prompt shows: "Meeting detected" (plan 8.2), "Meeting finished?" with a countdown, or "Transcription
 *  stopped" after the countdown ran out (owner, 5 Dec 2026). */
type Shown = { kind: "detected" | "finish" | "stopped"; app: string; seconds: number; n: number };

/** EsyMeet's prompt: a capsule at the top of the screen, like the recording pill. It never takes the keyboard and never
 *  records by itself; Start transcription starts the meeting session. */
function Prompt() {
  const [shown, setShown] = useState<Shown>({ kind: "detected", app: "", seconds: 5, n: 0 });
  const { kind, app, seconds } = shown;
  const capsule = useRef<HTMLDivElement>(null);

  useEffect(() => {
    invoke<boolean>("transparency_effects").then((on) => { document.documentElement.dataset.glass = on ? "on" : "off"; }).catch(() => {});
    // The glass's opacity (Settings > General > Appearance), live.
    const opacity = (v: number) => document.documentElement.style.setProperty("--pill-opacity", String(v));
    invoke<number>("glass_opacity").then(opacity).catch(() => {});
    const g = listen<number>("glass", (e) => opacity(e.payload));
    // n restarts the Stop button's fill each time the question shows
    const a = listen<{ kind?: Shown["kind"]; app?: string | null; seconds?: number }>("prompt", (e) =>
      setShown((s) => ({ kind: e.payload.kind ?? "detected", app: e.payload.app ?? "", seconds: e.payload.seconds ?? 5, n: s.n + 1 })));
    return () => { a.then((f) => f()); g.then((f) => f()); };
  }, []);

  // The window is exactly the capsule's size and follows it.
  useLayoutEffect(() => {
    const el = capsule.current;
    if (!el) return;
    const send = () => invoke("prompt_shape", { w: el.offsetWidth, h: el.offsetHeight }).catch(() => {});
    send();
    const ro = new ResizeObserver(send);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  return (
    <div className="pill-wrap">
      <div ref={capsule} className="pill meet-prompt" role="status" aria-live="polite"
        aria-label={kind === "finish" ? "Meeting finished?" : kind === "stopped" ? "Transcription stopped" : app ? `Meeting detected: ${app}` : undefined}>
        <span className="meet-icon" aria-hidden="true">
          <svg width="16" height="16" viewBox="0 0 20 20"><circle cx="7" cy="6.5" r="3" fill="none" stroke="currentColor" strokeWidth="1.6" /><path d="M1.8 17c.6-3.2 2.7-5 5.2-5s4.6 1.8 5.2 5" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" /><path d="M14 5.2c1 .9 1.5 2 1.5 3.3s-.5 2.4-1.5 3.3M16.4 3c1.6 1.5 2.4 3.4 2.4 5.5s-.8 4-2.4 5.5" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" /></svg>
        </span>
        {kind === "detected" && <>
          <span className="meet-text"><span className="meet-title">Meeting detected · {app}</span></span>
          <button className="copy" onClick={() => invoke("meet_answer", { start: true })}>Start transcription</button>
          <button className="copy quiet" onClick={() => invoke("meet_answer", { start: false })}>Not now</button>
        </>}
        {kind === "finish" && <>
          <span className="meet-text"><span className="meet-title">Meeting finished?{app ? ` · ${app}` : ""}</span></span>
          {/* fills over the countdown; when full, EsyType stops the transcription (the countdown itself runs in the app) */}
          <button key={shown.n} className="copy fill" style={{ ["--secs" as string]: `${seconds}s` }} aria-label={`Stop transcription in ${seconds} seconds`}
            onClick={() => invoke("meet_finish", { stop: true })}>Stop transcription</button>
          <button className="copy quiet" onClick={() => invoke("meet_finish", { stop: false })}>Not finished</button>
        </>}
        {kind === "stopped" && <span className="meet-text"><span className="meet-title">Transcription stopped · saved</span></span>}
      </div>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(<Prompt />);
