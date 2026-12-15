"""Run the secured hot-path review after preparing the 10% reader in secure-count.md."""
from secure_trials import run
import csv
engines=[("before","opt21.so"),("after","opt22.so"),("java",None)]
with open("review-hot.csv","w",newline="") as f:
    out=csv.writer(f,lineterminator="\n")
    out.writerow(["round","engine","query","workers","ns_per_op","worker_jvm_bytes_per_op","suite_peak_rss_kib","route"])
    for workers in [1,8]:
        for i in range(3):
            for name,so in engines[i:]+engines[:i]:
                rows,rss,routes=run("native" if so else "java",so,workers,10)
                for row in rows:
                    assert routes[row[0]]==("native" if so else "java")
                    out.writerow([i+1,name,*row,rss,routes[row[0]]])
                f.flush()
