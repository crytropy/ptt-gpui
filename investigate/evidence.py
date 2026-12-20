import re
import statistics
import sys
sys.path.insert(0, sys.argv[0].rsplit("/", 1)[0])
from analyze import parse, frames_of, name_of, ms, OVER
from collections import Counter

NEW_SIZE = 10_000
WAIT = 8_000
SAME_IN_EVERY_RUN = ("processor:", "graphics:")


def quartiles(values):
    values = sorted(values)
    pick = lambda p: values[min(len(values) - 1, int(len(values) * p))]
    return "/".join(ms(pick(p)) for p in (0.25, 0.5, 0.75, 0.95))


def draws_a_new_size(frame):
    return any(m["element"].get("text", 0) > NEW_SIZE for m in frame["messages"])


def outside_our_element(frame):
    size = sum(m["took"] for m in frame["sizes"])
    paint = sum(m["took"] - m["element"].get("paint", 0) - m["element"].get("prepaint", 0) for m in frame["paints"])
    return size, paint


def waits_of(first):
    new_sizes = [i for i, f in enumerate(first) if draws_a_new_size(f)]
    waits = []
    for i, f in enumerate(first):
        size, paint = outside_our_element(f)
        if max(size, paint) > WAIT and i > new_sizes[1]:
            before = max(n for n in new_sizes if n <= i)
            waits.append((i, max(size, paint), "WM_SIZE" if size >= paint else "WM_PAINT", i - before))
    return new_sizes, waits


def kept(run):
    return [line for line in run["summary"] if not line.startswith(SAME_IN_EVERY_RUN + ("exit 0", "MEASURE DONE", "####", "commit"))]


def zooming(run, with_waits):
    trace = run["traces"]["zooming"]
    frames = frames_of(trace)
    first, rest = frames[:160], frames[160:]
    lines = [f"== round {run['round']}, {run['build']}, {run['mode']}, {run['at']}"] + kept(run)
    over = [i for i, f in enumerate(first) if f["work"] > OVER]
    drawing = [i for i in over if draws_a_new_size(first[i])]
    others = [i for i in over if not draws_a_new_size(first[i])]
    new_sizes, waits = waits_of(first)
    lines.append(f"  trace: a new font size is drawn in frames {new_sizes}")
    lines.append(f"  trace: over 16.7 ms in the first pass: {len(over)} = {len(drawing)} that draw a new font size + {len(others)} others {others}")
    if with_waits:
        lines.append(f"  trace: waits over 8 ms outside our element, after frame {new_sizes[1]}: " + "; ".join(
            f"frame {i} {ms(took)} ms in {where} ({after} after a new font size)" for i, took, where, after in waits))
    else:
        lines.append(f"  trace: waits over 8 ms outside our element, after frame {new_sizes[1]}: {len(waits)}, {ms(min(w[1] for w in waits))} to {ms(max(w[1] for w in waits))} ms, {dict(sorted(Counter(w[3] for w in waits).items()))} frames after a new font size")
    paints = dict(sorted(Counter(len(f["paints"]) for f in rest).items()))
    element = lambda f: sum(m["element"].get("paint", 0) + m["element"].get("prepaint", 0) for m in f["messages"])
    lines.append(f"  trace: after the first pass, WM_PAINT in a frame {paints}; 25%/median/75%/95% in ms: WM_SIZE {quartiles(sum(m['took'] for m in f['sizes']) for f in rest)}, WM_PAINT {quartiles(sum(m['took'] for m in f['paints']) for f in rest)}, of that our element {quartiles(element(f) for f in rest)}")
    return lines


def pooled(runs):
    by_mode = {}
    for run in runs:
        by_mode.setdefault(run["mode"], []).append(run)
    lines = []
    for mode, group in by_mode.items():
        over, drawing, counts, waits, sizes = [], [], [], [], []
        for run in group:
            frames = frames_of(run["traces"]["zooming"])
            first, rest = frames[:160], frames[160:]
            slow = [f for f in first if f["work"] > OVER]
            over.append(len(slow))
            drawing.append(sum(1 for f in slow if draws_a_new_size(f)))
            found = waits_of(first)[1]
            counts.append(len(found))
            waits.extend(found)
            sizes.append(statistics.median(sum(m["took"] for m in f["sizes"]) for f in rest))
        after = dict(sorted(Counter(w[3] for w in waits).items()))
        lines.append(f"{mode}, {len(group)} runs: over 16.7 ms in the first pass {over}, of them drawing a new font size {drawing}; "
                     f"waits over 8 ms in a run {counts}, all {len(waits)} of them: {ms(min(w[1] for w in waits))} to {ms(max(w[1] for w in waits))} ms, median {ms(statistics.median(w[1] for w in waits))} ms, "
                     f"frames after a new font size {after}; median WM_SIZE after the first pass, in ms: {[ms(size) for size in sizes]}")
    return lines


def steady(run, scenario, steps):
    trace = run["traces"][scenario]
    rest = frames_of(trace)[steps:]
    element = lambda f: sum(m["element"].get("paint", 0) + m["element"].get("prepaint", 0) for m in f["messages"])
    lines = [f"== round {run['round']}, {run['build']}, {run['mode']}, {run['at']}"] + kept(run)
    lines.append(f"  trace: after the first pass, 25%/median/75%/95% in ms: our element {quartiles(element(f) for f in rest)}, the rest of WM_PAINT {quartiles(f['work'] - element(f) for f in rest)}")
    return lines


def messages(run, start_frame, count):
    trace = run["traces"]["zooming"]
    events = []
    for m in trace["m"]:
        mark = {"N": " (starts a frame)", "A": " (added to the frame)", "-": ""}[m["counted"]]
        events.append((m["at"], 1, f"{'  ' * m['depth']}WM_{name_of(m['message'])} took {m['took']} us{mark}"))
    for n in trace["n"]:
        text = {"played": "a step is played", "skipped": "(no step: the last one was under half a refresh ago)",
                "resize-begins": f"SetWindowPos to a client size of {' x '.join(n['rest'])} begins", "resize-ends": "SetWindowPos returns"}[n["what"]]
        events.append((n["at"], 0, f"-- {text}"))
    for e in trace["e"]:
        if e["name"] == "paint":
            events.append((e["at"], 2, f"      our element paints for {e['took']} us"))
    events.sort()
    plays = [at for at, _, text in events if text.startswith("-- a step is played")]
    lo, hi = plays[start_frame], plays[start_frame + count]
    lines = [f"== round {run['round']}, {run['build']}, {run['mode']}: frames {start_frame} and {start_frame + count - 1}, in milliseconds since the first step"]
    for at, _, text in events:
        if lo - 200 <= at < hi - 200:
            lines.append(f"  {(at - lo) / 1000:7.2f}  {text}")
    return lines


def plain(path, with_the_machine=False):
    lines = []
    seen_same = not with_the_machine
    for raw in open(path, encoding="utf-8"):
        line = raw.rstrip("\n")
        if line.startswith(SAME_IN_EVERY_RUN):
            if seen_same:
                continue
        if line.startswith("window:"):
            seen_same = True
        if line.startswith(("commit", "MEASURE DONE", "SPIN DONE", "####")) or line.startswith("T ") or not line.strip():
            continue
        lines.append(re.sub(r", busy: \[\]$", "", line))
    return lines


if __name__ == "__main__":
    what = sys.argv[1]
    if what == "plain":
        print("\n".join(plain(sys.argv[2], with_the_machine="--machine" in sys.argv)))
    elif what == "zooming":
        for run in parse(sys.argv[2]):
            print("\n".join(zooming(run, with_waits=run["round"] == 1)))
            print()
    elif what == "pooled":
        print("\n".join(pooled(parse(sys.argv[2]))))
    elif what == "steady":
        for run in parse(sys.argv[2]):
            print("\n".join(steady(run, sys.argv[3], int(sys.argv[4]))))
            print()
    elif what == "messages":
        for run in parse(sys.argv[2]):
            if run["round"] == 1 and run["build"] == "release":
                print("\n".join(messages(run, 300, 2)))
                print()
