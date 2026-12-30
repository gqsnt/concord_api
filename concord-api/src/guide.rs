//! A guide to describing APIs and using the clients that come out.
//!
//! Start with [`describing`] if you are writing a client and with [`calling`] if you were handed
//! one. The other pages stand on their own. Every example compiles, and those that send a
//! request run against a [fake transport](crate::fake).
//!
//! | Page | Covers |
//! |---|---|
//! | [`describing`] | Scopes, inputs, inheritance, parts, a second host. |
//! | [`calling`] | Handles, options, settings, and what a call can return. |
//! | [`responses`] | Readers, status arms, errors, streams. |
//! | [`bodies`] | JSON, forms, files, bodies that can be sent again. |
//! | [`pagination`] | Declaring how a list continues, and walking it. |
//! | [`credentials`] | Secrets, tokens that expire, signatures. |
//! | [`resilience`] | Timeouts, retries, rate limits. |
//! | [`testing`] | Fakes, virtual time, a local server. |
//! | [`extending`] | Your own writers, readers, middleware and transports. |
//!
//! This module is part of the documentation only. The exact rules of the language are on the
//! page of [`api!`](crate::api).

#[doc = include_str!("guide/describing.md")]
pub mod describing {}

#[doc = include_str!("guide/calling.md")]
pub mod calling {}

#[doc = include_str!("guide/responses.md")]
pub mod responses {}

#[doc = include_str!("guide/bodies.md")]
pub mod bodies {}

#[doc = include_str!("guide/pagination.md")]
pub mod pagination {}

#[doc = include_str!("guide/credentials.md")]
pub mod credentials {}

#[doc = include_str!("guide/resilience.md")]
pub mod resilience {}

#[doc = include_str!("guide/testing.md")]
pub mod testing {}

#[doc = include_str!("guide/extending.md")]
pub mod extending {}
