import { Fragment, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ask, Banner, Empty, exported, Icon, NoMatch, SearchBox, Switch, toast, toastError } from "./ui";
import type { Settings } from "./settings";

/** One side of the meeting, as the session reports it. */
type Side = { device: string | null; level: number; live: boolean; note: string | null };
type Line = { source: "you" | "others"; start_ms: number; text: string };
type State = { status: "idle" } | { status: "recording" | "paused"; id: number; app: string | null; elapsed_ms: number; you: Side; others: Side; lines: Line[]; behind: number; echo: number; failed: number };
/** Per meeting, its pieces not transcribed yet (0.14): side, start and length (ms). */
type Failed = Record<string, [Line["source"], number, number][]>;
/** What the transcript calls each side (Settings > Meetings, 9.3). */
type Names = { you: string; others: string };
type Meeting = { id: number; title: string; app: string | null; started_at: number; ended_at: number | null; duration_ms: number; status: string; hit: string | null };

const clock = (ms: number) => {
  const t = Math.floor(ms / 1000), h = Math.floor(t / 3600), m = Math.floor((t % 3600) / 60), s = t % 60;
  return (h ? `${h}:${String(m).padStart(2, "0")}` : `${m}`) + `:${String(s).padStart(2, "0")}`;
};
const length = (ms: number) => {
  const m = Math.round(ms / 60000);
  return ms < 60000 ? `${Math.max(1, Math.round(ms / 1000))} s` : m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`;
};
const when = (t: number) => new Date(t).toLocaleString(undefined, { weekday: "short", day: "numeric", month: "short", hour: "numeric", minute: "2-digit" });

/** Dots in a side's wave: its last few seconds of level, newest on the right. */
const WAVE = 32;
const IDLE: Side = { device: null, level: 0, live: true, note: null };

/** One side's level as a row of dots that rise with speech (speech RMS is about 0.02-0.1, shown ×8 like the pill).
 *  Still dots while nothing is recorded: the microphone is not opened before Start. */
function Wave({ label, side, dots }: { label: string; side: Side; dots: React.RefObject<HTMLSpanElement | null> }) {
  // The dots change 20 times a second, drawn directly (useWaves), never through React or the accessibility tree: a
  // meter that fast only floods screen readers, and re-rendering the page that often froze UI Automation in tests.
  return (
    <div className="meet-side">
      <span className="switch-title">{label}{side.device && <span className="sr-only">, {side.device}</span>}</span>
      <span ref={dots} className="meet-wave" aria-hidden="true" title={side.device ?? undefined}>
        {Array.from({ length: WAVE }, (_, i) => <i key={i} />)}
      </span>
      {!side.live && <span className="small meet-warn">{side.note ?? "Not available"}</span>}
    </div>
  );
}

/** Moves both waves while recording: reads the two levels 20 times a second and stretches each round dot (a GPU transform,
 *  no layout), newest on the right. Back to still dots when recording stops. */
function useWaves(live: boolean) {
  const you = useRef<HTMLSpanElement>(null), others = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    const hist = [Array(WAVE).fill(0), Array(WAVE).fill(0)];
    const draw = () => [you, others].forEach((r, k) => r.current?.querySelectorAll("i").forEach((el, i) => {
      el.style.transform = `scaleY(${1 + Math.min(1, hist[k][i] * 8) * 7})`; // a 3 px dot, up to 24 px tall
    }));
    draw();
    if (!live) return;
    const t = setInterval(() => invoke<[number, number]>("meet_levels").then((l) => {
      l.forEach((v, k) => { hist[k].shift(); hist[k].push(v); });
      draw();
    }).catch(() => {}), 50);
    return () => { clearInterval(t); hist.forEach((h) => h.fill(0)); draw(); };
  }, [live]);
  return [you, others] as const;
}

/** A transcript: who, minutes:seconds into the meeting, and what was said. */
function Lines({ lines, names, live }: { lines: Line[]; names: Names; live?: boolean }) {
  return (
    <ol className="meet-lines" aria-label="Transcript" aria-live={live ? "polite" : undefined}>
      {lines.map((l, i) => (
        <li key={i} className="meet-line">
          <span className="meet-who">{names[l.source]}</span>
          <span className="meet-at">{clock(l.start_ms)}</span>
          <span className="meet-text">{l.text}</span>
        </li>
      ))}
    </ol>
  );
}

/** EsyMeet (plan 8.3): start, pause and stop a meeting session; its time and both sides' levels while it runs; the
 *  latest sessions, each with its saved transcript (9.2). No audio is kept. */
export function MeetPage({ settings, save: saveSetting }: { settings: Settings; save: (p: Partial<Settings>) => unknown }) {
  const names: Names = { you: settings.meet_you.trim() || "You", others: settings.meet_others.trim() || "Others" };
  const [st, setSt] = useState<State>({ status: "idle" });
  const [list, setList] = useState<Meeting[]>([]);
  const [query, setQuery] = useState("");
  const search = useRef("");
  const [open, setOpen] = useState<{ id: number; lines: Line[] } | null>(null);
  const [failed, setFailed] = useState<Failed>({});
  const openRef = useRef(open);
  openRef.current = open;
  const toggle = (id: number) => open?.id === id ? setOpen(null) : invoke<Line[]>("meet_lines", { id }).then((lines) => setOpen({ id, lines })).catch(toastError);
  const refresh = () => {
    invoke<State>("meet_state").then(setSt).catch(() => {});
    invoke<Meeting[]>("meet_list", { query: search.current }).then(setList).catch(() => {});
    invoke<Failed>("meet_failed").then(setFailed).catch(() => {});
    const o = openRef.current; // an open transcript gains the lines a retry saves
    if (o) invoke<Line[]>("meet_lines", { id: o.id }).then((lines) => setOpen((x) => x?.id === o.id ? { id: o.id, lines } : x)).catch(() => {});
  };
  const retry = (id: number) => invoke<number>("meet_retry", { id }).then((n) => toast(`Transcribing ${n} ${n === 1 ? "piece" : "pieces"} again.`)).catch(toastError);
  /** The notice for a meeting with pieces not transcribed: which ones, and Retry. */
  const notice = (id: number) => {
    const f = failed[id];
    if (!f?.length) return null;
    const at = f.slice(0, 6).map(([side, start]) => `${names[side]} ${clock(start)}`).join(", ") + (f.length > 6 ? ", …" : "");
    return <Banner tone="amber" action={<button className="btn sm" onClick={() => retry(id)}>Retry</button>}>
      {`${f.length} ${f.length === 1 ? "piece" : "pieces"} of this meeting could not be transcribed yet (${at}). Their audio is kept on this PC until they are, or the meeting is deleted.`}
    </Banner>;
  };
  // Search as you type (debounced, as in History).
  useEffect(() => { search.current = query; const t = setTimeout(refresh, 200); return () => clearTimeout(t); }, [query]); // eslint-disable-line react-hooks/exhaustive-deps
  const copy = (id: number, format: "txt" | "ai") => invoke("meet_copy", { id, format })
    .then(() => toast(format === "ai" ? "Copied for an AI assistant: paste it with your question." : "Transcript copied.")).catch(toastError);
  const save = (id: number, format: string) => invoke<string>("meet_export", { id, format }).then(exported).catch(toastError);
  const remove = async (m: Meeting) => {
    if (!await ask({ title: `Delete "${m.title}"?`, body: "Its transcript is deleted too. This can’t be undone.", action: "Delete", danger: true })) return;
    try { await invoke("meet_delete", { id: m.id }); setOpen(null); toast("Meeting deleted."); refresh(); } catch (e) { toastError(e); }
  };
  useEffect(() => {
    refresh();
    const un = listen("meet-state", refresh);
    return () => { un.then((f) => f()); };
  }, []);
  useEffect(() => {
    if (st.status === "idle") return;
    const t = setInterval(() => invoke<State>("meet_state").then(setSt).catch(() => {}), 250);
    return () => clearInterval(t);
  }, [st.status]);

  const act = (cmd: string) => invoke(cmd).then(refresh).catch(toastError);
  // The open session is shown above, live; the list is the ones before it.
  const past = st.status === "idle" ? list : list.filter((m) => m.id !== st.id);
  const live = st.status !== "idle";
  const [youDots, othersDots] = useWaves(live);
  return (
    <>
      {/* One card in every state (owner, 2 Dec): the time, Start or Pause and Stop, both sides' waves, the live
          transcript while recording, and whether to ask when a call starts. */}
      <section className={"panel meet-card" + (live ? " on" : "")} aria-label={live ? "Meeting in progress" : "Meeting transcription"}>
        <div className="meet-top">
          <span className={"pill-dot " + (st.status === "recording" ? "rec" : "")} aria-hidden="true" />
          <span className="meet-clock" aria-label={`Time recorded ${clock(live ? st.elapsed_ms : 0)}`}>{clock(live ? st.elapsed_ms : 0)}</span>
          {live && <span className="small meet-state">{st.status === "recording" ? "Recording" : "Paused"}{st.app ? ` · ${st.app}` : ""}</span>}
          <span className="meet-buttons">
            {!live && <button className="btn primary meet-go" aria-label="Start transcription" onClick={() => act("meet_session_start")}>Start</button>}
            {st.status === "recording" && <button className="btn" onClick={() => act("meet_pause")}>Pause</button>}
            {st.status === "paused" && <button className="btn" onClick={() => act("meet_resume")}>Resume</button>}
            {live && <button className="btn primary meet-go" onClick={() => act("meet_stop")}>Stop</button>}
          </span>
        </div>
        <div className="meet-sides">
          <Wave label={names.you} side={live ? st.you : IDLE} dots={youDots} />
          <Wave label={names.others} side={live ? st.others : IDLE} dots={othersDots} />
        </div>
        {live && st.behind > 2 && <p className="small" role="status">Catching up: {st.behind} pieces waiting.</p>}
        {live && st.echo > 0 && <p className="small" role="status">Echo skipped: {st.echo} {st.echo === 1 ? "piece" : "pieces"} where your microphone heard the speakers. Headphones avoid this.</p>}
        {live && st.failed > 0 && notice(st.id)}
        {live && <Lines lines={st.lines} names={names} live />}
        <div className="switch-row meet-ask">
          <span className="switch-title">Ask to transcribe when a call starts in Teams, Zoom, Slack or a browser</span>
          <Switch on={settings.meet_detect} set={(v) => saveSetting({ meet_detect: v })} label="Ask to transcribe when a call starts" />
        </div>
      </section>
      <section className="panel">
        <h2>Meeting history</h2>
        {(past.length > 0 || query) && <SearchBox label="Search meetings" placeholder="Search titles and transcripts" value={query} onChange={setQuery} />}
        {past.length === 0 ? (query ? <NoMatch query={query} clear={() => setQuery("")} /> : <Empty icon="meet" title="No meetings yet" text="Meetings you transcribe appear here." />) : (
          <ul className="entries lrows" aria-label="Meeting history">
            {past.map((m) => (
              <Fragment key={m.id}>
              <li className="lrow">
                <span className="ltile" aria-hidden="true"><Icon name="meet" size={15} /></span>
                <div className="lmain">
                  <span className="lwords"><b>{m.title}</b></span>
                  <span className="ldetails">{when(m.started_at)} · {length(m.duration_ms)}</span>
                  {query && m.hit && <span className="ldetails meet-hit">“{m.hit}”</span>}
                </div>
                {m.status !== "done" && <span className={"chip " + (m.status === "interrupted" ? "amber" : "green")}>{m.status === "interrupted" ? "Interrupted" : m.status === "paused" ? "Paused" : "Recording"}</span>}
                {failed[m.id]?.length > 0 && <span className="chip amber">Not all transcribed</span>}
                <button className="btn" aria-expanded={open?.id === m.id} onClick={() => toggle(m.id)}>{open?.id === m.id ? "Hide transcript" : "Transcript"}</button>
              </li>
              {open?.id === m.id && (
                <li className="meet-past">
                  {notice(m.id)}
                  {open.lines.length ? <Lines lines={open.lines} names={names} /> : <p className="small">Nothing was transcribed in this meeting.</p>}
                  <div className="row meet-actions">
                    {open.lines.length > 0 && <>
                      <button className="btn sm" onClick={() => copy(m.id, "txt")}>Copy</button>
                      <button className="btn sm" onClick={() => copy(m.id, "ai")}>Copy for AI</button>
                      {([["txt", "TXT"], ["md", "Markdown"], ["json", "JSON"]] as const).map(([f, label]) => (
                        <button key={f} className="btn sm tool" aria-label={`Export ${label}`} onClick={() => save(m.id, f)}><Icon name="export" size={14} />{label}</button>
                      ))}
                    </>}
                    {m.status !== "recording" && m.status !== "paused" && <button className="btn sm danger" onClick={() => remove(m)}>Delete</button>}
                  </div>
                </li>
              )}
              </Fragment>
            ))}
          </ul>
        )}
      </section>
    </>
  );
}
