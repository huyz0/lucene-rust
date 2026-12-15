"""Summarize whole-profile GC pauses and JVM native memory tracking."""
import csv
import json
from pathlib import Path
import re
import subprocess
import sys

writer = csv.writer(sys.stdout,lineterminator='\n')
writer.writerow(['variant','collections','pause_ms','committed_kib','malloc_peak_kib'])
for arg in sys.argv[1:]:
    path = Path(arg)
    events = json.loads(subprocess.check_output(['jfr','print','--json','--events','jdk.GarbageCollection',arg]))
    pauses = [float(e['values']['sumOfPauses'][2:-1]) for e in events['recording']['events']]
    nmt = Path(str(path).removesuffix('.csv.jfr')+'.nmt').read_text()
    committed = re.search(r'Total: reserved=\d+KB, committed=(\d+)KB',nmt)[1]
    peak = re.search(r'malloc: .*peak=(\d+)KB',nmt)[1]
    writer.writerow([path.name.split('-')[-1].split('.')[0],len(pauses),round(sum(pauses)*1000,3),committed,peak])
