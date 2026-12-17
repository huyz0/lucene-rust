/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.substring;

import static org.junit.Assert.assertEquals;

import java.util.List;
import org.apache.lucene.search.MultiTermQuery;
import org.apache.lucene.search.Query;
import org.apache.lucene.util.automaton.RegExp;
import org.junit.Test;
import org.lucenerust.opensearch.substring.AcceleratedWildcardFieldMapper.AcceleratedWildcardFieldType;

public class AcceleratedWildcardFieldTypeTest {
    private final AcceleratedWildcardFieldType field = new AcceleratedWildcardFieldType("msg");
    private static final MultiTermQuery.RewriteMethod REWRITE = MultiTermQuery.CONSTANT_SCORE_REWRITE;

    private static void assertHits(Query query, String expected, String... values) {
        AcceleratedWildcardQuery matcher = (AcceleratedWildcardQuery) query;
        assertEquals(query.toString(), List.of(expected), List.of(values).stream().filter(matcher::matches).toList());
    }

    @Test
    public void prefixTakesLiteralCharacters() {
        for (String prefix : List.of("a?", "a*", "a\\")) {
            assertHits(field.prefixQuery(prefix, REWRITE, false, null), prefix + "b", "ab", "a", prefix + "b");
            assertHits(field.prefixQuery(prefix, REWRITE, true, null), "A" + prefix.substring(1), "AB", "A" + prefix.substring(1));
        }
    }

    @Test
    public void singletonRegexpMatchesItsLanguage() {
        assertHits(field.regexpQuery("(abc)", RegExp.ALL, 0, 10000, REWRITE, null), "abc", "abc", "(abc)");
        assertHits(field.regexpQuery("a{2}", RegExp.ALL, 0, 10000, REWRITE, null), "aa", "a{2}", "aa");
    }
}
