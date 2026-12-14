const fs = require('node:fs');
const path = require('node:path');

// Keep the chapter order and nesting in the same outline that check.py validates.
const root = {type: 'category', label: 'Lucene-RS', collapsed: false, items: []};
const stack = [root];
for (const line of fs.readFileSync(path.join(__dirname, 'src/SUMMARY.md'), 'utf8').split(/\r?\n/)) {
  if (!line || line === '# Summary') continue;
  if (line.startsWith('# ')) {
    stack.length = 1;
    const section = {type: 'category', label: line.slice(2), items: []};
    root.items.push(section);
    stack.push(section);
    continue;
  }
  const match = /^( *)(- )?\[(.+)\]\((.+)\.md\)$/.exec(line);
  if (!match) throw new Error('Invalid sidebar entry: ' + line);
  const [, spaces, bullet, label, id] = match;
  if (!bullet) {
    root.link = {type: 'doc', id};
    continue;
  }
  const depth = 2 + spaces.length / 2;
  const parent = stack[depth - 1];
  if (!parent) throw new Error('Invalid sidebar indentation: ' + line);
  if (parent.type === 'doc') {
    parent.type = 'category';
    parent.link = {type: 'doc', id: parent.id};
    delete parent.id;
    parent.items = [];
  }
  const page = {type: 'doc', label, id};
  parent.items.push(page);
  stack.length = depth;
  stack.push(page);
}

// A single overview and its children can share the section's disclosure row.
for (const section of root.items) {
  const [overview] = section.items;
  if (section.items.length === 1 && overview.link) {
    section.link = overview.link;
    section.items = overview.items;
  }
}
module.exports = {docs: [root]};
