// Turns the links of the guide, which are written for rustdoc, into links of the site.
//
// A link to a chapter becomes a link to its page here, and a link to an item goes to docs.rs. An item
// that is not listed below stops the build. `check.mjs --rustdoc target/doc` compares the list with
// what rustdoc generated.

import { BASE, DOCS_RS, ORIGIN, pages } from '../site.mjs';

const ITEMS = {
  api: 'macro.api.html',
  api_key: 'fn.api_key.html',
  basic: 'fn.basic.html',
  bearer: 'fn.bearer.html',
  by_cursor: 'fn.by_cursor.html',
  by_link: 'fn.by_link.html',
  by_next_url: 'fn.by_next_url.html',
  by_offset: 'fn.by_offset.html',
  by_offset_limit: 'fn.by_offset_limit.html',
  by_page: 'fn.by_page.html',
  by_page_bounds: 'fn.by_page_bounds.html',
  fake: 'fn.fake.html',
  try_basic: 'fn.try_basic.html',
  Binary: 'struct.Binary.html',
  Body: 'struct.Body.html',
  ByteStream: 'struct.ByteStream.html',
  Error: 'struct.Error.html',
  Http: 'struct.Http.html',
  Items: 'struct.Items.html',
  Jitter: 'enum.Jitter.html',
  Middleware: 'trait.Middleware.html',
  Pages: 'struct.Pages.html',
  Reader: 'trait.Reader.html',
  Retry: 'struct.Retry.html',
  Secret: 'struct.Secret.html',
  Text: 'struct.Text.html',
  Transport: 'trait.Transport.html',
  'auth::CredentialStore': 'auth/trait.CredentialStore.html',
  'auth::RenewalError': 'auth/enum.RenewalError.html',
  'auth::Renewed': 'auth/struct.Renewed.html',
  'auth::Rotating': 'auth/struct.Rotating.html',
  'auth::TokenPair': 'auth/struct.TokenPair.html',
  'auth::after_401': 'auth/fn.after_401.html',
  'auth::replay_after_401': 'auth/fn.replay_after_401.html',
  'error::Kind': 'error/enum.Kind.html',
  'limit::Limit': 'limit/struct.Limit.html',
  'limit::LimitError': 'limit/enum.LimitError.html',
  'limit::Window': 'limit/struct.Window.html',
  'page::Pager': 'page/trait.Pager.html',
  'page::Paging': 'page/struct.Paging.html',
  'page::by_offset_total': 'page/fn.by_offset_total.html',
  'read::JsonLines': 'read/struct.JsonLines.html',
  'read::Sse': 'read/struct.Sse.html',
  'read::Stream': 'read/struct.Stream.html',
  'sample::library::Call': 'sample/library/struct.Call.html',
  'sign::SigV4': 'sign/struct.SigV4.html',
  'sign::body_bytes': 'sign/fn.body_bytes.html',
  'sign::check_origin': 'sign/fn.check_origin.html',
  'transfer::at_call': 'transfer/fn.at_call.html',
  'transport::TransportError': 'transport/struct.TransportError.html',
  'transport::TryInfo': 'transport/struct.TryInfo.html',
};

/** Crates that Concord re-exports. */
const CRATES = {
  reqwest: 'https://docs.rs/reqwest/0.13/reqwest/',
  http: 'https://docs.rs/http/1/http/',
  bytes: 'https://docs.rs/bytes/1/bytes/',
  'bytes::Bytes': 'https://docs.rs/bytes/1/bytes/struct.Bytes.html',
};

const chapters = new Map(pages.filter((page) => page.module).map((page) => [page.module, page.path]));

/** The address of a link of the documentation: a path from the root of the site, or a full URL. */
export function resolve(href) {
  if (href.startsWith('#')) return href;

  const [, target, fragment = ''] = /^([^#]*)(#.*)?$/.exec(href);
  if (target.startsWith(`${ORIGIN}${BASE}`)) return (target.slice(ORIGIN.length + BASE.length) || 'index.html') + fragment;
  if (target === `${DOCS_RS}guide/index.html`) return `guide/index.html${fragment}`;
  if (target === `${DOCS_RS}macro.api.html`) return `reference.html${fragment}`;
  if (/^https?:/.test(target)) return href;

  const path = target.replace(/^(struct|enum|fn|mod|macro)@/, '');
  if (path === 'crate' && fragment === '#feature-flags') return 'features.html';
  if (path === 'crate::api') return `reference.html${fragment}`;
  if (path === 'crate::guide') return `guide/index.html${fragment}`;
  if (path.startsWith('crate::guide::')) {
    const chapter = chapters.get(path.slice('crate::guide::'.length));
    if (chapter) return chapter + fragment;
  } else if (path.startsWith('crate::')) {
    const name = path.slice('crate::'.length);
    if (CRATES[name]) return CRATES[name];
    if (ITEMS[name]) return DOCS_RS + ITEMS[name];
    const [, owner, member] = /^(.*)::(\w+)$/.exec(name) ?? [];
    if (ITEMS[owner]) return `${DOCS_RS}${ITEMS[owner]}#method.${member}`;
  }
  throw new Error(`a link that the site cannot resolve: ${href}. Add the item to website/lib/links.mjs.`);
}
