/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.sparse;

import org.apache.lucene.codecs.CompoundDirectory;
import org.apache.lucene.codecs.CompoundFormat;
import org.apache.lucene.index.SegmentInfo;
import org.apache.lucene.store.Directory;
import org.apache.lucene.store.IOContext;
import org.apache.lucene.store.IndexInput;

import java.io.IOException;
import java.util.HashSet;
import java.util.Set;

/** Keep the native sparse indexes independently mappable in a compound segment. */
final class SparseCompoundFormat extends CompoundFormat {
    private final CompoundFormat format;

    SparseCompoundFormat(CompoundFormat format) {
        this.format = format;
    }

    @Override
    public void write(Directory dir, SegmentInfo info, IOContext context) throws IOException {
        Set<String> packed = new HashSet<>(info.files());
        for (String file : info.files()) {
            if (file.endsWith(".nsparse")) {
                dir.copyFrom(dir, file, file + "c", context);
                packed.remove(file);
            }
        }
        if (packed.size() != info.files().size()) info.setFiles(packed);
        format.write(dir, info, context);
    }

    @Override
    public CompoundDirectory getCompoundReader(Directory dir, SegmentInfo info) throws IOException {
        CompoundDirectory archive = format.getCompoundReader(dir, info);
        return new CompoundDirectory() {
            @Override
            public IndexInput openInput(String name, IOContext context) throws IOException {
                return (name.endsWith(".nsparsec") ? dir : archive).openInput(name, context);
            }

            @Override
            public void checkIntegrity() throws IOException {
                archive.checkIntegrity();
            }

            @Override
            public String[] listAll() throws IOException {
                return archive.listAll();
            }

            @Override
            public long fileLength(String name) throws IOException {
                return archive.fileLength(name);
            }

            @Override
            public Set<String> getPendingDeletions() throws IOException {
                return archive.getPendingDeletions();
            }

            @Override
            public void close() throws IOException {
                archive.close();
            }
        };
    }
}
