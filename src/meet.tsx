import { Fragment, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ask, Empty, exported, Icon, NoMatch, SearchBox, toast, toastError } from "./ui";
import type { Settings } from "./settings";

/** One side of the meeting, as the session reports it. */
type Side = { device: string | null; level: number; live: boolean; note: string | null };
type Line = { source: "you" | "others"; start_ms: number; text: string };
type State = { status: "idle" } | { status: "recording" | "paused"; id: number; app: string | null; elapsed_ms: number; you: Side; others: Side; lines: Line[]; behind: number; echo: number };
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

/** A level meter for one side: speech RMS is about 0.02-0.1, shown ×8 like the pill. */
function Meter({ label, side }: { label: string; side: Side }) {
  const v = Math.min(1, side.level * 8);
  return (
    <div className="meet-side">
      <div className="meet-side-head">
        <span className="switch-title">{label}</span>
        <span className="small">{side.live ? side.device : "Not available"}</span>
      </div>
      <div className="meet-meter" role="meter" aria-label={`${label} level`} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(v * 100)}>
        <span style={{ width: `${Math.round(v * 100)}%` }} />
      </div>
      {!side.live && side.note && <p className="small meet-warn">{side.note}</p>}
    </div>
  );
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
export function MeetPage({ settings }: { settings: Settings }) {
  const names: Names = { you: settings.meet_you.trim() || "You", others: settings.meet_others.trim() || "Others" };
  const [st, setSt] = useState<State>({ status: "idle" });
  const [list, setList] = useState<Meeting[]>([]);
  const [query, setQuery] = useState("");
  const search = useRef("");
  const [open, setOpen] = useState<{ id: number; lines: Line[] } | null>(null);
  const toggle = (id: number) => open?.id === id ? setOpen(null) : invoke<Line[]>("meet_lines", { id }).then((lines) => setOpen({ id, lines })).catch(toastError);
  const refresh = () => {
    invoke<State>("meet_state").then(setSt).catch(() => {});
    invoke<Meeting[]>("meet_list", { query: search.current }).then(setList).catch(() => {});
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
  return (
    <>
      {st.status === "idle" ? (
        <section className="panel meet-start">
          <h2>Transcribe a meeting</h2>
          <p className="small">EsyMeet listens to your microphone (You) and to what your PC plays (Others), on this PC only. Let people know you're transcribing.</p>
          <p className="small">The transcript is saved on this PC as the meeting runs. No audio is kept.</p>
          <p className="small">Use headphones if you can. Through speakers your microphone also hears the others; EsyMeet skips that echo, but headphones keep your side clean.</p>
          <div className="row"><button className="btn primary" onClick={() => act("meet_session_start")}>Start transcription</button></div>
        </section>
      ) : (
        <section className="panel meet-live" aria-label="Meeting in progress">
          <div className="meet-live-head">
            <span className={"pill-dot " + (st.status === "recording" ? "rec" : "")} aria-hidden="true" />
            <span className="switch-title">{st.status === "recording" ? "Recording" : "Paused"}{st.app ? ` · ${st.app}` : ""}</span>
            <span className="meet-clock" aria-label={`Time recorded ${clock(st.elapsed_ms)}`}>{clock(st.elapsed_ms)}</span>
          </div>
          <div className="meet-sides">
            <Meter label={names.you} side={st.you} />
            <Meter label={names.others} side={st.others} />
          </div>
          {st.behind > 2 && <p className="small" role="status">Catching up: {st.behind} pieces waiting.</p>}
          {st.echo > 0 && <p className="small" role="status">Echo skipped: {st.echo} {st.echo === 1 ? "piece" : "pieces"} where your microphone heard the speakers.</p>}
          <Lines lines={st.lines} names={names} live />
          <div className="row">
            {st.status === "recording"
              ? <button className="btn" onClick={() => act("meet_pause")}>Pause</button>
              : <button className="btn" onClick={() => act("meet_resume")}>Resume</button>}
            <button className="btn primary" onClick={() => act("meet_stop")}>Stop</button>
          </div>
        </section>
      )}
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
                <button className="btn" aria-expanded={open?.id === m.id} onClick={() => toggle(m.id)}>{open?.id === m.id ? "Hide transcript" : "Transcript"}</button>
              </li>
              {open?.id === m.id && (
                <li className="meet-past">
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
