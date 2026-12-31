//! The compile-time capabilities of a generated call. Only generated code should name these items.

mod sealed {
    pub trait Sealed {}
}

/// The mode for an endpoint without a pager. Only generated code should name this type.
#[derive(Debug)]
pub struct NoPaginate;

/// The mode for an endpoint with a `paginate` expression. Only generated code should name this type.
#[derive(Debug)]
pub struct Paged;

/// Enables conditional sending for GET and HEAD. Only generated code should name this type.
#[derive(Debug)]
pub struct GetOrHead;

/// The mode for methods other than GET, HEAD, and POST. Only generated code should name this type.
#[derive(Debug)]
pub struct NotGetOrHead;

/// Disables conditional sending for POST. Only generated code should name this type.
#[derive(Debug)]
pub struct Post;

impl sealed::Sealed for NoPaginate {}
impl sealed::Sealed for Paged {}
impl sealed::Sealed for GetOrHead {}
impl sealed::Sealed for NotGetOrHead {}
impl sealed::Sealed for Post {}

/// Identifies whether an endpoint has a pager. Only generated code should name this trait.
pub trait PagingMode: sealed::Sealed {
    /// Evidence required to start a pager. Only generated code should name this type.
    #[doc(hidden)]
    type Proof;
    /// Keeps the two await implementations disjoint, including in generic code.
    #[doc(hidden)]
    type Dispatch;
}
impl PagingMode for NoPaginate {
    type Dispatch = Self;
    type Proof = std::convert::Infallible;
}
impl PagingMode for Paged {
    type Dispatch = Self;
    type Proof = ();
}

/// Identifies whether an endpoint supports conditional sending. Only generated code should name this trait.
pub trait ConditionalMode: sealed::Sealed {}
impl ConditionalMode for GetOrHead {}
impl ConditionalMode for NotGetOrHead {}
impl ConditionalMode for Post {}

/// Enables direct awaiting for calls without `paginate`. Only generated code should name this trait.
#[diagnostic::on_unimplemented(
    message = "a paged call cannot be awaited directly",
    label = "this endpoint declares `paginate`",
    note = "use `.send().await` for one page, or `.pages()` for all pages"
)]
pub trait AwaitWithoutPaginate:
    PagingMode<Dispatch = NoPaginate, Proof = std::convert::Infallible>
{
}
impl AwaitWithoutPaginate for NoPaginate {}

/// Separates the diagnostic bound from the dispatch type equality. A direct
/// equality on the paged implementation would contradict its own signature.
#[doc(hidden)]
pub trait DirectAwait: PagingMode {
    /// A pager proof and permission to await can never coexist.
    #[doc(hidden)]
    fn reject_paging(proof: Self::Proof) -> !;
}
impl<T: AwaitWithoutPaginate> DirectAwait for T {
    fn reject_paging(proof: Self::Proof) -> ! {
        match proof {}
    }
}

/// Enables `.pages()` for calls with `paginate`. Only generated code should name this trait.
#[diagnostic::on_unimplemented(
    message = "this call has no pager",
    label = "this endpoint does not declare `paginate`",
    note = "use `.await` or `.send().await` to send this call"
)]
pub trait DeclaresPaginate: PagingMode<Proof = ()> {}
impl DeclaresPaginate for Paged {}

/// Enables `.send_if_none_match()` for GET and HEAD calls. Only generated code should name this trait.
#[diagnostic::on_unimplemented(
    message = "this call cannot be sent with `If-None-Match`",
    label = "only a GET or HEAD call can be sent conditionally",
    note = "use `.send().await` to send this call"
)]
pub trait IsGetOrHead: ConditionalMode {}
impl IsGetOrHead for GetOrHead {}
