const fs = require('node:fs');
const path = require('node:path');
const {docs} = require('./sidebars');

// Copy only the selected reference pages from the files the repository checks.
for (const dir of ['src/reference', 'src/contributing/gates']) {
  fs.rmSync(dir, {recursive: true, force: true});
}

function copyReferences(items) {
  for (const item of items) {
    if (item.items) copyReferences(item.items);
    const id = item.id ?? item.link?.id;
    const source = id?.match(/^(?:reference|contributing\/gates)\/(.+)$/);
    if (!source) continue;
    const file = `src/${id}.md`;
    const content = fs.readFileSync(`../docs/${source[1]}.md`, 'utf8')
      // A reference may sit deeper in the handbook than it does in docs/.
      .replace(/\]\((?:\.\.\/)+site\/src\//g, `](${path.posix.relative(path.posix.dirname(id), '.')}/`)
      .replace(/\]\((?:\.\.\/)+(scripts|crates|opensearch-plugin|fixtures|benchmarks|docker|\.github|\.githooks|LICENSE|NOTICE|AGENTS\.md|README\.md|Cargo\.toml|rust-toolchain\.toml)(?=[/)#])/g,
        '](https://github.com/zeroio/lucene-rust/blob/main/$1')
      .replace(/\]\((?:\.\.\/)?(parity\/|parity\.md|plugin-parity\.md|development-speed\.md|lucene-port-anchor\.json)/g,
        '](https://github.com/zeroio/lucene-rust/blob/main/docs/$1');
    fs.mkdirSync(path.dirname(file), {recursive: true});
    fs.writeFileSync(file, content);
  }
}

copyReferences(docs);
