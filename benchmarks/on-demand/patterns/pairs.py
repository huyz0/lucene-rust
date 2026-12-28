import sys, re, collections, urllib.parse
from pathlib import Path
name = sys.argv[1]
c = collections.Counter(); uni = collections.Counter()
for i, l in enumerate(open(Path.home()/".cache/patterns/data"/f"{name}.tsv")):
    if i >= 100000: break
    b = l.rstrip("\n").split("\t")[-1].lower()
    w = re.findall(r"[a-z0-9]+", b)
    uni.update(set(w))
    c.update(set(zip(w, w[1:])))
top = [p for p, n in c.most_common(2000) if p[0] != p[1]]
q = lambda p: ",".join(urllib.parse.quote_plus(x) for x in p)
# prefix with many terms: 2-letter prefixes ranked by term count
pc = collections.Counter(t[:2] for t in uni if len(t) > 2 and t.isalpha())
pre = [p for p, n in pc.most_common(40)]
print(f"phrase_common\tmust:phrase:body:{q(top[0])}\tscore")
print(f"phrase_middle\tmust:phrase:body:{q(top[len(top)//2])}\tscore")
print(f"phrase_rare\tmust:phrase:body:{q(top[-1])}\tscore")
print(f"prefix_many\tmust:prefix:body:{pre[0]}\tscore")
print(f"prefix_mid\tmust:prefix:body:{pre[20]}\tscore")
