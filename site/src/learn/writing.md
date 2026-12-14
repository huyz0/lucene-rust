# Maintain this handbook

A reader who lands on a chapter from search needs to know what it helps them do and where to go next. Use these conventions when adding a page or changing a reading path.

Edit the chapter list in `site/src/SUMMARY.md`. Every parent should answer a useful question before linking to detail. Keep stable paths when moving a chapter. The breadcrumb and sidebar use the same tree. Handwritten pages live in `site/src`. Change generated references in `docs/` because the site build copies them again.

## Page and diagram conventions

Try entering the chapter from a search result. Can you tell what problem it solves and what you need to know first? Explain the job of an unfamiliar concept before using its name. Give a complex diagram a question to answer. For a short reference, name the decision the values support before the table. Link to prerequisites where readers need them and to the next task where the result becomes useful. Check that a related page links back into the new material.

Read neighbouring sections in order. When the topic changes, explain what the last result makes possible or what question remains. Share repeated setup through a direct link and keep the expected result beside the example. Leave a warning beside any step that needs it.

Keep settings in the reference and link to measured workloads for performance claims. Use the [sample index](indexing.md) when possible.

For a flow, use the existing SVGs in `site/src/img` as templates. Label each transition, keep the row short, describe the important outcome in text and use plain-language image descriptions. A comparison chart needs units, scale, corpus and a link to the measured values.

## Check a change

```sh
site/build.sh                # includes the checks
python3 site/check.py        # repeat on an existing build
```

The checker verifies that each chapter starts with a paragraph and that readers can reach every chapter from the overview and return through links in the articles. It ignores sidebar links, breadcrumbs and pagination for this check. It also resolves local links, fragments and images and parses the JSON bodies in the worked guides.

To test the reading paths, temporarily remove the links in a chapter’s rendered text while keeping its navigation. The check should identify the stranded chapter. Replace the opening paragraph with a heading to test the introduction check. Review the wording and destinations yourself. A paragraph can be unhelpful and a valid link can point to the wrong topic.

For link errors, try a broken fragment in a local generated page and verify that the checker reports the source page and target. Rebuild to restore the output. It cannot verify a remote URL, run an OpenSearch request, establish recall or judge diagram legibility. Test examples against the applicable build before claiming runtime verification.

Open a deep link in the generated book. Expand and collapse a parent with the keyboard, switch theme, narrow the viewport and inspect the widest table. For interactive vector pages, test an invalid dimension, a small payload and a change from IVF to a graph. Check that previous and next links follow the intended reading order.

Follow the [contribution workflow](../contributing.md) to submit the change.
