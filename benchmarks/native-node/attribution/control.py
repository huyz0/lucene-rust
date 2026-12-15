"""Compare the native-only pass to the default-buffer matrix, validating counts per request."""
from pathlib import Path
import csv,json,sys
base=Path(__file__).parent
default=base/'default'
control=base/'native'
def key(row):
    return row['topology'],row['variant'],row['shape'],int(row['clients'])
native={key(row):row for file in control.glob('*.jsonl') for row in map(json.loads,file.read_text().splitlines())}
def measure(row):
    n=row['calls']
    sums={}
    for node in row['phases']:
        for name,values in node['rust'].items():
            total=sums.setdefault(name,[0]*5)
            for i,value in enumerate(values):
                assert value>=0
                total[i]+=value
    if row['variant']!='stock':
        searches=sum(v[0] for name,v in sums.items() if 'reader_search' in name)
        assert searches==n*(1 if row['topology']=='local' else 4),(key(row),searches)
    return sums

for path in [default,base/'results',control]:
    for file in path.glob('*.jsonl'):
        for row in map(json.loads,file.read_text().splitlines()):
            if row['run']!='timing':
                measure(row)

with (control/'cpu.csv').open('w',newline='') as out:
    w=csv.writer(out,lineterminator='\n')
    w.writerow(['topology','variant','shape','clients','process_cpu_us','native_cpu_us','remaining_process_cpu_us',
                'native_share_pct','native_wall_us','query_cpu_us','fetch_cpu_us','native_alloc_B','native_copies_B','native_calls'])
    for r in csv.DictReader((default/'summary.csv').open()):
        k=key(r)
        proc=float(r['clean_cpu_ms'])*1000
        items={}
        n=int(r['requests'])
        if r['variant']!='stock':
            c=native[k]
            assert c['calls']==n and c['direct']==int(r['direct_calls']) and c['query']==int(r['query_calls'])
            proc=sum(c['process_cpu_ms'])*1000
            items=measure(c)
        def total(i,*words):
            return sum(v[i] for name,v in items.items() if not words or any(w in name for w in words))/n
        cpu=total(2)/1000
        row=[proc,cpu,proc-cpu,cpu*100/proc,total(1)/1000,total(2,'search','count','doc_freq')/1000,
             total(2,'document','stored','source')/1000,total(3),total(4),total(0)]
        w.writerow([*k,*[round(v,4) for v in row]])
print('Native cross-check passed for',len(native),'cases')
