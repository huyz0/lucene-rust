from fixture import *
import random, csv

randomizer=random.Random(4314)
verify(SEED)
path=index(SEED)
segments,=path.glob('segments_*')
with Path('diagnostic.csv').open('w') as output:
    w=csv.writer(output)
    w.writerow('mode stage shape clients calls elapsed_ns process_ns sum_ns p50_ns p95_ns p99_ns all_calls'.split())
    for mode in randomizer.sample(['lucene','engine','ffm'],3):
        cmd=['./diag',str(path),segments.name] if mode=='engine' else [
            'java','--add-modules=jdk.incubator.vector','-Xms1g','-Xmx1g','--enable-native-access=ALL-UNNAMED',
            '-XX:ActiveProcessorCount=6','-cp','runner:node34:repo-classes:lib/*:shared/*:modules/lang-painless/*',
            'org.lucenerust.opensearch.Diagnostic',mode,str(path)]
        types=['rank','page']+(['rankfast','pagefast'] if mode=='lucene' else [])
        with subprocess.Popen(['taskset','-c','0-5',*cmd],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
            def run(stage,s,n,ms):
                p.stdin.write(f'{s} {n} {ms}\n')
                p.stdin.flush()
                for line in p.stdout:
                    if line.startswith('ROW '):
                        stats=line[4:].strip().split(',')
                        if mode=='engine':stats.append('-1')
                        w.writerow([mode,stage,s,n,*stats])
                        output.flush()
                        return
                raise AssertionError(mode)
            for _ in range(12):
                randomizer.shuffle(types)
                for s in types:run('warm',s,8,5000//len(types))
            cells=[(s,n) for s in types for n in [1,8,32,64]]
            randomizer.shuffle(cells)
            for s,n in cells:run('measure',s,n,4000)
            p.stdin.close()
            assert p.wait(timeout=15)==0
        verify(SEED)
