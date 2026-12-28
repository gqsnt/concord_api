# How Concord sees an API

*[Concord](../../README.md) · [docs](../README.md) · guide · previous [Concord in ten minutes](tour.md) · next [Describe an API](describing-an-api.md)*

Start with two calls that someone working with your API would make together. Which choices can they make once? Which choices still belong to each operation?

```rust
let matches = riot.matches(Region::Europe);
let ids = matches.ids(&puuid).count(5).send().await?;
if let Some(id) = ids.first() {
    let game = matches.get(id).await?;
    let timeline = matches.timeline(id).await?;
}
```

In the [Riot example](../examples/riot.md), all three operations use the same region and path prefix. Only the list needs a player ID and a page size. Both lookups take a match ID. Choosing a region gives us a useful handle, even though the region appears in the host and never in the path.

## One kind of node, three positions

| Declaration | What the author puts there | What the caller gets |
|---|---|---|
| `client Riot(key: Secret)` | Common headers, the reader, the API's error type, middleware | A client constructed with the key |
| `scope matches(..region)` | The regional host from a part, plus the shared path prefix | A reusable handle from `riot.matches(Region::Europe)` |
| `GET get(id: MatchId) -> Option<Match>` | The last path segment and the meaning of a 404 | A typed call from `matches.get(id)` |

A scope can hold many path segments, or none. Adding one introduces a method and a handle. Choose it when that grouping helps someone use the client. A single shared setting can often live in a [part](describing-an-api.md#a-part-the-same-inputs-on-many-endpoints) instead.

The example uses a `region` part across several families. It also uses a `history` part for lists in different games. A part contributes inputs and statements where you write `..name`. It creates no handle. This lets two lists share pagination without adding a step to either lookup.

## Read the signature, then the block

Here is the list inside the matches scope, with its parts still named.

```rust
GET ids(puuid: Puuid, ..history, ..lol_filter) -> Vec<MatchId> {
    path "by-puuid/{puuid}/ids";
}
```

1. **Find the inputs.** The player ID is required. Expand `..history` and you find `count?: u32`, so the call gets a `.count(5)` setter. Leaving it unset lets the server choose the page size.
2. **Trace the request.** Read the client and scope for the header, host and prefix. The endpoint supplies the suffix. The part supplies `query { … }` and places `count` there. A value in `{puuid}` occupies one encoded path segment.
3. **Find the send operation.** The part also declares `paginate`. A `Vec<MatchId>` is one page. Use `.send().await` for one or `.pages().items()` for a stream of IDs. A call with no pager, such as `matches.get(id)`, can be awaited directly.
4. **Read the answer.** The nearest reader is `Json`. For `get`, a successful body decodes as a `Match`, wrapped in `Some`. Its `404 => None` arm maps that one status to absence. A 404 on `ids` has no such arm and remains an error.

## How each statement applies from root to leaf

| Statement | Rule |
|---|---|
| `path` | Join the segments in order, starting at the client. |
| `base`, `read`, `idle_timeout` | The nearest declaration wins. Changing the base keeps the accumulated path. |
| `headers`, `query` | Inherit by key. Header names ignore case. Write `override` to replace an inherited entry or `remove` to drop it. An inherited [secret stays with its base](credentials.md#a-secret-stays-with-its-base). |
| `status` | An inherited class arm such as `4xx` also covers `404`. An exact exception below it needs `override`. See [the full rules](../reference/rules.md#the-response) for class arms and `HEAD`. |
| `problem`, `middleware` | The client owns these. Every request passes through the declared middleware in order. |
| `body`, `paginate`, `idempotent`, response type | These belong to an endpoint. |

Parts contribute at the same level as the node that names them. Two parts at one level cannot both claim the same query key. An override refers to an ancestor. For the special case of merging body entries, see [Describe an API](describing-an-api.md#the-block).

## Placement is Concord's language, behaviour is Rust

The macro can check a placeholder against an input name or spot a repeated header because those relationships are visible in the declaration. Rust checks the types of the expressions inside it. The value of a header may come from a function. A body writer may serialize a struct or open a stream. The reader might return a domain type, bytes or a stream of records.

To change **where** a value goes, edit the path, query, header or body entry. To change **how** a response is interpreted, choose a [reader or status arm](responses-and-errors.md). To change **how much work** a caller will accept, look at [timeouts](calling.md#timeouts), [retries](retries.md) and [pages](pages.md).

Finally, build one call with representative values and inspect `.request()?`. This checks the assembled request before it reaches the transport. Use a [fake](testing.md) to check the answer as well. A correct Rust type can't tell you whether `startTime` should have been seconds or milliseconds.
