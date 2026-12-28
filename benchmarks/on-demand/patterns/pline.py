import sys, urllib.parse
sys.argv_saved = sys.argv[:]
exec(open('/tmp/scripts/patterns_run.py').read().split("def main(")[0])
from pathlib import Path
name, key, lim, eng = sys.argv_saved[1:5]
P, _ = patterns(Path.home() / ".cache/patterns/idx" / name)
q, mode = P[key]
enc = q  # stats values are already URL-encoded
L = {"exact": EXACT_J if eng == "java" else EXACT_R}.get(lim, lim)
print(f"{{n}} 10 {L} {enc} | {mode}")
