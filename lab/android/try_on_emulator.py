#!/usr/bin/env python3
"""Installs the phone check on a running emulator, uses it, and fails if it doesn't draw or type.

    try_on_emulator.py kroma-check.apk pictures
"""

import struct
import subprocess
import sys
import time
from collections import Counter
from pathlib import Path

APP = "dev.kroma.lab"
# The yellow of the block button. Nothing else on an empty phone has exactly this color.
BLOCK_YELLOW = bytes([0xFF, 0xC8, 0x57, 0xFF])
LEAST_YELLOW = 1000
STARTS = 12
SECONDS_TO_OPEN = 60
SECONDS_BEFORE_TOUCH = 3
SECONDS_TO_LEAVE = 3
# Any small change that comes with Android will do.
ANY_LOOK = "com.android.internal.systemui.navbar.threebutton"
SECONDS_FOR_KEYBOARD = 5
# The screen's own header: width, height, pixel format and color space.
HEADER_BYTES = 16
# Where things are, as shares of the screen's width and height.
TYPING_FIELD = (0.5, 0.15)
TYPING_FIELD_ENDS = 0.21
LOG_LINES = 160
STACK_LETTERS = 24_000
LOG_WORDS = [APP, "Rust", "AndroidRuntime", "DEBUG", "/vulkan", "Fatal signal", "onfiguration"]
MIDDLE_ROW_KEYS = [(0.2, 0.83), (0.4, 0.83), (0.6, 0.83)]


def adb(*words):
    return subprocess.run(["adb", *words], check=True, capture_output=True).stdout


class Screen:
    """What the phone shows right now."""

    def __init__(self):
        raw = adb("exec-out", "screencap")
        self.width, self.height = struct.unpack_from("<II", raw)
        self.pixels = raw[HEADER_BYTES:]

    def count(self, color):
        return sum(
            self.pixels[place : place + 4] == color for place in range(0, len(self.pixels), 4)
        )

    def top(self, share):
        return self.pixels[: int(self.height * share) * self.width * 4]


def tap(screen, place):
    across, down = place
    adb("shell", "input", "tap", str(int(screen.width * across)), str(int(screen.height * down)))


def save_picture(folder, name):
    (folder / f"{name}.png").write_bytes(adb("exec-out", "screencap", "-p"))


def wait_until_drawn():
    deadline = time.monotonic() + SECONDS_TO_OPEN
    while time.monotonic() < deadline:
        screen = Screen()
        if screen.count(BLOCK_YELLOW) >= LEAST_YELLOW:
            return screen
        time.sleep(2)
    raise RuntimeError(f"the phone check drew nothing in {SECONDS_TO_OPEN} s")


def process_id():
    """The number of the app's process, or None while it isn't running."""
    found = subprocess.run(["adb", "shell", "pidof", APP], capture_output=True).stdout.split()
    return found[0].decode() if found else None


def wait_until_replaced(old):
    deadline = time.monotonic() + SECONDS_TO_OPEN
    while time.monotonic() < deadline:
        if process_id() not in (None, old):
            return
        time.sleep(1)
    raise RuntimeError(f"Android didn't start the app again in {SECONDS_TO_OPEN} s")


def explain(folder):
    """Prints what the phone showed and said, for someone who can only read the log."""
    save_picture(folder, "failed")
    screen = Screen()
    colors = Counter(
        screen.pixels[place : place + 4].hex() for place in range(0, len(screen.pixels), 4)
    )
    print(f"screen {screen.width}x{screen.height}, most common colors {colors.most_common(6)}")
    windows = adb("shell", "dumpsys", "window").decode(errors="replace")
    print("\n".join(line for line in windows.splitlines() if "mCurrentFocus" in line))
    process = process_id()
    print("the app is running" if process else "the app is gone")
    if process:
        # Where each of the app's threads is stuck. Only an emulator lets anyone look.
        subprocess.run(["adb", "root"], capture_output=True)
        adb("wait-for-device")
        stacks = adb("shell", "debuggerd", "-b", process).decode(errors="replace")
        print(stacks[:STACK_LETTERS])
    # Android keeps the reason for every end of an app, also when nothing was written down.
    print(adb("shell", "dumpsys", "activity", "exit-info", APP).decode(errors="replace"))
    log = adb("logcat", "-d", "-v", "time").decode(errors="replace").splitlines()
    told = [line for line in log if any(word in line for word in LOG_WORDS)]
    print("\n".join(told[-LOG_LINES:]))


def leave_and_return():
    """Back leaves the app. The first press only closes the keyboard."""
    for _ in range(2):
        adb("shell", "input", "keyevent", "KEYCODE_BACK")
        time.sleep(SECONDS_TO_LEAVE)
    if Screen().count(BLOCK_YELLOW) >= LEAST_YELLOW:
        raise RuntimeError("Back didn't leave the app")
    adb("shell", "am", "start", "-W", "-n", f"{APP}/.LabActivity")
    wait_until_drawn()
    print("Back left it, and it opened again")


def survive_a_new_look():
    """A change to the phone's own look makes Android replace the screen of a running app.

    Android then waits for the old one to end, and once waited forever. It must also bring the app
    back by itself, so nothing here opens it again. A new phone does this in its first minutes.
    """
    for state in ["enable", "disable"]:
        old = process_id()
        adb("shell", "cmd", "overlay", state, "--user", "0", ANY_LOOK)
        wait_until_replaced(old)
        wait_until_drawn()
    print("it came back by itself after the phone's look changed")


def try_out(apk, folder):
    adb("install", "-r", apk)
    adb("logcat", "-c")
    # A phone that starts an app is busy in a different way each time, so once proves little.
    for _ in range(STARTS):
        adb("shell", "am", "force-stop", APP)
        adb("shell", "am", "start", "-W", "-n", f"{APP}/.LabActivity")
        screen = wait_until_drawn()
    save_picture(folder, "opened")
    print(f"it opened and drew its buttons {STARTS} times")

    # A window shows a moment before it takes touches.
    time.sleep(SECONDS_BEFORE_TOUCH)
    tap(screen, TYPING_FIELD)
    time.sleep(SECONDS_FOR_KEYBOARD)
    save_picture(folder, "keyboard")
    if b"mInputShown=true" not in adb("shell", "dumpsys", "input_method"):
        raise RuntimeError("the keyboard didn't open")
    print("the keyboard opened")

    empty_field = Screen().top(TYPING_FIELD_ENDS)
    for key in MIDDLE_ROW_KEYS:
        tap(screen, key)
        time.sleep(1)
    save_picture(folder, "typed")
    if Screen().top(TYPING_FIELD_ENDS) == empty_field:
        raise RuntimeError("the typed letters didn't show")
    print("typed letters showed")
    leave_and_return()
    survive_a_new_look()


def main():
    apk, folder = sys.argv[1], Path(sys.argv[2])
    folder.mkdir(parents=True, exist_ok=True)
    try:
        try_out(apk, folder)
    except (RuntimeError, subprocess.CalledProcessError) as error:
        explain(folder)
        sys.exit(f"failed: {error}")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main()
