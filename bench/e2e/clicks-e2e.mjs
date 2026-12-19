// Real mouse clicks in the e2e build, through WebView2's debugging port (Chrome DevTools Protocol). A click lands on
// whatever is on top at that point, as with a mouse, so a dialog covered by other elements fails here although a
// UI Automation Invoke would still press its buttons. The window never needs to be in front, nothing is typed into
// other programs, and the test uses its own data folder. Copy writes the clipboard: the text there is put back.
// Run: node bench/e2e/clicks-e2e.mjs [exe]
import { spawn, execFileSync } from "node:child_process";
import { mkdirSync, rmSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const exe = process.argv[2] ?? "D:/AI Projects/Tools/e2e/bin/esytype-e2e.exe";
const work = "D:/AI Projects/Tools/e2e";
const lad = join(work, "localappdata-clicks"), data = join(lad, "EsyAI/EsyType"), db = join(data, "esytype.db");
const seedPy = fileURLToPath(new URL("./history-db.py", import.meta.url));
const port = 9333;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let pass = 0, fail = 0;
const check = (name, ok, detail = "") => { ok ? pass++ : fail++; console.log(`${name.padEnd(64)} ${ok ? "PASS" : "FAIL"}  ${detail}`); };
const ps = (cmd) => execFileSync("powershell", ["-NoProfile", "-Command", cmd], { encoding: "utf8" });

rmSync(lad, { recursive: true, force: true });
mkdirSync(data, { recursive: true });
writeFileSync(join(data, "settings.json"), JSON.stringify({ model: "base", models_dir: join(work, "restart-models"), ptt: "Ctrl+F8", toggle: "Ctrl+F7", start_with_windows: false, meet_detect: false, update_check: false }));
const clipFile = join(work, "clicks-clipboard.txt");
ps(`Get-Clipboard -Raw | Set-Content -NoNewline -Encoding utf8 '${clipFile}'`); // text only
const app = spawn(exe, [], { env: { ...process.env, LOCALAPPDATA: lad, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` }, stdio: "ignore" });

let ws, id = 0;
const pending = new Map();
const send = (method, params = {}) => new Promise((res, rej) => { const n = ++id; pending.set(n, { res, rej }); ws.send(JSON.stringify({ id: n, method, params })); });
const js = async (expr) => {
  const r = await send("Runtime.evaluate", { expression: `(async () => { ${expr} })()`, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
  return r.result.value;
};
/** A real click at the centre of the element (and its point must hit it, as a mouse would). */
async function click(selector, label) {
  const at = await js(`const el = [...document.querySelectorAll(${JSON.stringify(selector)})].find((e) => ${label ? `(e.getAttribute("aria-label") ?? e.textContent).trim() === ${JSON.stringify(label)}` : "true"});
    if (!el) return null; el.scrollIntoView({ block: "center" }); const r = el.getBoundingClientRect();
    const x = r.left + r.width / 2, y = r.top + r.height / 2, top = document.elementFromPoint(x, y);
    return { x, y, hit: el === top || el.contains(top), top: top ? top.tagName + "." + top.className : "nothing" };`);
  if (!at) return { found: false };
  await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: at.x, y: at.y });
  await sleep(150); // hover: the row's buttons fade in
  await send("Input.dispatchMouseEvent", { type: "mousePressed", x: at.x, y: at.y, button: "left", clickCount: 1 });
  await send("Input.dispatchMouseEvent", { type: "mouseReleased", x: at.x, y: at.y, button: "left", clickCount: 1 });
  await sleep(400);
  return { found: true, hit: at.hit, top: at.top };
}
/** Notices sit at the bottom for 6 s and are on top of what is under them: wait them out before measuring. */
async function noToasts() { for (let i = 0; i < 40 && (await js(`return document.querySelectorAll(".toast").length`)); i++) await sleep(250); }
const dialogOpen = () => js(`return !!document.querySelector('[role="dialog"]')`);
const page = async (name) => { await noToasts(); const r = await click(".side-nav button", name); await sleep(500); return r; };
/** Every button on the page whose centre another element covers. */
const covered = () => js(`return [...(document.querySelector('[aria-modal="true"]') ?? document).querySelectorAll("button")].filter((b) => { // with a window open, only its own buttons
    if (b.closest("details:not([open])")) return false; // folded away, not on screen
    if (!b.getClientRects().length) return false; // not displayed
    b.scrollIntoView({ block: "center" }); // below the fold counts too: scroll to it, as a person would
    const r = b.getBoundingClientRect(); if (!r.width || !r.height) return false;
    const t = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); return t && !(b === t || b.contains(t));
  }).map((b) => { const r = b.getBoundingClientRect(), t = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    return (b.getAttribute("aria-label") ?? b.textContent).trim() + " (under " + t.tagName.toLowerCase() + "." + String(t.className).split(" ")[0] + " at y " + Math.round(r.top) + " of " + innerHeight + ")"; })`);

async function editFlow(where, rowSel, editLabel, field, newText, saveLabel) {
  await noToasts();
  // Cancel: the sheet closes and nothing changes
  let c = await click(rowSel + " button", editLabel);
  check(`${where}: Edit opens the sheet`, c.found && (await dialogOpen()), c.found ? "" : "no Edit button");
  const sheet = await js(`const d = document.querySelector('[role="dialog"]'); if (!d) return null; const r = d.getBoundingClientRect();
    const pts = [[r.left + 30, r.top + 30], [r.left + r.width / 2, r.top + r.height / 2], [r.right - 30, r.bottom - 30]];
    return { onTop: pts.every(([x, y]) => d.contains(document.elementFromPoint(x, y))), inRow: !!d.closest("li") };`);
  check(`${where}: the sheet is on top of everything`, sheet?.onTop, sheet ? `inside a row: ${sheet.inRow}` : "");
  if (process.env.CLICKS_SHOT) writeFileSync(join(process.env.CLICKS_SHOT, `${where.toLowerCase()}-edit.png`), Buffer.from((await send("Page.captureScreenshot", { format: "png" })).data, "base64"));
  c = await click('[role="dialog"] button', "Cancel");
  check(`${where}: Cancel is clickable and closes the sheet`, c.hit && !(await dialogOpen()), c.hit ? "" : `covered by ${c.top}`);
  // Save: the new text is kept
  await click(rowSel + " button", editLabel);
  await js(`const f = document.querySelector('[role="dialog"] ${field}'); const set = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(f), "value").set;
    set.call(f, ${JSON.stringify(newText)}); f.dispatchEvent(new Event("input", { bubbles: true }));`);
  c = await click('[role="dialog"] button', saveLabel);
  let shown = false; // a save may take a moment: it writes, then the list reloads
  for (let i = 0; i < 15 && !shown; i++) { await sleep(200); shown = await js(`return document.body.innerText.includes(${JSON.stringify(newText)})`); }
  check(`${where}: Save is clickable, closes the sheet and keeps the text`, c.hit && !(await dialogOpen()) && shown, c.hit ? `text shown: ${shown}` : `covered by ${c.top}`);
}

try {
  // The debugging port and the app's database
  let targets = [];
  const isMain = (t) => t.type === "page" && /^https?:\/\/tauri\.localhost\/?(index\.html)?$/.test(t.url);
  for (let i = 0; i < 60 && !targets.some(isMain); i++) {
    await sleep(1000);
    try { targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json(); } catch { /* not up yet */ }
    if (process.env.CLICKS_DEBUG && i % 5 === 4) console.log(JSON.stringify(targets.map((t) => [t.type, t.url])));
  }
  const main = targets.find(isMain);
  if (!main) throw new Error("the app's window did not open a debugging port");
  for (let i = 0; i < 30 && !existsSync(db); i++) await sleep(500);
  for (const [t, d] of [["Are these accredited?", 0], ["Do you think the certification goes well with the job description?", 0], ["Collete.", 0], ["Hello from last week.", 3]])
    execFileSync("python", ["-I", seedPy, "seed", db, t, String(d)]);
  ws = new WebSocket(main.webSocketDebuggerUrl);
  await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
  ws.onmessage = (m) => { const d = JSON.parse(m.data); const p = pending.get(d.id); if (p) { pending.delete(d.id); d.error ? p.rej(new Error(d.error.message)) : p.res(d.result); } };
  await send("Runtime.enable");
  for (let i = 0; i < 40 && !(await js(`return document.querySelectorAll(".side-nav button").length > 5`)); i++) await sleep(500);
  await sleep(2000); // the first page's entrance animation
  await js(`const i = window.__TAURI_INTERNALS__.invoke;
    await i("dict_add", { kind: "word", term: "metoprolol", replacement: null });
    await i("snip_add", { trigger: "my address", body: "1 Test Street", mode: "whole" });`);

  if (process.env.CLICKS_DEBUG) console.log(JSON.stringify(targets.map((t) => [t.type, t.url, t.title])));
  // History
  const h = await page("History");
  check("History: page opens", h.hit, h.hit ? "" : `found: ${h.found}, covered by ${h.top}`);
  check("History: no button is covered", (await covered()).length === 0, (await covered()).join(", "));
  const copy = await click(".hrow button", "Copy");
  await sleep(300);
  const copied = ps("Get-Clipboard -Raw").trim();
  check("History: Copy is clickable and copies the text", copy.hit && copied.length > 0, `clipboard: "${copied.slice(0, 40)}"`);
  await editFlow("History", ".hrow", "Edit", "textarea", "Are these accredited? (edited)", "Save");
  await noToasts();
  const del = await click(".hrow button", "Delete");
  check("History: Delete asks first", del.hit && (await dialogOpen()));
  const no = await click('[role="dialog"] button', "Cancel");
  check("History: Cancel in the Delete question is clickable", no.hit && !(await dialogOpen()), no.hit ? "" : `covered by ${no.top}`);

  // Dictionary and Snippets
  check("Dictionary: page opens", (await page("Dictionary")).hit);
  check("Dictionary: no button is covered", (await covered()).length === 0, (await covered()).join(", "));
  await editFlow("Dictionary", ".lrow", "Edit", 'input[aria-label="Note"]', "a heart medicine", "Save");
  check("Snippets: page opens", (await page("Snippets")).hit);
  check("Snippets: no button is covered", (await covered()).length === 0, (await covered()).join(", "));
  await editFlow("Snippets", ".lrow", "Edit", "textarea", "2 Test Street, Flat 3", "Save");

  // Every other page: nothing covers a button
  for (const p of ["Dictation", "EsyMeet", "Insights", "Style", "Scratchpad"]) {
    const o = await page(p);
    if (!o.found) { check(`${p}: page opens`, false, "no sidebar button"); continue; }
    const cov = await covered();
    check(`${p}: no button is covered`, o.hit && cov.length === 0, o.hit ? cov.join(", ") : `its sidebar button was covered by ${o.top}`);
  }
  // Settings and Help & contact open over the page: every section's buttons
  for (const p of ["Settings", "Help & contact"]) {
    const o = await page(p);
    const sections = await js(`return [...document.querySelectorAll(".settings-nav button, .settings-panel nav button")].map((b) => b.textContent.trim())`);
    for (const sec of sections.length ? sections : [""]) {
      if (sec) await click(".settings-nav button, .settings-panel nav button", sec);
      const cov = await covered();
      check(`${p}${sec ? " > " + sec : ""}: no button is covered`, o.hit && cov.length === 0, o.hit ? cov.join(", ") : `covered by ${o.top}`);
    }
    await send("Input.dispatchKeyEvent", { type: "keyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
    await send("Input.dispatchKeyEvent", { type: "keyUp", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
    await sleep(500);
  }
} catch (e) {
  check("test ran to the end", false, e.message);
} finally {
  ws?.close();
  app.kill();
  ps(`$t = Get-Content -Raw -Encoding utf8 '${clipFile}' -ErrorAction SilentlyContinue; if ($t) { Set-Clipboard -Value $t } else { Set-Clipboard -Value $null }`);
  rmSync(clipFile, { force: true });
  await sleep(1500);
  rmSync(lad, { recursive: true, force: true });
  console.log(`\n${pass} of ${pass + fail} checks passed`);
  process.exitCode = fail ? 1 : 0;
}
