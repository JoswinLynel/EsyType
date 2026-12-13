"""Long dictations (0.14 milestone): 2, 5 and 10 minute recordings, made from the accuracy clips (five voices, known text).

    python -I long.py build <audio dir>               writes <audio dir>\\long\\long-{120,300,600}.f32 and long.json
    python -I long.py score <long.json> <result.jsonl>...   scores stt-bench output (ESYTYPE_BENCH_APP=1)

Each recording is the clips in order (voices taken in turn), with 0.4 s of silence between them; the 2-minute one is the
start of the 5-minute one, which is the start of the 10-minute one. Per result line: word errors (WER, with S/D/I),
4-word runs said again within 30 words, beyond the script's own (repeats: a Whisper loop), the longest run of script words missing (dropped
text), time and real-time factor, CPU cores used and the process's peak memory. Clips scored one by one (the
`short` lines, the 2-minute recording's clips) give the same audio's word errors when it is not one long recording.
"""
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, r"D:\AI Projects\Tools\bench\scripts")
from wer import norm  # noqa: E402

HERE = Path(__file__).parent
VOICES = ["david", "hazel", "heera", "ravi", "zira"]
GAP = 0.4
LENGTHS = [120, 300, 600]


def build(audio: Path):
    sentences = json.loads((HERE / "sentences.json").read_text(encoding="utf-8"))
    out = audio / "long"
    out.mkdir(exist_ok=True)
    pcm, ref, clips, k = bytearray(), [], [], 0
    gap = bytes(int(GAP * 16000) * 4)
    sets = {}
    for target in LENGTHS:
        while len(pcm) / 4 / 16000 < target:
            s = sentences[k % len(sentences)]
            voice = VOICES[(k // len(sentences) + k) % len(VOICES)]
            f = audio / "accuracy" / f"{voice}-{s['id']}.f32"
            k += 1
            if not f.exists():
                continue
            pcm += f.read_bytes() + gap
            ref.append(s["ref"])
            clips.append(str(f))
        (out / f"long-{target}.f32").write_bytes(pcm)
        sets[str(target)] = {"file": str(out / f"long-{target}.f32"), "seconds": round(len(pcm) / 4 / 16000, 1), "reference": " ".join(ref), "clips": list(clips)}
    (out / "long.json").write_text(json.dumps(sets, indent=1), encoding="utf-8")
    for t, v in sets.items():
        print(f"long-{t}: {v['seconds']} s, {len(v['clips'])} clips")


def align(r, h):
    """Substitutions, deletions, insertions and the longest run of reference words deleted, for word lists r -> h."""
    n, m = len(r), len(h)
    d = [[0] * (m + 1) for _ in range(n + 1)]
    for i in range(n + 1):
        d[i][0] = i
    for j in range(m + 1):
        d[0][j] = j
    for i in range(1, n + 1):
        ri, row, up = r[i - 1], d[i], d[i - 1]
        for j in range(1, m + 1):
            row[j] = min(up[j] + 1, row[j - 1] + 1, up[j - 1] + (ri != h[j - 1]))
    i, j, s, de, ins, run, longest = n, m, 0, 0, 0, 0, 0
    while i or j:
        if i and j and d[i][j] == d[i - 1][j - 1] + (r[i - 1] != h[j - 1]):
            s += r[i - 1] != h[j - 1]
            i, j, run = i - 1, j - 1, 0
        elif i and d[i][j] == d[i - 1][j] + 1:
            de, i, run = de + 1, i - 1, run + 1
            longest = max(longest, run)
        else:
            ins, j, run = ins + 1, j - 1, 0
    return s, de, ins, longest


def repeats(r, h, near=30):
    """4-word runs said again within `near` words (how a Whisper loop looks), beyond those the script itself has. The
    script repeats its sentences minutes apart, so counting all repeats would flag every misheard name."""
    def loops(w):
        g = [" ".join(w[i:i + 4]) for i in range(len(w) - 3)]
        return sum(1 for i in range(len(g)) if g[i] in g[max(0, i - near):i])
    return max(0, loops(h) - loops(r))


def score(sets_file: Path, results):
    sets = json.loads(sets_file.read_text(encoding="utf-8"))
    key = lambda f: os.path.normcase(os.path.normpath(f))
    by_file = {key(v["file"]): (t, v) for t, v in sets.items()}
    refs = {}
    for s in json.loads((HERE / "sentences.json").read_text(encoding="utf-8")):
        refs[s["id"]] = s["ref"]
    print(f"{'model':8} {'audio':>7} {'WER':>6} {'S/D/I':>11} {'rep':>4} {'drop':>5} {'time s':>8} {'RTF':>6} {'cores':>6} {'peak MB':>8}")
    for res in results:
        lines = [json.loads(l) for l in Path(res).read_text(encoding="utf-8-sig").splitlines() if l.strip()]
        peak = next((l["peak_ws_mb"] for l in lines if l.get("summary")), None)
        model = Path(next((l["model"] for l in lines), "?")).stem.replace("ggml-", "")
        short = [l for l in lines if not l.get("summary") and key(l["clip"]) not in by_file]
        if short:  # clips one by one: their word errors together, against the same audio as one recording
            r = [w for l in short for w in norm(refs[Path(l["clip"]).stem.split("-", 1)[1]])]
            h = [w for l in short for w in norm(l["text"])]
            s, de, ins, lo = align(r, h)
            t = sum(l["transcribe_s"] for l in short)
            a = sum(l["audio_s"] for l in short)
            print(f"{model:8} {a:6.0f}s {(s + de + ins) / len(r):6.1%} {f'{s}/{de}/{ins}':>11} {repeats(r, h):4} {lo:5} {t:8.1f} {t / a:6.2f} {'':>6} {peak or 0:8.0f}  ({len(short)} clips one by one)")
        for l in lines:
            if l.get("summary") or key(l["clip"]) not in by_file:
                continue
            _, v = by_file[key(l["clip"])]
            r, h = norm(v["reference"]), norm(l["text"])
            s, de, ins, lo = align(r, h)
            print(f"{model:8} {l['audio_s']:6.0f}s {(s + de + ins) / len(r):6.1%} {f'{s}/{de}/{ins}':>11} {repeats(r, h):4} {lo:5} {l['transcribe_s']:8.1f} {l['rtf']:6.2f} {l['cpu_cores_avg']:6.2f} {peak or 0:8.0f}")


if __name__ == "__main__":
    if sys.argv[1] == "build":
        build(Path(sys.argv[2]))
    elif sys.argv[1] == "score":
        score(Path(sys.argv[2]), sys.argv[3:])
    elif sys.argv[1] == "test":  # self-check
        assert align("a b c d e".split(), "a b x e".split()) == (1, 1, 0, 1)
        assert align("a b c d e f".split(), "a f".split())[1:] == (4, 0, 4)
        assert repeats("a b c d e".split(), "a b c d a b c d".split()) == 1
        assert repeats("a b c d".split() + ["x"] * 40 + "a b c d".split(), "a b c d".split() + ["x"] * 40 + "a b c d".split()) == 0
        print("long.py self-check ok")
