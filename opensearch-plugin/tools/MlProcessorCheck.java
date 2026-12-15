// SPDX-License-Identifier: Apache-2.0
package org.lucenerust.opensearch.ml;

import java.util.List;
import java.util.Map;
import org.opensearch.ml.engine.processor.ProcessorChain;

/** Compare actual 3.9 processing chains with the independent implementation. */
public final class MlProcessorCheck {
    private static int count;

    private static void rejects(Class<? extends RuntimeException> failure, Runnable process) {
        try {
            process.run();
        } catch (RuntimeException expected) {
            if (!failure.isInstance(expected)) throw expected;
            return;
        }
        throw new AssertionError("Numeric array must fail capture group parsing");
    }

    private static void check(String input, String steps) {
        String json = "[" + steps + "]";
        List<Map<String, Object>> stock = ProcessorChain.extractProcessorConfigs(Map.of("output_processors", json));
        if (stock.isEmpty()) throw new AssertionError("Empty oracle chain " + json);
        Object reference = new ProcessorChain(stock).process(input);
        Object actual = MlProcessors.apply(input, MlProcessors.configs(json));
        Object expected = MlAgentRunner.json(MlCommons.json(reference));
        Object received = MlAgentRunner.json(MlCommons.json(actual));
        if (!java.util.Objects.equals(expected, received)) throw new AssertionError(json + " expected " + expected + " got " + received);
        count++;
    }

    public static void main(String[] args) {
        String source = "{\"a\":\"one\",\"n\":7,\"b\":{\"ok\":true},\"items\":[{\"x\":\"aa\"},{\"x\":\"bb\"}]}";
        String extract = "{\"type\":\"extract_json\"}";
        String filter = "{\"type\":\"jsonpath_filter\",\"path\":\"$.a\"}";
        String replace = "{\"type\":\"regex_replace\",\"pattern\":\"a\",\"replacement\":\"z\",\"replace_all\":false}";
        String copy = "{\"type\":\"set_field\",\"path\":\"$.b.copy\",\"source_path\":\"$.a\"}";
        String constant = "{\"type\":\"set_field\",\"path\":\"$.another\",\"value\":\"ok\"}";
        String missing = "{\"type\":\"jsonpath_filter\",\"path\":\"$.missing\",\"default\":\"fallback\"}";
        String remove = "{\"type\":\"remove_jsonpath\",\"paths\":[\"$.other\",\"$.a\",\"$.items[*].x\"]}";
        String serial = "{\"type\":\"to_string\"}";
        check("prefix " + source + " trailing", extract + "," + copy + "," + remove);
        check("prefix [1,2] tail", extract);
        check("broken", "{\"type\":\"extract_json\",\"default\":\"missing\"}");
        check("[1] " + source, "{\"type\":\"extract_json\",\"extract_type\":\"object\"}");
        check(source, filter);
        check(source, missing);
        check(source, copy);
        check(source, constant);
        check(source, remove);
        check(source, "{\"type\":\"set_field\",\"path\":\"$.b.xyz\",\"source_path\":\"$.absent\",\"default\":\"yes\"}");
        check(source, "{\"type\":\"set_field\",\"path\":\"$.none.xyz\",\"value\":\"no\"}");
        check(source, "{\"type\":\"process_and_set\",\"path\":\"$.new\",\"processors\":[" + filter + "]}");
        check(source, "{\"type\":\"for_each\",\"path\":\"$.items[*]\",\"processors\":{\"type\":\"jsonpath_filter\",\"path\":\"$.x\"}}");
        check(source, "{\"type\":\"for_each\",\"path\":\"$.items\",\"processors\":[" + constant + "]}");
        check(source, extract + "," + serial);
        check(source, "{\"type\":\"set_field\",\"path\":\"$.n\",\"value\":5},{\"type\":\"jsonpath_filter\",\"path\":\"$.n\"}," + serial);
        check(source, "{\"type\":\"jsonpath_filter\",\"path\":\"$.missing\",\"default\":5}," + serial);
        String numeric = "[{\"type\":\"regex_capture\",\"pattern\":\"(a)\",\"groups\":[1]}]";
        // The stock loader returns a null processor after logging the invalid group.
        rejects(NullPointerException.class, () -> new ProcessorChain(
            ProcessorChain.extractProcessorConfigs(Map.of("output_processors", numeric))).process("a"));
        rejects(NumberFormatException.class, () -> MlProcessors.apply("a", MlProcessors.configs(numeric)));
        check("hi / 漢\n\"x\"", "{\"type\":\"to_string\",\"escape_json\":true}");
        check("aba", replace);
        for (String groups : List.of("\"1\"", "\"[2,1]\"", "[\"0\",\"2\"]", "\"4\"")) {
            check("a\nb", "{\"type\":\"regex_capture\",\"pattern\":\"(a.)(b)\",\"groups\":" + groups + "}");
        }
        for (String condition : List.of("==7", ">=6", "<=9", "<7", ">7", "7", "exists", "regex:[0-9]", "contains:7", "not_exists")) {
            check(source, "{\"type\":\"conditional\",\"path\":\"$.n\",\"routes\":[{\"" + condition + "\":" + filter + "}],\"default\":" + missing + "}");
        }
        check(source, "{\"type\":\"conditional\",\"path\":\"$.missing\",\"routes\":[{\"not_exists\":" + filter + "}]}");
        System.out.println(count + " chains matched stock ML Commons");
    }
}
