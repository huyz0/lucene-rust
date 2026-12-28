"""Build a candidate work partition. No source hint grants review credit."""
from collections import defaultdict, Counter
import csv, hashlib, itertools, pathlib, re, sys, time
from taxonomy import classify
P=pathlib.Path(__file__).resolve().parent
ROOT=P.parents[1]
def read(path):
    with (ROOT/path).open(newline='') as f:
        yield from csv.DictReader(f,delimiter='\t')
def write(name,header,rows):
    path=P/name
    tmp=path.with_suffix('.tmp')
    with tmp.open('w',newline='') as f:
        w=csv.writer(f,delimiter='\t',lineterminator='\n')
        w.writerow(header.split())
        w.writerows(rows)
    if '--check' in sys.argv:
        same=path.exists() and tmp.read_bytes()==path.read_bytes()
        tmp.unlink()
        assert same,name
    else: tmp.replace(path)
def pack(ids):
    groups=itertools.groupby(enumerate(sorted(ids)),lambda pair:pair[1]-pair[0])
    out=[]
    for _,items in groups:
        a=[v for i,v in items]
        out.append(str(a[0]) if len(a)==1 else f'{a[0]}-{a[-1]}')
    return ','.join(out)
def expand(s):
    for part in filter(None,s.split(',')):
        ends=part.split('-')
        yield from range(int(ends[0]),int(ends[-1])+1)
def join(items):return ','.join(sorted(set(items)))
def key(s):return int(s.removeprefix('M'))
def fid(path):return ('J' if path.startswith('java/') else 'R')+hashlib.sha256(path.encode()).hexdigest()[:10]
def main():
    start=time.perf_counter()
    files={r['path']:r for r in read('file-coverage.tsv')}
    fp={r['path']:r['sha256'] for r in read('source/fingerprints.tsv')}
    assert files.keys()==fp.keys() and len(files)==6288
    paths={fid(p):p for p in files}
    assert len(paths)==len(files)
    ids=defaultdict(set)
    owner={}
    anchors=set()
    for r in read('coverage.tsv'):
        k=key(r['key'])
        assert k not in owner and r['path'] in files
        owner[k]=r['path']
        ids[r['path']].add(k)
        if r['status']=='anchor overlap only': anchors.add(k)
        else:assert r['status']=='open'
    assert len(anchors)==551 and len(owner)==96190
    queue=owner.keys()-anchors
    for p,r in files.items():assert int(r['methods'])==len(ids[p]),p
    scans=set()
    for r in read('compact/scan/groups.tsv'):
        for k in expand(r['ids']):
            assert k not in scans and k in queue
            scans.add(k)
    work=set()
    for r in read('compact/scan/work.tsv'):
        batch=set(expand(r['ids']))
        assert not work & batch and batch-scans==set(expand(r['open']))
        work.update(batch)
    assert work==queue and len(work)==95639
    baseline=set()
    for r in read(P/'backlog.tsv'):
        for k in expand(r['ids']):
            assert k not in baseline and k in scans
            baseline.add(k)
    assert len(baseline)==31632
    meta={p:classify(p,r['unit'],r['role']) for p,r in files.items()}
    links=defaultdict(set)
    status=defaultdict(set)
    for r in read('source/classes.tsv'):
        p,q=r['path'],r['candidate']
        assert p in files
        status[p].add(r['status'])
        if r['status']=='ported' and q in files:
            links[p].add(q)
            links[q].add(p)
    guesses=[]
    for r in read('pair-hints.tsv'):
        k=key(r['java_key'])
        assert owner[k]==r['java_path']
        targets=[key(v) for v in r['rust_method_keys'].split(',') if v]
        if targets:
            assert all(owner[v] in links[owner[k]] for v in targets)
            guesses.append((k,pack(targets)))
    write('name-hints.tsv','java rust_candidates',guesses)
    # Each Java type compilation unit seeds a boundary. Fold in only exclusive
    # candidates of the same scope. Shared Rust modules have separate ownership.
    primary={}
    for p in files:
        j=next(iter(links[p]),None)
        primary[p]=j if (p.startswith('crates/') and len(links[p])==1 and meta[p][1]==meta[j][1]) else p
    bundles=defaultdict(list)
    for p,j in primary.items():bundles[j].append(p)
    # Reverse links are context only, never secondary numeric coverage.
    slices=defaultdict(set)
    legacy=list(read(P/'slices.tsv'))
    areas=list(read(P/'areas.tsv'))
    assert len(legacy)==len(areas)==len(set(r['slice'] for r in legacy))
    assert Counter(r['area'] for r in legacy)==Counter(r['area'] for r in areas)
    for r in legacy:
        for p in r['paths'].split(','):
            if p in ('','-'):continue
            assert p in files,p
            slices[primary[p]].add(r['slice'])
    checks={r["area"]:r["verification"] for r in areas}
    verification={r["slice"]:checks[r["area"]] for r in legacy}
    challenges=list(read(P/'challenges.tsv'))
    external=list(read(P/'external.tsv'))
    labels={r['slice']:r['area'] for r in legacy}
    mapped=list(read(P/'mapping-observations.tsv'))
    assert len({r['claim'] for r in mapped})==len(mapped)
    for r in mapped:
        assert None not in r and all(r.values()) and r['status']=='pending',r
        assert labels[r['slice']].startswith(r['claim']+' '),r
        reviews=[c for c in challenges if c['claim']==r['claim']]
        assert reviews and all(c['slice']==r['slice'] and c['reviewer']!=r['author'] for c in reviews),r
    assert len({(r['claim'],r['reviewer']) for r in external})==len(external)
    assert {r['claim'] for r in external}.isdisjoint(r['claim'] for r in challenges)
    for r in external:
        assert None not in r and all(r.values()) and r['claim']==labels[r['slice']]
        assert re.fullmatch(r'PR[0-9]+-[A-Z]+',r['claim'])
    for r in challenges+external:
        v=verification[r["slice"]]
        assert r["claim"] in v and r["reviewer"] in v, r["claim"]
    closed={}
    for c in read(P/'closures.tsv'):
        k=c['slice']
        assert k in labels and k not in closed and all(c.values()) and c['state'] in ('verified','closed')
        assert c['owner']!=c['reviewer'] and c['reviewer'] in verification[k] and c['state'] in verification[k]
        for side,prefix in [('java','java/'),('rust','crates/')]:
            keys=set(expand(c[side]))
            assert keys and keys<=scans|anchors and all(owner[i].startswith(prefix) for i in keys)
        closed[k]=c['state']
    print("Area dispositions",Counter(closed.values()))
    print("Independent claim checks",len(challenges),"across",len({r["slice"] for r in challenges}),"slices.")
    next_revisit={r['area']:r['revisit'] for r in areas}
    subject=Counter()
    for r in legacy:
        name=r['area']
        state='reopened'
        if name.startswith('W041') or next_revisit[name]=='initial paired read':state='first-pass'
        if name in {'IC01 hard deletes read','IC03 supplied-source miss'}:state='revisited'
        if name.startswith('PR1008-'):state='targeted'
        state=closed.get(r["slice"],state)
        ps=[p for p in r['paths'].split(',') if p in files]
        subs={meta[p][0] for p in ps if p.startswith('java/')} or {meta[p][0] for p in ps}
        sub=next(iter(subs)) if len(subs)==1 else ('cross-cutting' if subs else 'unresolved')
        subject[sub,state]+=1
    stats=defaultdict(Counter)
    ledger=[]
    assignment=[]
    accounted=set()
    for j,ps in sorted(bundles.items()):
        sub,scope=meta[j]
        ref=fid(j)
        members=set().union(*(ids[p] for p in ps))
        assert not members & accounted
        accounted.update(members)
        fixed=members & queue
        hints=set().union(*(links[p] for p in ps))-set(ps)
        sides={p.startswith('java/') for p in ps}
        if len(sides)==2:mapping='candidate'
        elif hints:mapping='shared' if any(meta[q][1]==scope for q in hints) else 'cross-scope'
        elif j.startswith('java/'):
            mapping='reported-gap' if status[j] & {'not-needed','not-supported'} else 'unmapped-java'
        else:mapping='unmapped-rust' if scope in ('port','unresolved') else 'separate'
        for p in sorted(ps):
            assignment.append([fid(p),ref,p,pack(ids[p]&queue),pack(ids[p]&anchors),join(status[p]),join(fid(q) for q in links[p])])
        counts=[1,len(ps),len(fixed),len(members&anchors),len(fixed&scans),len(fixed-scans),len(fixed&baseline),int(len(sides)==2),int(len(sides)==1),int(bool(slices[j])),int(mapping=='reported-gap')]
        stats[scope,sub].update(dict(enumerate(counts)))
        ledger.append([ref,scope,sub,mapping,len(fixed),len(fixed&scans),len(fixed-scans),join(fid(p) for p in ps),join(fid(primary[p]) for p in hints),join(slices[j])])
    assert accounted==set(owner)
    import citations
    cited=citations.locate(P,legacy,areas,owner,queue,read,write,key,pack,fid)
    import routes
    routes.build(P,owner,queue,scans,meta,read,write,expand,pack,key,cited,fid)
    import functions
    functions.build(files,ids,owner,links,meta,queue,scans,read(P/"function-scope.tsv"),read(P/"functions.tsv"),write,expand,pack,fid,join)
    functions.crosswalk(read(P/"functions.tsv"),cited,queue,scans,expand,join,write)
    functions.upstream(P,read,write,queue,owner,meta,expand,pack,fid)
    write('ownership.tsv','file area path queue anchors class_status candidate_files',assignment)
    write('boundaries.tsv','area scope subsystem mapping queue scanned open files overlaps slice_links',ledger)
    write('totals.tsv','scope subsystem areas files queue prior scanned remaining baseline both one_side slice_link reported_gap',([*k,*[v[h] for h in range(11)]] for k,v in sorted(stats.items())))
    states=['first-pass','reopened','revisited','targeted','verified','closed']
    write('slice-progress.tsv','subsystem '+' '.join(states),([sub,*[subject[sub,s] for s in states]] for sub in sorted(set(k[0] for k in subject))))
    assert sum(subject.values())==len(areas)
    print('Boundaries',len(bundles),Counter(r[3] for r in ledger))
    print('Scopes',Counter(r[1] for r in ledger))
    print('Slices',len(legacy),'with gaps',sum(bool(r['gaps']) for r in legacy),'without paths',sum(not r['paths'] for r in legacy))
    print('Fixed',len(queue),'scanned',len(scans),'remaining',len(queue-scans),'anchor-only',len(anchors),'seconds',round(time.perf_counter()-start,3))
if __name__=='__main__':main()
