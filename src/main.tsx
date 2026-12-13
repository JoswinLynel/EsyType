import { createRoot } from "react-dom/client";
import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { HistoryPage } from "./history";
import { DictionaryPage } from "./dictionary";
import { SnippetsPage } from "./snippets";
import { StylePage } from "./style";
import { ScratchpadPage, padOpen } from "./scratchpad";
import { SECTIONS, SettingsPanel, SettingsProblem, type Progress, type Section, type Settings, type Status } from "./settings";
import { Setup } from "./setup";
import { CleanCard, Home, TextMode } from "./home";
import { InsightsPage } from "./insights";
import { loadMemory, remember, remembered, Banner, DialogHost, Empty, focusField, Icon, ToastHost, toastError, useDialogOpen, type IconName } from "./ui";
import "./styles.css";
import { MeetPage } from "./meet";

type Page = "dictation" | "meet" | "insights" | "history" | "dictionary" | "snippets" | "style" | "scratchpad";
const PAGES: { id: Page; name: string; icon: IconName; lead: string; words?: true; soon?: true }[] = [
  { id: "dictation", name: "Dictation", icon: "dictation", lead: "" },
  { id: "meet", name: "EsyMeet", icon: "meet", lead: "Transcribes a meeting on this PC: your microphone as “You”, everything the PC plays as “Others”. Audio isn’t kept once it is transcribed." },
  { id: "insights", name: "Insights", icon: "insights", lead: "Your own numbers, worked out on this PC. They stay even when History is off or trimmed." },
  { id: "history", name: "History", icon: "history", lead: "Your dictations, kept on this PC only, for as long as you choose.", words: true },
  { id: "dictionary", name: "Dictionary", icon: "dictionary", lead: "Names and terms spelled your way, every time they are heard.", words: true },
  { id: "snippets", name: "Snippets", icon: "snippets", lead: "Say a trigger and EsyType inserts the saved text.", words: true },
  { id: "style", name: "Style", icon: "style", lead: "How dictated text is finished in each app.", words: true },
  { id: "scratchpad", name: "Scratchpad", icon: "scratchpad", lead: "Notes that save themselves as you write or dictate.", words: true },
];
const isPage = (p: string | null): p is Page => PAGES.some((x) => x.id === p);

function Sidebar({ page, setPage, status, engine, openSettings, icons, toggle }: { page: Page; setPage: (p: Page) => void; status: Status; engine: string; openSettings: (s?: Section) => void; icons: boolean; toggle: () => void }) {
  const nav = useRef<HTMLElement>(null);
  // Up and Down move between the items, as in a list.
  const arrows = (e: React.KeyboardEvent) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    const items = Array.from(nav.current?.querySelectorAll<HTMLButtonElement>("button") ?? []);
    const at = items.indexOf(document.activeElement as HTMLButtonElement);
    if (at < 0) return;
    e.preventDefault();
    items[(at + (e.key === "ArrowDown" ? 1 : items.length - 1)) % items.length].focus();
  };
  const item = (p: (typeof PAGES)[number]) => (
    <button key={p.id} className={page === p.id ? "on" : ""} aria-current={page === p.id ? "page" : undefined} onClick={() => setPage(p.id)} title={icons ? p.name : undefined}>
      <Icon name={p.icon} size={20} /><span className="side-label">{p.name}</span>{p.soon && <span className="soon side-label" aria-label=", coming soon">Soon</span>}
    </button>
  );
  const ready = status.loaded !== null;
  const model = status.models.find((m) => m.model.id === status.loaded)?.model.name ?? status.loaded;
  return (
    <aside className="side">
      {/* the selected page's icon is drawn in the wave's amber and blue (styles.css) */}
      <svg className="sr-only" width="0" height="0" aria-hidden="true" focusable="false"><defs><linearGradient id="et-wave-ink" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" style={{ stopColor: "var(--et-ink-top)" }} /><stop offset="0.5" style={{ stopColor: "var(--et-ink-mid)" }} /><stop offset="1" style={{ stopColor: "var(--et-ink-bottom)" }} /></linearGradient></defs></svg>
      <div className="side-top">
        <span className="wordmark side-label">EsyType.</span>
        <button className="side-toggle" onClick={toggle} aria-expanded={!icons} aria-label={icons ? "Show the sidebar" : "Hide the sidebar"} title={icons ? "Show the sidebar" : "Hide the sidebar"}><Icon name="sidebar" size={20} /></button>
      </div>
      <nav ref={nav} className="side-nav" aria-label="Sections" onKeyDown={arrows}>
        {PAGES.filter((p) => !p.words).map(item)}
        <span className="side-eyebrow side-label">Your words</span>
        {PAGES.filter((p) => p.words).map(item)}
        <span className="side-gap" />
        <button onClick={() => openSettings("help")} title={icons ? "Help & contact" : undefined}><Icon name="help" size={20} /><span className="side-label">Help & contact</span></button>
        <button onClick={() => openSettings()} title={icons ? "Settings" : undefined}><Icon name="settings" size={20} /><span className="side-label">Settings</span></button>
      </nav>
      <button className="side-status" onClick={() => openSettings("models")} title={icons ? (ready ? `Speech engine: ${model}` : "Speech engine") : "Speech engine"}>
        <span className={"chip " + (ready ? "green" : engine === "error" ? "red" : "amber")}>
          <span className="side-label">{ready ? `Local · ${model} · ${status.threads_effective} threads` : engine === "error" ? "Model failed to load" : "Loading model…"}</span>
        </span>
      </button>
    </aside>
  );
}

/** What screen readers hear for each dictation state (the pill also announces, for when this window is closed). */
const SPOKEN: Record<string, (m: string) => string> = {
  listening: () => "Listening", processing: () => "Transcribing", done: () => "Typed", cleaned: () => "Typed",
  copied: () => "Copied. Press Ctrl+V to paste.", error: (m) => m, unsure: (m) => `Not typed: ${m}`, undone: (m) => m,
};

/** A polite live region announcing dictation (design system section 10). */
function Announcer() {
  const [text, setText] = useState("");
  useEffect(() => {
    const u = listen<{ state: string; message: string }>("pill", (e) => { const f = SPOKEN[e.payload.state]; if (f) setText(f(e.payload.message)); });
    return () => { u.then((f) => f()); };
  }, []);
  return <div id="dictation-status" className="sr-only" role="status" aria-live="polite">{text}</div>;
}

function Loading() {
  return (
    <div className={remembered("et-side") === "icons" ? "app icons" : "app"} aria-busy="true">
      <aside className="side"><span className="wordmark side-label">EsyType.</span></aside>
      <main className="main"><div className="page">
        <div className="skel" style={{ height: 40, width: "60%" }} />
        <div className="skel" style={{ height: 16, width: "45%", marginBottom: 24 }} />
        <div className="skel" style={{ height: 140 }} /><div className="skel" style={{ height: 96 }} />
        <span className="sr-only">Loading…</span>
      </div></main>
    </div>
  );
}

function App() {
  const [status, setStatus] = useState<Status | null>(null);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [engine, setEngine] = useState("");
  const [page, setPageNow] = useState<Page>(() => { const p = remembered("et-page"); return isPage(p) ? p : "dictation"; });
  const setPage = useCallback((p: Page) => { setPageNow(p); remember("et-page", p); }, []);
  const [settingsAt, setSettingsAt] = useState<Section | null>(null);
  const openSettings = useCallback((at?: Section) => {
    const last = remembered("et-settings");
    setSettingsAt(at ?? (SECTIONS.some(([id]) => id === last) ? last as Section : "general"));
  }, []);
  const closeSettings = useCallback(() => setSettingsAt(null), []);
  const setSection = (s: Section) => { setSettingsAt(s); remember("et-settings", s); };
  const [setupOpen, setSetupOpen] = useState(false);
  const [icons, setIcons] = useState(() => remembered("et-side") === "icons");
  const toggleSide = () => setIcons((v) => { remember("et-side", v ? "full" : "icons"); return !v; });
  const dialogOpen = useDialogOpen();
  const main = useRef<HTMLElement>(null);

  const refresh = useCallback(async () => {
    const s = await invoke<Status>("get_status");
    setStatus(s);
    return s;
  }, []);

  useEffect(() => {
    refresh();
    const subs = [
      listen<Progress>("download", (e) => {
        setProgress(e.payload);
        if (e.payload.error) toastError(e.payload.error);
        if (e.payload.finished || e.payload.error) refresh();
      }),
      listen<{ engine: string }>("status", (e) => { setEngine(e.payload.engine); refresh(); }),
      listen("transcript", () => refresh()),
      listen("settings", () => refresh()),
      listen<string>("open-tab", (e) => { if (e.payload === "settings") openSettings(); else if (isPage(e.payload)) setPage(e.payload); }),
      listen("flush", () => { if (!padOpen) invoke("flushed"); }),
    ];
    return () => subs.forEach((p) => p.then((f) => f()));
  }, [refresh, openSettings, setPage]);
  // Ctrl+, opens Settings, as in other Windows apps.
  useEffect(() => {
    const k = (e: KeyboardEvent) => { if (e.ctrlKey && e.key === "," && !e.altKey && !e.shiftKey) { e.preventDefault(); openSettings(); } };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [openSettings]);
  useEffect(() => { main.current?.scrollTo(0, 0); }, [page]);
  // Frosted glass follows Windows' Transparency effects switch; checked again whenever the window comes back to the front.
  useEffect(() => {
    const glass = () => invoke<boolean>("transparency_effects").then((on) => { document.documentElement.dataset.glass = on ? "on" : "off"; }).catch(() => {});
    glass();
    window.addEventListener("focus", glass);
    return () => window.removeEventListener("focus", glass);
  }, []);

  if (!status) return <Loading />;

  const save = async (patch: Partial<Settings>) => {
    try {
      await invoke("save_settings", { new: { ...status.settings, ...patch } });
      await refresh();
      return true;
    } catch (e) {
      toastError(e);
      return false;
    }
  };
  const problem = status.settings_problem && (
    <SettingsProblem p={status.settings_problem} onDismiss={() => invoke("dismiss_settings_problem").then(refresh)} />
  );
  const hosts = <><DialogHost /><ToastHost /><Announcer /></>;

  // Not set up yet (a new user), or "Run setup again" from Settings.
  if (status.settings.setup_done === false || setupOpen) {
    return (
      <>
        <div className="setup-wrap" inert={dialogOpen}>
          <Setup status={status} save={save} progress={progress} setProgress={setProgress} onDone={() => { setSetupOpen(false); setPage("dictation"); }} />
        </div>
        {hosts}
      </>
    );
  }

  const info = PAGES.find((p) => p.id === page)!;
  const db = { available: status.history_available, dbError: status.history_error };
  return (
    <>
      <div className={icons ? "app icons" : "app"} inert={dialogOpen || settingsAt !== null}>
        <Sidebar page={page} setPage={setPage} status={status} engine={engine} openSettings={openSettings} icons={icons} toggle={toggleSide} />
        <main className="main" ref={main}>
          <div className="page">
            {problem}
            {(page === "meet" || page === "insights") && (   // the other pages draw their own title and banner
              <header className="page-head">
                <h1 className="display">{info.name}{page === "meet" && <span className="beta">Beta</span>}</h1>
                <p className="lead">{info.lead}</p>
              </header>
            )}
            {page === "dictation" ? <Home status={status} engine={engine} openSettings={(at) => openSettings(at)} go={setPage} />
              : page === "meet" ? <MeetPage settings={status.settings} save={save} />
              : page === "insights" ? <InsightsPage settings={status.settings} save={save} />
              : page === "history" ? <HistoryPage settings={status.settings} {...db} openPrivacy={() => openSettings("privacy")}
                tryIt={() => { setPage("scratchpad"); focusField("note-text"); }} />
              : page === "dictionary" ? <DictionaryPage {...db} hint={status.settings.dictionary_hint} hintWords={status.dictionary_hint_words} setHint={async (on) => { await save({ dictionary_hint: on }); }}
                builtin={status.settings.builtin_vocabulary} setBuiltin={async (on) => { await save({ builtin_vocabulary: on }); }} />
              : page === "snippets" ? <SnippetsPage {...db} />
              : page === "style" ? <StylePage top={<TextMode settings={status.settings} save={save} />} clean={<CleanCard settings={status.settings} save={save} />} settings={status.settings} save={async (p) => { await save(p); }} cleanOn={status.settings.text_mode !== "verbatim"} />
              : <ScratchpadPage {...db} />}
          </div>
        </main>
      </div>
      {settingsAt && (
        <div inert={dialogOpen}>
          <SettingsPanel section={settingsAt} setSection={setSection} close={closeSettings} status={status} save={save} refresh={refresh}
            progress={progress} setProgress={setProgress} openSetup={() => { setSettingsAt(null); setSetupOpen(true); }} />
        </div>
      )}
      {hosts}
    </>
  );
}

loadMemory().finally(() => createRoot(document.getElementById("root")!).render(<App />));
