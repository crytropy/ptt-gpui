import re
import statistics
import sys
from collections import Counter, defaultdict

WM = {0x0005: "SIZE", 0x000F: "PAINT", 0x0047: "POSCHANGED", 0x0046: "POSCHANGING",
      0x0083: "NCCALCSIZE", 0x0085: "NCPAINT", 0x0014: "ERASEBKGND", 0x0003: "MOVE",
      0x0024: "GETMINMAXINFO", 0x007E: "DISPLAYCHANGE", 0x02E0: "DPICHANGED",
      0x0086: "NCACTIVATE", 0x0006: "ACTIVATE", 0x0281: "IME_SETCONTEXT", 0x0282: "IME_NOTIFY",
      0x0084: "NCHITTEST", 0x0020: "SETCURSOR", 0x0200: "MOUSEMOVE", 0x031F: "DWMNCRENDERINGCHANGED",
      0x000D: "GETTEXT", 0x000E: "GETTEXTLENGTH", 0x007F: "GETICON", 0x003D: "GETOBJECT",
      0x0408: "GPUI_PRESENTABILITY"}

OVER = 16_667


def name_of(message):
    return WM.get(message, hex(message))


def parse(path):
    runs = []
    run = None
    trace = None
    for raw in open(path, encoding="utf-8-sig", errors="replace"):
        line = raw.rstrip("\r\n")
        header = re.match(r"== round (\d+), (\w+), ([\w-]+), (\S+)", line)
        if header:
            run = {"round": int(header[1]), "build": header[2], "mode": header[3],
                   "at": header[4].rstrip(","), "summary": [], "traces": {}}
            runs.append(run)
            continue
        if run is None:
            continue
        if line.startswith("T begin "):
            trace = {"m": [], "n": [], "e": [], "placement": None}
            run["traces"][line[8:]] = trace
        elif line.startswith("T end "):
            trace = None
        elif line.startswith("T ") and trace is not None:
            parts = line.split()
            if parts[1] == "m":
                trace["m"].append({"at": int(parts[2]), "took": int(parts[3]), "depth": int(parts[4]),
                                   "message": int(parts[5], 16), "counted": parts[6],
                                   "wparam": int(parts[7], 16), "lparam": int(parts[8], 16)})
            elif parts[1] == "n":
                trace["n"].append({"at": int(parts[2]), "what": parts[3], "rest": parts[4:]})
            elif parts[1] == "e":
                trace["e"].append({"at": int(parts[2]), "took": int(parts[3]), "name": parts[4]})
            elif parts[1] == "placement:":
                trace["placement"] = line[2:]
        elif line.strip():
            run["summary"].append(line)
    return runs


def frames_of(trace):
    timed = sorted((m for m in trace["m"] if m["counted"] in "NA"), key=lambda m: m["at"])
    frames = []
    for message in timed:
        if message["counted"] == "N":
            frames.append({"started": message["at"], "messages": []})
        if frames:
            frames[-1]["messages"].append(message)
    elements = sorted(trace["e"], key=lambda e: e["at"])
    for frame in frames:
        frame["work"] = sum(m["took"] for m in frame["messages"])
        frame["paints"] = [m for m in frame["messages"] if m["message"] == 0x000F]
        frame["sizes"] = [m for m in frame["messages"] if m["message"] == 0x0005]
        for message in frame["messages"]:
            inside = [e for e in elements if message["at"] <= e["at"] <= message["at"] + message["took"]]
            message["element"] = {e["name"]: e["took"] for e in inside}
    return frames


def median(values):
    values = list(values)
    return statistics.median(values) if values else float("nan")


def ms(micros):
    return f"{micros / 1000:.1f}"


def describe_frame(index, frame, steps):
    parts = []
    for message in frame["messages"]:
        kind = name_of(message["message"])
        text = f"{kind} {ms(message['took'])}"
        if message["element"]:
            element = message["element"]
            text += f" (text {ms(element.get('text', 0))}, paint {ms(element.get('paint', 0))}, prepaint {ms(element.get('prepaint', 0))})"
        text += f" @+{ms(message['at'] - frame['started'])}"
        parts.append(text)
    return f"    frame {index:3} step {index % steps:3} work {ms(frame['work']):>5} ms: " + "; ".join(parts)


def report(run, scenario="zooming", steps=160, verbose=True):
    trace = run["traces"].get(scenario)
    if trace is None:
        return
    frames = frames_of(trace)
    first, rest = frames[:steps], frames[steps:]
    print(f"\n#### round {run['round']} {run['build']} {run['mode']}  ({trace['placement']})")
    for line in run["summary"]:
        if line.startswith(scenario) or line.startswith("  "):
            print("   |", line)
    over = [(i, f) for i, f in enumerate(first) if f["work"] > OVER]
    print(f"  first pass: {len(first)} frames, {len(over)} over 16.7 ms, at steps {[i for i, _ in over]}")
    for which, group in (("first", first), ("rest", rest)):
        if not group:
            continue
        paints = Counter(len(f["paints"]) for f in group)
        sizes = Counter(len(f["sizes"]) for f in group)
        size_time = median(sum(m["took"] for m in f["sizes"]) for f in group)
        paint_time = median(sum(m["took"] for m in f["paints"]) for f in group)
        first_paint = median(f["paints"][0]["took"] for f in group if f["paints"])
        later_paint = median(sum(m["took"] for m in f["paints"][1:]) for f in group if len(f["paints"]) > 1)
        drawn = Counter(sum(1 for m in f["paints"] if "paint" in m["element"]) for f in group)
        element = median(sum(m["element"].get("paint", 0) + m["element"].get("prepaint", 0) for m in f["messages"]) for f in group)
        print(f"  {which}: work median {ms(median(f['work'] for f in group))}; WM_SIZE median {ms(size_time)}; WM_PAINT total median {ms(paint_time)}"
              f" (first {ms(first_paint)}, later {ms(later_paint)}); element median {ms(element)}")
        print(f"        WM_PAINT per frame {dict(sorted(paints.items()))}; WM_SIZE per frame {dict(sorted(sizes.items()))}; draws per frame {dict(sorted(drawn.items()))}")
    if verbose:
        for index, frame in over:
            print(describe_frame(index, frame, steps))
    return frames


if __name__ == "__main__":
    runs = parse(sys.argv[1])
    verbose = "-q" not in sys.argv
    for run in runs:
        report(run, verbose=verbose)
