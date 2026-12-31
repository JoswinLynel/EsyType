import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { HistoryPrivacy, type HistorySettings } from "./history";
import type { StyleSettings } from "./style";
import { MicTest } from "./setup";
import iconUrl from "../src-tauri/icons/128x128.png";
import { ask, Banner, exported, Icon, Switch, toast, toastError } from "./ui";

export type Model = {
  id: string; name: string; tagline: string; engine: string; bytes: number; languages: string;
  peak_ram_mb: number; ref_seconds_10s: number; ref_wer_pct: number;
};
export type Settings = { model: string; mic: string | null; threads: number; ptt: string; toggle: string; models_dir: string | null; start_with_windows: boolean;
  text_mode: "clean" | "verbatim"; clean_fillers_extended: boolean; clean_small_numbers_as_words: boolean; dictionary_hint: boolean; builtin_vocabulary: boolean;
  undo_shortcut: string; paste_last_shortcut: string; undo_on_pill: boolean; undo_never: string[]; setup_done: boolean | null; theme: "system" | "dark" | "light"; user_name: string; glass_opacity: number; typing_wpm: number; max_record_minutes: number; sound_start: boolean; sound_stop: boolean; sound_volume: number; language: string; translate: boolean; ptt_key: string; double_tap: boolean; meet_detect: boolean; meet_off: string[]; meet_you: string; meet_others: string; meet_retention_days: number; meet_finish_ask: boolean; meet_finish_secs: number; meet_quiet_mins: number; update_check: boolean } & HistorySettings & StyleSettings;
export type Status = {
  settings: Settings;
  models: { model: Model; installed: boolean; fit: "ok" | "ram" | "disk" }[];
  /** Base, or Tiny when Base does not fit; null when neither fits. */
  recommended: string | null;
  hardware: { cpu: string; logical: number; physical: number | null; avx2: boolean; total_ram_mb: number; available_ram_mb: number; free_disk_mb: number };
  mics: string[];
  loaded: string | null;
  threads_auto: number;
  threads_effective: number;
  downloading: string | null;
  shortcuts_ok: boolean;
  last: { text: string; outcome: string; seconds: number; audio_seconds: number } | null;
  models_dir: string;
  models_dir_default: string;
  history_available: boolean;
  history_error: string | null;
  dictionary_hint_words: number;
  settings_problem: { reset: string[]; kept: string | null } | null;
  data_bytes: number;
  models_bytes: number;
  /** When the newest restore safety copy was made (Undo restore), Unix ms. */
  undo_restore: number | null;
  download_source: string[];
  data_dir: string;
  version: string;
};
export type Progress = { id: string; done?: number; total?: number; finished?: boolean; error?: string };
/** Saves a change; false (with the error shown) if it was refused. */
export type Save = (patch: Partial<Settings>) => Promise<boolean>;

export const mb = (b: number) => `${Math.round(b / 1_000_000)} MB`;
const SLOW_SECONDS = 3; // the brief's target: 10 s of speech in 2-3 s

/** Names for settings.json keys, for the "these settings were reset" banner. */
const LABELS: Record<string, string> = {
  model: "Speech model", mic: "Microphone", threads: "Processor threads", ptt: "Hold-to-talk shortcut", toggle: "Start/stop shortcut",
  models_dir: "Model folder", start_with_windows: "Start with Windows", history_enabled: "Save dictations in History",
  history_retention_days: "Keep history", history_record_app: "Note the program", history_keep_raw: "Keep the original transcription",
  text_mode: "Clean or Verbatim", clean_fillers_extended: "Extra fillers", clean_small_numbers_as_words: "Zero to nine as words",
  dictionary_hint: "Dictionary hint", builtin_vocabulary: "Correct common product names", style_default: "Style for other apps", style_rules: "Style rules for apps", style_custom: "Custom style",
  undo_shortcut: "Undo shortcut", paste_last_shortcut: "Paste last shortcut", undo_on_pill: "Undo on the pill", undo_never: "Programs without Undo", theme: "Theme", user_name: "Your name", glass_opacity: "Pill and prompt glass", typing_wpm: "Typing speed", max_record_minutes: "Maximum recording length", sound_start: "Start sound", sound_stop: "Stop sound", sound_volume: "Sound volume", language: "Language", translate: "Translate to English", ptt_key: "Push to talk on one key", double_tap: "Double-tap for hands-free", meet_detect: "Detect meetings", meet_off: "Meeting apps switched off", meet_you: "Your name in meeting transcripts", meet_others: "Name for the other people", meet_retention_days: "Keep meetings", meet_finish_ask: "Ask when a meeting seems finished", meet_finish_secs: "Stop automatically after", meet_quiet_mins: "Ask after nobody speaks for", update_check: "Check for updates",
};

/** Where the volume slider's wave fill ends (a 30 px thumb). */
const volFill = (v: number) => `calc(${v / 100} * (100% - 30px) + 15px)`;

export function SettingsProblem({ p, onDismiss }: { p: NonNullable<Status["settings_problem"]>; onDismiss: () => void }) {
  const what = p.reset.length
    ? <>Some settings could not be read and were reset to their defaults: {p.reset.map((k) => LABELS[k] ?? k).join(", ")}. Your other settings are kept.</>
    : <>Your settings file could not be read, so EsyType is using default settings.</>;
  return (
    <Banner tone="amber" action={<span className="row">
      {p.kept && <button className="btn sm" onClick={() => invoke("show_in_folder", { path: p.kept }).catch(toastError)}>Show in folder</button>}
      <button className="btn sm" onClick={onDismiss}>Dismiss</button>
    </span>}>
      {what} {p.kept ? "The original file was kept as " + p.kept.split(/[\\/]/).pop() + "." : "The file could not be copied."}
    </Banner>
  );
}

function ModelCard({ entry, recommended, selected, onSelect, active }: {
  entry: Status["models"][number]; recommended: boolean; selected: boolean; onSelect: () => void; active: boolean;
}) {
  const { model: m, installed, fit } = entry;
  const slow = m.ref_seconds_10s > SLOW_SECONDS;
  const chip = fit === "ram" ? ["red", "Not enough free memory"] : fit === "disk" ? ["red", "Not enough free storage"]
    : slow ? ["amber", "Slow on many PCs"] : ["green", "Fits this PC"];
  const tag = m.id === BEST ? "Best · Recommended" : recommended ? "Recommended for this PC" : null;
  return (
    <button className={"card" + (selected ? " selected" : "")} onClick={onSelect} aria-pressed={selected}>
      <div>
        <div className="row" style={{ justifyContent: "space-between" }}>
          <span className="name">{m.name}</span>
          {active && <span className="badge">Active</span>}
        </div>
        {tag && <div className="tags"><span className="badge">{tag}</span></div>}
      </div>
      <div className="small">{m.tagline}</div>
      <dl>
        <dt>Model</dt><dd>{m.engine}</dd>
        <dt>Download</dt><dd>{installed ? "Downloaded" : mb(m.bytes)}</dd>
        <dt>Memory</dt><dd>{m.peak_ram_mb} MB</dd>
        <dt>Speed*</dt><dd>{m.ref_seconds_10s.toFixed(1)} s</dd>
        <dt>Languages</dt><dd>{m.languages}</dd>
      </dl>
      <div className="card-foot"><span className={"chip " + chip[0]}>{chip[1]}</span></div>
    </button>
  );
}

/** Fast is the best model on every PC (owner, 31 Dec 2026); `status.recommended` is the Whisper model that suits this PC. */
export const BEST = "fast";

/** The model a page starts with selected: the active one once any is installed, else Fast. */
export const initialModel = (status: Status) =>
  status.models.some((x) => x.installed) ? status.settings.model : BEST;

/** Asks first when the model may not fit or may feel slow; true to go ahead. */
export async function confirmModel(status: Status, id: string) {
  const entry = status.models.find((x) => x.model.id === id)!;
  const m = entry.model;
  const hw = status.hardware;
  const go = entry.installed ? `Use ${m.name}` : `Download ${m.name}`;
  if (entry.fit !== "ok" && !await ask({ title: `${m.name} may not run well on this PC`, body: `This PC has ${hw.available_ram_mb} MB of free memory and ${hw.free_disk_mb} MB of free storage.`, action: go })) return false;
  if (entry.fit === "ok" && m.ref_seconds_10s > SLOW_SECONDS && !await ask({ title: `${m.name} may feel slow here`, body: `It took about ${m.ref_seconds_10s.toFixed(1)} s to transcribe 10 s of speech on a 4-core test laptop.`, action: go })) return false;
  return true;
}

export function ModelCards({ status, selected, onSelect }: { status: Status; selected: string; onSelect: (id: string) => void }) {
  const anyInstalled = status.models.some((x) => x.installed);
  return (
    <>
      <div className="cards">
        {status.models.map((e) => (
          <ModelCard key={e.model.id} entry={e} recommended={e.model.id === status.recommended} selected={e.model.id === selected}
            active={anyInstalled && e.model.id === status.loaded} onSelect={() => onSelect(e.model.id)} />
        ))}
      </div>
      <p className="small">*Time to type 10 s of speech on a 4-core laptop without a graphics card; yours may differ. Only the model you choose is downloaded, and each download is checked (SHA-256) before use.</p>
    </>
  );
}

/** The model cards with download and delete, used by Settings. */
export function ModelChooser({ status, progress, setProgress, save, refresh }: {
  status: Status; progress: Progress | null; setProgress: (p: Progress | null) => void; save: Save; refresh: () => Promise<unknown>;
}) {
  const [choice, setChoice] = useState<string | null>(null);
  const selected = choice ?? initialModel(status);
  const sel = status.models.find((x) => x.model.id === selected)!;
  const downloading = status.downloading ?? (progress && !progress.finished && !progress.error ? progress.id : null);
  const pct = progress?.total ? Math.round(((progress.done ?? 0) / progress.total) * 100) : 0;
  const hw = status.hardware;

  const pick = async (id: string) => {
    const entry = status.models.find((x) => x.model.id === id)!;
    const m = entry.model;
    if (!await confirmModel(status, id)) return;
    if (entry.installed) return save({ model: id });
    try {
      setProgress({ id, done: 0, total: m.bytes });
      await invoke("download_model", { id });
    } catch (e) {
      toastError(e);
    }
  };

  const remove = async (id: string) => {
    const m = status.models.find((x) => x.model.id === id)!.model;
    if (!await ask({ title: `Delete ${m.name}?`, body: `This frees ${mb(m.bytes)}. You can download it again at any time.`, action: `Delete ${m.name}`, danger: true })) return;
    try { await invoke("delete_model", { id }); toast(`${m.name} deleted.`); await refresh(); } catch (e) { toastError(e); }
  };

  return (
    <>
      <ModelCards status={status} selected={selected} onSelect={setChoice} />
      <div className="row">
        {sel.installed ? (
          <button className="btn primary" disabled={status.loaded === selected} onClick={() => pick(selected)}>
            {status.loaded === selected ? `${sel.model.name} is active` : `Use ${sel.model.name}`}
          </button>
        ) : (
          <button className="btn primary" disabled={!!downloading} onClick={() => pick(selected)}>
            Download {sel.model.name} · {mb(sel.model.bytes)}
          </button>
        )}
        {sel.installed && status.loaded !== selected && status.settings.model !== selected &&
          <button className="btn" onClick={() => remove(selected)}>Delete {sel.model.name}</button>}
        {downloading && <button className="btn" onClick={() => invoke("cancel_download")}>Cancel download</button>}
      </div>
      {downloading && (
        <>
          <div className="progress" aria-label="Download progress"><div style={{ width: `${pct}%` }} /></div>
          <p className="small" role="status">Downloading {downloading}: {pct}%{progress?.done ? ` (${mb(progress.done)} of ${mb(progress.total ?? 0)})` : ""}</p>
        </>
      )}
      <p className="small">This PC: {hw.cpu || "CPU"} · {hw.physical ? `${hw.physical} cores, ` : ""}{hw.logical} threads · {Math.round(hw.total_ram_mb / 1024)} GB RAM ({hw.available_ram_mb} MB free) · {Math.round(hw.free_disk_mb / 1024)} GB free storage{hw.avx2 ? "" : " · no AVX2 (untested)"}</p>
    </>
  );
}

export const CTRL_SPACE_NOTE = "Ctrl+Space is also used by Windows to switch Chinese input methods, by Excel to select a column, by code editors for suggestions and by Word to clear formatting. If you use those, choose another shortcut.";

const MODIFIER_CODES = /^(Control|Shift|Alt|Meta|OS)(Left|Right)?$/;
/** A key press as EsyType writes shortcuts ("Ctrl+Shift+Space", "Ctrl+F8", "Alt+D"). */
function combo(e: React.KeyboardEvent) {
  const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Win"].filter(Boolean) as string[];
  // Input without a hardware scan code (remote desktops, on-screen keyboards) has no code: fall back to the key name.
  const k = e.key;
  const code = e.code && e.code !== "Unidentified" ? e.code
    : k === " " ? "Space" : /^[a-z]$/i.test(k) ? "Key" + k.toUpperCase() : /^\d$/.test(k) ? "Digit" + k : k;
  if (MODIFIER_CODES.test(code)) return { text: mods.join("+") + "+…", done: false };
  const key = code.replace(/^Key([A-Z])$/, "$1").replace(/^Digit(\d)$/, "$1");
  return { text: [...mods, key].join("+"), done: true };
}

/**
 * A shortcut shown as keys, changed by pressing the new keys. EsyType's own shortcuts are paused while capturing
 * (Windows would otherwise hand them to EsyType), and resumed on Use, Cancel, Esc, leaving the window, or after
 * 20 seconds (by EsyType itself).
 */
export function KeyCapture({ label, value, save, optional }: { label: string; value: string; save: (v: string) => Promise<boolean>; optional?: boolean }) {
  const [capturing, setCapturing] = useState(false);
  const [keys, setKeys] = useState<{ text: string; done: boolean } | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const stop = () => {
    setCapturing(false);
    setKeys(null);
    setProblem(null);
    invoke("pause_shortcuts", { on: false });
  };
  useEffect(() => {
    if (!capturing) return;
    box.current?.focus();
    // Only when the window really lost focus: a click inside it can blur it for a moment.
    const blur = () => setTimeout(() => { if (!document.hasFocus()) stop(); }, 150);
    window.addEventListener("blur", blur);
    const timedOut = listen("shortcuts-resumed", () => {
      setCapturing(false);
      setKeys(null);
      toast("Shortcut change timed out. Your shortcuts are unchanged.");
    });
    return () => {
      window.removeEventListener("blur", blur);
      timedOut.then((f) => f());
      invoke("pause_shortcuts", { on: false }); // also when the page changes mid-capture; resuming twice is harmless
    };
  }, [capturing]);

  const start = async () => {
    await invoke("pause_shortcuts", { on: true });
    setCapturing(true);
  };
  const onKey = async (e: React.KeyboardEvent) => {
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat) return;
    if (e.key === "Tab" && !e.ctrlKey && !e.altKey && !e.shiftKey) { // Tab leaves the box, to reach Use this
      e.currentTarget.parentElement?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
      return;
    }
    if (e.key === "Escape" && !e.ctrlKey && !e.altKey && !e.shiftKey) return stop();
    const c = combo(e);
    setKeys(c);
    setProblem(c.done ? await invoke<string | null>("check_shortcut", { text: c.text }) : null);
  };
  const use = async () => {
    if (!keys?.done || problem) return;
    const v = keys.text;
    stop(); // resumes the current shortcuts first; saving then swaps them for the new one
    if (v !== value && await save(v)) toast(`${label}: ${v}`);
  };

  return (
    <div className="keyrow">
      <span className="keyname">{label}</span>
      {capturing ? (
        <div className="capture" ref={box} tabIndex={0} role="textbox" aria-label={`Press the new ${label} shortcut`} onKeyDown={onKey} onKeyUp={(e) => e.preventDefault()}>
          {keys ? <kbd>{keys.text}</kbd> : <span className="muted">Press the keys you want…</span>}
        </div>
      ) : value ? <kbd>{value}</kbd> : <span className="muted">none</span>}
      {capturing ? (
        <span className="row" key="capturing">
          <button className="btn sm primary" disabled={!keys?.done || !!problem} onClick={use}>Use this</button>
          <button className="btn sm" onClick={stop}>Cancel</button>
        </span>
      ) : (
        <span className="row" key="idle">
          <button className="btn sm" aria-label={`Change ${label} shortcut`} onClick={start}>Change</button>
          {optional && value && <button className="btn sm" aria-label={`Remove ${label} shortcut`} onClick={async () => { if (await save("")) toast(`${label}: no shortcut`); }}>Remove</button>}
        </span>
      )}
      {capturing && problem && <span className="keyproblem" role="alert">{problem}</span>}
    </div>
  );
}

/** "28 KB", "60 MB", "1.2 GB". */
const size = (b: number) => b < 1_000_000 ? `${Math.max(1, Math.round(b / 1000))} KB` : b < 1_000_000_000 ? `${Math.round(b / 1_000_000)} MB` : `${(b / 1_000_000_000).toFixed(1)} GB`;

/** A setting's value in words, for the import list. */
const shown = (v: unknown): string =>
  typeof v === "boolean" ? (v ? "on" : "off") : v === null || v === "" ? "none" : Array.isArray(v) ? `${v.length} ${v.length === 1 ? "item" : "items"}` : typeof v === "object" ? "changed" : String(v);

type BackupInfo = { app_version: string; schema: number; made_at: number; model: string; counts: { transcripts: number; dictionary: number; snippets: number; notes: number } };
type Preview = { changes: { key: string; from: unknown; to: unknown }[]; skipped: { key: string; why: string }[] };

/** Backups, the settings file, internet use and Delete all EsyType data (Settings, Data and privacy). */
function DataTools({ status, refresh }: { status: Status; refresh: () => Promise<unknown> }) {
  const backupFile = useRef<HTMLInputElement>(null);
  const settingsFile = useRef<HTMLInputElement>(null);
  const [working, setWorking] = useState(false);
  const run = async (f: () => Promise<void>) => {
    setWorking(true);
    try { await f(); } catch (e) { toastError(e); }
    setWorking(false);
    await refresh();
  };
  const done = (note: string | null, ok: string) => note ? toast(note) : toast(ok);

  const backupNow = () => run(async () => {
    const r = await invoke<{ path: string }>("backup_now");
    exported(r.path);
  });
  const restore = (f: File) => run(async () => {
    const info = await invoke<BackupInfo>("backup_check", new Uint8Array(await f.arrayBuffer()));
    const c = info.counts;
    const model = status.models.find((m) => m.model.id === info.model);
    const list = [
      `${c.transcripts} ${c.transcripts === 1 ? "dictation" : "dictations"}, ${c.dictionary} dictionary ${c.dictionary === 1 ? "entry" : "entries"}, ${c.snippets} ${c.snippets === 1 ? "snippet" : "snippets"}, ${c.notes} ${c.notes === 1 ? "note" : "notes"}, and settings`,
      "Your microphone and model folder on this PC are kept",
      ...(model && !model.installed ? [`The backup used the ${model.model.name} speech model, which is not downloaded here: your current model is kept`] : []),
    ];
    if (!await ask({
      title: `Restore the backup from ${new Date(info.made_at).toLocaleString()}?`,
      body: "It replaces your current History, Dictionary, Snippets, notes and settings. A safety copy of your current data is made first, so you can undo this.",
      list, action: "Restore", danger: true,
    })) { await invoke("backup_forget"); return; }
    done(await invoke<string | null>("restore_backup"), "Backup restored. Undo restore puts your previous data back.");
  });
  const undoRestore = () => run(async () => {
    if (!await ask({ title: "Undo the restore?", body: "Your data goes back to how it was before the last restore.", action: "Undo restore" })) return;
    done(await invoke<string | null>("undo_restore"), "Restore undone.");
  });
  const exportSettings = () => run(async () => { exported(await invoke<string>("settings_export")); });
  const importSettings = (f: File) => run(async () => {
    const text = await f.text();
    const p = await invoke<Preview>("settings_import_preview", { text });
    const skipped = p.skipped.map((x) => `Not changed: ${LABELS[x.key] ?? x.key} (${x.why})`);
    if (!p.changes.length) { toast(skipped.length ? `Nothing to change. ${skipped.join(". ")}.` : "Nothing to change: these settings are the same as yours."); return; }
    const list = [...p.changes.map((c) => `${LABELS[c.key] ?? c.key}: ${shown(c.from)} → ${shown(c.to)}`), ...skipped];
    if (!await ask({ title: `Change ${p.changes.length} ${p.changes.length === 1 ? "setting" : "settings"}?`, list, action: "Apply" })) return;
    done(await invoke<string | null>("settings_import_apply", { text }), "Settings imported.");
  });
  const deleteAll = () => run(async () => {
    const check = { label: `Also delete the downloaded speech models (${size(status.models_bytes)}). EsyType then sets up again from the start.`, value: false };
    if (!await ask({
      title: "Delete all EsyType data?",
      body: "This cannot be undone. Make a backup first if you may want any of it back.",
      list: [
        "Deleted: History, Dictionary, Snippets and notes, so they cannot be recovered from the file",
        "Settings go back to their defaults; safety copies and kept damaged-settings files are deleted",
        "Kept: backups and exports in your Downloads folder, and the program itself",
      ],
      check, action: "Delete everything", danger: true,
    })) return;
    done(await invoke<string | null>("delete_all_data", { models: check.value }), "All EsyType data deleted.");
  });

  const [whisperSrc, fastSrc] = status.download_source.map((u) => u.replace(/^https:\/\//, "").replace(/\/resolve\/(\w{7})\w*(\/.*)?$/, " (version $1)"));
  return (
    <>
      <h3>Backups</h3>
      <p className="small">A backup is one file holding your History, Dictionary, Snippets, notes and settings (not the speech models), saved to your Downloads folder. <b>It is not encrypted:</b> keep it somewhere private.</p>
      <div className="row">
        <button className="btn" disabled={working} onClick={backupNow}>Back up now</button>
        <button className="btn" disabled={working} onClick={() => backupFile.current?.click()}>Restore from a backup…</button>
        {status.undo_restore && <button className="btn" disabled={working} onClick={undoRestore}>Undo restore</button>}
        <input ref={backupFile} type="file" accept=".esytype-backup" hidden aria-label="Backup file" onChange={(e) => { const f = e.target.files?.[0]; if (f) restore(f); e.target.value = ""; }} />
      </div>
      {status.undo_restore && <p className="small">Undo restore puts back your data from before the restore on {new Date(status.undo_restore).toLocaleString()}. Delete all history removes these safety copies.</p>}

      <h3>Settings file</h3>
      <p className="small">Shortcuts, text, styles, Undo and History options, to move to another PC or keep. Your microphone and model folder are never taken from a file: they belong to this PC.</p>
      <div className="row">
        <button className="btn" disabled={working} onClick={exportSettings}>Export settings</button>
        <button className="btn" disabled={working} onClick={() => settingsFile.current?.click()}>Import settings…</button>
        <input ref={settingsFile} type="file" accept=".json,application/json" hidden aria-label="Settings file" onChange={(e) => { const f = e.target.files?.[0]; if (f) importSettings(f); e.target.value = ""; }} />
      </div>

      <h3>Internet use</h3>
      <p className="small">EsyType connects to the internet only when you download a speech model: one file from {whisperSrc} (Fast: {fastSrc}), checked by its SHA-256 fingerprint before it is used. Nothing you say or write is sent anywhere. No account, no analytics, no update checks.</p>

      <h3>Delete all EsyType data</h3>
      <p className="small">History, Dictionary, Snippets, notes and settings, from this PC. The speech models only if you choose.</p>
      <button className="btn danger" disabled={working} onClick={deleteAll}>Delete all EsyType data</button>
    </>
  );
}

/** Languages Whisper Small understands well, for Settings > Speech; "auto" detects. */
const LANGUAGES: [string, string][] = [["en", "English"], ["auto", "Detect automatically"], ["ar", "Arabic"], ["bn", "Bengali"], ["zh", "Chinese"], ["nl", "Dutch"],
  ["fr", "French"], ["de", "German"], ["gu", "Gujarati"], ["hi", "Hindi"], ["id", "Indonesian"], ["it", "Italian"], ["ja", "Japanese"], ["kn", "Kannada"],
  ["ko", "Korean"], ["ml", "Malayalam"], ["mr", "Marathi"], ["pl", "Polish"], ["pt", "Portuguese"], ["pa", "Punjabi"], ["ru", "Russian"], ["es", "Spanish"],
  ["sv", "Swedish"], ["ta", "Tamil"], ["te", "Telugu"], ["tr", "Turkish"], ["uk", "Ukrainian"], ["ur", "Urdu"], ["vi", "Vietnamese"]];

/** The Settings panel's sections (Mac design system, Settings), in sidebar order. */
export const SECTIONS = [
  ["general", "General"], ["shortcuts", "Shortcuts"], ["recording", "Recording"], ["speech", "Speech"], ["models", "Models"],
  ["meetings", "Meetings"], ["privacy", "History & Privacy"], ["permissions", "Permissions"], ["help", "Help & contact"], ["about", "About"],
] as const;
/** The last sections, listed under "EsyType" in the panel's sidebar. */
const APP_SECTIONS = 2;
export type Section = (typeof SECTIONS)[number][0];

/** Settings > Meetings (EsyMeet plan 8.2): whether EsyType offers to transcribe when a meeting starts, and for which apps. */
/** The pill's and the meeting prompt's glass (Settings > General > Appearance): a slider with the recommended value
 *  marked, and a preview of both over a sample page that changes as the slider moves. Saved a moment after it stops. */
const GLASS = { min: 50, max: 100, recommended: 75 };
function GlassSlider({ s, save }: { s: Settings; save: (p: Partial<Settings>) => unknown }) {
  const [v, setV] = useState(s.glass_opacity);
  useEffect(() => setV(s.glass_opacity), [s.glass_opacity]);
  useEffect(() => {
    if (v === s.glass_opacity) return;
    const t = setTimeout(() => save({ glass_opacity: v }), 300);
    return () => clearTimeout(t);
  }, [v]); // eslint-disable-line react-hooks/exhaustive-deps
  const glassOn = document.documentElement.dataset.glass !== "off";
  const at = (x: number) => `calc(${(x - GLASS.min) / (GLASS.max - GLASS.min)} * (100% - 30px) + 15px)`; // the thumb's centre (a 30 px capsule)
  const bars = [6, 12, 20, 28, 18, 24, 30, 16, 22, 10, 26, 14, 8, 20, 12, 6];
  return (
    <div className="glass-field">
      <div className="glass-head">
        <label className="switch-title" htmlFor="glass-opacity">Pill and prompt glass</label>
        <span className="small">{v}%{v === GLASS.recommended ? " · recommended" : ""}</span>
      </div>
      <div className="glass-range">
        <input id="glass-opacity" type="range" min={GLASS.min} max={GLASS.max} step={1} value={v} onChange={(e) => setV(Number(e.target.value))} style={{ ["--fill" as string]: at(v) }}
          aria-valuetext={`${v}%${v === GLASS.recommended ? ", recommended" : ""}`} />
        <span className="glass-mark" style={{ left: at(GLASS.recommended) }} aria-hidden="true">Recommended</span>
      </div>
      <div className="glass-preview" style={{ ["--pill-opacity" as string]: v / 100 }} role="img"
        aria-label={`Preview: the recording pill and the meeting prompt at ${v}% over a light and a dark page`}>
        <div className="pill" aria-hidden="true">
          <span className="pill-dot rec" />
          <span className="bars">{bars.map((h, i) => <i key={i} style={{ height: h }} />)}</span>
          <span className="label">Listening</span>
        </div>
        <div className="pill meet-prompt" aria-hidden="true">
          <span className="meet-text"><span className="meet-title">Meeting detected · Teams</span></span>
          <span className="copy">Start transcription</span>
          <span className="copy quiet">Not now</span>
        </div>
      </div>
      <div className="row" style={{ gap: 12, alignItems: "center" }}>
        <span className="small" style={{ flex: 1 }}>
          {!glassOn ? "Windows' Transparency effects are off, so the pill and the prompt are solid. Turn them on in Windows Settings, Personalisation, Colours."
            : v < GLASS.recommended ? `Below ${GLASS.recommended}% the text can be hard to read over light pages.`
            : "Lower lets more of what is behind show through; 100% is solid."}
        </span>
        {v !== GLASS.recommended && <button className="btn sm" onClick={() => setV(GLASS.recommended)}>Use recommended ({GLASS.recommended}%)</button>}
      </div>
    </div>
  );
}

/** Settings > About: the daily update check (owner, 6 Dec 2026: on by default) and Check now. Nothing installs by itself. */
function Updates({ s, save, version }: { s: Settings; save: (p: Partial<Settings>) => void; version: string }) {
  const [checking, setChecking] = useState(false);
  const [result, setResult] = useState<{ text: string; newer?: boolean } | null>(null);
  const check = async () => {
    setChecking(true);
    setResult(null);
    try {
      const v = await invoke<string | null>("update_check");
      setResult(v ? { text: `EsyType ${v} is available.`, newer: true } : { text: `You have the latest version (${version}).` });
    } catch (e) {
      setResult({ text: String(e) });
    }
    setChecking(false);
  };
  return (
    <div style={{ display: "grid", gap: 8, justifySelf: "stretch", margin: "6px 0" }}>
      <div className="switch-row">
        <span><span className="switch-title">Check for updates</span><span className="small">Once a day EsyType reads a small version file from GitHub, and tells you on the Dictation page and in the tray menu when a newer version is out. Nothing about you is sent, and nothing is installed by itself.</span></span>
        <Switch on={s.update_check} set={(v) => save({ update_check: v })} label="Check for updates" />
      </div>
      <div className="row" style={{ alignItems: "center" }}>
        <button className="btn" disabled={checking} onClick={check}>{checking ? "Checking…" : "Check now"}</button>
        {result?.newer && <button className="btn primary" onClick={() => invoke("update_open", { what: "download" }).catch(toastError)}>Download</button>}
        <span className="small" role="status">{result?.text}</span>
      </div>
    </div>
  );
}

/** Settings > Help & contact (owner, 7 Dec 2026): a message to EsyAI through its website (it reaches info@esyai.co.uk),
 *  with the problem report when reporting a problem, and Copy problem report. The report is shown before it is sent and
 *  holds nothing the user said or wrote. Nothing is sent until Send is pressed. */
const TOPICS = [["problem", "Report a problem"], ["question", "Ask a question"], ["idea", "Suggest an idea"]] as const;
function Help() {
  const [topic, setTopic] = useState<string>("problem");
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [text, setText] = useState("");
  const [attach, setAttach] = useState(true);
  const [report, setReport] = useState("");
  const [sending, setSending] = useState(false);
  const [result, setResult] = useState<{ ok: boolean; text: string } | null>(null);
  useEffect(() => { invoke<string>("problem_report").then(setReport).catch(() => {}); }, []);
  const send = async (e: React.FormEvent) => {
    e.preventDefault();
    setSending(true);
    setResult(null);
    try {
      await invoke("contact_send", { name, email, topic, message: text, attach: topic === "problem" && attach });
      setResult({ ok: true, text: `Sent. Thank you: EsyAI will reply to ${email.trim()}.` });
      setText("");
    } catch (err) {
      setResult({ ok: false, text: String(err) });
    }
    setSending(false);
  };
  const problem = topic === "problem";
  return (
    <>
      <section className="panel" id="set-contact">
        <h2>Contact EsyAI</h2>
        <p className="small">Report a problem, ask a question or suggest an idea. Your message goes to EsyAI (info@esyai.co.uk) through the EsyAI website, and the reply comes to your email. EsyType sends what you write here only when you press Send.</p>
        <form onSubmit={send} className="contact-form">
          <div className="seg" role="group" aria-label="What is it about?">
            {TOPICS.map(([id, label]) => <button type="button" key={id} className={topic === id ? "on" : ""} aria-pressed={topic === id} onClick={() => setTopic(id)}>{label}</button>)}
          </div>
          <div className="row" style={{ gap: 12 }}>
            <label className="field" style={{ flex: 1 }}><span>Your name</span><input type="text" value={name} onChange={(e) => setName(e.target.value)} autoComplete="name" maxLength={100} required /></label>
            <label className="field" style={{ flex: 1 }}><span>Your email</span><input type="email" value={email} onChange={(e) => setEmail(e.target.value)} autoComplete="email" maxLength={200} required /></label>
          </div>
          <label className="field"><span>{problem ? "What happened?" : "Message"}</span>{/* new box per topic: its name follows the label */}
            <textarea key={topic} value={text} onChange={(e) => setText(e.target.value)} maxLength={5000} required
              placeholder={problem ? "What were you doing, what did you expect, and what happened instead?" : ""} />
          </label>
          {problem && <label className="row"><input type="checkbox" checked={attach} onChange={(e) => setAttach(e.target.checked)} /><span>Include the problem report (shown below)</span></label>}
          <div className="row" style={{ alignItems: "center" }}>
            <button className="btn primary" type="submit" disabled={sending}>{sending ? "Sending…" : "Send"}</button>
            <span className="small" role="status">{result?.text}</span>
          </div>
        </form>
      </section>
      <section className="panel" id="set-report">
        <h2>Problem report</h2>
        <p className="small">EsyType’s version, Windows, the processor, memory, speech model, main settings and EsyType’s own recent error messages. None of your dictations, meetings, notes, file paths or device names.</p>
        <div className="row"><button className="btn" onClick={() => invoke("copy_text", { text: report }).then(() => toast("Problem report copied."), toastError)}>Copy problem report</button></div>
        <details className="small"><summary>See what is in it</summary><pre className="report">{report}</pre></details>
      </section>
    </>
  );
}

/** Settings > Meetings > When a meeting ends (owner, 5 Dec 2026): ask "Meeting finished?" when the call ends or nobody
 *  speaks, and how long the question waits before it stops the transcription (5, 10, 15, 30 or 60 s, or custom). */
const FINISH_SECS = [5, 10, 15, 30, 60];
function MeetingEnd({ s, save }: { s: Settings; save: (p: Partial<Settings>) => void }) {
  const [custom, setCustom] = useState(!FINISH_SECS.includes(s.meet_finish_secs));
  const off = !s.meet_finish_ask;
  return (
    <section className="panel" id="set-meeting-end">
      <h2>When a meeting ends</h2>
      <div className="switch-row">
        <span><span className="switch-title">Ask when a meeting seems finished</span><span className="small">When the meeting app ends the call, or nobody on either side speaks for a while, EsyMeet asks "Meeting finished?". If nobody answers, it stops the transcription and keeps it.</span></span>
        <Switch on={s.meet_finish_ask} set={(v) => save({ meet_finish_ask: v })} label="Ask when a meeting seems finished" />
      </div>
      <div className="row" style={{ flexWrap: "wrap", gap: 16, alignItems: "flex-end" }}>
        <label className="field" style={{ maxWidth: 220 }}>
          <span>Ask after nobody speaks for</span>
          <select value={s.meet_quiet_mins} disabled={off} onChange={(e) => save({ meet_quiet_mins: Number(e.target.value) })}>
            {[1, 2, 5, 10].map((m) => <option key={m} value={m}>{m} {m === 1 ? "minute" : "minutes"}</option>)}
          </select>
        </label>
        <label className="field" style={{ maxWidth: 220 }}>
          <span>Stop automatically after</span>
          <select value={custom ? "custom" : s.meet_finish_secs} disabled={off} onChange={(e) => {
            if (e.target.value === "custom") { setCustom(true); return; }
            setCustom(false);
            save({ meet_finish_secs: Number(e.target.value) });
          }}>
            {FINISH_SECS.map((n) => <option key={n} value={n}>{n === 60 ? "1 minute" : `${n} seconds`}</option>)}
            <option value="custom">Custom…</option>
          </select>
        </label>
        {custom && (
          <label className="field" style={{ maxWidth: 160 }}>
            <span>Seconds (5 to 600)</span>
            <input type="number" min={5} max={600} step={1} disabled={off} defaultValue={s.meet_finish_secs} key={s.meet_finish_secs}
              onBlur={(e) => { const n = Math.min(600, Math.max(5, Math.round(Number(e.target.value) || 5))); if (n !== s.meet_finish_secs) save({ meet_finish_secs: n }); else e.target.value = String(n); }}
              onKeyDown={(e) => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); }} />
          </label>
        )}
      </div>
      <p className="small">The Stop transcription button fills up while EsyMeet waits. Not finished keeps the transcription going.</p>
    </section>
  );
}

function MeetingSettings({ s, save }: { s: Settings; save: (p: Partial<Settings>) => void }) {
  const [apps, setApps] = useState<[string, string][]>([]);
  useEffect(() => { invoke<[string, string][]>("meet_apps").then(setApps).catch(() => {}); }, []);
  const on = (key: string) => !s.meet_off.includes(key);
  const flip = (key: string, v: boolean) => save({ meet_off: v ? s.meet_off.filter((k) => k !== key) : [...s.meet_off, key] });
  return (
    <>
      <section className="panel" id="set-meetings">
        <h2>Meeting prompt</h2>
        <div className="switch-row">
          <span><span className="switch-title">Detect meetings</span><span className="small">When a meeting app or a browser starts using your microphone, EsyType offers to transcribe the meeting. It never records until you press Start transcription.</span></span>
          <Switch on={s.meet_detect} set={(v) => save({ meet_detect: v })} label="Detect meetings" />
        </div>
      </section>
      <section className="panel" id="set-meeting-apps">
        <h2>Apps that can prompt</h2>
        {apps.map(([key, name]) => (
          <div className="switch-row" key={key}>
            <span className="switch-title">{name}</span>
            <Switch on={s.meet_detect && on(key)} set={(v) => { if (s.meet_detect) flip(key, v); }} label={name} />
          </div>
        ))}
        <p className="small">Browsers are named, not the website: EsyType doesn't read your tabs. Discord is off unless you switch it on, as it is often used for game chat.</p>
      </section>
      <section className="panel" id="set-meeting-names">
        <h2>Names in transcripts</h2>
        <div className="row" style={{ flexWrap: "wrap" }}>
          {([["meet_you", "Your microphone", "You"], ["meet_others", "What your PC plays", "Others"]] as const).map(([key, label, fallback]) => (
            <label className="field" style={{ maxWidth: 240 }} key={key}>
              <span>{label}</span>
              <input type="text" placeholder={fallback} maxLength={40} defaultValue={s[key]} key={s[key]}
                onBlur={(e) => { const v = e.target.value.trim(); if (v !== s[key]) save({ [key]: v }); }}
                onKeyDown={(e) => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); }} />
            </label>
          ))}
        </div>
        <p className="small">Shown on every meeting's transcript, past ones too. Leave empty for You and Others.</p>
      </section>
      <MeetingEnd s={s} save={save} />
      <section className="panel" id="set-meeting-keep">
        <h2>Meeting history</h2>
        <label className="field" style={{ maxWidth: 240 }}>
          <span>Keep meetings</span>
          <select value={s.meet_retention_days} onChange={async (e) => {
            const days = Number(e.target.value);
            if (days && !await ask({ title: `Keep meetings for ${days} days?`, body: `Meetings older than ${days} days, with their transcripts, will be deleted now and from then on.`, action: "Continue", danger: true })) return;
            save({ meet_retention_days: days });
          }}>
            <option value={30}>30 days</option>
            <option value={90}>90 days</option>
            <option value={365}>1 year</option>
            <option value={0}>Until I delete them</option>
          </select>
        </label>
        <p className="small">Transcripts are kept on this PC only, apart from your dictation History. No meeting audio is ever kept.</p>
      </section>
      <section className="panel">
        <h2>What EsyType reads</h2>
        <p className="small">Only which program is using the microphone, from Windows' own record (the one behind the taskbar's microphone icon). Never window titles, meeting names or who is in the meeting. Nothing is recorded or saved until you start transcribing.</p>
      </section>
    </>
  );
}

/** Settings as a panel over the main window: its own sidebar, one section at a time. Esc or a click outside closes it. */
export function SettingsPanel({ section, setSection, close, ...rest }: Parameters<typeof SettingsPage>[0] & { setSection: (s: Section) => void; close: () => void }) {
  const panel = useRef<HTMLDivElement>(null);
  const before = useRef<HTMLElement | null>(null);
  useEffect(() => {
    before.current = document.activeElement as HTMLElement | null;
    panel.current?.querySelector<HTMLElement>(".side-nav button.on")?.focus();
    // A confirmation dialog on top handles its own Esc.
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape" && !document.querySelector(".dialog") && !e.defaultPrevented) { e.preventDefault(); close(); } };
    window.addEventListener("keydown", esc);
    return () => { window.removeEventListener("keydown", esc); before.current?.focus?.(); };
  }, [close]);
  const label = SECTIONS.find(([id]) => id === section)![1];
  const row = ([id, name]: (typeof SECTIONS)[number]) => (
    <button key={id} className={section === id ? "on" : ""} aria-current={section === id ? "page" : undefined} onClick={() => setSection(id)}>
      <span className="side-label">{name}</span>
    </button>
  );
  const arrows = (e: React.KeyboardEvent<HTMLElement>) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    const at = SECTIONS.findIndex(([id]) => id === section);
    e.preventDefault();
    const next = SECTIONS[(at + (e.key === "ArrowDown" ? 1 : SECTIONS.length - 1)) % SECTIONS.length][0];
    setSection(next);
    setTimeout(() => panel.current?.querySelector<HTMLElement>(".side-nav button.on")?.focus(), 0);
  };
  return (
    <div className="scrim settings-scrim" onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <div ref={panel} className="settings-panel" role="dialog" aria-modal="true" aria-label="Settings">
        <aside className="settings-side">
          <nav className="side-nav" aria-label="Settings sections" onKeyDown={arrows}>
            <span className="side-eyebrow">Settings</span>
            {SECTIONS.slice(0, -APP_SECTIONS).map(row)}
            <span className="side-rule" />
            <span className="side-eyebrow">EsyType</span>
            {SECTIONS.slice(-APP_SECTIONS).map(row)}
          </nav>
          <p className="settings-foot"><span>EsyType {rest.status.version}</span><span title="Everything runs on this PC"><Icon name="lock" size={14} /> On this PC</span></p>
        </aside>
        <div className="settings-content">
          <h1 className="settings-title">{label}</h1>
          <SettingsPage section={section} {...rest} />
        </div>
      </div>
    </div>
  );
}

export function SettingsPage({ section, status, save, refresh, progress, setProgress, openSetup }: {
  section: Section; status: Status; save: Save; refresh: () => Promise<unknown>; progress: Progress | null; setProgress: (p: Progress | null) => void; openSetup: () => void;
}) {
  const s = status.settings;
  const hw = status.hardware;
  const [never, setNever] = useState<string | null>(null);
  const [folder, setFolder] = useState(status.models_dir);
  const [moving, setMoving] = useState(false);
  const [mic, setMic] = useState<boolean | null>(null);
  useEffect(() => { if (section === "permissions") invoke<boolean>("microphone_allowed").then(setMic).catch(() => setMic(null)); }, [section]);
  const is = (...ids: Section[]) => ids.includes(section);

  return (
    <>
      {is("models") && <section className="panel" id="set-model">
        <h2>Speech model</h2>
        <ModelChooser status={status} progress={progress} setProgress={setProgress} save={save} refresh={refresh} />
      </section>}

      {is("recording") && <section className="panel" id="set-microphone">
        <h2>Microphone</h2>
        <label className="field" style={{ maxWidth: 420 }}>
          <span>Microphone</span>
          <select value={s.mic ?? ""} onChange={(e) => save({ mic: e.target.value || null })}>
            <option value="">Windows default</option>
            {status.mics.map((m) => <option key={m} value={m}>{m}</option>)}
          </select>
        </label>
        {s.mic && !status.mics.includes(s.mic) && (
          <div style={{ marginTop: 12 }}><Banner tone="amber">"{s.mic}" is not connected. EsyType will use the Windows default microphone until it is.</Banner></div>
        )}
        <span className="field-label">Test your microphone</span>
        <MicTest key={s.mic ?? ""} mic={s.mic} />
        <p className="small">The test records for 3 seconds and keeps nothing.</p>
      </section>}

      {is("recording") && <section className="panel" id="set-sounds">
        <h2>Sounds</h2>
        <div className="switch-row">
          <span><span className="switch-title">Start sound</span><span className="small">A soft rising tone when EsyType starts listening.</span></span>
          <Switch on={s.sound_start} set={(on) => save({ sound_start: on })} label="Start sound" />
        </div>
        <div className="switch-row">
          <span><span className="switch-title">Stop sound</span><span className="small">A soft falling tone when it stops.</span></span>
          <Switch on={s.sound_stop} set={(on) => save({ sound_stop: on })} label="Stop sound" />
        </div>
        <div className="switch-row">
          <span className="switch-title">Volume</span>
          <input type="range" min={0} max={100} step={5} aria-label="Sound volume" defaultValue={s.sound_volume} key={s.sound_volume} className="volume"
            style={{ ["--fill" as string]: volFill(s.sound_volume) }} onInput={(e) => e.currentTarget.style.setProperty("--fill", volFill(Number(e.currentTarget.value)))}
            onPointerUp={(e) => { const v = Number((e.target as HTMLInputElement).value); save({ sound_volume: v }); invoke("preview_sound", { start: true, volume: v }).catch(() => {}); }}
            onKeyUp={(e) => { const v = Number((e.target as HTMLInputElement).value); save({ sound_volume: v }); }} />
        </div>
      </section>}

      {is("recording") && <section className="panel" id="set-limits">
        <h2>Limits</h2>
        <div className="switch-row">
          <span><span className="switch-title">Maximum recording length</span><span className="small">A dictation stops and is typed after this long, for example a hands-free one you forgot.</span></span>
          <div className="seg" role="group" aria-label="Maximum recording length">
            {[5, 10, 20, 30].map((m) => <button key={m} className={s.max_record_minutes === m ? "on" : ""} aria-pressed={s.max_record_minutes === m} onClick={() => save({ max_record_minutes: m })}>{m} min</button>)}
          </div>
        </div>
      </section>}

      {is("shortcuts") && <section className="panel" id="set-shortcuts">
        <h2>Shortcuts</h2>
        {!status.shortcuts_ok && <Banner tone="red">A shortcut could not be registered; another app may be using it. Choose a different one.</Banner>}
        <div className="keys">
          <KeyCapture label="Hold to talk" value={s.ptt} save={(v) => save({ ptt: v })} />
          <KeyCapture label="Start / stop" value={s.toggle} save={(v) => save({ toggle: v })} />
          <KeyCapture label="Undo last dictation" value={s.undo_shortcut} save={(v) => save({ undo_shortcut: v })} optional />
          <KeyCapture label="Paste last again" value={s.paste_last_shortcut} save={(v) => save({ paste_last_shortcut: v })} optional />
        </div>
        <p className="small">{CTRL_SPACE_NOTE} <kbd>Esc</kbd> always cancels a dictation.</p>
      </section>}

      {is("shortcuts") && <section className="panel" id="set-one-key">
        <h2>One key</h2>
        <div className="switch-row">
          <span><span className="switch-title">Push to talk on one key</span><span className="small">Hold it and speak, as with the shortcut above, which keeps working too. While chosen, the key does nothing else: Right Alt can’t type characters such as € (AltGr).</span></span>
          <select aria-label="Push to talk on one key" value={s.ptt_key} onChange={(e) => save({ ptt_key: e.target.value })}>
            <option value="">Off</option>
            <option value="RightCtrl">Right Ctrl</option>
            <option value="RightAlt">Right Alt</option>
            <option value="RightShift">Right Shift</option>
          </select>
        </div>
        <div className="switch-row">
          <span><span className="switch-title">Double-tap for hands-free</span><span className="small">Tap the key twice quickly to start; tap it once to stop and type.</span></span>
          <Switch on={s.double_tap} set={(on) => save({ double_tap: on })} label="Double-tap for hands-free" />
        </div>
      </section>}

      {is("speech") && <section className="panel" id="set-language">
        <h2>Language</h2>
        {(() => {
          const multilingual = status.models.find((m) => m.model.id === s.model)?.model.languages !== "English";
          return <>
            <div className="switch-row">
              <span><span className="switch-title">Language you speak</span><span className="small">{multilingual ? "Detect automatically works out the language each time; choosing it is a little faster and surer." : "Tiny and Base understand English only. Choose Small in Models for other languages."}</span></span>
              <select aria-label="Language" value={multilingual ? s.language : "en"} disabled={!multilingual} onChange={(e) => save({ language: e.target.value })}>
                {LANGUAGES.map(([code, name]) => <option key={code} value={code}>{name}</option>)}
              </select>
            </div>
            <div className="switch-row">
              <span><span className="switch-title">Translate to English</span><span className="small">Speak another language and EsyType types it in English.</span></span>
              <Switch on={multilingual && s.translate} set={(on) => { if (multilingual) save({ translate: on }); }} label="Translate to English" />
            </div>
            <p className="small">Clean, Style and your Dictionary’s spelling rules are written for English, so other languages are typed as heard.</p>
          </>;
        })()}
      </section>}

      {is("speech") && <section className="panel" id="set-text">
        <h2>Text</h2>
        <p className="small">Clean or Verbatim, Clean’s options and per-app style are on the Style page.</p>
      </section>}

      {is("shortcuts") && <section className="panel" id="set-undo">
        <h2>Undo</h2>
        <div className="switch-row">
          <span className="switch-title">Show Undo on the pill after a dictation</span>
          <Switch on={s.undo_on_pill} set={(on) => save({ undo_on_pill: on })} label="Show Undo on the pill after a dictation" />
        </div>
        <p className="small">Undo sends the app's own Ctrl+Z once, and only for the last dictation, within 60 seconds, in the same window, and if you have not typed or clicked since; otherwise EsyType tells you why it did nothing. It is never offered in consoles and terminals.</p>
        <div className="row">
          <label className="field" style={{ flex: 1 }}>
            <span>Never offer Undo in these programs too</span>
            <input type="text" value={never ?? s.undo_never.join(", ")} onChange={(e) => setNever(e.target.value)} />
          </label>
          <button className="btn" style={{ alignSelf: "end" }} disabled={never === null} onClick={async () => {
            if (await save({ undo_never: (never ?? "").split(",").map((x) => x.trim()).filter(Boolean) })) { setNever(null); toast("List saved."); }
          }}>Save list</button>
        </div>
      </section>}

      {is("general") && <section className="panel" id="set-appearance">
        <h2>Appearance</h2>
        <div className="seg" role="radiogroup" aria-label="Theme">
          {([["system", "Follow Windows", "monitor"], ["dark", "Dark", "moon"], ["light", "Light", "sun"]] as const).map(([v, name, icon]) => (
            <button key={v} role="radio" aria-checked={s.theme === v} className={s.theme === v ? "on" : ""} onClick={() => save({ theme: v })}><Icon name={icon} size={16} />{name}</button>
          ))}
        </div>
        <p className="small">Follow Windows switches with your Windows light or dark mode. Frosted glass appears while Windows' Transparency effects are on (Settings, Personalisation, Colours).</p>
        <GlassSlider s={s} save={save} />
      </section>}

      {is("general") && <section className="panel" id="set-about-you">
        <span className="side-eyebrow card-eyebrow">About you</span>
        <label className="field" style={{ maxWidth: 360 }}>
          <span>Your name</span>
          <input type="text" placeholder="Optional" maxLength={60} defaultValue={s.user_name} key={s.user_name}
            onBlur={(e) => { const v = e.target.value.trim(); if (v !== s.user_name) save({ user_name: v }); }}
            onKeyDown={(e) => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); }} />
        </label>
        <p className="small">Its first word greets you on the Dictation page. Kept only in EsyType's settings file on this PC.</p>
      </section>}

      {is("general") && <section className="panel" id="set-startup">
        <h2>Startup</h2>
        <div className="switch-row">
          <span><span className="switch-title">Open at login</span><span className="small">EsyType starts with Windows and waits in the system tray.</span></span>
          <Switch on={s.start_with_windows} set={(on) => save({ start_with_windows: on })} label="Start EsyType when Windows starts" />
        </div>
      </section>}

      {is("speech") && <section className="panel" id="set-performance">
        <h2>Performance</h2>
        <label className="field" style={{ marginTop: 12, maxWidth: 240 }}>
          <span>Processor threads</span>
          <select value={s.threads} onChange={(e) => save({ threads: Number(e.target.value) })}>
            <option value={0}>Automatic ({status.threads_auto})</option>
            {Array.from({ length: hw.logical }, (_, i) => i + 1).map((n) => <option key={n} value={n}>{n}</option>)}
          </select>
        </label>
        <p className="small">Automatic uses one thread per processor core{hw.physical ? ` (${hw.physical} here)` : ""}, leaving room for other programs: more threads are slightly faster on an idle PC but can be much slower while other programs are busy. Fewer threads: slower transcription, less load.</p>
      </section>}

      {is("meetings") && <MeetingSettings s={s} save={save} />}

      {is("permissions") && <section className="panel" id="set-permissions">
        <h2>Microphone</h2>
        <div className="row">
          <span className={"chip " + (mic === false ? "red" : mic ? "green" : "amber")}>{mic === false ? "Blocked in Windows" : mic ? "Allowed" : "Checking…"}</span>
          {mic === false && <button className="btn sm" onClick={() => invoke("open_mic_privacy").catch(toastError)}>Open Windows settings</button>}
        </div>
        <p className="small">EsyType needs the microphone to hear you. Windows asks for nothing else: typing into your apps needs no permission.</p>
      </section>}

      {is("models") && <section className="panel" id="set-storage">
        <h2>Storage</h2>
        <div className="row">
          <label className="field" style={{ flex: 1 }}>
            <span>Folder for speech models</span>
            <input type="text" value={folder} onChange={(e) => setFolder(e.target.value)} style={{ width: "100%" }} />
          </label>
          <button className="btn" style={{ alignSelf: "end" }} disabled={moving || !folder || folder === status.models_dir}
            onClick={async () => {
              setMoving(true);
              try { toast(await invoke<string>("set_models_dir", { path: folder })); await refresh(); }
              catch (e) { toastError(e); }
              setMoving(false);
            }}>{moving ? "Moving…" : "Move models here"}</button>
        </div>
        <p className="small">Now: {status.models_dir}. Downloaded models are moved and checked before the old copies are deleted; future downloads go here. {Math.round(hw.free_disk_mb / 1024)} GB free on this drive.</p>
      </section>}

      {is("privacy") && <div className="privacy-intro">
        <p className="statement">Nothing leaves this PC.</p>
        <p className="small">No account, no cloud, no analytics. Your voice is turned into text on this PC and never recorded to disk; History, Dictionary, Snippets and notes stay in EsyType’s folder until you delete them.</p>
      </div>}

      {is("privacy") && <section className="panel" id="set-privacy">
        <h2>Data and privacy</h2>
        <p className="small"><Icon name="lock" size={14} /> Dictation runs on this PC. Your voice is never recorded to disk, and nothing you say or write is sent anywhere, unless you send a message to EsyAI from Help & contact.</p>
        <dl className="facts">
          <div><dt>Settings, History, Dictionary, Snippets, notes · {size(status.data_bytes)}</dt><dd>{status.data_dir}</dd><dd><button className="btn sm" onClick={() => invoke("open_folder", { which: "data" }).catch(toastError)}>Open folder</button></dd></div>
          <div><dt>Speech models · {size(status.models_bytes)}</dt><dd>{status.models_dir}</dd><dd><button className="btn sm" onClick={() => invoke("open_folder", { which: "models" }).catch(toastError)}>Open folder</button></dd></div>
        </dl>
        <HistoryPrivacy settings={s} save={save} />
        <DataTools status={status} refresh={refresh} />
      </section>}

      {is("help") && <Help />}

      {is("about") && <section className="panel about" id="set-about">
        <img src={iconUrl} width={60} height={60} alt="" className="about-icon" />
        <p className="empty-title">EsyType</p>
        <p className="small">Version {status.version}</p>
        <p>Private voice typing by EsyAI. Make Life Esy.</p>
        <p><a href="#" onClick={(e) => { e.preventDefault(); invoke("open_website").catch(toastError); }}>esyai.co.uk</a></p>
        <p className="small">Runs on this PC. It uses the internet only to download the speech model you choose (from a fixed address, checked before use), to check once a day for a newer EsyType (unless you turn it off), and to send a message you write in Help & contact. No account.</p>
        <Updates s={s} save={save} version={status.version} />
        <button className="btn" onClick={openSetup}>Run setup again</button>
        <p className="small">Walks through the first-run steps with your current choices. Nothing is deleted or reset.</p>
        <details className="small acknowledgements">
          <summary>Acknowledgements</summary>
          <p>EsyType is built with open-source software. Thank you to their authors.</p>
          <ul>
            <li>Tauri: MIT or Apache-2.0</li>
            <li>whisper.cpp (through whisper-rs): MIT</li>
            <li>Whisper speech models by OpenAI: MIT</li>
            <li>TinyASR by Telegram (the Fast model and its code): Apache-2.0</li>
            <li>Silero VAD (finds speech): MIT</li>
            <li>React: MIT</li>
            <li>Instrument Serif font: SIL Open Font License 1.1</li>
            <li>cpal (audio): Apache-2.0</li>
            <li>SQLite (through rusqlite): public domain; rusqlite: MIT</li>
            <li>windows-rs, serde, reqwest, arboard, sysinfo, sha2: MIT or Apache-2.0</li>
          </ul>
          <p>MIT License: Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the “Software”), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions: The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software. THE SOFTWARE IS PROVIDED “AS IS”, WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.</p>
          <p>Apache-2.0: Licensed under the Apache License, Version 2.0; you may not use these files except in compliance with the License. Software distributed under the License is distributed on an “AS IS” basis, without warranties or conditions of any kind.</p>
        </details>
      </section>}
    </>
  );
}
