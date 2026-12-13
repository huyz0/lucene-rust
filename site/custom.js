// Tables: wrap each one in a block that scrolls sideways when the table is wider than the page,
// label the cells of a table that holds prose so a phone layout can stack its rows as cards, and
// show a hint above a table that has to scroll.
(function () {
    function labelCells(t) {
        var heads = Array.prototype.map.call(
            t.querySelectorAll('thead th'),
            function (th) { return th.textContent.trim(); });
        if (heads.length < 3) return;
        // Only tables with prose in a column become cards. Tables of numbers read better as a
        // grid, so they stay a grid and scroll sideways.
        var rows = t.querySelectorAll('tbody tr');
        var prose = heads.some(function (_, i) {
            var total = 0;
            rows.forEach(function (tr) { total += tr.children[i] ? tr.children[i].textContent.length : 0; });
            return rows.length > 0 && total / rows.length > 40;
        });
        if (!prose) return;
        t.classList.add('stack');
        t.querySelectorAll('tbody tr').forEach(function (tr) {
            Array.prototype.forEach.call(tr.children, function (td, i) {
                if (heads[i]) td.setAttribute('data-label', heads[i]);
            });
        });
    }

    function hint(wrap) {
        var h = wrap.previousElementSibling;
        if (!h || !h.classList.contains('table-scroll-hint')) {
            h = document.createElement('p');
            h.className = 'table-scroll-hint';
            h.textContent = 'This table scrolls sideways.';
            wrap.parentNode.insertBefore(h, wrap);
        }
        var stacked = wrap.firstChild.classList.contains('stack') &&
            window.matchMedia('(max-width: 700px)').matches;
        h.classList.toggle('is-visible', !stacked && wrap.scrollWidth > wrap.clientWidth + 1);
    }

    function setup() {
        document.querySelectorAll('.content main table').forEach(function (t) {
            if (t.parentElement && t.parentElement.classList.contains('table-wrap')) return;
            labelCells(t);
            var d = document.createElement('div');
            d.className = 'table-wrap';
            t.parentNode.insertBefore(d, t);
            d.appendChild(t);
        });
        refresh();
    }

    function refresh() {
        document.querySelectorAll('.table-wrap').forEach(hint);
    }

    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', setup);
    else setup();
    window.addEventListener('resize', refresh);
})();

// mdBook 0.4 renders a branch and its child list as adjacent list items.
// Leave the built-in toggle and URL resolution intact.
(function () {
    const root = document.querySelector('#sidebar .chapter');
    const main = document.querySelector('main');
    if (!root || !main) return;
    const current = root.querySelector('a.active');
    const path = [];
    let item = current && current.parentElement;
    while (item && item.matches('.chapter-item')) {
        path.unshift(item);
        const list = item.parentElement;
        item = list.matches('ol.section') ? list.parentElement.previousElementSibling : null;
    }
    if (current) current.setAttribute('aria-current', 'page');

    root.querySelectorAll('a.toggle').forEach(function (toggle, index) {
        const row = toggle.parentElement;
        const page = row.querySelector('a[href]');
        const children = row.nextElementSibling?.querySelector(':scope > ol.section');
        if (!page || !children) return;
        const key = 'lucene-rs:branch:' + page.pathname;
        let saved;
        try { saved = localStorage.getItem(key); } catch (_) { /* Storage is optional. */ }
        row.classList.toggle('expanded', path.includes(row) || saved === 'true');
        children.id = 'doc-branch-' + index;
        toggle.setAttribute('role', 'button');
        toggle.setAttribute('aria-label', 'Toggle ' + page.textContent.trim());
        toggle.setAttribute('aria-controls', children.id);
        toggle.tabIndex = document.documentElement.classList.contains('sidebar-visible') ? 0 : -1;
        function sync() {
            toggle.setAttribute('aria-expanded', String(row.classList.contains('expanded')));
        }
        sync();
        // mdBook may stop before attaching its listener if session storage is blocked.
        toggle.addEventListener('click', function (event) {
            event.stopImmediatePropagation();
            row.classList.toggle('expanded');
            sync();
            try { localStorage.setItem(key, toggle.getAttribute('aria-expanded')); } catch (_) {}
        }, true);
        toggle.addEventListener('keydown', function (event) {
            if (event.key !== 'Enter' && event.key !== ' ') return;
            event.preventDefault();
            toggle.click();
        });
    });
    if (path.length > 1) {
        const nav = document.createElement('nav');
        nav.className = 'doc-trail';
        nav.setAttribute('aria-label', 'Breadcrumb');
        path.forEach(function (row) {
            const link = row.querySelector('a[href]');
            const crumb = document.createElement(link === current ? 'span' : 'a');
            if (link !== current) crumb.href = link.href;
            else crumb.setAttribute('aria-current', 'page');
            crumb.textContent = link.textContent;
            nav.appendChild(crumb);
        });
        main.prepend(nav);
    }
    function reveal() {
        if (current) current.scrollIntoView({block: 'center'});
    }
    reveal();
    document.querySelector('#sidebar-toggle-anchor')?.addEventListener('change', reveal);
})();
