# The website

The source of <https://gqsnt.github.io/concord_api/>. It needs Node 24 and no package:

```sh
node website/build.mjs                          # writes website/dist
node website/check.mjs                          # links, anchors, metadata, search index
node website/check.mjs --rustdoc target/doc     # the links to docs.rs too, after `cargo doc`
node website/serve.mjs                          # http://localhost:4000/concord_api/
```

The text is not here. The site renders the files that rustdoc and GitHub show, so edit those:

| Page | Comes from |
|---|---|
| The guide, the recipes, the glossary | `concord-api/src/guide/*.md` |
| The `api!` language | `concord-macros/src/reference.md` |
| Feature flags | the front page of `concord-api/src/lib.rs`, compared with its `Cargo.toml` |
| Examples | `examples/README.md` and `examples/*.rs` |
| Changelog, version | `CHANGELOG.md`, `Cargo.toml` |
| The code on the front page | `README.md` |

`site.mjs` lists the pages in reading order. To add one that belongs to no crate, write
`website/content/<name>.md` and add a line there:

```js
{ path: 'name.html', title: 'Its title', menu: 'Its title', source: 'website/content/name.md' }
```

The build stops at Markdown that it does not support, at a link to an item that `lib/links.mjs` does
not list, and at a chapter or an example that the site leaves out.

The fonts in `assets/fonts` are Instrument Sans and JetBrains Mono, under the SIL Open Font License.
