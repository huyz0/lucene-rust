"""Locate methods intersecting explicit source citations. Never count as review."""
import re
from collections import defaultdict
from slices import aliases, IDS, GROUP, expand_ids

SPAN=re.compile(r'(?<![\w./-])([A-Za-z_][\w./-]*)\)?:(\d+(?:[-–]\d+)?(?:,\d+(?:[-–]\d+)?)*)')
def locate(root, legacy, areas, owner, queue, read, write, key, pack, fid):
    paths={fid(p):p for p in set(owner.values())}
    lookup=defaultdict(set)
    for r in read(root/'resolutions.tsv'):
        name=r['gap'].split(':')[2].split('(')[0]
        if r['file'] in paths:
            lookup[r['slice'],name].add(paths[r['file']])
    spans=defaultdict(list)
    for r in read('coverage.tsv'):
        spans[r['path']].append((int(r['line']),int(r['end']),key(r['key'])))
    byname={r['area']:r for r in areas}
    out=[]
    allhits=set()
    for s in legacy:
        sid=s['slice']
        row=byname[s['area']]
        files=set(s['paths'].split(','))
        explicit=set()
        excluded=set()
        hits=set()
        misses=set()
        for lang,prefix in [('Java','java/'),('Rust','crates/')]:
            text=row[lang]
            include,_,exclude=text.partition(' except ')
            ids=lambda t:{key(m) for group in IDS.findall(t) for m in expand_ids(group)}
            excluded.update(ids(exclude))
            explicit.update(ids(include)-ids(exclude))
            text=GROUP.sub(lambda m:' '.join(m[1]+p for p in re.split(r',\s*(?=[A-Za-z_])',m[2])),include)
            for match in SPAN.finditer(text):
                name,ranges=match.groups()
                stem=re.sub(r'\.(java|rs)$','',name)
                options=lookup[sid,name] or {p for p in files if p.startswith(prefix) and stem in aliases(p)}
                if len(options)!=1:
                    misses.add(match[0])
                    continue
                path=next(iter(options))
                assert path in files and path.startswith(prefix)
                for token in ranges.split(','):
                    ends=re.split('[-–]',token)
                    lo,hi=int(ends[0]),int(ends[-1])
                    found={k for a,b,k in spans[path] if a<=hi and b>=lo} if hi>=lo else set()
                    if not found:misses.add(name+':'+token)
                    hits.update(found)
        assert all(owner[k] in files for k in explicit)
        both=explicit|(hits-excluded)
        allhits.update(both)
        java={k for k in both if owner[k].startswith('java/')}
        out.append([sid,pack(java),pack(both-java),pack(explicit),';'.join(sorted(misses))])
    write('citations.tsv','slice java rust explicit unmatched',out)
    print('Citation candidates',len(allhits&queue),'queue,',len(allhits-queue),'anchors,',sum(bool(r[1] and r[2]) for r in out),'two-sided slices,',sum(bool(r[-1]) for r in out),'with unmatched spans')
    return [dict(zip(("slice","java","rust","explicit","unmatched"),r)) for r in out]
