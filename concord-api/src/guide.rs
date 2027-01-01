//! A guide to describing APIs and using the clients that come out.
//!
//! Read it in this order, or start with [`calling`] if you were handed a client that somebody else
//! described. Each page ends with a link to the next one. Every example compiles, and those that
//! send a request run against a [fake transport](crate::fake).
//!
//! | | Page | Covers |
//! |---|---|---|
//! | 1 | [`getting_started`] | The dependency, a first client, and where to put it. |
//! | 2 | [`describing`] | Scopes, inputs, inheritance, parts, several files, a second host. |
//! | 3 | [`calling`] | Handles, options, settings, and what a call can return. |
//! | 4 | [`responses`] | Readers, status arms, errors, streams. |
//! | 5 | [`bodies`] | JSON, forms, files, bodies that can be sent again. |
//! | 6 | [`credentials`] | Secrets, tokens that expire, signatures. |
//! | 7 | [`pagination`] | Declaring how a list continues, and walking it. |
//! | 8 | [`resilience`] | Timeouts, retries, redirects, rate limits. |
//! | 9 | [`observability`] | Logs, metrics, and finding out why a call failed. |
//! | 10 | [`testing`] | Fakes, virtual time, a local server. |
//! | 11 | [`extending`] | Your own writers, readers, middleware and transports. |
//! | 12 | [`recipes`] | Concord in an application: `axum`, error types, OAuth, `reqwest`. |
//!
//! The [`glossary`] defines the words that these pages use. The exact rules of the language are on
//! the page of [`api!`](crate::api).
//!
//! This module is part of the documentation only: it is not in the crate that you depend on.

#[doc = include_str!("guide/getting_started.md")]
///
/// ---
///
/// Next: [Describing an API](crate::guide::describing)
pub mod getting_started {}

#[doc = include_str!("guide/describing.md")]
///
/// ---
///
/// Previous: [Getting started](crate::guide::getting_started) · Next: [Calling a client](crate::guide::calling)
pub mod describing {}

#[doc = include_str!("guide/calling.md")]
///
/// ---
///
/// Previous: [Describing an API](crate::guide::describing) · Next: [Responses and errors](crate::guide::responses)
pub mod calling {}

#[doc = include_str!("guide/responses.md")]
///
/// ---
///
/// Previous: [Calling a client](crate::guide::calling) · Next: [Bodies and streams](crate::guide::bodies)
pub mod responses {}

#[doc = include_str!("guide/bodies.md")]
///
/// ---
///
/// Previous: [Responses and errors](crate::guide::responses) · Next: [Credentials](crate::guide::credentials)
pub mod bodies {}

#[doc = include_str!("guide/credentials.md")]
///
/// ---
///
/// Previous: [Bodies and streams](crate::guide::bodies) · Next: [Pagination](crate::guide::pagination)
pub mod credentials {}

#[doc = include_str!("guide/pagination.md")]
///
/// ---
///
/// Previous: [Credentials](crate::guide::credentials) · Next: [Resilience](crate::guide::resilience)
pub mod pagination {}

#[doc = include_str!("guide/resilience.md")]
///
/// ---
///
/// Previous: [Pagination](crate::guide::pagination) · Next: [Observability](crate::guide::observability)
pub mod resilience {}

#[doc = include_str!("guide/observability.md")]
///
/// ---
///
/// Previous: [Resilience](crate::guide::resilience) · Next: [Testing](crate::guide::testing)
pub mod observability {}

#[doc = include_str!("guide/testing.md")]
///
/// ---
///
/// Previous: [Observability](crate::guide::observability) · Next: [Extending Concord](crate::guide::extending)
pub mod testing {}

#[doc = include_str!("guide/extending.md")]
///
/// ---
///
/// Previous: [Testing](crate::guide::testing) · Next: [Recipes](crate::guide::recipes)
pub mod extending {}

#[doc = include_str!("guide/recipes.md")]
///
/// ---
///
/// Previous: [Extending Concord](crate::guide::extending) · Next: [Glossary](crate::guide::glossary)
pub mod recipes {}

#[doc = include_str!("guide/glossary.md")]
///
/// ---
///
/// Previous: [Recipes](crate::guide::recipes)
pub mod glossary {}
