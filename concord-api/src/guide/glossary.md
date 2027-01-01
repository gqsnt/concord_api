The words that this guide and the reference use, and what each one means here.

# In a description

- **Description.** Everything between the braces of one `api!`: the facts about an API, with no
  choices of the caller in it.
- **Client.** The root of the tree. It becomes the type that you construct, `Github`, and a module of
  the same name in snake case, `github`.
- **Scope.** A branch: endpoints that share a path, an input or a host. It becomes a method that
  returns a handle.
- **Endpoint.** A leaf: one HTTP method and what it returns. It becomes a method that returns a call.
- **Part.** A named group of inputs and the statements that place them, added to an endpoint with
  `..name`. Callers do not see it.
- **Input.** A value that the caller provides. `owner: String` is an argument, and `page?: u32` is an
  optional setter.
- **Statement.** One line or block of a node, such as `path`, `query { }` or `read`.
- **Entry.** One line inside `query`, `headers` or a body: a key and the value it gets.
- **Template.** Text with placeholders, such as `"repos/{owner}/{name}"`.
- **`override` and `remove`.** The only two ways to change an entry or an arm that was inherited.
- **Extension.** Resources added to a client from another file, with the `extend!` macro of its
  module.

# From a response to a value

- **Reader.** What turns a response body into a value: `Json`, `Text`, `Binary`, or your own. Named by
  `read`.
- **Writer.** A function that returns a request [`Body`](crate::Body), such as `json` or `form`.
- **Arm.** One line of `status { }`, which gives a status its own meaning: `404 => None`.
- **Problem.** The API's own error body, declared once with `problem`, and decoded for every refusal.

# The four kinds of error

- **Build.** The request could not be built. Nothing was sent.
- **Transport.** There is no complete response: no connection, a timeout, or a body that broke off.
- **Refused.** A status outside `2xx` that no arm handles, or the API's own problem returned by an
  arm. A redirect that was not followed and a crash of the server are both Refused.
- **Mismatch.** A response that does not fit the description: a body that does not decode or is too
  large, or a status that a strict set of arms leaves out.

# On the caller's side

- **Handle.** The value of a scope, such as `github.repo("me", "app")`. It sends nothing. Keep it,
  clone it, pass it on.
- **Call.** The value of an endpoint: a request that has not been sent. `.await` sends it.
- **Setting.** A choice of the caller, on a client or on one call. Its name starts with `with_`.
- **Page and item.** One response of a list, and one element in it. `.pages()` walks the first, and
  `.pages().items()` the second.
- **Pager.** The rule that gives the call for the next page, such as `by_link()`. Named by `paginate`.
- **Slot.** Inside `paginate`, an input is not its value but its place on the call, which the pager
  fills in for the next page.

# When a call runs

- **Attempt.** One try at sending the request. A call has one, or several with a retry policy.
- **Middleware.** A layer that every attempt passes through, such as a signer or a rate limit.
- **Transport.** What sends the request in the end: `reqwest`, or a function in a test.
- **Idle timeout.** How long no data may move before the call ends. 30 seconds by default.
- **Call timeout.** The limit on everything: attempts, waits and reading the body. None by default.
- **Origin.** The scheme, the host and the port of a URL. Credentials never cross from one origin to
  another by themselves.
- **Secret.** Text that is sent, and never printed. It stays with the `base` it was written under.
