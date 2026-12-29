import org.apache.lucene.index.Term;
import org.apache.lucene.search.MultiTermQuery;
import org.apache.lucene.search.RegexpQuery;
import org.apache.lucene.search.WildcardQuery;
import org.apache.lucene.util.BytesRef;
import org.apache.lucene.util.automaton.CompiledAutomaton;
import org.apache.lucene.util.automaton.RegExp;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import java.util.Random;
import java.util.TreeSet;

/**
 * Random regular expressions and wildcards, and which of a set of byte terms
 * Lucene's {@code RegexpQuery} and {@code WildcardQuery} accept: syntax flags,
 * case insensitivity, malformed patterns with their messages, surrogates and
 * terms that are not UTF-8.
 *
 * <p>Writes one file. Its first line is {@code T} and the terms in hex; every
 * other line is {@code R|W, syntax flags, case insensitive, pattern in hex,
 * answer}, tab-separated. The answer is {@code E} and the exception's message,
 * or one hex digit for every four terms, the first term the highest bit. An
 * empty byte string is {@code -}.
 *
 * <p>Arguments: the fixture directory, then optionally seed, patterns and
 * terms, for a wider search than the committed file's.
 */
public class GenRandomPatterns {
  static final String[] ATOMS = {
    "a", "b", "k", "K", "s", "\u017f", "\u212a", "1", "2", "0", "-", ".", ".", "\u00e9", "\u00c9",
    "\u20ac", "\ud834\udd1e", "\u00df", "\u03c3", "\u03c2", "\u03a3", "@", "#", "\"ab\"", "\"\"",
    "()", "\\d", "\\w", "\\W", "\\s", "\\S", "\\D", "\\\\", "\\.", "\\*", "<1-12>", "<01-12>",
    "<3-1>", "<0-9>", "<\u0661-\u0669>", "<+1-20>", "<007-100>", "[a-c]", "[^a]", "[^a-k]",
    "[ks]", "[^s]", "[\\d_]", "[\\w-z]", "[a-]", "[a-\u20ac]", "[\ud7ff-\ue000]", "[K-S]",
    "[^\\W]", "[\\]]", "[\u00e9-\u03c3]", "~", "\ufffd", "i", "I", "\u0130", "\u0131", "\u01c5"
  };
  static final int[] FLAGS = {255, 255, 255, 0, 1, 4, 8, 16, 32, 0x2d};

  static Random random;

  static String pick(String... from) {
    return from[random.nextInt(from.length)];
  }

  static String regexp(int depth) {
    switch (random.nextInt(depth <= 0 ? 1 : 8)) {
      case 0:
      case 1:
        return pick(ATOMS);
      case 2:
      case 3:
        return regexp(depth - 1) + regexp(depth - 1);
      case 4:
        return "(" + regexp(depth - 1) + "|" + regexp(depth - 1) + ")";
      case 5:
        return "(" + regexp(depth - 1) + ")"
            + pick("*", "+", "?", "{2}", "{1,}", "{0,2}", "{2,3}", "{0,0}");
      case 6:
        return regexp(depth - 1) + pick("*", "+", "?", "{2}", "|", "&", "**");
      default:
        return "(" + regexp(depth - 1) + "&" + regexp(depth - 1) + ")";
    }
  }

  static String mostlyMalformed() {
    StringBuilder b = new StringBuilder();
    for (int n = random.nextInt(7); n > 0; n--) {
      b.append(pick("a", "b", "(", ")", "[", "]", "{", "}", "<", ">", "-", "|", "&", "*", "?",
          "+", "\\", "\"", "1", "2", ",", "^", "n", "\ud834\udd1e", "~", "@", "#", "."));
    }
    return b.toString();
  }

  static String wildcard() {
    StringBuilder b = new StringBuilder();
    for (int n = random.nextInt(7); n > 0; n--) {
      b.append(pick("a", "b", "k", "1", "*", "*", "?", "?", "\\*", "\\?", "\\\\", "\\a",
          "\u00e9", "\u20ac", "\ud834\udd1e", "\\\u20ac"));
    }
    return random.nextInt(12) == 0 ? b + "\\" : b.toString();
  }

  static List<BytesRef> terms(int count) {
    List<byte[]> parts = new ArrayList<>();
    for (String s : new String[] {"a", "b", "k", "K", "s", "1", "2", "0", "-", "&", "*", ".",
        "\\", "i", "I", "\u017f", "\u212a", "\u00e9", "\u00c9", "\u20ac", "\ud834\udd1e",
        "\u00df", "\u1e9e", "\u03c3", "\u03c2", "\u03a3", "\ufffd", "\u0130", "\u0131"}) {
      parts.add(s.getBytes(StandardCharsets.UTF_8));
    }
    // A surrogate on its own, and bytes that encode nothing.
    parts.add(new byte[] {(byte) 0xed, (byte) 0xa0, (byte) 0x80});
    parts.add(new byte[] {(byte) 0xff});
    parts.add(new byte[] {(byte) 0xc3});
    parts.add(new byte[] {(byte) 0x80});
    TreeSet<BytesRef> terms = new TreeSet<>();
    terms.add(new BytesRef());
    for (byte[] p : parts) {
      terms.add(new BytesRef(p));
    }
    while (terms.size() < count) {
      ByteArrayOutputStream b = new ByteArrayOutputStream();
      int from = random.nextInt(6) == 0 ? parts.size() : 14;
      for (int n = 1 + random.nextInt(5); n > 0; n--) {
        b.writeBytes(parts.get(random.nextInt(from)));
      }
      terms.add(new BytesRef(b.toByteArray()));
    }
    return new ArrayList<>(terms);
  }

  static boolean accepts(CompiledAutomaton c, BytesRef term) {
    return switch (c.type) {
      case ALL -> true;
      case NONE -> false;
      case SINGLE -> c.term.equals(term);
      case NORMAL -> c.runAutomaton.run(term.bytes, term.offset, term.length);
    };
  }

  static String answer(boolean wildcard, String pattern, int flags, boolean fold,
      List<BytesRef> terms) {
    CompiledAutomaton c;
    try {
      Term term = new Term("f", pattern);
      c = wildcard
          ? new WildcardQuery(term).getCompiled()
          : new RegexpQuery(term, flags, fold ? RegExp.ASCII_CASE_INSENSITIVE : 0,
              RegexpQuery.DEFAULT_PROVIDER, 1_000_000,
              MultiTermQuery.CONSTANT_SCORE_BLENDED_REWRITE).getCompiled();
    } catch (IllegalArgumentException e) {
      return "E" + e.getMessage();
    }
    StringBuilder b = new StringBuilder();
    for (int i = 0; i < terms.size(); i += 4) {
      int digit = 0;
      for (int j = i; j < i + 4; j++) {
        digit = digit << 1 | (j < terms.size() && accepts(c, terms.get(j)) ? 1 : 0);
      }
      b.append(Character.forDigit(digit, 16));
    }
    return b.toString();
  }

  static String hex(byte[] bytes) {
    return bytes.length == 0 ? "-" : HexFormat.of().formatHex(bytes);
  }

  public static void main(String[] args) throws IOException {
    boolean wider = args.length > 3;
    random = new Random(wider ? Long.parseLong(args[1]) : 1);
    int patterns = wider ? Integer.parseInt(args[2]) : 800;
    List<BytesRef> terms = terms(wider ? Integer.parseInt(args[3]) : 160);
    Path out = Path.of(args[0]).resolve("regexp");
    Files.createDirectories(out);
    List<String> lines = new ArrayList<>();
    StringBuilder head = new StringBuilder("T");
    for (BytesRef t : terms) {
      head.append('\t').append(hex(Arrays.copyOfRange(t.bytes, t.offset,
          t.offset + t.length)));
    }
    lines.add(head.toString());
    for (int i = 0; i < patterns; i++) {
      boolean wildcard = random.nextInt(4) == 0;
      String pattern = wildcard ? wildcard()
          : random.nextInt(4) == 0 ? mostlyMalformed() : regexp(1 + random.nextInt(3));
      int flags = wildcard ? 0 : FLAGS[random.nextInt(FLAGS.length)];
      boolean fold = !wildcard && random.nextInt(3) == 0;
      lines.add(String.join("\t", wildcard ? "W" : "R", Integer.toString(flags), fold ? "1" : "0",
          hex(pattern.getBytes(StandardCharsets.UTF_8)),
          answer(wildcard, pattern, flags, fold, terms)));
    }
    Files.write(out.resolve("random.tsv"), lines, StandardCharsets.UTF_8);
  }
}
