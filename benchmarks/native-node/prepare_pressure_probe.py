"""Prepare a disposable allocation-only plugin copy, leaving the timing build intact."""
from pathlib import Path
from shutil import copyfile, copytree
import os
import subprocess
import sys

home, output, stats_source, library = map(Path, sys.argv[1:])
copytree(home, output, symlinks=True)
plugin = output / 'plugins/accelerated-search'
jar, = plugin.glob("lucene-rust-*.jar")
folder = output / "allocation-probe"
folder.mkdir()
source = folder / "RestStatsAction.java"
text = stats_source.read_text()
needle = 'b.field("accelerated_queries", stats.nativeCount());'
assert text.count(needle) == 1
source.write_text(text.replace(needle, needle + """
        var threads = java.lang.management.ManagementFactory.getPlatformMXBean(com.sun.management.ThreadMXBean.class);
        long[] totals = new long[13];
        if (NativeLimits.memoryStats(totals) != NativeBridge.OK || totals[12] <= 0
                || !threads.isThreadAllocatedMemoryEnabled()) {
            throw new IllegalStateException("measurement counters unavailable");
        }
        b.field("probe_jvm_bytes", threads.getTotalThreadAllocatedBytes());
        b.field("probe_native_bytes", totals[12]);"""))
cp = os.pathsep.join(str(home / d / '*') for d in ['lib','modules/lang-painless','plugins/accelerated-search'])
subprocess.run([home/'jdk/bin/javac', '-proc:none', '-cp', cp, '-d', folder, source], check=True)
subprocess.run([home/'jdk/bin/jar', 'uf', jar, '-C', folder, 'org'], check=True)
copyfile(library, plugin / 'native/linux-x86_64/liblucene_ffi.so')
