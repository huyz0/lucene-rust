/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.knn.codec;

import static org.junit.Assert.assertEquals;

import org.apache.lucene.codecs.Codec;
import org.apache.lucene.codecs.StoredFieldsReader;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.KnnByteVectorField;
import org.apache.lucene.document.NumericDocValuesField;
import org.apache.lucene.document.StoredField;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.index.SegmentReader;
import org.apache.lucene.store.ByteBuffersDirectory;
import org.apache.lucene.store.IOContext;
import org.apache.lucene.util.BytesRef;
import org.junit.Test;

public class DerivedSourceStoredFieldsFormatTest {
    @Test
    public void restoresSparseChildVectorsAcrossParentWindows() throws Exception {
        Codec codec = Codec.getDefault();
        try (var dir = new ByteBuffersDirectory()) {
            var config = new IndexWriterConfig().setCodec(codec).setUseCompoundFile(false);
            try (var writer = new IndexWriter(dir, config)) {
                for (int id = 0; id <= 152; id++) {
                    var doc = new Document();
                    if (id == 1 || id == 152) {
                        doc.add(new NumericDocValuesField("_primary_term", 1));
                    }
                    // The first block's vector must never leak into the second block.
                    if (id == 0 || id == 2 || id == 151) {
                        doc.add(new KnnByteVectorField("items.v", new byte[] { (byte) id, 1 }));
                    }
                    if (id == 152) {
                        doc.add(new StoredField("_source", new BytesRef("{\"items\":[{\"v\":1},{\"v\":1}]}")));
                    }
                    writer.addDocument(doc);
                }
            }
            try (var index = DirectoryReader.open(dir)) {
                var segment = (SegmentReader) index.leaves().getFirst().reader();
                var info = segment.getSegmentInfo().info;
                info.putAttribute(DerivedSourceStoredFieldsFormat.NESTED_DERIVED_VECTOR_FIELDS, "items.v");
                var format = new DerivedSourceStoredFieldsFormat(codec, codec);
                try (StoredFieldsReader reader = format.fieldsReader(dir, info, segment.getFieldInfos(), IOContext.DEFAULT)) {
                    assertEquals(
                        "{\"items\":[{\"v\":[2,1]},{\"v\":[-105,1]}]}",
                        reader.document(152).getBinaryValue("_source").utf8ToString()
                    );
                }
            }
        }
    }
}
