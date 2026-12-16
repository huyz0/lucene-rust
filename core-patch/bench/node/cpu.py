import sys, json, os, subprocess
sys.path.insert(0, "/home/user/lucene-rust/opensearch-plugin/e2e")
import benchhttp as bh
pid = subprocess.check_output("pgrep -f org.opensearch.bootstrap.OpenSearch | head -1", shell=True).decode().strip()
tck = os.sysconf("SC_CLK_TCK")
def cpu():
    f = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()
    return (int(f[11]) + int(f[12])) / tck
c = bh.Client("http://localhost:9250")
for idx, name, body in [("big", "20KB sorted size 100", {"size": 100, "sort": ["n"]}), ("ns", "1KB sorted size 500", {"size": 500, "sort": ["n"]})]:
    b = json.dumps(body); fn = lambda: c.request("POST", f"/{idx}/_search", b)
    bh.warm(fn, 300, 3)
    n = 1500; t0 = cpu()
    for _ in range(n): fn()
    print(sys.argv[1], name, "cpu_ms_per_req=%.3f" % ((cpu() - t0) * 1000 / n), flush=True)
