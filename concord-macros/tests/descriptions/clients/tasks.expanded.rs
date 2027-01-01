/// A client for creating, finding, and deleting tasks.
///
/// # Example
///
/// ```no_run
/// use clients::Tasks;
///
/// # async fn example() -> clients::tasks::Result<()> {
/// let tasks = Tasks::new();
/// let open = tasks.list().done(false).await?;
/// # Ok(())
/// # }
/// ```
///
/// A client for `tasks`.
pub struct Tasks {
    __core: ::concord_api::__private::Core<
        <tasks::Call<
            ::concord_api::__private::ClientKey,
        > as ::concord_api::__private::ClientProblem>::Problem,
    >,
}
///Calls and results for [`Tasks`].
pub mod tasks {
    type __Problem = <Call<
        ::concord_api::__private::ClientKey,
    > as ::concord_api::__private::ClientProblem>::Problem;
    ///The error of each call: [`concord_api::Error`].
    #[allow(dead_code)]
    pub type Error = ::concord_api::Error;
    /// The result of a call, with this client's error.
    #[allow(dead_code)]
    pub type Result<T> = ::core::result::Result<T, Error>;
    ///The retry policy for this client: [`concord_api::Retry`].
    #[allow(dead_code)]
    pub type Retry = ::concord_api::Retry;
    #[allow(unused_macros)]
    macro_rules! extend {
        ($($body:tt)*) => {
            ::concord_api::__extend! { { pub client Tasks { base
            "https://tasks.example.com/api/tasks"; read Json; } } $($body)* }
        };
    }
    #[allow(unused_imports)]
    pub(crate) use extend;
    pub(crate) mod __sealed {
        pub trait Sealed: ::concord_api::__private::EndpointStorage<
                super::Call<::concord_api::__private::ClientKey>,
            > {}
    }
    #[allow(deprecated)]
    impl __sealed::Sealed for List {}
    #[allow(deprecated)]
    impl __sealed::Sealed for Create {}
    #[allow(deprecated)]
    impl __sealed::Sealed for Get {}
    #[allow(deprecated)]
    impl __sealed::Sealed for Delete {}
    impl __sealed::Sealed for ::concord_api::__private::ClientKey {}
    #[doc(hidden)]
    impl Endpoint for ::concord_api::__private::ClientKey {
        type Value = ::core::convert::Infallible;
        type Paging = ::concord_api::call::NoPaginate;
        type Conditional = ::concord_api::call::NotGetOrHead;
        const NAME: &'static ::core::primitive::str = "";
        const __DEBUG: &'static ::core::primitive::str = "";
        const __TEMPLATE: &'static ::core::primitive::str = "";
        const __METHOD: &'static ::core::primitive::str = "";
        fn __core(value: &Self::Data) -> &::concord_api::__private::Core<__Problem> {
            match *value {}
        }
        fn __build_draft(value: &Self::Data) -> Result<::concord_api::__private::Draft> {
            match *value {}
        }
        async fn __read_answer(
            value: &Self::Data,
            _: ::concord_api::reqwest::Response,
            _: ::concord_api::transport::TryInfo,
        ) -> Result<::concord_api::Answer<Self::Value>> {
            match *value {}
        }
        fn __pages(
            _: Call<Self>,
            proof: ::core::convert::Infallible,
        ) -> ::concord_api::Pages<Self::Value, __Problem> {
            match proof {}
        }
    }
    /// The endpoint types of this client. The client supplies all implementations.
    ///
    /// Use `E: Endpoint` with `Call<E>` to write code that accepts any call of this client.
    pub trait Endpoint: __sealed::Sealed + ::core::marker::Sized + ::core::marker::Send + ::core::marker::Sync + 'static {
        /// The value of a successful send. For a paged endpoint, this is one page.
        type Value: ::core::marker::Send + 'static;
        #[doc(hidden)]
        type Paging: ::concord_api::call::PagingMode;
        #[doc(hidden)]
        type Conditional: ::concord_api::call::ConditionalMode;
        /// The endpoint's stable name, the one `TryInfo::endpoint()` reports: the module of the
        /// client, its scopes and the endpoint, joined with `.`.
        ///
        /// Use it as a key for limits and in logs.
        const NAME: &'static ::core::primitive::str;
        #[doc(hidden)]
        const __DEBUG: &'static ::core::primitive::str;
        #[doc(hidden)]
        const __TEMPLATE: &'static ::core::primitive::str;
        #[doc(hidden)]
        const __METHOD: &'static ::core::primitive::str;
        #[doc(hidden)]
        fn __core(__value: &Self::Data) -> &::concord_api::__private::Core<__Problem>;
        #[doc(hidden)]
        fn __settings(
            __value: &Self::Data,
            __draft: &mut ::concord_api::__private::Options<__Problem>,
        ) -> ::concord_api::__private::Idempotent {
            ::concord_api::__private::Idempotent::ByMethod
        }
        #[doc(hidden)]
        fn __build_draft(
            __value: &Self::Data,
        ) -> Result<::concord_api::__private::Draft>;
        #[doc(hidden)]
        fn __read_answer(
            __value: &Self::Data,
            __response: ::concord_api::reqwest::Response,
            __info: ::concord_api::transport::TryInfo,
        ) -> impl ::core::future::Future<
            Output = Result<::concord_api::Answer<Self::Value>>,
        > + ::core::marker::Send;
        #[doc(hidden)]
        fn __pages(
            __call: Call<Self>,
            __proof: <Self::Paging as ::concord_api::call::PagingMode>::Proof,
        ) -> ::concord_api::Pages<Self::Value, __Problem>;
    }
    /// A call to the endpoint named by its type argument.
    ///
    /// The endpoint's page lists its request, inputs, options, and result.
    /// Use the endpoint name to find its options.
    pub struct Call<
        E: Endpoint<Paging: ::concord_api::call::PagingMode<Dispatch = M>>,
        M = <<E as Endpoint>::Paging as ::concord_api::call::PagingMode>::Dispatch,
    > {
        __data: E::Data,
        __options: ::concord_api::__private::Options<__Problem>,
    }
    impl<E: Endpoint> ::core::marker::Unpin for Call<E> {}
    impl<E: Endpoint> ::core::clone::Clone for Call<E> {
        fn clone(&self) -> Self {
            Self {
                __data: ::core::clone::Clone::clone(&self.__data),
                __options: ::core::clone::Clone::clone(&self.__options),
            }
        }
    }
    impl<E: Endpoint> ::core::fmt::Debug for Call<E> {
        fn fmt(
            &self,
            formatter: &mut ::core::fmt::Formatter<'_>,
        ) -> ::core::fmt::Result {
            let mut debug = ::core::fmt::Formatter::debug_struct(
                formatter,
                <E as Endpoint>::__DEBUG,
            );
            ::core::fmt::DebugStruct::field(
                &mut debug,
                "endpoint",
                &<E as Endpoint>::NAME,
            );
            ::core::fmt::DebugStruct::finish_non_exhaustive(&mut debug)
        }
    }
    impl<E: Endpoint> Call<E> {
        #[doc(hidden)]
        pub(crate) fn __new(data: E::Data) -> Self {
            Self {
                __data: data,
                __options: ::concord_api::__private::Options::default(),
            }
        }
        #[doc(hidden)]
        pub(crate) fn __data(&self) -> &E::Data {
            &self.__data
        }
        #[doc(hidden)]
        pub(crate) fn __data_mut(&mut self) -> &mut E::Data {
            &mut self.__data
        }
        fn __build_request(
            &self,
            take: bool,
        ) -> Result<::concord_api::reqwest::Request> {
            ::concord_api::__private::Draft::finish_request(
                <E as Endpoint>::__build_draft(&self.__data)?,
                <E as Endpoint>::__core(&self.__data),
                &self.__options,
                <E as Endpoint>::NAME,
                take,
            )
        }
        fn __prepare_inner(
            mut self,
        ) -> Result<::concord_api::__private::Prepared<E::Value, __Problem>> {
            let run = ::concord_api::__private::Run::start(
                    <E as Endpoint>::__core(&self.__data),
                    &self.__options,
                    <E as Endpoint>::NAME,
                )
                .with_template(<E as Endpoint>::__TEMPLATE);
            let idempotent = <E as Endpoint>::__settings(
                &self.__data,
                &mut self.__options,
            );
            let draft = <E as Endpoint>::__build_draft(&self.__data)?;
            ::concord_api::__private::prepare_call(
                draft,
                run,
                ::core::clone::Clone::clone(<E as Endpoint>::__core(&self.__data)),
                ::core::clone::Clone::clone(&self.__options),
                idempotent,
                self,
                |call, response, info| async move {
                    <E as Endpoint>::__read_answer(&call.__data, response, info).await
                },
            )
        }
        /// The retry policy for this call. Accepts a [`concord_api::Retry`].
        #[must_use = "a call does nothing until sent or awaited"]
        pub fn with_retry(mut self, retry: self::Retry) -> Self {
            ::concord_api::__private::Options::with_retry(&mut self.__options, retry);
            self
        }
        /// The longest the whole call may take, retries and reading included. No limit by default. Accepts a [`std::time::Duration`].
        #[must_use = "a call does nothing until sent or awaited"]
        pub fn with_timeout(mut self, timeout: ::std::time::Duration) -> Self {
            ::concord_api::__private::Options::with_timeout(
                &mut self.__options,
                timeout,
            );
            self
        }
        /// The longest the transport or a body read may be silent. Accepts a [`std::time::Duration`].
        /// Precedence: this call, the endpoint's `idle_timeout`, the client setting, then 30 seconds.
        /// The endpoint's `idle_timeout` still runs once for every send, before
        /// `idempotent` and request construction, even when this call sets the length.
        #[must_use = "a call does nothing until sent or awaited"]
        pub fn with_idle_timeout(mut self, timeout: ::std::time::Duration) -> Self {
            ::concord_api::__private::Options::with_idle_timeout(
                &mut self.__options,
                timeout,
            );
            self
        }
        /// The longest one attempt may take, from its entry into the middleware to the end of the reading. No limit by default. Accepts a [`std::time::Duration`].
        /// An attempt that takes longer ends with a timeout, which the retry policy may try again; `with_timeout` still bounds the whole call.
        /// The body that `send_raw` or a stream hands over is read after the attempt, under the two other clocks.
        #[must_use = "a call does nothing until sent or awaited"]
        pub fn with_attempt_timeout(mut self, timeout: ::std::time::Duration) -> Self {
            ::concord_api::__private::Options::with_attempt_timeout(
                &mut self.__options,
                timeout,
            );
            self
        }
        /// The most redirects that one attempt follows. None by default: a `3xx` is a response.
        ///
        /// Another origin receives a `GET` or a `HEAD` only, without a body, `Authorization`,
        /// cookies, API keys, signatures or any header of the API other than those that
        /// choose a representation, such as `Accept`. `https` is never left for `http`. A redirect
        /// that is not followed is returned as the response.
        /// This replaces the setting of the client and of its transport. A `reqwest::Client` that
        /// you pass as the transport still follows redirects by itself, unless you build it with
        /// `Policy::none()`.
        #[must_use = "a call does nothing until sent or awaited"]
        pub fn with_redirects(mut self, max: ::core::primitive::u32) -> Self {
            ::concord_api::__private::Options::with_redirects(&mut self.__options, max);
            self
        }
        /// Read a response that you obtained yourself using this endpoint's reader and status rules. No retry, call timeout, or idle timeout is started; pages are not advanced, and errors report zero attempts.
        pub fn read_response(
            &self,
            response: ::concord_api::reqwest::Response,
        ) -> impl ::core::future::Future<
            Output = Result<E::Value>,
        > + ::core::marker::Send + '_ {
            async move {
                ::core::result::Result::map(
                    <E as Endpoint>::__read_answer(
                            &self.__data,
                            response,
                            ::concord_api::__private::read_info(
                                <E as Endpoint>::NAME,
                                <E as Endpoint>::__METHOD,
                            ),
                        )
                        .await,
                    ::concord_api::Answer::into_value,
                )
            }
        }
        /// The [`reqwest::Request`](https://docs.rs/reqwest/latest/reqwest/struct.Request.html) that this call would send.
        /// The call can still be sent. This is the request before any middleware (such as a signer).
        /// Refuses a one-shot body without taking it; a wholly repeatable body stays unopened. The call timeout does not start, and neither the endpoint's `idle_timeout` nor its `idempotent` runs.
        pub fn request(&self) -> Result<::concord_api::reqwest::Request> {
            Self::__build_request(self, false)
        }
        /// The [`reqwest::Request`](https://docs.rs/reqwest/latest/reqwest/struct.Request.html) that this call would send, and the call is used up.
        ///
        /// Needed when the body is a stream that can be read only once.
        /// Takes that one-shot body. This is the request before any middleware.
        /// A repeatable body is exported as one lazy stream, without its Concord retry plan.
        /// The call timeout does not start, and neither `idle_timeout` nor `idempotent`
        /// from the endpoint runs.
        pub fn into_request(self) -> Result<::concord_api::reqwest::Request> {
            Self::__build_request(&self, true)
        }
        /// Change the built request before it enters the middleware chain.
        ///
        /// The changed request is used on every attempt. Several changes run in the order added.
        /// When the body contains a `Body::repeatable` source, an edit sees an unreadable placeholder;
        /// Reading it, removing it or a detected replacement is a Build error.
        /// Wrappers and look-alikes cannot always be detected; edits must leave the body alone.
        /// If building succeeds, each attempt receives the declared repeatable body as a fresh stream.
        /// A header value marked sensitive is left out of the same-request comparison
        /// for pages, including when this edit sets that flag.
        /// If an edit changes the URL, its secret marks are no longer known;
        /// page comparison uses that URL as it is, without its fragment.
        #[must_use = "a call does nothing until sent or awaited"]
        pub fn edit_request(
            mut self,
            edit: impl ::core::ops::Fn(
                &mut ::concord_api::reqwest::Request,
            ) + ::core::marker::Send + ::core::marker::Sync + 'static,
        ) -> Self {
            ::concord_api::__private::Options::edit_request(&mut self.__options, edit);
            self
        }
    }
    #[doc(hidden)]
    impl<E: Endpoint> ::concord_api::__private::ConditionalCall for Call<E>
    where
        E::Conditional: ::concord_api::call::IsGetOrHead,
    {
        fn set_if_none_match(
            &mut self,
            _: ::concord_api::__private::ConditionalAccess<Self>,
            etag: &::core::primitive::str,
        ) {
            ::concord_api::__private::Options::if_none_match(&mut self.__options, etag);
        }
    }
    #[doc(hidden)]
    impl<E: Endpoint> ::concord_api::page::Call for Call<E> {
        type Value = E::Value;
        type Problem = __Problem;
        fn at_url(mut self, url: &::core::primitive::str) -> Self {
            ::concord_api::__private::Options::at_url(
                &mut self.__options,
                ::concord_api::__private::without_fragment(url),
            );
            self
        }
    }
    #[doc(hidden)]
    impl<E: Endpoint> ::concord_api::page::NamedCall for Call<E> {
        const ENDPOINT: &'static ::core::primitive::str = E::NAME;
    }
    #[doc(hidden)]
    impl<E: Endpoint> ::concord_api::__private::Call for Call<E> {
        fn request(&self) -> Result<::concord_api::reqwest::Request> {
            Self::__build_request(self, false)
        }
        fn prepare(
            self,
        ) -> Result<::concord_api::__private::Prepared<E::Value, __Problem>> {
            Self::__prepare_inner(self)
        }
        fn answered_from(mut self, url: ::concord_api::reqwest::Url) -> Self {
            ::concord_api::__private::Options::answered_from(&mut self.__options, url);
            self
        }
        fn links_from(
            mut self,
            base: ::core::result::Result<
                ::concord_api::Base,
                ::concord_api::base::BaseError,
            >,
        ) -> Self {
            ::concord_api::__private::Options::links_from(&mut self.__options, base);
            self
        }
        fn public_url(&self) -> ::core::option::Option<::concord_api::reqwest::Url> {
            ::concord_api::__private::Draft::public_url(
                ::core::result::Result::ok(
                    <E as Endpoint>::__build_draft(&self.__data),
                )?,
                <E as Endpoint>::__core(&self.__data),
                &self.__options,
                <E as Endpoint>::NAME,
            )
        }
        fn edit_request(
            self,
            edit: impl ::core::ops::Fn(
                &mut ::concord_api::reqwest::Request,
            ) + ::core::marker::Send + ::core::marker::Sync + 'static,
        ) -> Self {
            Self::edit_request(self, edit)
        }
    }
    /// List tasks in their current order.
    ///
    /// Its name in errors and logs: [`Endpoint::NAME`](super::tasks::Endpoint::NAME).
    ///
    /// Request: `GET https://tasks.example.com/api/tasks ?done&tags`.
    ///
    /// Call type: `tasks::Call<tasks::List>`, returned by `Tasks::list`.
    ///
    /// `List` names the endpoint and has no value.
    ///
    /// Options:
    ///
    /// Each option is a method of the call (`call.done(v)`) and a function of this type (`List::done(call, v)`).
    ///
    ///
    /// [`done(impl Arg<Option<bool>>)`](Self::done): Accepts a `bool`, a &`bool`, or an [`Option`]<`bool`>. `None` clears it.
    ///
    /// Filter tasks by completion state.
    ///
    /// [`tags(impl Arg<Option<Vec<String>>>)`](Self::tags): Accepts a `Vec`<`String`>, a &`Vec`<`String`>, or an [`Option`]<`Vec`<`String`>>. `None` clears it. Text and list conversions: [`concord_api::arg::Arg`](https://docs.rs/concord-api/1.1.0/concord_api/arg/index.html).
    ///
    /// Keep only tasks that carry every one of these tags.
    ///
    /// `.await` returns [`tasks::Result`](super::tasks::Result)<`Vec`<[`Task`](super::Task)>>.
    ///
    /// Methods shared by every call: see [`Call`](super::tasks::Call).
    #[allow(missing_debug_implementations, clippy::empty_enums)]
    pub enum List {}
    /// Create a task with a title.
    ///
    /// Its name in errors and logs: [`Endpoint::NAME`](super::tasks::Endpoint::NAME).
    ///
    /// Request: `POST https://tasks.example.com/api/tasks`.
    ///
    /// Call type: `tasks::Call<tasks::Create>`, returned by `Tasks::create`.
    ///
    /// `Create` names the endpoint and has no value.
    ///
    /// Inputs:
    ///
    ///
    /// `task`: Accepts a [`NewTask`](super::NewTask) or a &[`NewTask`](super::NewTask).
    ///
    /// The task to create.
    ///
    /// A retry does not repeat this endpoint unless `Retry::not_applied_on` lists the status.
    ///
    /// `.await` returns [`tasks::Result`](super::tasks::Result)<[`Task`](super::Task)>.
    ///
    /// Methods shared by every call: see [`Call`](super::tasks::Call).
    #[allow(missing_debug_implementations, clippy::empty_enums)]
    pub enum Create {}
    /// Fetch one task by its identifier.
    ///
    /// Its name in errors and logs: [`Endpoint::NAME`](super::tasks::Endpoint::NAME).
    ///
    /// Request: `GET https://tasks.example.com/api/tasks/{id}`.
    ///
    /// Call type: `tasks::Call<tasks::Get>`, returned by `Tasks::get`.
    ///
    /// `Get` names the endpoint and has no value.
    ///
    /// Inputs:
    ///
    ///
    /// `id`: Accepts a `u64` or a &`u64`.
    ///
    /// The identifier of the task to fetch.
    ///
    /// `.await` returns [`tasks::Result`](super::tasks::Result)<[`Task`](super::Task)>.
    ///
    /// Methods shared by every call: see [`Call`](super::tasks::Call).
    #[allow(missing_debug_implementations, clippy::empty_enums)]
    pub enum Get {}
    /// Delete one task by its identifier.
    ///
    /// Its name in errors and logs: [`Endpoint::NAME`](super::tasks::Endpoint::NAME).
    ///
    /// Request: `DELETE https://tasks.example.com/api/tasks/{id}`.
    ///
    /// Call type: `tasks::Call<tasks::Delete>`, returned by `Tasks::delete`.
    ///
    /// `Delete` names the endpoint and has no value.
    ///
    /// Inputs:
    ///
    ///
    /// `id`: Accepts a `u64` or a &`u64`.
    ///
    /// The identifier of the task to delete.
    ///
    /// `.await` returns [`tasks::Result`](super::tasks::Result)<`()`>.
    ///
    /// Methods shared by every call: see [`Call`](super::tasks::Call).
    #[allow(missing_debug_implementations, clippy::empty_enums)]
    pub enum Delete {}
}
#[allow(unused_braces, clippy::redundant_closure_call)]
const _: () = {
    #[doc(hidden)]
    impl ::concord_api::__private::ClientProblem
    for tasks::Call<::concord_api::__private::ClientKey> {
        type Problem = ();
    }
    impl Tasks {
        #[doc(hidden)]
        pub(crate) fn __concord_inputs(
            &self,
        ) -> <tasks::Call<
            ::concord_api::__private::ClientKey,
        > as ::concord_api::__private::OwnerView<0>>::View<'_> {
            <tasks::Call<
                ::concord_api::__private::ClientKey,
            > as ::concord_api::__private::OwnerView<0>>::View::new(())
        }
        #[doc(hidden)]
        pub(crate) fn __concord_core(
            &self,
        ) -> &::concord_api::__private::Core<
            <tasks::Call<
                ::concord_api::__private::ClientKey,
            > as ::concord_api::__private::ClientProblem>::Problem,
        > {
            &self.__core
        }
    }
    const _: () = {
        #[allow(unused_imports)]
        use ::core::mem::drop as etag;
        impl<E: tasks::Endpoint> tasks::Call<E> {
            #[doc(hidden)]
            pub fn __prepare_if_none_match(
                self,
                etag: &::core::primitive::str,
            ) -> tasks::Result<
                ::concord_api::__private::Prepared<
                    ::core::option::Option<E::Value>,
                    <tasks::Call<
                        ::concord_api::__private::ClientKey,
                    > as ::concord_api::__private::ClientProblem>::Problem,
                >,
            >
            where
                E::Conditional: ::concord_api::call::IsGetOrHead,
            {
                ::concord_api::__private::prepare_conditional(self, etag)
            }
            /// Send a conditional GET or HEAD with `If-None-Match`.
            ///
            /// The ETag is written as given: pass it as it arrived, quotes included
            /// (`"\"v1\""`, `W/"v1"`).
            ///
            /// Replaces any `If-None-Match` set for this endpoint before the
            /// `edit_request` edits run, so those edits can replace or remove it.
            /// On success: `None` for a 304 that no status arm matches, `Some(value)` otherwise.
            /// The status and headers are retained in both cases.
            ///
            /// # Panics
            ///
            /// Sending a call needs a Tokio 1.x runtime with its time and IO drivers enabled.
            /// Polling elsewhere panics with Tokio's own message. Building a client or call needs no runtime.
            pub fn send_if_none_match(
                self,
                etag: &::core::primitive::str,
            ) -> ::concord_api::Sending<
                ::concord_api::Answer<::core::option::Option<E::Value>>,
            >
            where
                E::Conditional: ::concord_api::call::IsGetOrHead,
            {
                <Self as ::concord_api::__private::ConditionalCall>::send_conditional(
                    self,
                    etag,
                )
            }
        }
        impl<E: tasks::Endpoint> tasks::Call<E> {
            /// Send the call. On a paged endpoint this returns one page.
            /// Preparation starts on the first poll; only the value is kept.
            ///
            /// # Panics
            ///
            /// Sending a call needs a Tokio 1.x runtime with its time and IO drivers enabled.
            /// Polling elsewhere panics with Tokio's own message. Building a client or call needs no runtime.
            pub fn send(self) -> ::concord_api::Sending<E::Value> {
                ::concord_api::Sending::new(async move {
                    ::core::result::Result::map(
                        <Self as ::concord_api::__private::Call>::send_full(self).await,
                        ::concord_api::Answer::into_value,
                    )
                })
            }
            /// Send the call, and keep the status and the headers beside the value.
            ///
            /// The value is in a [`concord_api::Answer`]. Use `value()` to borrow it,
            /// or `into_parts()` to take the status, headers, and value.
            /// Prepares once on the first poll, then sends that preparation.
            ///
            /// # Panics
            ///
            /// Sending a call needs a Tokio 1.x runtime with its time and IO drivers enabled.
            /// Polling elsewhere panics with Tokio's own message. Building a client or call needs no runtime.
            pub fn send_full(
                self,
            ) -> ::concord_api::Sending<::concord_api::Answer<E::Value>> {
                <Self as ::concord_api::__private::Call>::send_full(self)
            }
            /// Send the call and get the [`reqwest::Response`](https://docs.rs/reqwest/latest/reqwest/struct.Response.html) as it came.
            ///
            /// Concord passes a response with a status of 400 or above to the retry rules. It does not
            /// apply the endpoint's status rules or read the body. On the first poll, prepares exactly as for
            /// `send_full()`, then sends that preparation only as far as the head.
            ///
            /// # Panics
            ///
            /// Sending a call needs a Tokio 1.x runtime with its time and IO drivers enabled.
            /// Polling elsewhere panics with Tokio's own message. Building a client or call needs no runtime.
            pub fn send_raw(
                self,
            ) -> ::concord_api::Sending<::concord_api::reqwest::Response> {
                <Self as ::concord_api::__private::Call>::send_raw(self)
            }
        }
        impl<E: tasks::Endpoint> tasks::Call<E> {
            /// `.send().await` returns one page; `.pages()` yields them all, and `.pages().items()` each item.
            #[allow(dead_code)]
            pub fn pages(self) -> ::concord_api::Pages<E::Value>
            where
                E::Paging: ::concord_api::call::DeclaresPaginate,
            {
                <E as tasks::Endpoint>::__pages(self, ())
            }
        }
    };
    #[doc(hidden)]
    impl<E: tasks::Endpoint<Paging = ::concord_api::call::Paged>> ::core::future::Future
    for tasks::Call<E, ::concord_api::call::Paged>
    where
        E::Paging: ::concord_api::call::DirectAwait,
    {
        type Output = ::core::convert::Infallible;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            _: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            <E::Paging as ::concord_api::call::DirectAwait>::reject_paging(())
        }
    }
    ///Awaiting an unpaged call gives [`tasks::Result<E::Value>`](tasks::Result).
    impl<E: tasks::Endpoint> ::core::future::IntoFuture
    for tasks::Call<E, ::concord_api::call::NoPaginate>
    where
        E::Paging: ::concord_api::call::AwaitWithoutPaginate,
    {
        type Output = ::core::result::Result<E::Value, ::concord_api::Error<()>>;
        type IntoFuture = ::concord_api::Sending<E::Value>;
        fn into_future(self) -> Self::IntoFuture {
            tasks::Call::<E>::send(self)
        }
    }
    #[doc(hidden)]
    impl ::concord_api::__private::StoredType<5usize>
    for tasks::Call<::concord_api::__private::ClientKey> {
        type Value = Tasks;
    }
    #[doc(hidden)]
    impl ::concord_api::__private::StoredType<0usize>
    for tasks::Call<::concord_api::__private::ClientKey> {
        type Value = bool;
    }
    #[doc(hidden)]
    impl ::concord_api::__private::StoredType<1usize>
    for tasks::Call<::concord_api::__private::ClientKey> {
        type Value = Vec<String>;
    }
    #[doc(hidden)]
    impl ::concord_api::__private::StoredType<2usize>
    for tasks::Call<::concord_api::__private::ClientKey> {
        type Value = NewTask;
    }
    #[doc(hidden)]
    impl ::concord_api::__private::StoredType<3usize>
    for tasks::Call<::concord_api::__private::ClientKey> {
        type Value = u64;
    }
    #[doc(hidden)]
    impl ::concord_api::__private::StoredType<4usize>
    for tasks::Call<::concord_api::__private::ClientKey> {
        type Value = u64;
    }
    const _: () = {
        #[doc(hidden)]
        #[allow(dead_code)]
        pub struct __View {}
        #[allow(unused_imports)]
        use ::core::mem::drop as __fields;
        impl __View {
            #[doc(hidden)]
            #[allow(dead_code)]
            pub fn new(__fields: ()) -> Self {
                Self {}
            }
        }
        #[doc(hidden)]
        impl ::concord_api::__private::OwnerView<0usize>
        for tasks::Call<::concord_api::__private::ClientKey> {
            type View<'__a> = __View;
        }
    };
    const _: () = {
        #[allow(unused_imports)]
        use ::core::mem::drop as task;
        #[allow(unused_imports)]
        use ::core::mem::drop as id;
        impl Tasks {
            /// Create a client with the default transport and settings.
            #[allow(clippy::new_without_default)]
            pub fn new() -> Self {
                let __client = Self {
                    __core: <::concord_api::__private::Core<
                        _,
                    > as ::core::default::Default>::default(),
                };
                __client
            }
            /// The retry policy of this client. Accepts a [`concord_api::Retry`].
            #[must_use]
            pub fn with_retry(mut self, __retry: ::concord_api::Retry) -> Self {
                self.__core = ::concord_api::__private::Core::with_retry(
                    self.__core,
                    __retry,
                );
                self
            }
            /// The longest a call may take. Accepts a [`std::time::Duration`].
            #[must_use]
            pub fn with_timeout(mut self, __timeout: ::std::time::Duration) -> Self {
                self.__core = ::concord_api::__private::Core::with_timeout(
                    self.__core,
                    __timeout,
                );
                self
            }
            /// The longest a transport or body read may be silent. Accepts a [`std::time::Duration`].
            #[must_use]
            pub fn with_idle_timeout(
                mut self,
                __timeout: ::std::time::Duration,
            ) -> Self {
                self.__core = ::concord_api::__private::Core::with_idle_timeout(
                    self.__core,
                    __timeout,
                );
                self
            }
            /// The longest one attempt may take, reading included. No limit by default. The retry policy may try again after an attempt that took longer. Accepts a [`std::time::Duration`].
            #[must_use]
            pub fn with_attempt_timeout(
                mut self,
                __timeout: ::std::time::Duration,
            ) -> Self {
                self.__core = ::concord_api::__private::Core::with_attempt_timeout(
                    self.__core,
                    __timeout,
                );
                self
            }
            /// The most redirects that one attempt follows. None by default: a `3xx` is a response. Another origin never receives credentials or a body.
            #[must_use]
            pub fn with_redirects(mut self, __max: ::core::primitive::u32) -> Self {
                self.__core = ::concord_api::__private::Core::with_redirects(
                    self.__core,
                    __max,
                );
                self
            }
            /// Replace the base URL. Accepts a [`concord_api::Base`] or text through [`concord_api::base::IntoBase`].
            #[must_use]
            pub fn with_base(
                mut self,
                __base: impl ::concord_api::base::IntoBase,
            ) -> Self {
                self.__core = ::concord_api::__private::Core::with_base(
                    self.__core,
                    __base,
                );
                self
            }
            /// Choose the [`concord_api::Transport`] beneath this client's middleware.
            #[must_use]
            pub fn with_transport(
                mut self,
                __transport: impl ::concord_api::Transport,
            ) -> Self {
                self.__core = ::concord_api::__private::Core::with_transport(
                    self.__core,
                    __transport,
                );
                self
            }
            /// Add a [`concord_api::Middleware`] before this client's middleware.
            #[must_use]
            pub fn with_middleware(
                mut self,
                __middleware: impl ::concord_api::Middleware,
            ) -> Self {
                self.__core = ::concord_api::__private::Core::with_middleware(
                    self.__core,
                    __middleware,
                );
                self
            }
            /// List tasks in their current order.
            ///
            /// Call: `tasks.list().await?`.
            ///
            /// Request: `GET https://tasks.example.com/api/tasks ?done&tags`.
            ///
            /// Options:
            ///
            ///
            /// `done`: Accepts a [`bool`], a &[`bool`], or an [`Option`]<[`bool`]>. `None` clears it.
            ///
            /// Filter tasks by completion state.
            ///
            /// `tags`: Accepts a [`Vec`]<[`String`]>, a &[`Vec`]<[`String`]>, or an [`Option`]<[`Vec`]<[`String`]>>. `None` clears it. Text and list conversions: [`concord_api::arg::Arg`](https://docs.rs/concord-api/1.1.0/concord_api/arg/index.html).
            ///
            /// Keep only tasks that carry every one of these tags.
            ///
            /// `.await` returns [`tasks::Result`]<[`Vec`]<[`Task`]>>.
            ///
            /// See [`List`](tasks::List) for the endpoint documentation.
            #[must_use = "a call does nothing until sent or awaited"]
            pub fn list(&self) -> tasks::Call<tasks::List> {
                tasks::Call::__new(
                    ::concord_api::__private::CallData::new(
                        ::core::clone::Clone::clone(self),
                        (::core::option::Option::None, ::core::option::Option::None),
                    ),
                )
            }
            /// Create a task with a title.
            ///
            /// Call: `tasks.create(task).await?`.
            ///
            /// Request: `POST https://tasks.example.com/api/tasks`.
            ///
            /// Inputs:
            ///
            ///
            /// `task`: Accepts a [`NewTask`] or a &[`NewTask`].
            ///
            /// The task to create.
            ///
            /// A retry does not repeat this endpoint unless `Retry::not_applied_on` lists the status.
            ///
            /// `.await` returns [`tasks::Result`]<[`Task`]>.
            ///
            /// See [`Create`](tasks::Create) for the endpoint documentation.
            #[must_use = "a call does nothing until sent or awaited"]
            pub fn create(
                &self,
                task: impl ::concord_api::arg::Arg<NewTask>,
            ) -> tasks::Call<tasks::Create> {
                tasks::Call::__new(
                    ::concord_api::__private::CallData::new(
                        ::core::clone::Clone::clone(self),
                        (::concord_api::arg::Arg::into_input(task),),
                    ),
                )
            }
            /// Fetch one task by its identifier.
            ///
            /// Call: `tasks.get(id).await?`.
            ///
            /// Request: `GET https://tasks.example.com/api/tasks/{id}`.
            ///
            /// Inputs:
            ///
            ///
            /// `id`: Accepts a [`u64`] or a &[`u64`].
            ///
            /// The identifier of the task to fetch.
            ///
            /// `.await` returns [`tasks::Result`]<[`Task`]>.
            ///
            /// See [`Get`](tasks::Get) for the endpoint documentation.
            #[must_use = "a call does nothing until sent or awaited"]
            pub fn get(
                &self,
                id: impl ::concord_api::arg::Arg<u64>,
            ) -> tasks::Call<tasks::Get> {
                tasks::Call::__new(
                    ::concord_api::__private::CallData::new(
                        ::core::clone::Clone::clone(self),
                        (::concord_api::arg::Arg::into_input(id),),
                    ),
                )
            }
            /// Delete one task by its identifier.
            ///
            /// Call: `tasks.delete(id).await?`.
            ///
            /// Request: `DELETE https://tasks.example.com/api/tasks/{id}`.
            ///
            /// Inputs:
            ///
            ///
            /// `id`: Accepts a [`u64`] or a &[`u64`].
            ///
            /// The identifier of the task to delete.
            ///
            /// `.await` returns [`tasks::Result`]<`()`>.
            ///
            /// See [`Delete`](tasks::Delete) for the endpoint documentation.
            #[must_use = "a call does nothing until sent or awaited"]
            pub fn delete(
                &self,
                id: impl ::concord_api::arg::Arg<u64>,
            ) -> tasks::Call<tasks::Delete> {
                tasks::Call::__new(
                    ::concord_api::__private::CallData::new(
                        ::core::clone::Clone::clone(self),
                        (::concord_api::arg::Arg::into_input(id),),
                    ),
                )
            }
        }
    };
    impl ::core::marker::Unpin for Tasks {}
    impl ::core::clone::Clone for Tasks {
        fn clone(&self) -> Self {
            Self {
                __core: ::core::clone::Clone::clone(&self.__core),
            }
        }
    }
    impl ::core::fmt::Debug for Tasks {
        fn fmt(&self, __f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
            ::core::fmt::DebugStruct::finish_non_exhaustive(
                &mut ::core::fmt::Formatter::debug_struct(__f, "Tasks"),
            )
        }
    }
    const _: () = {
        #[allow(unused_imports)]
        use ::core::mem::drop as done;
        #[allow(unused_imports)]
        use ::core::mem::drop as tags;
        impl tasks::List {
            /// Option `done` of `list`.
            ///
            /// The first argument is the call.
            ///
            /// Filter tasks by completion state.
            ///
            /// Accepts a `bool`, a &`bool`, or an [`Option`]<`bool`>. `None` clears it.
            #[must_use = "a call does nothing until sent or awaited"]
            #[doc(alias = "list done")]
            pub fn done(
                mut __call: tasks::Call<tasks::List>,
                done: impl ::concord_api::arg::Arg<::core::option::Option<bool>>,
            ) -> tasks::Call<tasks::List> {
                (*tasks::Call::__data_mut(&mut __call)).__inputs.0 = ::concord_api::arg::Arg::into_input(
                    done,
                );
                __call
            }
            /// Option `tags` of `list`.
            ///
            /// The first argument is the call.
            ///
            /// Keep only tasks that carry every one of these tags.
            ///
            /// Accepts a `Vec`<`String`>, a &`Vec`<`String`>, or an [`Option`]<`Vec`<`String`>>. `None` clears it. Text and list conversions: [`concord_api::arg::Arg`](https://docs.rs/concord-api/1.1.0/concord_api/arg/index.html).
            #[must_use = "a call does nothing until sent or awaited"]
            #[doc(alias = "list tags")]
            pub fn tags(
                mut __call: tasks::Call<tasks::List>,
                tags: impl ::concord_api::arg::Arg<::core::option::Option<Vec<String>>>,
            ) -> tasks::Call<tasks::List> {
                (*tasks::Call::__data_mut(&mut __call)).__inputs.1 = ::concord_api::arg::Arg::into_input(
                    tags,
                );
                __call
            }
        }
        #[doc(hidden)]
        impl tasks::Call<tasks::List> {
            /// Option `done` of `list`.
            ///
            /// Filter tasks by completion state.
            ///
            /// Accepts a [`bool`], a &[`bool`], or an [`Option`]<[`bool`]>. `None` clears it.
            #[must_use = "a call does nothing until sent or awaited"]
            #[allow(deprecated)]
            pub fn done(
                self,
                done: impl ::concord_api::arg::Arg<::core::option::Option<bool>>,
            ) -> Self {
                tasks::List::done(self, done)
            }
            /// Option `tags` of `list`.
            ///
            /// Keep only tasks that carry every one of these tags.
            ///
            /// Accepts a [`Vec`]<[`String`]>, a &[`Vec`]<[`String`]>, or an [`Option`]<[`Vec`]<[`String`]>>. `None` clears it. Text and list conversions: [`concord_api::arg::Arg`](https://docs.rs/concord-api/1.1.0/concord_api/arg/index.html).
            #[must_use = "a call does nothing until sent or awaited"]
            #[allow(deprecated)]
            pub fn tags(
                self,
                tags: impl ::concord_api::arg::Arg<::core::option::Option<Vec<String>>>,
            ) -> Self {
                tasks::List::tags(self, tags)
            }
        }
    };
    const _: () = {
        impl __check_problem_1::Declared for __check_problem_1::Witness {
            type Value = <tasks::List as tasks::Endpoint>::Value;
            type Problem = <tasks::Call<
                ::concord_api::__private::ClientKey,
            > as ::concord_api::__private::ClientProblem>::Problem;
        }
        #[allow(dead_code, clippy::needless_borrow)]
        mod __check_problem_1 {
            pub(super) struct Witness;
            pub(super) trait Declared {
                type Value: ?::core::marker::Sized;
                type Problem;
            }
            const _: () = {
                #[allow(unused_imports)]
                use ::concord_api::__private::{Arrow, Output, PlainArrow as _};
                Output::<<Witness as Declared>::Value>::ARROW.check(Arrow::Plain);
            };
            fn check() {
                use ::concord_api::__private::{TypedStream as _, OrdinaryOutput as _};
                (&::concord_api::__private::Output::<
                    <Witness as Declared>::Value,
                >::new())
                    .must_name_the_clients_problem_type::<
                        <Witness as Declared>::Problem,
                    >();
            }
        }
    };
    #[allow(deprecated)]
    #[doc(hidden)]
    impl<__Key> ::concord_api::__private::EndpointStorage<__Key> for tasks::List
    where
        __Key: ::concord_api::__private::StoredType<5usize>,
        __Key: ::concord_api::__private::StoredType<0usize>,
        __Key: ::concord_api::__private::StoredType<1usize>,
    {
        type Data = ::concord_api::__private::CallData<
            <__Key as ::concord_api::__private::StoredType<5usize>>::Value,
            (
                ::core::option::Option<
                    <__Key as ::concord_api::__private::StoredType<0usize>>::Value,
                >,
                ::core::option::Option<
                    <__Key as ::concord_api::__private::StoredType<1usize>>::Value,
                >,
            ),
            Self,
        >;
    }
    impl tasks::Endpoint for tasks::List {
        type Value = Vec<Task>;
        type Paging = ::concord_api::call::NoPaginate;
        type Conditional = ::concord_api::call::GetOrHead;
        const NAME: &'static ::core::primitive::str = "tasks.list";
        const __DEBUG: &'static ::core::primitive::str = "List";
        const __TEMPLATE: &'static ::core::primitive::str = "/";
        const __METHOD: &'static ::core::primitive::str = "GET";
        fn __core(
            __value: &Self::Data,
        ) -> &::concord_api::__private::Core<
            <tasks::Call<
                ::concord_api::__private::ClientKey,
            > as ::concord_api::__private::ClientProblem>::Problem,
        > {
            &__value.__parent.__core
        }
        fn __build_draft(
            __value: &Self::Data,
        ) -> tasks::Result<::concord_api::__private::Draft> {
            let mut __draft = ::concord_api::__private::Draft::from_literal(
                ::concord_api::http::Method::GET,
                "https://tasks.example.com/api/tasks",
            );
            {
                ::concord_api::__private::Draft::query_value(
                    &mut __draft,
                    "done",
                    "done",
                    ::concord_api::__private::AdaptPlacement::adapt_placement(
                        &&__value.__inputs.0,
                    ),
                );
                ::concord_api::__private::Draft::query_value(
                    &mut __draft,
                    "tags",
                    "tags",
                    ::concord_api::__private::AdaptPlacement::adapt_placement(
                        &&__value.__inputs.1,
                    ),
                );
            }
            ::core::result::Result::Ok(__draft)
        }
        fn __read_answer(
            __value: &Self::Data,
            __response: ::concord_api::reqwest::Response,
            __info: ::concord_api::transport::TryInfo,
        ) -> impl ::core::future::Future<
            Output = tasks::Result<::concord_api::Answer<Self::Value>>,
        > + ::core::marker::Send {
            ::concord_api::__private::answer_read(
                __response,
                __info,
                move || {
                    ::concord_api::__private::reader_for_response::<
                        Self::Value,
                        _,
                    >((|| { Json })())
                },
                ::core::convert::identity,
                ::concord_api::__private::PlainRefusal,
            )
        }
        fn __pages(
            _: tasks::Call<Self>,
            __proof: ::core::convert::Infallible,
        ) -> ::concord_api::Pages<
            Self::Value,
            <tasks::Call<
                ::concord_api::__private::ClientKey,
            > as ::concord_api::__private::ClientProblem>::Problem,
        > {
            match __proof {}
        }
    }
    const _: () = {
        impl __check_problem_2::Declared for __check_problem_2::Witness {
            type Value = <tasks::Create as tasks::Endpoint>::Value;
            type Problem = <tasks::Call<
                ::concord_api::__private::ClientKey,
            > as ::concord_api::__private::ClientProblem>::Problem;
        }
        #[allow(dead_code, clippy::needless_borrow)]
        mod __check_problem_2 {
            pub(super) struct Witness;
            pub(super) trait Declared {
                type Value: ?::core::marker::Sized;
                type Problem;
            }
            const _: () = {
                #[allow(unused_imports)]
                use ::concord_api::__private::{Arrow, Output, PlainArrow as _};
                Output::<<Witness as Declared>::Value>::ARROW.check(Arrow::Plain);
            };
            fn check() {
                use ::concord_api::__private::{TypedStream as _, OrdinaryOutput as _};
                (&::concord_api::__private::Output::<
                    <Witness as Declared>::Value,
                >::new())
                    .must_name_the_clients_problem_type::<
                        <Witness as Declared>::Problem,
                    >();
            }
        }
    };
    #[allow(deprecated)]
    #[doc(hidden)]
    impl<__Key> ::concord_api::__private::EndpointStorage<__Key> for tasks::Create
    where
        __Key: ::concord_api::__private::StoredType<5usize>,
        __Key: ::concord_api::__private::StoredType<2usize>,
    {
        type Data = ::concord_api::__private::CallData<
            <__Key as ::concord_api::__private::StoredType<5usize>>::Value,
            (<__Key as ::concord_api::__private::StoredType<2usize>>::Value,),
            Self,
        >;
    }
    impl tasks::Endpoint for tasks::Create {
        type Value = Task;
        type Paging = ::concord_api::call::NoPaginate;
        type Conditional = ::concord_api::call::Post;
        const NAME: &'static ::core::primitive::str = "tasks.create";
        const __DEBUG: &'static ::core::primitive::str = "Create";
        const __TEMPLATE: &'static ::core::primitive::str = "/";
        const __METHOD: &'static ::core::primitive::str = "POST";
        fn __core(
            __value: &Self::Data,
        ) -> &::concord_api::__private::Core<
            <tasks::Call<
                ::concord_api::__private::ClientKey,
            > as ::concord_api::__private::ClientProblem>::Problem,
        > {
            &__value.__parent.__core
        }
        fn __build_draft(
            __value: &Self::Data,
        ) -> tasks::Result<::concord_api::__private::Draft> {
            let mut __draft = ::concord_api::__private::Draft::from_literal(
                ::concord_api::http::Method::POST,
                "https://tasks.example.com/api/tasks",
            );
            {
                #[allow(unused_imports)]
                use ::core::mem::drop as task;
                #[allow(unused_variables)]
                let task = &__value.__inputs.0;
                let __body = ::concord_api::__private::evaluate_body(
                    <Self as tasks::Endpoint>::NAME,
                    || ::core::result::Result::Ok({ json(task) }),
                )?;
                ::concord_api::__private::Draft::whole_body(&mut __draft, __body);
            }
            ::core::result::Result::Ok(__draft)
        }
        fn __read_answer(
            __value: &Self::Data,
            __response: ::concord_api::reqwest::Response,
            __info: ::concord_api::transport::TryInfo,
        ) -> impl ::core::future::Future<
            Output = tasks::Result<::concord_api::Answer<Self::Value>>,
        > + ::core::marker::Send {
            ::concord_api::__private::answer_read(
                __response,
                __info,
                move || {
                    ::concord_api::__private::reader_for_response::<
                        Self::Value,
                        _,
                    >((|| { Json })())
                },
                ::core::convert::identity,
                ::concord_api::__private::PlainRefusal,
            )
        }
        fn __pages(
            _: tasks::Call<Self>,
            __proof: ::core::convert::Infallible,
        ) -> ::concord_api::Pages<
            Self::Value,
            <tasks::Call<
                ::concord_api::__private::ClientKey,
            > as ::concord_api::__private::ClientProblem>::Problem,
        > {
            match __proof {}
        }
    }
    const _: () = {
        impl __check_problem_3::Declared for __check_problem_3::Witness {
            type Value = <tasks::Get as tasks::Endpoint>::Value;
            type Problem = <tasks::Call<
                ::concord_api::__private::ClientKey,
            > as ::concord_api::__private::ClientProblem>::Problem;
        }
        #[allow(dead_code, clippy::needless_borrow)]
        mod __check_problem_3 {
            pub(super) struct Witness;
            pub(super) trait Declared {
                type Value: ?::core::marker::Sized;
                type Problem;
            }
            const _: () = {
                #[allow(unused_imports)]
                use ::concord_api::__private::{Arrow, Output, PlainArrow as _};
                Output::<<Witness as Declared>::Value>::ARROW.check(Arrow::Plain);
            };
            fn check() {
                use ::concord_api::__private::{TypedStream as _, OrdinaryOutput as _};
                (&::concord_api::__private::Output::<
                    <Witness as Declared>::Value,
                >::new())
                    .must_name_the_clients_problem_type::<
                        <Witness as Declared>::Problem,
                    >();
            }
        }
    };
    #[allow(deprecated)]
    #[doc(hidden)]
    impl<__Key> ::concord_api::__private::EndpointStorage<__Key> for tasks::Get
    where
        __Key: ::concord_api::__private::StoredType<5usize>,
        __Key: ::concord_api::__private::StoredType<3usize>,
    {
        type Data = ::concord_api::__private::CallData<
            <__Key as ::concord_api::__private::StoredType<5usize>>::Value,
            (<__Key as ::concord_api::__private::StoredType<3usize>>::Value,),
            Self,
        >;
    }
    impl tasks::Endpoint for tasks::Get {
        type Value = Task;
        type Paging = ::concord_api::call::NoPaginate;
        type Conditional = ::concord_api::call::GetOrHead;
        const NAME: &'static ::core::primitive::str = "tasks.get";
        const __DEBUG: &'static ::core::primitive::str = "Get";
        const __TEMPLATE: &'static ::core::primitive::str = "/{id}";
        const __METHOD: &'static ::core::primitive::str = "GET";
        fn __core(
            __value: &Self::Data,
        ) -> &::concord_api::__private::Core<
            <tasks::Call<
                ::concord_api::__private::ClientKey,
            > as ::concord_api::__private::ClientProblem>::Problem,
        > {
            &__value.__parent.__core
        }
        fn __build_draft(
            __value: &Self::Data,
        ) -> tasks::Result<::concord_api::__private::Draft> {
            let mut __draft = ::concord_api::__private::Draft::from_literal(
                ::concord_api::http::Method::GET,
                "https://tasks.example.com/api/tasks",
            );
            ::concord_api::__private::Draft::segment_value(
                &mut __draft,
                "id",
                ::concord_api::__private::AdaptPlacement::adapt_placement(
                    &&__value.__inputs.0,
                ),
                false,
            );
            ::core::result::Result::Ok(__draft)
        }
        fn __read_answer(
            __value: &Self::Data,
            __response: ::concord_api::reqwest::Response,
            __info: ::concord_api::transport::TryInfo,
        ) -> impl ::core::future::Future<
            Output = tasks::Result<::concord_api::Answer<Self::Value>>,
        > + ::core::marker::Send {
            ::concord_api::__private::answer_read(
                __response,
                __info,
                move || {
                    ::concord_api::__private::reader_for_response::<
                        Self::Value,
                        _,
                    >((|| { Json })())
                },
                ::core::convert::identity,
                ::concord_api::__private::PlainRefusal,
            )
        }
        fn __pages(
            _: tasks::Call<Self>,
            __proof: ::core::convert::Infallible,
        ) -> ::concord_api::Pages<
            Self::Value,
            <tasks::Call<
                ::concord_api::__private::ClientKey,
            > as ::concord_api::__private::ClientProblem>::Problem,
        > {
            match __proof {}
        }
    }
    const _: () = {
        impl __check_problem_4::Declared for __check_problem_4::Witness {
            type Value = <tasks::Delete as tasks::Endpoint>::Value;
            type Problem = <tasks::Call<
                ::concord_api::__private::ClientKey,
            > as ::concord_api::__private::ClientProblem>::Problem;
        }
        #[allow(dead_code, clippy::needless_borrow)]
        mod __check_problem_4 {
            pub(super) struct Witness;
            pub(super) trait Declared {
                type Value: ?::core::marker::Sized;
                type Problem;
            }
            fn check() {
                use ::concord_api::__private::{TypedStream as _, OrdinaryOutput as _};
                (&::concord_api::__private::Output::<
                    <Witness as Declared>::Value,
                >::new())
                    .must_name_the_clients_problem_type::<
                        <Witness as Declared>::Problem,
                    >();
            }
        }
    };
    #[allow(deprecated)]
    #[doc(hidden)]
    impl<__Key> ::concord_api::__private::EndpointStorage<__Key> for tasks::Delete
    where
        __Key: ::concord_api::__private::StoredType<5usize>,
        __Key: ::concord_api::__private::StoredType<4usize>,
    {
        type Data = ::concord_api::__private::CallData<
            <__Key as ::concord_api::__private::StoredType<5usize>>::Value,
            (<__Key as ::concord_api::__private::StoredType<4usize>>::Value,),
            Self,
        >;
    }
    impl tasks::Endpoint for tasks::Delete {
        type Value = ();
        type Paging = ::concord_api::call::NoPaginate;
        type Conditional = ::concord_api::call::NotGetOrHead;
        const NAME: &'static ::core::primitive::str = "tasks.delete";
        const __DEBUG: &'static ::core::primitive::str = "Delete";
        const __TEMPLATE: &'static ::core::primitive::str = "/{id}";
        const __METHOD: &'static ::core::primitive::str = "DELETE";
        fn __core(
            __value: &Self::Data,
        ) -> &::concord_api::__private::Core<
            <tasks::Call<
                ::concord_api::__private::ClientKey,
            > as ::concord_api::__private::ClientProblem>::Problem,
        > {
            &__value.__parent.__core
        }
        fn __build_draft(
            __value: &Self::Data,
        ) -> tasks::Result<::concord_api::__private::Draft> {
            let mut __draft = ::concord_api::__private::Draft::from_literal(
                ::concord_api::http::Method::DELETE,
                "https://tasks.example.com/api/tasks",
            );
            ::concord_api::__private::Draft::segment_value(
                &mut __draft,
                "id",
                ::concord_api::__private::AdaptPlacement::adapt_placement(
                    &&__value.__inputs.0,
                ),
                false,
            );
            ::core::result::Result::Ok(__draft)
        }
        fn __read_answer(
            __value: &Self::Data,
            __response: ::concord_api::reqwest::Response,
            __info: ::concord_api::transport::TryInfo,
        ) -> impl ::core::future::Future<
            Output = tasks::Result<::concord_api::Answer<Self::Value>>,
        > + ::core::marker::Send {
            ::concord_api::__private::answer_empty(
                __response,
                __info,
                ::concord_api::__private::PlainRefusal,
            )
        }
        fn __pages(
            _: tasks::Call<Self>,
            __proof: ::core::convert::Infallible,
        ) -> ::concord_api::Pages<
            Self::Value,
            <tasks::Call<
                ::concord_api::__private::ClientKey,
            > as ::concord_api::__private::ClientProblem>::Problem,
        > {
            match __proof {}
        }
    }
};
