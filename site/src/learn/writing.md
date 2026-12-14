# Maintain this handbook

**Rule: say only what readers do not already know.** Assume they know Lucene and OpenSearch. Where behaviour is standard, say in one line that it works as in Lucene or OpenSearch, then list what is unique: perf optimisations with measured numbers, limits, gotchas, extra features and defaults that differ from stock. Do not teach the standard parts or write walkthroughs of generic steps.

## Layout

Edit the chapter list in `site/src/SUMMARY.md`; the sidebar and breadcrumbs come from it. Keep paths stable when moving a chapter. Handwritten pages live in `site/src`. Pages under `reference/` and `contributing/gates/` are copies of files in `docs/`: change them there, because the build copies them again.

Link measured claims to their report and keep settings in the settings reference. For a flow diagram, use the SVGs in `site/src/img` as templates and give every chart units, scale, corpus and a link to the measured values.

## Check a change

```sh
site/build.sh                # includes the checks
python3 site/check.py        # repeat on an existing build
```

The checker verifies that each chapter starts with a paragraph, that every chapter is reachable from the overview through links in the articles (sidebar, breadcrumbs and pagination do not count), that local links, fragments and images resolve, and that JSON bodies in the guides parse. It cannot verify remote URLs, run an OpenSearch request or judge diagram legibility; test examples against the applicable build before claiming they run.

Follow the [contribution workflow](../contributing.md) to submit the change.
