// Keep mdBook bookmarks working on static hosts, including heading fragments.
const fs = require('node:fs');
const path = require('node:path');

for (const file of fs.globSync('**/*.md', {cwd: 'src'})) {
  if (file === 'SUMMARY.md') continue;
  const id = file.slice(0, -3);
  const route = id === 'introduction' ? './' : './' + path.basename(id) + '/';
  const target = path.join('book', path.dirname(id), route, 'index.html');
  if (!fs.existsSync(target)) throw new Error(`Missing destination for ${file}`);
  fs.writeFileSync(`book/${id}.html`, `<!doctype html>
<meta charset="utf-8">
<title>Lucene-RS</title>
<script>location.replace("${route}" + location.search + location.hash)</script>
<meta http-equiv="refresh" content="0; url=${route}">
<a href="${route}">Open documentation</a>
`);
}

// Handbook pages that were folded into the pages below keep their old URLs working.
const removed = {
  analytics: 'learn/cache', batches: 'guides/realtime', columns: 'guides/doc-values',
  concurrency: 'performance', configuration: 'settings', dense: 'guides/neural-and-sparse',
  diagnostics: 'reference/operations', execution: 'learn/learn-eligible', experiments: 'benchmarks/how-to-read',
  fetch: 'features', fields: 'engine', indexing: 'get-started', lifecycle: 'guides/realtime',
  memory: 'reference/operations', monitor: 'reference/operations', pager: 'learn/storage',
  patterns: 'features', plans: 'guides/sql', production: 'reference/operations',
  rag: 'guides/neural-and-sparse', scoring: 'features', search: 'get-started',
  skew: 'guides/partitions', sparse: 'guides/neural-and-sparse', trace: 'contributing',
  updates: 'guides/realtime', visibility: 'guides/realtime',
};
for (const [name, to] of Object.entries(removed)) {
  if (!fs.existsSync(path.join('book', to, 'index.html'))) throw new Error(`Missing destination for learn/${name}: ${to}`);
  const page = (up) => `<!doctype html>
<meta charset="utf-8">
<title>Lucene-RS</title>
<script>location.replace("${up}${to}/" + location.search)</script>
<meta http-equiv="refresh" content="0; url=${up}${to}/">
<a href="${up}${to}/">Open documentation</a>
`;
  fs.writeFileSync(`book/learn/${name}.html`, page('../'));
  fs.mkdirSync(`book/learn/${name}`, {recursive: true});
  fs.writeFileSync(`book/learn/${name}/index.html`, page('../../'));
}
