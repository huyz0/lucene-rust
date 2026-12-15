"""Separate async-profiler CPU samples for a warmed secured node."""
from collections import Counter
from pathlib import Path
import os
import subprocess
import sys

from layers import launch, invoke, stats
from screen import options

name = sys.argv[1]
os.environ['LAYER_JVM'] = options(name)
profiler = os.environ.get('ASPROF','asprof')
with launch('enhanced') as (node, runner):
    invoke('node','page',8,10000,runner)
    before = stats('enhanced')
    pid = str(node.pid)
    subprocess.run([profiler,'start','-e','cpu','-i','2ms',pid],check=True)
    invoke('node','page',32,10000,runner)
    subprocess.run([profiler,'dump','-f',name+'.html',pid],check=True)
    subprocess.run([profiler,'stop','-f',name+'.collapsed',pid],check=True)
    q, f, errors = [v-u for u,v in zip(before,stats('enhanced'))]
    assert f == q*100 and not errors
    totals = Counter()
    for line in Path(name+'.collapsed').read_text().splitlines():
        stack, n = line.rsplit(' ',1)
        totals['total'] += int(n)
        for key in ('NativeDocumentBatch','NativeStoredFieldsReader','SearchHit','FetchPhase',
                    'DlsFls','SecurityFilter','lucene_ffi','decompress','Visitor','NativeMemory'):
            if key in stack:
                totals[key] += int(n)
    print(name, q, f, dict(totals))
