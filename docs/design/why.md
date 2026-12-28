# Why Concord

*[Concord](../../README.md) · [docs](../README.md) · design · next [alternatives](alternatives.md)*

When you add an operation to a Rust client, what do you have to know about the service? What else do you have to remember about the way your team writes clients?

Concord tries to make the answer to the second question small. You describe where an operation belongs, what callers can ask for and how to interpret the reply. The macro uses those decisions to build the interface and the request together.

[How I got to Concord](../design.html) is the longer argument. It starts with [four flat methods](../../tests/real-apis/tests/design/flat.rs), then works through [twelve implementations of an endpoint trait](../../tests/real-apis/tests/design/endpoints.rs). At forty operations, which relationships can a caller still see? Open the essay in a browser to follow the changes and inspect the resulting declaration.

## Consider a small patch

The [Riot client](../examples/riot.md) already lists a player's matches and looks up a match by ID. Add the timeline of a game. Suppose the caller got the ID from a teammate. They know the region and the match ID. Asking them for the player who played it would be a mistake.

Here's the addition inside `scope matches(..region)`.

```rust
GET timeline(id: MatchId) -> Option<Timeline> {
    path "{id}/timeline";
    status { 404 => None }
}
```

And here's the call a reader can predict from it.

```rust
let matches = riot.matches(Region::Europe);
let game = matches.get(&id).await?;
let events = matches.timeline(&id).await?;
```

The author of the patch has made a few consequential decisions. A reviewer with the provider's docs open can check each one.

| Question | Where to look |
|---|---|
| Which host serves the request? | `matches` takes `..region`. Its `Region` selects the host. |
| Which version does it use? | The scope owns `lol/match/v5/matches`. The method adds the ID and `timeline`. |
| Does it accept paging options? | Only the history list brings in `..history`. The timeline call has no `.count(…)` setter. |
| What if the game has expired? | The new method gives a 404 the meaning `None`. A 404 on the list remains a refusal. |
| Will the reply decode? | The client selects `Json`. Rust checks the reader against the type. The author still has to check `Timeline` against real data. |

The most useful decision here is **where the method lives**. Its position determines which handle offers it and which request rules it inherits. There is no separate forwarding method to keep in sync.

## Read the same code six months later

If the whole match family moves, change one prefix. A new endpoint under `matches` gets it too. If the timeline stays on the old version, the declaration has to change shape. Shorten the parent path and put the version on each affected operation until the paths agree again. The caller can keep using `matches.timeline(&id)`.

Other changes cut across branches. The time filter belongs to histories in both League of Legends and Teamfight Tactics. In the [description](../../tests/real-apis/src/riot/description.rs), `part history` keeps the optional input, its wire name `startTime` and the paging rule together. Each list that opts in names the part. Sharing that rule adds no level to the caller's interface.

## Which mistakes become harder?

A child can't quietly replace a header set by its parent. An explicit `override` also fails to compile when the inherited header disappears. The [pull request example](../../concord-api/examples/pull_request.rs) uses this rule to ask for a diff instead of JSON at the same address.

An incorrect media type can still be a valid header. A stale path can still return a 404 that the client interprets as absence. Check the actual request and the meaning of the reply against evidence independent of the declaration. The [offline tests](../../tests/real-apis/tests/design.rs) illustrate what a fake can check.

## When the trade is worthwhile

For a few independent operations, flat methods with good helpers are hard to beat. An endpoint trait can share execution and preserve each operation's result type. A private constructor can enforce a common prefix. If those are enough, keep them.

Concord becomes useful when the same relationships keep turning up in client construction, method signatures, request assembly and code review. In exchange, contributors learn the declaration syntax, compile generated Rust and maintain the mapping as the service changes. You still write the data types, provider-specific Rust and application workflows.

[How to model an API](../guide/model.md) · [How generation works](../internals/macro.md) · [Scope and limits](scope.md)
