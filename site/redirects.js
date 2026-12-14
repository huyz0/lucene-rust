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
