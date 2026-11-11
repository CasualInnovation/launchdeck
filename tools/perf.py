#!/usr/bin/env python3
"""Measure launchdeck against the performance budgets in docs/architecture.md.

Usage:  python3 tools/perf.py [--no-build] [--json]

Needs: a Hyprland session (the app opens real windows on it), `wtype` and `hyprctl`. It builds
the release binary, runs the app in a sandbox (a temporary state directory and five throwaway git
projects, so your real projects and state are untouched), drives it with synthetic key presses,
and prints a table of measurement, budget and pass/fail. It measures:

  - cold start: process start to window shown, and to the first terminal output (3 runs)
  - project switch time (swap and next frame) and the first visit that starts a terminal
  - markdown: first document with a cold web process, a second plain document, a document with
    six Mermaid diagrams
  - memory (PSS, proportional share, of the app and its child processes): one terminal, five
    terminals (each printed 30,000 lines first, so its 10,000-line scrollback is full), with a Mermaid document open, after closing the documents
  - idle CPU with five projects loaded

Not measured here (needs a human): key-to-pixel feel compared with your normal terminal, and
scrolling smoothness of a long document.
"""
import json
import os
import pathlib
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
BIN = ROOT / "target/release/launchdeck"
CLK = os.sysconf("SC_CLK_TCK")


def run(cmd, **kw):
    return subprocess.run(cmd, check=False, capture_output=True, text=True, **kw)


def hypr(lua):
    run(["hyprctl", "dispatch", lua])


def focus_app():
    hypr('hl.dsp.focus({window="class:dev.launchdeck.Launchdeck"})')
    time.sleep(0.5)


def keys(*args):
    """One wtype process: a harmless shift tap first (the first key of a new virtual keyboard can be
    lost), then the given wtype arguments."""
    subprocess.run(["wtype", "-M", "shift", "-m", "shift", "-s", "300", *args], check=False)


def ctrl_alt(*args):
    return ["-M", "ctrl", "-M", "alt", *args, "-m", "alt", "-m", "ctrl"]


def children(pid):
    """pid and all its descendants."""
    parent = {}
    for p in os.listdir("/proc"):
        if p.isdigit():
            try:
                parent[int(p)] = int(pathlib.Path(f"/proc/{p}/stat").read_text().rsplit(")", 1)[1].split()[1])
            except (OSError, IndexError, ValueError):
                pass
    out = []
    for p in parent:
        q, n = p, 0
        while q and n < 12:
            if q == pid:
                out.append(p)
                break
            q, n = parent.get(q, 0), n + 1
    return out


def pss_mb(pid):
    """(total, {name: MB}) of PSS over the process tree."""
    total, names = 0, {}
    for p in children(pid):
        try:
            roll = pathlib.Path(f"/proc/{p}/smaps_rollup").read_text()
            kb = int(next(line for line in roll.splitlines() if line.startswith("Pss:")).split()[1])
            comm = pathlib.Path(f"/proc/{p}/comm").read_text().strip()
        except (OSError, StopIteration):
            continue
        total += kb
        if kb > 4096:
            names[comm] = names.get(comm, 0) + kb / 1024
    return total / 1024, names


def cpu_seconds(pid):
    t = 0
    for p in children(pid):
        try:
            f = pathlib.Path(f"/proc/{p}/stat").read_text().rsplit(")", 1)[1].split()
            t += int(f[11]) + int(f[12])
        except (OSError, IndexError, ValueError):
            pass
    return t / CLK


def idle_cpu(pid, seconds=10):
    a, t0 = cpu_seconds(pid), time.time()
    time.sleep(seconds)
    return (cpu_seconds(pid) - a) / (time.time() - t0) * 100


def make_sandbox(tmp):
    projects = []
    for i in range(1, 6):
        d = tmp / f"p{i}"
        (d / "docs").mkdir(parents=True)
        subprocess.run(["git", "-C", str(d), "init", "-q", "-b", "main"], check=False)
        (d / "README.md").write_text(f"# Project {i}\n")
        projects.append(d)
    docs = projects[0] / "docs"
    section = "## Section\n\nSome text with `code`, a [link](README.md) and **bold**.\n\n- item one\n- item two\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```rust\nfn main() {}\n```\n\n"
    body = "# A long document\n\n" + section * 34  # about 500 lines
    (docs / "plain.md").write_text(body)
    (docs / "plain2.md").write_text(body)
    shutil.copy(ROOT / "spikes/markdown/samples/mermaid-six.md", docs / "mm.md")
    shutil.copy(ROOT / "spikes/markdown/samples/pic.png", docs / "pic.png")
    state = tmp / "state/launchdeck"
    state.mkdir(parents=True)
    pins = [docs / "plain.md", docs / "plain2.md", docs / "mm.md"]
    (state / "state.toml").write_text(
        "version = 1\npins = [%s]\nprojects = [%s]\nselected = \"%s\"\n"
        % (", ".join(f'"{p}"' for p in pins), ", ".join(f'"{p}"' for p in projects), projects[0])
    )
    return projects, docs


def start_app(tmp, log):
    env = dict(os.environ, XDG_STATE_HOME=str(tmp / "state"), LAUNCHDECK_TIMING="1", LAUNCHDECK_TERMINAL_CMD="seq 1 30000; echo ready; sleep 3000")
    return subprocess.Popen([str(BIN)], env=env, stderr=open(log, "w"), stdout=subprocess.DEVNULL)


def stop_app(p):
    p.terminate()
    try:
        p.wait(5)
    except subprocess.TimeoutExpired:
        p.kill()
    time.sleep(1)


def grep(log, pattern):
    return [m for m in re.findall(pattern, pathlib.Path(log).read_text(errors="replace"))]


def main():
    if "--no-build" not in sys.argv:
        r = run(["mise", "exec", "--", "cargo", "build", "--release", "-p", "app"], cwd=ROOT)
        if r.returncode:
            sys.exit(r.stderr)
    if shutil.which("wtype") is None or shutil.which("hyprctl") is None:
        sys.exit("needs wtype and hyprctl")
    rows = []  # (area, measurement, budget, passed)

    def add(area, measured, budget, ok):
        rows.append((area, measured, budget, ok))

    tmp = pathlib.Path(tempfile.mkdtemp(prefix="launchdeck-perf-"))
    try:
        projects, docs = make_sandbox(tmp)

        # 1. cold start, three runs
        shown, prompt = [], []
        for i in range(3):
            log = tmp / f"start{i}.log"
            p = start_app(tmp, log)
            time.sleep(3)
            stop_app(p)
            shown += [int(x) for x in grep(log, r"window presented at (\d+) ms")]
            prompt += [int(x) for x in grep(log, r"first terminal output at (\d+) ms")]
        add("Cold start to window shown (median of 3)", f"{statistics.median(shown)} ms (max {max(shown)})", "< 300 ms", statistics.median(shown) < 300)
        add("Cold start to first terminal output (median of 3)", f"{statistics.median(prompt)} ms (max {max(prompt)})", "< 500 ms", statistics.median(prompt) < 500)

        # 2. main session
        log = tmp / "main.log"
        app = start_app(tmp, log)
        time.sleep(3.5)
        pid = app.pid
        focus_app()
        base, names = pss_mb(pid)
        one_terminal = base
        add("Memory, app with one terminal (PSS)", f"{base:.0f} MB", "native app < 150 MB", base < 150)

        # visit the other four projects (each starts its terminal), then switch back and forth
        for _ in range(4):
            keys(*ctrl_alt("-k", "Down"), "-s", "700")
        first_visits = [float(x) for x in grep(log, r"project switch: [\d.]+ ms to swap, ([\d.]+) ms to next frame")][:4]
        for i in range(10):
            keys(*ctrl_alt("-k", "Up" if i % 2 else "Down"), "-s", "250")
        time.sleep(1)
        switches = [float(x) for x in grep(log, r"project switch: [\d.]+ ms to swap, ([\d.]+) ms to next frame")][4:]
        # a measurement only counts if every key press registered
        if len(switches) == 10:
            add("Project switch to next frame (10 switches, median / max)", f"{statistics.median(switches):.1f} / {max(switches):.1f} ms", "< 50 ms", max(switches) < 50)
        else:
            add("Project switch to next frame", f"only {len(switches)} of 10 switches registered", "< 50 ms", False)
        if len(first_visits) == 4:
            add("First visit of a project, incl. starting its terminal (4 visits, max)", f"{max(first_visits):.1f} ms", "< 50 ms", max(first_visits) < 50)
        else:
            add("First visit of a project", f"only {len(first_visits)} of 4 visits registered", "< 50 ms", False)
        five, names = pss_mb(pid)
        extra = (five - one_terminal) / 4
        add("Memory, each extra terminal (PSS, from 4 more)", f"{extra:.1f} MB ({one_terminal:.0f} -> {five:.0f} MB)", "< 40 MB", len(first_visits) == 4 and extra < 40)
        cpu = idle_cpu(pid)
        add("Idle CPU, 5 projects loaded (10 s)", f"{cpu:.2f} %", "< 1 %", cpu < 1)

        # 3. markdown documents (pins: plain.md, plain2.md, mm.md)
        focus_app()
        keys(*ctrl_alt("f"), "-s", "400", "-k", "Return", "-s", "4000")  # plain.md, cold web process
        cold = grep(log, r"document ready: plain\.md in (\d+) ms")
        keys(*ctrl_alt("f"), "-s", "400", "-k", "Down", "-s", "300", "-k", "Return", "-s", "3000")  # plain2.md, web process warm
        warm = grep(log, r"document ready: plain2\.md in (\d+) ms")
        text_pss, text_names = pss_mb(pid)
        text_web = sum(v for k, v in text_names.items() if "WebKitWeb" in k)
        keys(*ctrl_alt("f"), "-s", "400", "-k", "Down", "-s", "300", "-k", "Down", "-s", "300", "-k", "Return", "-s", "5000")  # mm.md
        mm = grep(log, r"document ready: mm\.md in (\d+) ms \(page reports mm:(\d+)\)")
        if cold:
            add("Markdown: first document, cold web process (~500 lines)", f"{cold[0]} ms", "< 500 ms", int(cold[0]) < 500)
        else:
            add("Markdown: first document", "not measured (key press lost?)", "< 500 ms", False)
        if warm:
            add("Markdown: second document, web process warm (~500 lines)", f"{warm[0]} ms", "< 150 ms", int(warm[0]) < 150)
        else:
            add("Markdown: second document", "not measured (key press lost?)", "< 150 ms", False)
        add("Memory, text documents open: WebKit web process", f"{text_web:.0f} MB (app total {text_pss:.0f} MB)", "<= 200 MB", 0 < text_web <= 200)
        if mm:
            total_ms, mermaid_ms = int(mm[0][0]), int(mm[0][1])
            add("Mermaid: 6 diagrams, time per diagram", f"{mermaid_ms / 6:.0f} ms (page {total_ms} ms, mermaid run {mermaid_ms} ms)", "< 200 ms", mermaid_ms / 6 < 200)
        else:
            add("Mermaid document", "not measured (key press lost?)", "< 200 ms per diagram", False)
        with_docs, names = pss_mb(pid)
        webkit = sum(v for k, v in names.items() if "WebKit" in k)
        web = sum(v for k, v in names.items() if "WebKitWeb" in k)
        add("Memory, Mermaid document open: all WebKit processes", f"{webkit:.0f} MB (web process {web:.0f} MB, app total {with_docs:.0f} MB)", "<= 450 MB", webkit <= 450)

        # 4. close the three document tabs: the web process should go away
        focus_app()
        for _ in range(3):
            keys("-M", "ctrl", "-M", "shift", "w", "-m", "shift", "-m", "ctrl", "-s", "600")
        time.sleep(3)
        after, names = pss_mb(pid)
        web_left = sum(v for k, v in names.items() if "WebKitWeb" in k)
        add("Memory, after closing the documents: WebKit web process", f"{web_left:.0f} MB (total {after:.0f} MB)", "gone", web_left == 0)
        stop_app(app)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    if "--json" in sys.argv:
        print(json.dumps([dict(area=a, measured=m, budget=b, passed=ok) for a, m, b, ok in rows], indent=2))
    else:
        print("| Area | Measured | Budget | Result |\n|---|---|---|---|")
        for a, m, b, ok in rows:
            print(f"| {a} | {m} | {b} | {'pass' if ok else 'FAIL'} |")


if __name__ == "__main__":
    main()
