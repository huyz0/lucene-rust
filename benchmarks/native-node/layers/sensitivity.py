"""Extra controls. Keep the original randomized matrix intact."""
import layers
from fixture import *
import random

source=Path('LocalLayer.java').read_text().replace('class LocalLayer','class SequentialLayer')
source=source.replace('                        try {\n                            for(int i=0;i<100;i++){','''                        var codec=((CodecReader)raw.leaves().get(0).reader()).getFieldsReader();
                        try(var seq=codec.getMergeInstance()){
                            for(int i=0;i<100;i++){''')
source=source.replace('var bytes=stored.document(i).getBinaryValue("_source");\n                                if(bytes.length','var bytes=seq.document(i).getBinaryValue("_source");\n                                if(bytes.length')
assert 'seq.document' in source and 'getMergeInstance' in source
Path('SequentialLayer.java').write_text(source)
subprocess.run(['javac','-proc:none','-cp',layers.CLASSPATH,'-d','runner','SequentialLayer.java'],check=True)
if sys.argv[1:] == ["--compile-only"]:
    sys.exit(0)
# Keep seeds and warmup thresholds. Extend the cap for the two flagged comparator sessions.
program=Path('layers.py').read_text().replace("else 'measurements'", "else 'sensitivity'")
program=program.replace("range(4):","range(8):").replace("'lucene','engine','ffm'","'lucene','engine','ffm','sequential'")
program=program.replace("'org.lucenerust.opensearch.LocalLayer'","'org.lucenerust.opensearch.SequentialLayer'")
assert 'sequential' in program and 'sensitivity' in program
Path('extended.py').write_text(program)
import extended
tasks=[(i,'sequential') for i in range(1,6)]+[(i,'standard') for i in [4,5]]
random.Random(3234).shuffle(tasks)
for f,m in tasks:
    extended.run(f,m)
