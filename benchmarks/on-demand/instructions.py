"""Count retired user instructions on each synchronous replay thread."""
import ctypes
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile


def attach(stack, engines, mode):
    if mode == "off":
        return {}
    try:
        with tempfile.TemporaryDirectory() as tmp:
            library = Path(tmp) / "instructions.so"
            subprocess.run(["cc", "-shared", "-fPIC", Path(__file__).with_suffix(".c"),
                            "-o", library], check=True)
            open_counter = ctypes.CDLL(str(library), use_errno=True).open_instructions
        counters = {}
        for label, process in engines.items():
            tid = process.pid
            if label == "java":
                # The launcher and the thread running main are different.
                print("@tid", file=process.stdin, flush=True)
                tid = int(process.stdout.readline())
                if not Path(f"/proc/{process.pid}/task/{tid}").exists():
                    raise RuntimeError("Java replay thread not found")
            fd = open_counter(tid)
            if fd < 0:
                err = ctypes.get_errno()
                raise OSError(err, os.strerror(err))
            stack.callback(os.close, fd)
            counters[label] = fd
        return counters
    except (OSError, subprocess.CalledProcessError) as exc:
        if mode == "required":
            raise
        print(f"Instruction counters unavailable ({exc}). Checking timing noise.", file=sys.stderr)
        return {}


def snapshot(fd):
    return struct.unpack("=QQQ", os.read(fd, 24))


def per_search(before, after, repeats):
    count, enabled, running = (end - start for start, end in zip(before, after))
    # Reject multiplexed or unscheduled samples instead of reporting a false gain.
    if count <= 0 or enabled <= 0 or running < 0.99 * enabled:
        return None
    return count / repeats
