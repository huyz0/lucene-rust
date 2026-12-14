import React, {useEffect, useRef, useState} from 'react';
import Link from '@docusaurus/Link';

const storageKey = 'lucene-rs:open-branches';
const normalize = path => path.replace(/\/$/, '');
const keyOf = item => item.href ? normalize(item.href) : item.label;

function ancestors(items, path) {
  for (const item of items) {
    if (keyOf(item) === path) return item.items ? [keyOf(item)] : [];
    const nested = item.items && ancestors(item.items, path);
    if (nested) return [keyOf(item), ...nested];
  }
  return null;
}

export default function Content({sidebar, path: pathname}) {
  const path = normalize(pathname);
  const tree = useRef(null);
  const [open, setOpen] = useState(() => new Set(ancestors(sidebar, path)));
  const [focus, setFocus] = useState(path);

  useEffect(() => {
    const branches = new Set(ancestors(sidebar, path));
    try {
      for (const key of JSON.parse(localStorage.getItem(storageKey) || '[]')) {
        branches.add(key);
      }
    } catch { /* Storage is optional. */ }
    setOpen(branches);
    setFocus(path);
    const current = tree.current.querySelector('[aria-current]');
    if (current) current.firstElementChild.scrollIntoView({block: 'nearest'});
  }, [sidebar, path]);

  function toggle(key) {
    const next = new Set(open);
    if (next.has(key)) next.delete(key);
    else next.add(key);
    setOpen(next);
    try {
      // The production transpiler assumes spread operands are arrays.
      localStorage.setItem(storageKey, JSON.stringify(Array.from(next)));
    } catch { /* Keep navigation working when storage is disabled. */ }
  }

  function onKey(event, item) {
    event.stopPropagation();
    const node = event.currentTarget;
    const rows = Array.from(tree.current.querySelectorAll('[role=treeitem]'));
    const index = rows.indexOf(node);
    const key = keyOf(item);
    switch (event.key) {
      case 'Home': rows[0].focus(); break;
      case 'End': rows.at(-1).focus(); break;
      case 'ArrowUp': rows[index - 1]?.focus(); break;
      case 'ArrowDown': rows[index + 1]?.focus(); break;
      case 'ArrowRight':
        if (item.items && !open.has(key)) toggle(key);
        else node.querySelector('[role=treeitem]')?.focus();
        break;
      case 'ArrowLeft':
        if (open.has(key)) toggle(key);
        else node.parentElement.closest('[role=treeitem]')?.focus();
        break;
      case 'Enter':
      case ' ':
        node.firstElementChild.lastElementChild.click();
        break;
      default: return;
    }
    event.preventDefault();
  }

  function render(item) {
    const key = keyOf(item);
    const expanded = item.items ? open.has(key) : undefined;
    return (
      <li key={key} role="treeitem" aria-label={item.label}
          aria-expanded={expanded} aria-current={key === path ? 'page' : undefined}
          tabIndex={focus === key ? 0 : -1}
          onFocus={event => {event.stopPropagation(); setFocus(key);}}
          onKeyDown={event => onKey(event, item)}>
        <div className="tree-row" onClick={event => {
          if (event.target.closest('a')) return;
          event.currentTarget.parentElement.focus();
          if (item.items) toggle(key);
          else event.currentTarget.querySelector('a').click();
        }}>
          {item.items && (
            <svg viewBox="0 0 20 20" aria-hidden="true">
              <path d="M8 5l5 5-5 5" fill="none" stroke="currentColor" strokeWidth="1.7" />
            </svg>
          )}
          {item.href
            ? <Link to={item.href} tabIndex={-1}>{item.label}</Link>
            : <span>{item.label}</span>}
        </div>
        {expanded && <ul role="group">{item.items.map(render)}</ul>}
      </li>
    );
  }

  return (
    <nav className="docs-tree thin-scrollbar" aria-label="Docs sidebar">
      <ul role="tree" aria-label="Documentation" ref={tree}>{sidebar.map(render)}</ul>
    </nav>
  );
}
