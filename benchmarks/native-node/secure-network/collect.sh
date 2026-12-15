set -eu
mkdir -p secure-results
for name in stock standard enhanced repeat baseline direct-buffer visitor combined compressed; do
  cp "$name.jsonl" secure-results/
  grep -E '^(HTTPS verified|[0-9]+ verified HTTP|grpc [0-9]+ mean |stream (verified|UNIMPLEMENTED) )' "$name.log" > "secure-results/$name.txt"
done
cp x86-64*.csv enhanced-alloc.txt baseline-alloc.txt visitor-alloc.txt combined-alloc.txt direct-buffer-alloc.txt secure-results/
python3 summarize_secure.py secure-results > summary.txt
grep ' 8 page ' summary.txt
