const {themes} = require('prism-react-renderer');
const repo = 'https://github.com/zeroio/lucene-rust';

module.exports = {
  title: 'Lucene-RS',
  tagline: 'Native search and indexing for Apache Lucene indexes',
  url: 'https://zeroio.github.io',
  baseUrl: '/lucene-rust/',
  trailingSlash: true,
  onBrokenLinks: 'throw',
  markdown: {format: 'md', mermaid: true, hooks: {onBrokenMarkdownLinks: 'throw'}},
  presets: [['classic', {
    blog: false,
    pages: false,
    docs: {
      path: 'src',
      exclude: ['SUMMARY.md'],
      routeBasePath: '/',
      sidebarPath: require.resolve('./sidebars.js'),
      editUrl: ({docPath}) => {
        const source = docPath.replace(/^(reference|contributing\/gates)\//, 'docs/');
        return `${repo}/edit/main/${source === docPath ? 'site/src/' : ''}${source}`;
      },
    },
    theme: {customCss: require.resolve('./custom.css')},
  }]],
  clientModules: [require.resolve('./custom.js')],
  themes: [
    '@docusaurus/theme-mermaid',
    [require.resolve('@easyops-cn/docusaurus-search-local'), {
      docsDir: 'src', docsRouteBasePath: '/', indexBlog: false, hashed: true,
    }],
  ],
  themeConfig: {
    colorMode: {respectPrefersColorScheme: true},
    docs: {sidebar: {hideable: true, autoCollapseCategories: false}},
    navbar: {
      title: 'Lucene-RS',
      items: [
        {to: '/get-started/', activeBaseRegex: '/get-started/?$', label: 'Get started'},
        {to: '/benchmarks/', activeBaseRegex: '/benchmarks/?$', label: 'Benchmarks'},
        {href: repo, label: 'GitHub', position: 'right'},
      ],
    },
    prism: {
      theme: themes.github, darkTheme: themes.dracula,
      additionalLanguages: ['rust', 'java', 'bash', 'sql', 'toml', 'http'],
    },
  },
};
