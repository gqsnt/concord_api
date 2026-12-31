// What the site holds, and in which order.
//
// To add a page: write its Markdown, in `website/content/` unless it belongs to the crate, and add a
// line below. The menu, the previous and next links, the search, the site map and the checks follow
// from this list.

export const TITLE = 'Concord';
export const TAGLINE = 'Describe an HTTP API once, as a tree, and call it as typed Rust.';
export const ORIGIN = 'https://gqsnt.github.io';
/** Where the site is served. Only `404.html` and the absolute links in metadata depend on it. */
export const BASE = '/concord_api/';
export const REPOSITORY = 'https://github.com/gqsnt/concord_api';
export const DOCS_RS = 'https://docs.rs/concord-api/latest/concord_api/';

const guide = (module, title, menu) => ({
  path: `guide/${module.replace(/_/g, '-')}.html`,
  title,
  menu: menu ?? title,
  source: `concord-api/src/guide/${module}.md`,
  module,
});

/**
 * A page has a `path`, a `title`, a `menu` label and one of:
 * - `source`: a Markdown file of the repository, rendered as it is;
 * - `view`: a page that `build.mjs` assembles from several files.
 */
export const groups = [
  {
    title: 'Guide',
    pages: [
      guide('getting_started', 'Getting started'),
      guide('describing', 'Describing an API'),
      guide('calling', 'Calling a client'),
      guide('responses', 'Responses and errors'),
      guide('bodies', 'Bodies and streams'),
      guide('credentials', 'Credentials and OAuth'),
      guide('pagination', 'Pagination'),
      guide('resilience', 'Resilience and retries'),
      guide('observability', 'Observability and tracing', 'Observability'),
      guide('testing', 'Testing with concord-testkit', 'Testing'),
      guide('extending', 'Extending Concord'),
    ],
  },
  {
    title: 'In practice',
    pages: [
      guide('recipes', 'Recipes'),
      { path: 'examples.html', title: 'Examples', menu: 'Examples', view: 'examples' },
    ],
  },
  {
    title: 'Reference',
    pages: [
      {
        path: 'reference.html',
        title: 'The api! language',
        menu: 'The api! language',
        source: 'concord-macros/src/reference.md',
      },
      { path: 'features.html', title: 'Feature flags', menu: 'Feature flags', view: 'features' },
      { ...guide('glossary', 'Glossary'), path: 'glossary.html', terms: true },
      { path: 'changelog.html', title: 'Changelog', menu: 'Changelog', source: 'CHANGELOG.md' },
    ],
  },
];

/** The chapter that explains what each example shows. */
export const companions = {
  github: 'getting_started',
  pull_request: 'describing',
  pagination: 'pagination',
  errors: 'responses',
  uploads: 'bodies',
  rate_limits: 'resilience',
  token_renewal: 'credentials',
};

export const pages = groups.flatMap((group) => group.pages.map((page) => ({ ...page, group: group.title })));
