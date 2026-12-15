#!/bin/bash
set -euo pipefail
# Run inside sbx, from the directory holding the three staged format sources.
mkdir -p borrowing vector
cp strings.rs borrowing/
cp strings.rs vector/
cp scan.rs vector/
cp json.rs borrowing.rs
sed 's/Token::Str(self.string()?)/Token::Str(self.value_string()?)/' json.rs >vector.rs
echo 'mod scan;' >>vector.rs
deps=repo/target/release/deps
rustc --edition 2024 -O -C target-cpu=x86-64-v3 -L dependency="$deps" \
  --extern memchr="$(ls "$deps"/libmemchr-*.rlib | head -1)" \
  --extern simdutf8="$(ls "$deps"/libsimdutf8-*.rlib | head -1)" reader.rs -o reader
javac -proc:none -cp "lib/*" StreamBench.java
python3 - <<'PY'
import json
from pathlib import Path
hits = [{'_index':'example','_id':str(i),'_score':None,'sort':[i],
         '_source':{'n':i,'payload':'x'*1024,'label':'quoted "thing" λ'}} for i in range(256)]
page = dict(took=2,timed_out=False,_shards=dict(total=4,successful=4,failed=0),
            hits=dict(total=dict(value=65536,relation='eq'),max_score=None,hits=hits))
Path('page.json').write_text(json.dumps(page))
for name,value in [('short','a'), ('plain','x'*1024), ('escaped','x"\\'*256), ('unicode','λ'*512)]:
    body = dict(size=0,query={'bool':{'filter':[{'term':{'tag':value}},{'range':{'price':{'lt':32768}}}]}})
    Path(name+'.json').write_text(json.dumps(body,ensure_ascii=False,indent=2))
PY
if [[ $1 == run ]]; then
    ./reader {short,plain,escaped,unicode}.json >results/reader.csv
    java -Xms384m -Xmx384m -XX:ActiveProcessorCount=2 -cp ".:lib/*" StreamBench {short,plain,escaped,unicode}.json >results/stream.csv
fi
