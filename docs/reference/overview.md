# Concord on one page

*[Concord](../../README.md) · [docs](../README.md) · reference · next: [the grammar](grammar.md)*

Keep this page open when you use Concord and have read the tour. It sums up what a description may contain, what a call returns, what Concord promises, and where each of these stops. Each section ends with links to the pages that cover it in full.

## What Concord is

1. An API is a tree, and you describe it as one, in `concord::api!`: the client at the root, scopes for the levels in between, and endpoints at the leaves.
2. The client is a type. A scope becomes a method that returns a handle (a value that holds the inputs of the scope); an endpoint becomes a method that returns a call, and `.await` sends it.
3. Every request is built from the description, so each promise is enforced in one place, for every endpoint.
4. The macro knows no data format, authentication scheme or pager: `json`, `Json` and `by_offset` are ordinary Rust items, and you can replace them with your own.
5. It is built on `reqwest`, and is async only, on Tokio.
6. [Depend on the package `concord-api`](../../README.md#install) and use `concord` in code.

```rust
use concord::Json;

concord::api! {
    pub client Tasks {
        base "https://tasks.example.com/api/tasks";
        read Json;

        GET get(id: u64) -> Task { path "{id}"; }
    }
}
```

```rust
let tasks = Tasks::new();
let task = tasks.get(7).await?;                 // `Task` is your own struct
```

→ [The tour](../guide/tour.md); [the crates](crates.md#the-crates); [scope and limits](../design/scope.md).

## The language

### The tree

There are three kinds of node. `client Riot(key: Secret) { … }` generates a type, built with `Riot::new(key)`. `scope matches(route: MatchRoute) { … }` generates a method that returns a handle. `GET get(id: MatchId) -> Match { … }` generates a method that returns a call; an empty block is written `;`. In a block, statements come first, then children (the scopes and endpoints inside it); on the client, parts come between the two. There are seven HTTP method keywords; `METHOD "VERSION-CONTROL"` names any other method.

### The signature and the block

The signature and the inputs of any named parts determine the method arguments, setters and success type. The block describes the exchange. Look for `paginate` in the endpoint or its parts to see whether the caller must choose between one page and the full list.

- `id: u64`: required. An argument of the method, in the order written.
- `count?: u32`: optional. A setter with the same name; the input is not sent unless it is set.
- `x: Option<T>`: a required argument that may be `None`.
- `milestone?: Option<u64>`: optional, with three states: not set, set to nothing, set to a number.
- `..page`: a part (a named group of inputs and statements, declared on the client), named at the end of the inputs.
- `-> T`: the return type, what a success returns. With no arrow, a success returns `()`.

Every input must be used, at its node or below, or the description does not compile. An argument accepts the declared type, a reference to it, a string for a `String` or a `Secret`, or an array or a slice for a `Vec`.

### Twelve statements and one declaration

| Statement | What it declares | Smallest example |
|---|---|---|
| `base` | Where the URL starts. | `base "https://uploads.example.com";` |
| `path` | Segments added to the URL. | `path "files/{name}";` |
| `query` | Pairs of the query string. | `query { count; }` |
| `headers` | Request headers. | `headers { "x-api-key" = key; }` |
| `body` | The request body. | `body json(task);`, `body json { text; cursor; }` |
| `read` | The reader: how a response body becomes a value. | `read Json;` |
| `status` | Arms, written like `match` arms: what a status means here. | `status { 404 => None }` |
| `problem` | The type of the API's own error body. | `problem RiotProblem;` |
| `middleware` | A value that every request passes through, such as a signer. | `middleware Signed::new(key.clone());` |
| `paginate` | How to fetch the next page of a list. | `paginate by_offset_limit(start, count);` |
| `idempotent` | Whether the request may be sent twice, when retries are on. | `idempotent;`, `idempotent false;` |
| `idle_timeout` | How long the server may stay silent, for the calls below. | `idle_timeout Duration::from_secs(u64::from(timeout.unwrap_or(0)) + 10);` |
| `part` | A named group of inputs, with the statements that use them. | `part regional(route: Region) { base "https://{route}.api.riotgames.com"; }` |

`problem`, `middleware` and `part` appear on the client only; `body`, `paginate` and `idempotent` on an endpoint or in a part; `path` anywhere except in a part; the rest anywhere. A statement appears at most once in a node, except `middleware`.

An entry, one line of `query`, `headers` or a body, is `name;` (the key and the input share one name) or `"key" = value;`. A value is an input, fixed text, a template (`"v{version}"`) or any Rust expression. A placeholder `{x}` fills one segment of a path, or part of one; in the host, one label, or part of one. `{*x}` is allowed in a path only, as a whole segment, and its value may contain several segments. An arm binds the fields it uses, as in `200 { body } => Some(body)`: the fields are `body`, `headers` and `status`, and naming `body` reads the body.

### Names in the Rust expressions

What follows `body`, `read`, `middleware`, `paginate`, `idempotent` and `idle_timeout` is ordinary Rust, and so are the expression of an arm and the value of an entry that is not a template. No keyword of the language appears there.

- A bare name is an input of the node where the statement is written; an input of a node above is qualified with its owner: `client.key` or `matches.route`. In these expressions, an input is a reference: `&Option<u32>` for `count?: u32`.
- A bare name that is not an input is whatever Rust finds in your module, with no message.
- In its node, an input shadows an item with the same name, so refer to the item by its path: `body concord::form(form);`. The `f` of `body f { … }` is a path and is never shadowed.
- In `paginate`, an input refers to its slot on the call, which the pager reads and sets, not to its value. In `middleware`, only the client's required inputs are available.
- `?` ends the call: with a Build error in an entry or a `body`, and with the API's problem or a Mismatch in an arm. In `paginate`, `idempotent`, `idle_timeout` and `middleware`, `rustc` rejects it. In `read`, its behaviour is not promised either way.

### What a node inherits

What a node sets applies to everything below it.

- `base`, `read`, `idle_timeout`: the nearest one applies. `path` only adds segments, from the root down.
- An entry or an arm set above can be set again only with `override`, and removed only with `remove`. Within one node, each key is written once.
- Arms add to the simple rule, which reads a 2xx into the return type and makes any other status an error. An exact status wins over a class (`4xx`); under a class arm inherited from above, an exact status needs `override`.
- A part's inputs come after the node's own inputs, and its statements before the node's own statements. A key that both the part and the node set does not compile.
- Every request passes through each middleware, and nothing can remove one.
- An entry or a `path` that holds a `Secret` stays with the `base` that applies where it was written: under a different `base` below, the description does not compile until it is written again ([rule 16](rules.md#behaviour)).

→ [The grammar](grammar.md); [the rules](rules.md), rules 1 to 4, 7, 10, 13, 16, 25; [the cases](cases.md), tables 1 to 3.

## The call

```rust
let riot = Riot::new(key);
let ids  = riot.matches(Europe).ids(&puuid).count(5).send().await?;   // one page
```

Each level of the tree is one method call. A required input is an argument. An optional input has a setter with the same name; it accepts a `T`, a `&T` or an `Option<T>` (`None` unsets it).

Generated names follow the tree: the client `Riot` generates the module `riot`, its scope `matches` the handle `riot::Matches`, and the endpoint `ids` inside it the endpoint type `riot::matches::Ids`. The method `Matches::ids` returns `riot::Call<riot::matches::Ids>`. The error is `riot::Error`, with `riot::Result<T>`; the retry policy is `riot::Retry` (`concord::Retry<RiotProblem>`).

### The methods of a call

| On a call | What it does |
|---|---|
| `.await`, `send()` | Sends the request and returns the value. |
| `send_full()` | Returns the value with the status and the headers: an `Answer<T>`. |
| `send_raw()` | Returns the `reqwest::Response`, with nothing read and no arm applied. |
| `send_if_none_match(etag)` | A conditional request, on a `GET` or a `HEAD`: returns an `Answer<Option<T>>`, which is `None` on a `304` that no arm matches. |
| `pages()`, `pages().items()` | On an endpoint with `paginate`: every page; every item. |
| `request()`, `into_request()` | The built `reqwest::Request`: `request()` builds it to inspect and keeps the call; `into_request()` consumes the call. |
| `edit_request(…)` | Changes the built request before it is sent. |
| `read_response(response)` | Reads a response that you obtained yourself, with the endpoint's arms and reader. |
| `with_retry`, `with_timeout`, `with_idle_timeout` | Concord's settings, for this call. |

A client has `new(required inputs)`, the same settings, and `with_base`, `with_transport` (the transport, which actually sends the request) and `with_middleware`. An API option keeps its own name; a Concord setting starts with `with_`. Concord's own method names form a closed list that no child or optional input may use, and a minor version adds none to it unless the name starts with `with_`.

### What `.await` returns

| The response | What the caller gets |
|---|---|
| A status that an arm matches | The value of the arm. |
| A 2xx that no arm matches, `-> T` | The body, read into `T` by the nearest `read`. |
| The same, `-> Option<T>` or `-> Result<T, E>` | The body read as `T`, wrapped in `Some` or `Ok`. A `null` body does not become `None`. An alias that hides the outer wrapper fails to compile. |
| A 2xx, no arrow | `()`. The body is ignored. |
| A 2xx that no arm matches, `HEAD` with an arrow | A Mismatch. |
| Any other status that no arm matches | An error. |

A call to an endpoint with `paginate` **cannot be awaited directly**, so that nobody mistakes one page for the whole list: `.send().await` returns one page, and `.pages()` yields all of them. If you await it by mistake, `rustc` reports that it is not a future.

### The error type

Each client has one error type, with four kinds. **Build**: nothing was sent. **Transport**: the exchange failed; its class is timeout, connect, body, blocked or other. **Refused**: the API rejected the request, with a status that is not a 2xx and that no arm matches, or through an arm that ended with the API's own error. **Mismatch**: the response is not what the description promised, such as a body that cannot be read.

An error keeps the status, the headers and at most 64 KiB of the body; `e.problem()` returns the API's own error in your type. It also has `e.is_status(404)`, `e.class()`, `e.tries()`, `e.retry_after()` and `e.details()`.

### What ships beside the macro

The macro knows none of these: each is an ordinary item of `concord`, used in a description or on a client like your own would be.

| Item | What it does |
|---|---|
| `json(x)`, `form(x)`, `multipart()` (feature `multipart`) | Write a body. |
| `bracket_form(value)`, `bracket_pairs(value)` (feature `form`) | Write nested maps and indexed lists as a form or unencoded query pairs. |
| `gzip(body)` (feature `gzip-body`) | Compress buffered bytes, keeping their content type; the description sets Content-Encoding. |
| `multipart_mixed(parts)`, `multipart_related(parts)` (feature `multipart`) | Write ordered buffered or repeatable parts with their own headers; the first related part is the root. |
| `json_lines(records, max_bytes)` (feature `json`) | Write compact JSON and LF after every record, within a whole-body byte bound. |
| `Json`, `Text`, `Binary`, `read::Stream` | Read a body: whole, at most 10 MiB, or as a `ByteStream`. |
| `read::JsonLines::new(n)` (feature `json`), `read::Sse::new(n)` | Read a body as records, each at most `n` bytes, into a `RecordStream`: JSON Lines, or server-sent events. |
| `.try_map(f)`, then `.until_last_record()` or `.until_end_of_body()` | Map each record with your own function into a typed stream, `RecordStream<T, client::Error>`: a value, a record skipped, the end, or the API's own error. |
| `by_offset`, `by_offset_limit`, `by_page`, `by_page_bounds`, `by_cursor`, `by_link`, `by_next_url`, and `page::by_offset_total` | Fetch the next page. Each returns a `page::Paging`, whose methods (`has_more`, `stop_on_short_page`, …) say what the page states. |
| `basic(user, password)` | The value of an `Authorization` header for HTTP Basic. |
| `auth::Renewed`, `auth::after_401` (feature `auth`) | A middleware: a token that expires, renewed once for all the calls that wait for it, and sent only to the origin of its base. A retry rule for one more attempt after a `401`. |
| `auth::Rotating` (feature `rotating`) | A middleware: a refresh token that the server replaces at each exchange. Each new pair is saved before either token is used; the application polls its `RotationDriver`. |
| `sign::SigV4` (feature `sign`) | A middleware: AWS Signature Version 4 for each attempt, after a check of the origin; `SigV4::sign` signs one request. `sign::body_bytes` and `sign::check_origin` serve a provider's own proof. |
| `limit::Limit` (feature `limit`) | A middleware for rate limits. It waits after a `429` with `Retry-After`; it can cap the calls in flight, in all or for each key of a bucket, and keep buckets with windows known in advance or learned from the headers of responses. |
| `transfer::at(call, url)`, `transfer::at_call(call, url)` | A call of a second description, sent to a URL that the API returned, once the URL is checked. `at_call` reports a bad URL as a Build error of that client. |

Other formats use the same extension points. [Binary frames](../guide/recipes.md#binary-frames) use `LengthDelimitedCodec` on a `ByteStream`; provider checks and terminal events remain the application's responsibility. [Multipart responses and batches](../guide/recipes.md#a-multipart-response-and-its-batch) use `multer` under a whole-response bound and `multipart_mixed` for the request, keeping completed replies when a later part fails. A JSON array is read whole with `Json.limit(…)` into `Vec<T>`; Concord has no incremental JSON reader. [Several hosts](../guide/recipes.md#several-hosts) use separate clients and an application loop with engine retries off and one overall timeout; Concord supplies no host pool.

→ [The rules](rules.md), rules 2, 11, 12, 15, 17, 20, 21, 24; [what a generated client has](crates.md#what-a-generated-client-has), in the crates; [the contracts](contracts.md), C5, C6, C8.8.

## What Concord promises

The promises cover the requests that the description builds.

| # | Concord promises | It depends on |
|---|---|---|
| G1 | Default error formatting, attempt logs and documented redacted `Debug` types omit payload values. | `e.details()`, raw requests/responses and testkit captures can show values on purpose. |
| G2 | A value stays where it is placed: it cannot change the structure of the request. | The request as built. After `.edit_request(…)`, it is not checked again. |
| G3 | Nothing declared goes to another origin; a secret does not follow a change of `base`. | Concord's own client, which follows no redirects. Your own client that follows them is outside the promise. |
| G4 | The body of an error response is never read as the success type. | None of your arms saying otherwise. |
| G5 | A body read whole stops at 10 MiB, and what an error keeps is bounded. | A body read whole. A stream has no limit. |
| G6 | The request is built once. Buffered multipart boundaries are deterministic; streaming form-data chooses one random boundary per body and reuses it for every attempt. | Your own code doing the same: a middleware can compute anything. |
| G7 | No call waits forever on a silent server: 30 seconds of silence at most. | Silence of the transport, or of a body being read. A middleware's or a reader's own wait is bounded only by the call timeout, `timeout`. |
| G8 | Concord's engine retries a request only when you set a retry policy, and only when the request as it was built may be sent again: by its method, by its `idempotent` mark, or because the policy lists the status of its refusal. | What Concord itself passes down. `concord::Http` resends nothing on its own; what a middleware, or a `reqwest::Client` of your own, sends again happens below it ([what can send a request twice](../guide/retries.md#what-can-send-a-request-twice)). |
| G9 | With no arrow, the status alone is the result. | No arm that applies reads a body; otherwise it does not compile. |
| G10 | A list never looks complete when it is not: a next page that cannot be fetched is an error. | Five checks, one of them against the request just sent. A longer cycle, or a list that never ends, is not detected. |

**A signed API is signed by construction:** its signer is a `middleware`, and nothing can remove it. This depends on the author declaring the signer last.

Four things are your own code: `.edit_request(…)`; a pager; a middleware or a transport; and a response that you obtained yourself.

→ [What Concord promises](../guide/promises.md): the promises, the safe defaults, and where the promises stop.

## What fails silently

If you guess wrong about one of these, no message tells you, so learn them first. Each number is a rule in [the rules](rules.md).

- **5.** The URL is the nearest `base`, then every `path`. It ends with `/` when the last of these does.
- **8.** A value is sent as `serde` serializes it. A list repeats its key. A `None` in an entry sends nothing.
- **15.** An error keeps 64 KiB of the body and prints no value; call `details()` when you want the values.
- **18.** Retries are off until you turn them on. Then only a request that may be repeated is retried: `GET`, `HEAD`, `OPTIONS`, `PUT`, `DELETE` unless `idempotent false;`, an endpoint marked `idempotent;`, a status listed with `not_applied_on`. An unmarked `POST` is not retried after a failed connection. `with_retry` on a call replaces the client's policy.
- **19.** At most 30 seconds of silence, on the transport and on a body while it is read; time spent in a middleware is not silence. A body in memory is sent in one piece. The whole call has no limit until you set a call timeout, `timeout`.
- **22.** `concord::Http`: 30 seconds to connect, no redirects followed, no cookies by default. Your own `reqwest::Client` keeps its own settings.
- **23.** Names in the logs, never values.

And the silent half of seven rules that are otherwise checked:

- **9.** A whole-body `None` omits the body and its inferred content type. A `None` passed to the JSON writer can produce `null`. A body of entries leaves out an entry whose outer value is `None`; in JSON, `"k" = Some(x);` writes `null` when `x` is `None`. A form has no `null`.
- **10.** An `override` with `None` sends nothing for that key. For each send, the order is `idle_timeout`, then `idempotent`, then the request by kind, from the client down. An entry keeps the position where its key was first written.
- **11.** There is no default format: the nearest `read` applies. `Json`, `Text` and `Binary` stop at 10 MiB.
- **12.** With no arrow, success returns `()` and the body is ignored.
- **16.** A secret is read once, when the request is built.
- **20.** `request()` shows the values that the description places, including a `Secret`, but not what a middleware or a transport adds.
- **26.** A middleware is made once, in `new`, and shared by every handle and every call.

→ [The silent rules, in short](rules.md#the-silent-rules-in-short), in the rules.

## What Concord does not do

A fact of the API that every caller shares belongs in the description; state that lives across calls (a cache of responses) belongs in your own Rust value.

| Concord does not | The escape hatch |
|---|---|
| Obtain a token (OAuth2 and the like), sign with a protocol other than AWS Signature Version 4, or share a limit between processes | A middleware that you write. A token that is renewed, a refresh token that rotates, AWS Signature Version 4, and limits shared by the calls of one process ship: `concord::auth`, `concord::sign`, `concord::limit`. |
| Retry by default | `with_retry(Retry::standard())`. |
| Follow a redirect | An arm for the `3xx` and a second request; or your own `reqwest::Client` that follows them, outside G3. |
| Send a `Body::stream` twice | `Body::repeatable`, when the source can be opened again ([a body that is opened again](../guide/bodies.md#a-body-that-is-opened-again-for-each-attempt)); otherwise your own loop ([a body that is a stream](../guide/bodies.md#a-body-that-is-a-stream)). |
| Follow pages to another host, or poll by repeating a request | Your own loop. |
| Send a call of the API to another origin that the server returns | Same origin: `call.at_url(url)`. Another origin: a second description of that host, with none of your keys, and `concord::transfer::at(call, url)`. |
| Send a header whose name the caller chooses (`x-amz-meta-*`) | Your own method on the call, using `.edit_request(…)`. |
| Put a `middleware` on a scope | A middleware on the client that looks at `info.endpoint()`. |
| Make a raw call on a handle | An endpoint, or your own method beside the generated ones. |
| Decompress a response by default | The feature `gzip` or `deflate`, then `builder.gzip(true)` or `builder.deflate(true)` in `concord::Http::with(…)` ([compression, proxies and TLS](../guide/calling.md#compression-proxies-and-tls)); or your own reader. |
| Read CSV records, or reconnect a stream of server-sent events | `read Stream;` yields the bytes, and another crate splits them into records; a loop of your own reconnects. |
| Offer a blocking API | A blocking program runs it on its own Tokio runtime. |

→ [Scope and limits](../design/scope.md).

This checkout reports `5.0.0-rc.1` and disables publishing. The tests use fixtures and loopback servers. Editor support inside `api! { }` has not been verified.

See [Alternatives](../design/alternatives.md) for why each choice was made, and for the strongest alternative to each.
