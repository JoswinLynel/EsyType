// The Dictation page (Mac design system: Dictation (home)): greeting, microphone permission, the hero with your
// numbers, and recent dictations by day. Also the Clean or Verbatim choice, which now sits on the Style page.
import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Settings, Status } from "./settings";
import type { Entry } from "./history";
import { PageTop } from "./hero";
import { Meter, weekly } from "./insights";
import { AppLogo, appName, ask, Banner, Icon, remember, remembered, Switch, toastError, useAppLogos } from "./ui";

type Usage = { words: number; audio_ms: number; dictations: number; since: string | null; streak: number; dictionary: number; snippets: number };
type Go = "insights" | "history" | "dictionary" | "style";

/** Speaking speed, from words and seconds of speech; null until there is speech to measure. */
export const wpm = (words: number, audio_ms: number) => audio_ms >= 1000 ? Math.round(words / (audio_ms / 60000)) : null;

const dayKey = (ms: number) => new Date(ms).toDateString();
function dayLabel(ms: number) {
  const d = new Date(ms), today = new Date();
  const yesterday = new Date(today.getFullYear(), today.getMonth(), today.getDate() - 1);
  if (d.toDateString() === today.toDateString()) return "Today";
  if (d.toDateString() === yesterday.toDateString()) return "Yesterday";
  return d.toLocaleDateString(undefined, { day: "numeric", month: "long", year: "numeric" });
}

export function Home({ status, engine, openSettings, go }: { status: Status; engine: string; openSettings: (at?: "privacy" | "shortcuts" | "models" | "permissions") => void; go: (p: Go) => void }) {
  const s = status.settings;
  const first = s.user_name.trim().split(/\s+/)[0];
  const [usage, setUsage] = useState<Usage | null>(null);
  const [weeks, setWeeks] = useState<number[]>([]);
  const [recent, setRecent] = useState<Entry[] | null>(null);
  const [mic, setMic] = useState<boolean | null>(null);
  // A newer EsyType on GitHub (update check, 6 Dec 2026); "Not now" hides it until the next version.
  const [update, setUpdate] = useState<string | null>(null);
  const [skipped, setSkipped] = useState(remembered("update_skip"));
  useEffect(() => {
    const get = () => invoke<string | null>("update_state").then(setUpdate).catch(() => {});
    get();
    const sub = listen("update", get);
    return () => { sub.then((f) => f()); };
  }, []);

  // Dictations not finished (0.14: not transcribed, or cut off before their text was saved): their recordings are kept
  // until tried again or discarded. The pill said why at the time; this says only what is true in every case.
  const [kept, setKept] = useState<{ seconds: number; at: number }[]>([]);
  useEffect(() => {
    const get = () => invoke<{ seconds: number; at: number }[]>("dictation_kept").then(setKept).catch(() => {});
    get();
    const sub = listen("dictation-kept", get);
    return () => { sub.then((f) => f()); };
  }, []);
  const retry = () => invoke("dictation_retry", { discard: false }).catch(toastError);
  const discard = async () => {
    if (await ask({ title: "Discard this recording?", body: "It is deleted from this PC and can’t be transcribed later.", action: "Discard", danger: true })) invoke("dictation_retry", { discard: true }).catch(toastError);
  };

  const load = useCallback(() => {
    invoke<Usage>("usage_summary").then(setUsage).catch(() => setUsage(null));
    invoke<Parameters<typeof weekly>[0]>("insights_data").then((d) => setWeeks(weekly(d))).catch(() => setWeeks([]));
    if (s.history_enabled) invoke<{ items: Entry[] }>("history_list", { query: "", offset: 0 }).then((r) => setRecent(r.items.slice(0, 40))).catch(() => setRecent([]));
    else setRecent([]);
  }, [s.history_enabled]);
  useEffect(() => {
    load();
    const subs = ["transcript", "history", "usage"].map((ev) => listen(ev, load));
    return () => subs.forEach((p) => p.then((f) => f()));
  }, [load]);
  // The microphone permission: checked on open and when the window comes back to the front; every 2 s while blocked.
  useEffect(() => {
    const check = () => invoke<boolean>("microphone_allowed").then(setMic).catch(() => setMic(null));
    check();
    window.addEventListener("focus", check);
    const t = window.setInterval(() => { if (mic === false) check(); }, 2000);
    return () => { window.removeEventListener("focus", check); window.clearInterval(t); };
  }, [mic]);

  useAppLogos((recent ?? []).flatMap((e) => e.app ?? []), recent);

  const speed = usage ? wpm(usage.words, usage.audio_ms) : null;
  const typing = Math.min(150, Math.max(10, s.typing_wpm || 40));
  const groups: { key: string; label: string; items: Entry[] }[] = [];
  for (const e of recent ?? []) {
    const k = dayKey(e.created_at);
    if (groups.at(-1)?.key !== k) groups.push({ key: k, label: dayLabel(e.created_at), items: [] });
    groups.at(-1)!.items.push(e);
  }

  return (
    <div className="home">
      <header className="page-head title-row dated"><h1 className="display">{first ? `Welcome back, ${first}` : "Welcome back"}</h1><span className="title-date">{new Date().toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long" })}</span></header>
      {!status.shortcuts_ok && <Banner tone="red" action={<button className="btn sm" onClick={() => openSettings("shortcuts")}>Change shortcuts</button>}>A shortcut could not be registered; another app may be using it.</Banner>}
      {kept.length > 0 && <Banner tone="amber" action={<span className="row">
        <button className="btn sm primary" onClick={retry}>Try again</button>
        <button className="btn sm" onClick={discard}>Discard</button>
      </span>}><b>{kept.length === 1 ? `A dictation (${Math.max(1, Math.round(kept[0].seconds))} s) was not finished.` : `${kept.length} dictations were not finished.`}</b> {kept.length > 1 ? "Their recordings are kept on this PC until you try again or discard them (the oldest first)." : "Its recording is kept on this PC until you try again or discard it."} Try again copies the text, ready to paste.</Banner>}
      {engine === "error" && <Banner tone="red" action={<button className="btn sm" onClick={() => openSettings("models")}>Speech model settings</button>}>The speech model could not be loaded, so dictation is not available.</Banner>}
      {update && update !== skipped && <Banner tone="info" action={<span className="row">
        <button className="btn sm primary" onClick={() => invoke("update_open", { what: "download" }).catch(toastError)}>Download</button>
        <button className="btn sm" onClick={() => invoke("update_open", { what: "changes" }).catch(toastError)}>What&rsquo;s new</button>
        <button className="btn sm" onClick={() => { remember("update_skip", update); setSkipped(update); }}>Not now</button>
      </span>}><b>{`EsyType ${update} is available.`}</b> {`You have ${status.version}.`} Download it and run the installer; your settings, History and models are kept.</Banner>}
      {mic === false && (
        <section className="panel permission">
          <h2>EsyType needs your permission</h2>
          <p className="small">Windows decides which apps may use the microphone. Allow desktop apps, and EsyType notices by itself.</p>
          <div className="perm-row">
            <span className="perm-dot" aria-hidden="true" />
            <div><p className="perm-title">Microphone</p><p className="small">Needed to hear you</p></div>
            <button className="btn sm" onClick={() => invoke("open_mic_privacy")}>Allow…</button>
          </div>
        </section>
      )}

      <div className="home-top">
        <PageTop id="dictation" foldable={false} hero={{ headline: ["Your voice, typed ", "anywhere", "."], glow: "var(--et-mark-amber)",
          message: <>Hold <kbd>{s.ptt}</kbd> in any app and speak. Or press <kbd>{s.toggle}</kbd> to start and stop. <kbd>Esc</kbd> cancels. It all stays on this PC.</>,
          actions: <button className="hero-btn" onClick={() => go("style")}>Set your style</button> }} />
        <section className="numbers" aria-label="Your numbers">
          <button className="numbers-stats" onClick={() => go("insights")} title="Open Insights">
            <span className="stat"><b>{usage ? usage.words.toLocaleString() : "—"}</b> words in total</span>
            <Meter values={weeks} />
            <span className="stat"><b>{speed ?? "—"}</b> words per minute</span>
            <span className="versus">
              {([["Speaking", speed ?? 0], ["Typing", typing]] as const).map(([name, n]) => <span key={name}>{name}<i style={{ width: `${(n / Math.max(speed ?? 0, typing)) * 100}%` }} /><b>{n || "—"}</b></span>)}
            </span>
            <span className="stat"><b>{usage ? usage.streak : "—"}</b> day streak</span>
            <span className="streak" aria-hidden="true">{Array.from({ length: 7 }, (_, i) => <i key={i} className={usage && i < usage.streak ? "on" : undefined} />)}</span>
          </button>
          <button className="numbers-words" onClick={() => go("dictionary")} title="Open Dictionary">
            <span className="numbers-title">Your words</span>
            <span className="small">{usage ? `${usage.dictionary} in your dictionary · ${usage.snippets} ${usage.snippets === 1 ? "snippet" : "snippets"}` : "Dictionary and snippets"}</span>
          </button>
        </section>
      </div>

      <section className="recent" aria-label="Recent dictations">
        {recent === null ? null : groups.length === 0 ? (
          <>
            <div className="day-head"><span className="day-eyebrow">Today</span></div>
            <p className="small recent-empty">{s.history_enabled
              ? <>Your dictations appear here. Hold <kbd>{s.ptt}</kbd> in any app and speak.</>
              : <>History is off, so dictations aren’t listed here. Your totals still count. <a href="#" onClick={(e) => { e.preventDefault(); openSettings("privacy"); }}>History settings</a></>}</p>
          </>
        ) : groups.map((g, i) => (
          <div key={g.key} className="day">
            <div className="day-head">
              <span className="day-eyebrow">{g.label}</span>
              {i === 0 && <button className="icon-btn" aria-label="Search your dictations in History" title="Search in History" onClick={() => go("history")}><Icon name="search" size={15} /></button>}
            </div>
            <ul className="day-card">
              {g.items.map((e) => (
                <li key={e.id}>
                  <span className="day-time">{new Date(e.created_at).toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" })}</span>
                  <p className="day-text">{e.edited_text ?? e.final_text}</p>
                  {e.app && <span className="day-app">{appName(e.app)}<AppLogo app={e.app} /></span>}
                </li>
              ))}
            </ul>
          </div>
        ))}
      </section>
    </div>
  );
}

/** Clean or Verbatim (also in the tray menu). */
export function TextMode({ settings, save }: { settings: Settings; save: (p: Partial<Settings>) => Promise<boolean> }) {
  const clean = settings.text_mode !== "verbatim";
  return (
    <section className="panel">
      <h2>Clean or Verbatim</h2>
      <div className="choice" role="radiogroup" aria-label="Text mode">
        <label className={"card" + (clean ? " selected" : "")}>
          <input type="radio" name="mode" checked={clean} onChange={() => save({ text_mode: "clean" })} />
          <span className="name">Clean</span>
          <span className="small">Removes fillers like "um", follows "scratch that" and "new line", formats numbers, money, dates and times, fixes capitals. Same words otherwise.</span>
        </label>
        <label className={"card" + (!clean ? " selected" : "")}>
          <input type="radio" name="mode" checked={!clean} onChange={() => save({ text_mode: "verbatim" })} />
          <span className="name">Verbatim</span>
          <span className="small">Exactly what the speech engine heard.</span>
        </label>
      </div>
      <p className="small">Also in the tray menu. Styles below apply in Clean mode.</p>
    </section>
  );
}

/** Clean, before any style (Mac design: Style). EsyType's Clean always removes fillers, follows "scratch that" and "new
 * line", fixes spacing and capitals, and formats numbers; these are its two choices. */
export function CleanCard({ settings, save }: { settings: Settings; save: (p: Partial<Settings>) => Promise<boolean> }) {
  return (
    <section className="panel">
      <h2>Clean, before any style</h2>
      <p className="small">Clean runs first in every app: it removes fillers (“um, uh, erm”), follows “scratch that” and “new line”, fixes spacing, punctuation and capitals, and writes numbers, money, dates and times as you would type them. Links, emails and code are never changed.</p>
      <div className="switch-row">
        <span><span className="switch-title">Also remove “you know”, “I mean”, “like”, “sort of” and “kind of”</span><span className="small">only when set off by commas</span></span>
        <Switch on={settings.clean_fillers_extended} set={(on) => save({ clean_fillers_extended: on })} label="Also remove you know, I mean, like, sort of and kind of" />
      </div>
      <div className="switch-row">
        <span><span className="switch-title">Write zero to nine as words</span><span className="small">“3 apples” → “three apples”; larger numbers, money and times stay as digits</span></span>
        <Switch on={settings.clean_small_numbers_as_words} set={(on) => save({ clean_small_numbers_as_words: on })} label="Write zero to nine as words" />
      </div>
      <p className="small">The original is kept in History (unless you turned that off). Rules only: nothing leaves this PC.</p>
    </section>
  );
}
