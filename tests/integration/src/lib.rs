//! Generated clients that the integration tests share, and promises about what does not compile.
//!
//! | Client | What it has |
//! |---|---|
//! | [`Tasks`] | A small JSON API: list, create, get, delete. |
//! | [`Riot`] | Regional hosts, a secret in a header, a declared problem, offset pages. |
//! | [`Files`] | A signer, a second host, streams, `HEAD`, a form with a secret. |
//! | [`Feed`] | Pages by offset, by cursor and by `Link`. |
//! | [`Shapes`] | One endpoint for each remaining combination of inputs, arms, readers and pagers. |

use concord_api::page::Slot;
use concord_api::{
    by_cursor, by_link, by_next_url, by_offset, by_offset_limit, by_page, form, json, read::Stream,
    Json, Secret, Text,
};

mod data;
pub use data::*;

include!("tasks.rs");
include!("feed.rs");
include!("riot.rs");
include!("files.rs");
include!("shapes.rs");

/// A `Secret` has no `Serialize`, so `json(x)` of a type that holds one does not compile:
///
/// ```compile_fail
/// #[derive(serde::Serialize)]
/// struct Task {
///     title: String,
///     key: concord_api::Secret,
/// }
/// let task = Task { title: "t".into(), key: concord_api::Secret::new("k") };
/// let _ = concord_api::json(task);
/// ```
///
/// The same type without the secret compiles:
///
/// ```
/// #[derive(serde::Serialize)]
/// struct Task {
///     title: String,
/// }
/// let _ = concord_api::json(Task { title: "t".into() });
/// ```
///
/// A list of secrets cannot be placed:
///
/// ```compile_fail
/// use concord_api::__private::{AdaptValue as _, Piece, ValueRef};
/// let keys = vec![concord_api::Secret::new("a")];
/// let _ = Piece::Val("keys", &(&ValueRef(&keys)).adapt());
/// ```
///
/// A secret, an optional secret, and references to them can:
///
/// ```
/// use concord_api::__private::{AdaptValue as _, Piece, ValueRef};
/// let key = concord_api::Secret::new("a");
/// let optional = Some(concord_api::Secret::new("b"));
/// let _ = Piece::Val("key", &(&ValueRef(&key)).adapt());
/// let _ = Piece::Val("key", &(&ValueRef(&&key)).adapt());
/// let _ = Piece::Val("optional", &(&ValueRef(&optional)).adapt());
/// let _ = Piece::Val("optional", &(&ValueRef(&None::<concord_api::Secret>)).adapt());
/// ```
///
/// `Kind`, `Class` and `Kept` are `#[non_exhaustive]`. A match outside the crate that
/// names every variant and has no `_` arm does not compile, for each of the three:
///
/// ```compile_fail,E0004
/// use concord_api::error::Kind;
/// fn word(kind: Kind) -> &'static str {
///     match kind {
///         Kind::Build => "build",
///         Kind::Transport => "transport",
///         Kind::Refused => "refused",
///         Kind::Mismatch => "mismatch",
///     }
/// }
/// ```
///
/// ```compile_fail,E0004
/// use concord_api::error::Class;
/// fn word(class: Class) -> &'static str {
///     match class {
///         Class::Timeout => "timeout",
///         Class::Connect => "connect",
///         Class::Body => "body",
///         Class::Blocked => "blocked",
///         Class::Other => "other",
///     }
/// }
/// ```
///
/// ```compile_fail,E0004
/// use concord_api::error::Kept;
/// fn word(kept: Kept) -> &'static str {
///     match kept {
///         Kept::Complete => "complete",
///         Kept::Cut => "cut",
///         Kept::Interrupted => "interrupted",
///     }
/// }
/// ```
///
/// The same matches with a `_` arm compile, so the three above fail for that reason alone:
///
/// ```
/// use concord_api::error::{Class, Kept, Kind};
/// fn words(kind: Kind, class: Class, kept: Kept) -> [&'static str; 3] {
///     [
///         match kind {
///             Kind::Build => "build",
///             Kind::Transport => "transport",
///             Kind::Refused => "refused",
///             Kind::Mismatch => "mismatch",
///             _ => "other",
///         },
///         match class {
///             Class::Timeout => "timeout",
///             Class::Connect => "connect",
///             Class::Body => "body",
///             Class::Blocked => "blocked",
///             Class::Other => "other",
///             _ => "other",
///         },
///         match kept {
///             Kept::Complete => "complete",
///             Kept::Cut => "cut",
///             Kept::Interrupted => "interrupted",
///             _ => "other",
///         },
///     ]
/// }
/// ```
///
/// A `TryInfo` carries the clocks of its call, so it is `Clone` and not `Copy`:
///
/// ```compile_fail,E0277
/// fn copy<T: Copy>() {}
/// copy::<concord_api::transport::TryInfo>();
/// ```
///
/// ```
/// fn clone<T: Clone>() {}
/// clone::<concord_api::transport::TryInfo>();
/// ```
pub mod compile_time {}

/// The program of the front page, and the one of the test kit's.
#[cfg(doctest)]
#[doc = include_str!("../../../README.md")]
#[doc = include_str!("../../../concord-testkit/README.md")]
pub mod readmes {}
