"""Generate diagnostic copies only, keeping the clean timed binaries untouched."""
from pathlib import Path
import subprocess

java=Path('LocalLayer.java').read_text().replace('class LocalLayer','class Diagnostic')
java=java.replace('boolean page=args2[0].equals("page");','''boolean page=true;
            boolean rank=args2[0].startsWith("rank");
            boolean shortcut=args2[0].endsWith("fast");''')
java=java.replace('new TopScoreDocCollectorManager(100,Integer.MAX_VALUE)','new TopScoreDocCollectorManager(100,shortcut?100:Integer.MAX_VALUE)')
java=java.replace('if(hits.totalHits.value()!=65536', 'if((shortcut?searcher.count(all):hits.totalHits.value())!=65536')
java=java.replace('                    if(page) {','''                    if(rank) {
                        for(int i=0;i<100;i++) if(docs[i]!=i) throw new AssertionError();
                        return;
                    }
                    if(page) {''')
java=java.replace('if(nativeRun && (stats.fetchCount()', 'if(nativeRun && !rank && (stats.fetchCount()')
assert 'if(rank)' in java and 'shortcut?searcher.count' in java
Path('Diagnostic.java').write_text(java)
rust=Path('engine.rs').read_text().replace('format!("{shape}.blob")','"page.blob"')
rust=rust.replace('let buf = fetch::document_blob','if shape == "rank" { continue; } let buf = fetch::document_blob')
assert 'if shape == "rank"' in rust
Path('diag.rs').write_text(rust)
cmd=Path('engine.sh').read_text().replace('engine.rs -o engine','diag.rs -o diag')
assert 'diag.rs -o diag' in cmd
subprocess.run(['bash','-c',cmd],check=True)
subprocess.run(['javac','-proc:none','-cp','repo-classes:lib/*:shared/*:modules/lang-painless/*:node34','-d','runner','Diagnostic.java'],check=True)
