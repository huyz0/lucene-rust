# Maintain this handbook

Edit the chapter list in `site/src/SUMMARY.md`. Every parent should answer a useful question before linking to detail. Keep stable paths when moving a chapter. The breadcrumb and sidebar use the same tree. Handwritten pages live in `site/src`. Change generated references in `docs/` because the site build copies them again.

## Page and diagram conventions

Open with the decision or action. State prerequisites, provide a complete example and name an observable result. Include at least one case where the advice changes. Keep settings in the reference and link to measured workloads for performance claims. Use the [sample index](indexing.md) when possible.

For a flow, use the existing SVGs in `site/src/img` as templates. Label each transition, keep the row short, describe the important outcome in text and use plain-language image descriptions. A comparison chart needs units, scale, corpus and a link to the measured values.

## Check a change

```sh
site/build.sh                # includes the checks
python3 site/check.py        # repeat on an existing build
```

The checker resolves local chapter links, fragments and image paths, parses the JSON bodies in the worked guides and checks expected pages against the generated site. To check the checker, try a broken fragment or a site-root link to a file outside the published book in a local generated page and verify it reports the source page and target. Rebuild to restore the output. It cannot verify a remote URL, run an OpenSearch request, establish recall or judge diagram legibility. Test examples against the applicable build before claiming runtime verification.

Open a deep link in the generated book. Expand and collapse a parent with the keyboard, switch theme, narrow the viewport and inspect the widest table. For interactive vector pages, test an invalid dimension, a small payload and a change from IVF to a graph. Check that previous and next links follow the intended reading order.
