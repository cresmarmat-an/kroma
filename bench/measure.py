#!/usr/bin/env python3
"""Measures the same counter in each framework on Linux with X11 (needs python-xlib).

For every program: the time until its first letters are on the screen, the memory that is its own,
and the processor time it uses while nobody touches it.

    ./measure.py egui/target/release/counter-egui kroma/target/release/counter-kroma
"""

import os
import statistics
import subprocess
import sys
import time
from pathlib import Path

from Xlib import X, Xatom, display

RUNS = 10
SECONDS_TO_SETTLE = 3
SECONDS_AT_REST = 10
GIVE_UP_AFTER = 20
# An empty window has one or two colors. Letters with smooth edges have many.
COLORS_IN_LETTERS = 8
TICKS_PER_SECOND = os.sysconf("SC_CLK_TCK")


def open_windows(connection):
    atom = connection.intern_atom("_NET_CLIENT_LIST")
    windows = connection.screen().root.get_full_property(atom, Xatom.WINDOW)
    return set(windows.value) if windows else set()


def shows_letters(connection, window_id):
    window = connection.create_resource_object("window", window_id)
    size = window.get_geometry()
    width, height = min(size.width, 300), min(size.height, 160)
    picture = window.get_image(0, 0, width, height, X.ZPixmap, 0xFFFFFFFF).data
    pixels = {picture[start : start + 3] for start in range(0, len(picture), 4)}
    return len(pixels) >= COLORS_IN_LETTERS


def start(program, connection):
    """Opens the program and returns it with the milliseconds until its letters showed."""
    before = open_windows(connection)
    began = time.perf_counter()
    process = subprocess.Popen([program], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    while time.perf_counter() - began < GIVE_UP_AFTER:
        for window in open_windows(connection) - before:
            try:
                if shows_letters(connection, window):
                    return process, (time.perf_counter() - began) * 1000
            except Exception as error:  # The window can go away between two looks.
                if process.poll() is not None:
                    raise RuntimeError(f"{program} closed by itself") from error
        time.sleep(0.002)
    process.kill()
    raise RuntimeError(f"{program} showed nothing for {GIVE_UP_AFTER} s")


def processor_ms(pid):
    fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return (int(fields[11]) + int(fields[12])) * 1000 / TICKS_PER_SECOND


def own_memory_mb(pid):
    status = Path(f"/proc/{pid}/status").read_text()
    line = next(line for line in status.splitlines() if line.startswith("RssAnon"))
    return int(line.split()[1]) / 1024


def stop(process):
    process.terminate()
    process.wait()


def measure(program, connection):
    times = []
    # The first start reads the program from the disk, so it doesn't count.
    stop(start(program, connection)[0])
    for _ in range(RUNS):
        process, milliseconds = start(program, connection)
        times.append(milliseconds)
        stop(process)
    process, _ = start(program, connection)
    time.sleep(SECONDS_TO_SETTLE)
    before = processor_ms(process.pid)
    time.sleep(SECONDS_AT_REST)
    busy = processor_ms(process.pid) - before
    memory = own_memory_mb(process.pid)
    stop(process)
    size = Path(program).stat().st_size / 1e6
    print(
        f"{Path(program).name:14} first letters {statistics.median(times):5.0f} ms "
        f"({min(times):.0f} to {max(times):.0f})  own memory {memory:5.0f} MB  "
        f"at rest {busy:5.0f} ms in {SECONDS_AT_REST} s  program {size:5.1f} MB",
        flush=True,
    )


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    for path in sys.argv[1:]:
        measure(path, display.Display())
