"""Aggregate phase probes per request. CPU and wall are exclusive within the agent only."""
import csv
import json
from pathlib import Path
import sys

writer = csv.writer(sys.stdout, lineterminator='\n')
writer.writerow(['fork','variant','route','shape','clients','native','phase','calls','wall_us','cpu_us',
                 'allocated_bytes','arraycopy_bytes','segment_bytes'])
for filename in sys.argv[1:]:
    path = Path(filename)
    fork, _, variant = path.stem.split('-')
    for line in path.read_text().splitlines():
        record = json.loads(line)
        n = record['queries']
        for phase, (calls, wall, cpu, alloc, arrays, segments) in record['phases'].items():
            if not any((calls, wall, cpu, alloc, arrays, segments)):
                continue
            writer.writerow([fork,variant,record['route'],record['shape'],record['clients'],int(record['enabled']),
                             phase, *(round(x/n, 3) for x in [calls,wall/1000,cpu/1000,alloc,arrays,segments])])
