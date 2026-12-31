// The Fast model's download and switching in the e2e build: a damaged download is refused and removed; a good one
// (from a local server, never the internet) is checked, becomes the active model and loads; then Base and Fast are
// switched inside the running app; a model not in use is deleted (the one in use cannot be). Own data folder; nothing is
// typed anywhere.
// Run: node bench/e2e/fast-switch.mjs [exe] [en-ru-uk.tzf.gz]
import { spawn } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readdirSync, rmSync, writeFileSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const exe = process.argv[2] ?? "D:/AI Projects/Tools/e2e/bin/esytype-e2e.exe";
const model = process.argv[3] ?? "D:/AI Projects/Tools/tinyasr/src-c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models/en-ru-uk.tzf.gz";
const work = "D:/AI Projects/Tools/e2e", base = "D:/AI Projects/Tools/bench/models/ggml-base.en-q5_1.bin";
const server = fileURLToPath(new URL("./model-server.py", import.meta.url));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let pass = 0, fail = 0;
const check = (name, ok, detail = "") => { ok ? pass++ : fail++; console.log(`${name.padEnd(58)} ${ok ? "PASS" : "FAIL"}  ${detail}`); };

// Two local servers: one with the real file, one with a copy damaged in the middle (same size).
const good = join(work, "fast-serve-good"), bad = join(work, "fast-serve-bad"), models = join(work, "fast-switch-models");
for (const d of [good, bad, models]) { rmSync(d, { recursive: true, force: true }); mkdirSync(d, { recursive: true }); }
copyFileSync(model, join(good, "en-ru-uk.tzf.gz"));
const broken = readFileSync(model); broken[broken.length >> 1] ^= 0xff; writeFileSync(join(bad, "en-ru-uk.tzf.gz"), broken);
copyFileSync(base, join(models, "ggml-base.en-q5_1.bin"));
const servers = [spawn("python", ["-I", server, good, "8771"], { stdio: "ignore" }), spawn("python", ["-I", server, bad, "8772"], { stdio: "ignore" })];

async function withApp(url, steps) {
  const lad = join(work, "localappdata-fastswitch"), data = join(lad, "EsyAI/EsyType"), port = 9336;
  rmSync(lad, { recursive: true, force: true }); mkdirSync(data, { recursive: true });
  writeFileSync(join(data, "settings.json"), JSON.stringify({ model: "base", models_dir: models, ptt: "Ctrl+F8", toggle: "Ctrl+F7", start_with_windows: false, meet_detect: false, update_check: false, setup_done: true }));
  const app = spawn(exe, ["--minimized"], { env: { ...process.env, LOCALAPPDATA: lad, ESYTYPE_MODEL_BASE_URL: url, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` }, stdio: "ignore" });
  let ws;
  try {
    let main;
    for (let i = 0; i < 60 && !main; i++) { await sleep(1000); try { main = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === "page" && /^https?:\/\/tauri\.localhost\/?$/.test(t.url)); } catch {} }
    ws = new WebSocket(main.webSocketDebuggerUrl); await new Promise((r) => (ws.onopen = r));
    let id = 0; const pending = new Map();
    ws.onmessage = (m) => { const d = JSON.parse(m.data); pending.get(d.id)?.(d.result ?? d); pending.delete(d.id); };
    const send = (method, params = {}) => new Promise((r) => { const n = ++id; pending.set(n, r); ws.send(JSON.stringify({ id: n, method, params })); });
    const call = async (cmd, args = {}) => (await send("Runtime.evaluate", { expression: `window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)}).then((v) => ({ ok: v }), (e) => ({ err: String(e) }))`, awaitPromise: true, returnByValue: true })).result?.value;
    const status = async () => (await call("get_status")).ok;
    const until = async (f, secs) => { for (let i = 0; i < secs * 4; i++) { const s = await status(); if (f(s)) return s; await sleep(250); } return status(); };
    await until((s) => s?.loaded === "base", 60);
    const js = async (expr) => (await send("Runtime.evaluate", { expression: `(async () => { ${expr} })()`, awaitPromise: true, returnByValue: true })).result?.value;
    await steps({ call, status, until, js });
  } finally { ws?.close(); app.kill(); await sleep(1500); rmSync(join(work, "localappdata-fastswitch"), { recursive: true, force: true }); }
}
const fastOf = (s) => s.models.find((e) => e.model.id === "fast");

try {
  await withApp("http://127.0.0.1:8772", async ({ call, until }) => {
    const r = await call("download_model", { id: "fast" });
    const s = await until((s) => !s.downloading, 120);
    check("Damaged download: refused", r.ok === null && !fastOf(s).installed && s.loaded === "base", `installed=${fastOf(s).installed}, loaded=${s.loaded}`);
    check("Damaged download: nothing left in the models folder", !readdirSync(models).some((f) => f.startsWith("en-ru-uk")), readdirSync(models).join(", "));
  });
  await withApp("http://127.0.0.1:8771", async ({ call, until, js }) => {
    const t = Date.now();
    await call("download_model", { id: "fast" });
    let s = await until((s) => s.loaded === "fast", 180);
    check("Good download: checked, active and loaded", fastOf(s).installed && s.loaded === "fast" && s.settings.model === "fast", `${((Date.now() - t) / 1000).toFixed(1)} s, loaded=${s.loaded}`);
    check("Good download: file kept packed, as checked", existsSync(join(models, "en-ru-uk.tzf.gz")) && !existsSync(join(models, "en-ru-uk.tzf.gz.partial")));
    for (const m of ["base", "fast", "base"]) {
      await call("save_settings", { new: { ...s.settings, model: m } });
      s = await until((x) => x.loaded === m, 60);
      check(`Switch in the running app to ${m}`, s.loaded === m, `loaded=${s.loaded}`);
    }
    // Delete (owner, 31 Dec 2026): Base is in use now, Fast is not.
    const refused = await call("delete_model", { id: "base" });
    check("Delete: the model in use is refused", refused.err && existsSync(join(models, "ggml-base.en-q5_1.bin")), refused.err ?? "deleted");
    await js(`[...document.querySelectorAll(".side-nav button")].find((b) => b.textContent.trim() === "Settings").click()`); await sleep(700);
    await js(`[...document.querySelectorAll(".settings-panel nav button")].find((b) => b.textContent.trim() === "Models").click()`); await sleep(700);
    const order = await js(`return [...document.querySelectorAll(".settings-panel .card .name")].map((e) => e.textContent).join(", ")`);
    check("Cards in order Fast, Base, Small, Tiny", order === "Fast, Base, Small, Tiny", order);
    const tags = await js(`return [...document.querySelectorAll(".settings-panel .card")].map((c) => c.querySelector(".name").textContent + ": " + [...c.querySelectorAll(".badge")].map((b) => b.textContent).join(" + ")).join("; ")`);
    check("Tags: Fast best, the PC's Whisper pick, Active", tags.startsWith("Fast: Best · Recommended;") && /Recommended for this PC/.test(tags) && /Base: Active/.test(tags), tags);
    const noDeleteActive = await js(`return ![...document.querySelectorAll(".settings-panel button")].some((b) => b.textContent.trim() === "Delete Base")`);
    await js(`[...document.querySelectorAll(".settings-panel .card")].find((c) => c.querySelector(".name").textContent === "Fast").click()`); await sleep(400);
    const hasDelete = await js(`const b = [...document.querySelectorAll(".settings-panel button")].find((b) => b.textContent.trim() === "Delete Fast"); b?.click(); return !!b`); await sleep(600);
    check("Delete: offered for Fast, not for Base in use", noDeleteActive && hasDelete);
    await js(`[...document.querySelectorAll(".dialog button")].find((b) => b.textContent.trim() === "Delete Fast").click()`);
    s = await until((x) => !fastOf(x).installed, 10);
    check("Delete: Fast removed after confirming, Base still active", !existsSync(join(models, "en-ru-uk.tzf.gz")) && s.loaded === "base", readdirSync(models).join(", "));
  });
} finally {
  servers.forEach((p) => p.kill());
  for (const d of [good, bad, models]) rmSync(d, { recursive: true, force: true });
}
console.log(`${pass} of ${pass + fail} checks passed`);
process.exit(fail ? 1 : 0);
