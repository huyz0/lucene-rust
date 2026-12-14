import {setupVectorTool} from './vectors';

let observer;
// Tables: wrap each one in a block that scrolls sideways when the table is wider than the page,
// label the cells of a table that holds prose so a phone layout can stack its rows as cards, and
// show a hint above a table that has to scroll.
export function onRouteDidUpdate() {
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
        document.querySelectorAll('.markdown table').forEach(function (t) {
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

    observer?.disconnect();
    observer = new ResizeObserver(refresh);
    setup();
    document.querySelectorAll('.table-wrap').forEach(wrap => observer.observe(wrap));
    setupVectorTool();
}
