#!/usr/bin/env bash
# Regenerates the flexible query parser's translated JavaCC code
# (crates/lucene-queryparser/src/flexible/{token_manager,constants,
# lookahead}.rs) from Lucene 10.6.1's generated Java:
#
#   crates/lucene-search/tools/gen_flexible.sh LUCENE_CHECKOUT
#
# LUCENE_CHECKOUT is a Lucene 10.6.1 source tree (its lucene/queryparser
# holds the generated StandardSyntaxParser*.java). The output is formatted
# with rustfmt; a clean `git diff` afterwards shows the files are exactly
# the tools' output.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../.."
lucene="${1:?usage: gen_flexible.sh LUCENE_CHECKOUT}"
java="$lucene/lucene/queryparser/src/java/org/apache/lucene/queryparser/flexible/standard/parser"
tools=crates/lucene-search/tools
# Translate and format all three files before replacing any checked-in source.
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
python3 "$tools/javacc_lexer.py" "$java/StandardSyntaxParserTokenManager.java" \
  "$tools/flexible_token_manager.header.rs" > "$out/token_manager.rs"
{ cat "$tools/flexible_constants.header.rs"; echo
  python3 "$tools/javacc_parser.py" "$java/StandardSyntaxParserConstants.java" "$java/StandardSyntaxParser.java" constants
} > "$out/constants.rs"
{ cat "$tools/flexible_lookahead.header.rs"; echo
  python3 "$tools/javacc_parser.py" "$java/StandardSyntaxParserConstants.java" "$java/StandardSyntaxParser.java" lookahead
} > "$out/lookahead.rs"
rustfmt --edition 2021 --config skip_children=true "$out/token_manager.rs" "$out/constants.rs" "$out/lookahead.rs"
cp "$out"/{token_manager,constants,lookahead}.rs crates/lucene-queryparser/src/flexible/
