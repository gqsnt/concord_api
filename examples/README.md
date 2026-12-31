# Examples

Each file is a complete program, short enough to read in one sitting.

```sh
cargo run -p examples --example github
```

| Example | Shows |
|---|---|
| [`github`](github.rs) | A client for the real GitHub API: scopes, an optional token, a `404` that means `None`, pages. Needs a network. |
| [`pull_request`](pull_request.rs) | Nested GitHub scopes, a shared pagination `part`, and an `Accept` override for JSON vs. diff at the same URL. |
| [`pagination`](pagination.rs) | A paginated list, page by page and item by item. |
| [`errors`](errors.rs) | The API's own error type, and telling a refusal from a timeout or a malformed answer. |
| [`uploads`](uploads.rs) | A file streamed to a second host, and reopened when an attempt fails. |
| [`rate_limits`](rate_limits.rs) | A budget shared by every task that uses the client. |
| [`token_renewal`](token_renewal.rs) | A token that expires, renewed once for all the calls that wait for it. |

The [website](https://gqsnt.github.io/concord_api/examples.html) shows their source, next to the
chapter of the guide that each one goes with.

All but the first answer from a script or a function in place of the network, which is also how
you would test a client of your own.

For larger descriptions, see the [real APIs](../tests/apis/src) that the tests compile: Stripe,
Slack, Kubernetes, Amazon S3 and others.
