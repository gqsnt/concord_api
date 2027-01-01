//! `or_when_set` knows an input by the input of the call, not by the Rust type of the slot
//! that names it. Two inputs behind one slot type are two inputs; one input reached directly and
//! through a slot of your own that forwards to it is one input; of two registrations of one
//! input, the first written moves.
#![allow(clippy::unwrap_used)]

use concord_api::page::{Call, Paging, Slot};
use concord_api::{by_cursor, Json};
use concord_testkit::Script;

/// A slot of your own that forwards to another.
#[derive(Clone, Copy)]
struct Forward<S>(S);
impl<C, S: Slot<C>> Slot<C> for Forward<S> {
    type Value = S::Value;
    fn get<'a>(&self, call: &'a C) -> Option<&'a S::Value> {
        self.0.get(call)
    }
    fn set(&self, call: C, value: S::Value) -> C {
        self.0.set(call, value)
    }
    fn input(&self) -> concord_api::page::InputId {
        self.0.input()
    }
}

/// One slot type for either of two inputs.
#[derive(Clone, Copy)]
enum Either<X, Y> {
    X(X),
    Y(Y),
}
impl<C, X: Slot<C, Value = u8>, Y: Slot<C, Value = u8>> Slot<C> for Either<X, Y> {
    type Value = u8;
    fn get<'a>(&self, call: &'a C) -> Option<&'a u8> {
        match self {
            Self::X(slot) => slot.get(call),
            Self::Y(slot) => slot.get(call),
        }
    }
    fn set(&self, call: C, value: u8) -> C {
        match self {
            Self::X(slot) => slot.set(call, value),
            Self::Y(slot) => slot.set(call, value),
        }
    }
    fn input(&self) -> concord_api::page::InputId {
        match self {
            Self::X(slot) => slot.input(),
            Self::Y(slot) => slot.input(),
        }
    }
}

fn either<C, X, Y>(x: X, y: Y) -> Paging<C>
where
    C: Call<Value = Vec<u8>>,
    X: Slot<C, Value = u8>,
    Y: Slot<C, Value = u8>,
{
    let (a, b): (Either<X, Y>, Either<X, Y>) = (Either::X(x), Either::Y(y));
    by_cursor(x, |_| Some(99))
        .or_when_set(a, by_cursor(x, |_| Some(1)))
        .or_when_set(b, by_cursor(y, |_| Some(2)))
        .has_more(|page| !page.is_empty())
}

concord_api::api! {
    client Api {
        base "https://api.test";
        read Json;
        part second(y?: u8) { query { y; } }
        GET two(x?: u8, ..second) -> Vec<u8> {
            query { x; }
            paginate either(x, y);
        }
        GET forwarded(x?: u8) -> Vec<u8> {
            query { x; }
            paginate by_cursor(x, |_| Some(0))
                .or_when_set(x, by_cursor(x, |_| Some(1)))
                .or_when_set(Forward(x), by_cursor(x, |_| Some(2)))
                .has_more(|page| !page.is_empty());
        }
        GET twice(x?: u8) -> Vec<u8> {
            query { x; }
            paginate by_cursor(x, |_| Some(0))
                .or_when_set(x, by_cursor(x, |_| Some(1)))
                .or_when_set(x, by_cursor(x, |_| Some(2)))
                .has_more(|page| !page.is_empty());
        }
    }
}

/// Walks `pages` over a first page `first` and an empty second one: the URLs sent, and the end
/// (`Ok` or the reason of the error).
async fn walk(which: &str, first: &'static str) -> (Vec<String>, Result<(), Option<String>>) {
    let script = Script::new().lenient();
    script.answer(200).body(first);
    script.answer(200).body("[]");
    let api = Api::new().with_transport(script.clone());
    let mut pages = match which {
        "two" => api.two().x(7).y(8).pages(),
        "forwarded" => api.forwarded().x(7).pages(),
        _ => api.twice().x(7).pages(),
    };
    let end = loop {
        match pages.try_next().await {
            Ok(Some(_)) => {}
            Ok(None) => break Ok(()),
            Err(error) => break Err(error.reason().map(str::to_owned)),
        }
    };
    let urls = script
        .requests()
        .iter()
        .map(|request| request.url().to_string())
        .collect();
    (urls, end)
}

const TWO_MOVES: &str = "the call chooses two moves: it sets two inputs that each choose one";

#[tokio::test]
async fn two_inputs_behind_one_slot_type_are_two_inputs() {
    for first in ["[4]", "[]"] {
        let (urls, end) = walk("two", first).await;
        assert_eq!(urls, ["https://api.test/?y=8&x=7"], "{first}");
        assert_eq!(end, Err(Some(TWO_MOVES.to_owned())), "{first}");
    }
}

#[tokio::test]
async fn one_input_reached_through_a_slot_of_your_own_is_one_input() {
    let (urls, end) = walk("forwarded", "[4]").await;
    assert_eq!(urls, ["https://api.test/?x=7", "https://api.test/?x=1"]);
    assert_eq!(end, Ok(()));
    let (urls, end) = walk("forwarded", "[]").await;
    assert_eq!(urls, ["https://api.test/?x=7"]);
    assert_eq!(end, Ok(()));
}

#[tokio::test]
async fn of_two_registrations_of_one_input_the_first_written_moves() {
    let (urls, end) = walk("twice", "[4]").await;
    assert_eq!(urls, ["https://api.test/?x=7", "https://api.test/?x=1"]);
    assert_eq!(end, Ok(()));
}

// Where a value lives is not which input it is: the four cases below share storage, or answer
// from storage of their own, and each input keeps its identity.

/// An input that takes no room: every value of it is the same.
#[derive(Clone, Copy, Debug)]
pub struct Flag;
impl serde::Serialize for Flag {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str("on")
    }
}

/// An input whose value is shared through an `Arc`.
#[derive(Clone, Debug)]
pub struct Shared(std::sync::Arc<u8>);
impl serde::Serialize for Shared {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(*self.0)
    }
}

/// A slot of yours that reads inside the shared value: it forwards to the input it reads.
#[derive(Clone, Copy)]
struct Inside<S>(S);
impl<C, S: Slot<C, Value = Shared>> Slot<C> for Inside<S> {
    type Value = u8;
    fn get<'a>(&self, call: &'a C) -> Option<&'a u8> {
        self.0.get(call).map(|shared| shared.0.as_ref())
    }
    fn set(&self, call: C, value: u8) -> C {
        self.0.set(call, Shared(std::sync::Arc::new(value)))
    }
    fn input(&self) -> concord_api::page::InputId {
        self.0.input()
    }
}

/// A slot of yours that answers from storage of its own.
#[derive(Clone, Copy)]
struct Answered<S>(S);
static YES: bool = true;
static NO: bool = false;
impl<C, S: Slot<C, Value = bool>> Slot<C> for Answered<S> {
    type Value = bool;
    fn get<'a>(&self, call: &'a C) -> Option<&'a bool> {
        self.0
            .get(call)
            .map(|value| if *value { &YES } else { &NO })
    }
    fn set(&self, call: C, value: bool) -> C {
        self.0.set(call, value)
    }
    fn input(&self) -> concord_api::page::InputId {
        self.0.input()
    }
}

fn choose<C, L, R, T>(left: L, right: R, cursor: T) -> Paging<C>
where
    C: Call<Value = Vec<u8>>,
    L: Slot<C>,
    R: Slot<C>,
    T: Slot<C, Value = u8>,
{
    by_cursor(cursor, |_| Some(0))
        .or_when_set(left, by_cursor(cursor, |_| Some(1)))
        .or_when_set(right, by_cursor(cursor, |_| Some(2)))
        .has_more(|page| !page.is_empty())
}

concord_api::api! {
    client Storage {
        base "https://storage.test";
        read Json;
        part second(y: Flag) { query { y; } }
        GET required(x: Flag, t?: u8, ..second) -> Vec<u8> { query { x; t; } paginate choose(x, y, t); }
        GET mixed(x: Flag, y?: Flag, t?: u8) -> Vec<u8> { query { x; y; t; } paginate choose(x, y, t); }
        GET shared(x: Shared, y: Shared, t?: u8) -> Vec<u8> {
            query { x; y; t; }
            paginate choose(Inside(x), Inside(y), t);
        }
        GET answered(x: bool, t?: u8) -> Vec<u8> {
            query { x; t; }
            paginate choose(x, Answered(x), t);
        }
    }
}

async fn walk_storage(which: &str) -> (Vec<String>, Result<(), Option<String>>) {
    let script = Script::new().lenient();
    script.answer(200).body("[1]");
    script.answer(200).body("[]");
    let api = Storage::new().with_transport(script.clone());
    let one = Shared(std::sync::Arc::new(7));
    let mut pages = match which {
        "required" => api.required(Flag, Flag).pages(),
        "mixed" => api.mixed(Flag).y(Flag).pages(),
        "shared" => api.shared(one.clone(), one).pages(),
        _ => api.answered(true).pages(),
    };
    let end = loop {
        match pages.try_next().await {
            Ok(Some(_)) => {}
            Ok(None) => break Ok(()),
            Err(error) => break Err(error.reason().map(str::to_owned)),
        }
    };
    let urls = script
        .requests()
        .iter()
        .map(|request| request.url().to_string())
        .collect();
    (urls, end)
}

#[tokio::test]
async fn two_required_inputs_of_a_zero_sized_type_are_two_inputs() {
    let (urls, end) = walk_storage("required").await;
    assert_eq!(urls, ["https://storage.test/?y=on&x=on"]);
    assert_eq!(end, Err(Some(TWO_MOVES.to_owned())));
}

#[tokio::test]
async fn a_required_flag_and_an_optional_flag_are_two_inputs() {
    let (urls, end) = walk_storage("mixed").await;
    assert_eq!(urls, ["https://storage.test/?x=on&y=on"]);
    assert_eq!(end, Err(Some(TWO_MOVES.to_owned())));
}

#[tokio::test]
async fn two_inputs_that_share_storage_are_two_inputs() {
    let (urls, end) = walk_storage("shared").await;
    assert_eq!(urls, ["https://storage.test/?x=7&y=7"]);
    assert_eq!(end, Err(Some(TWO_MOVES.to_owned())));
}

#[tokio::test]
async fn a_slot_that_answers_from_its_own_storage_is_the_input_it_forwards_to() {
    let (urls, end) = walk_storage("answered").await;
    assert_eq!(
        urls,
        [
            "https://storage.test/?x=true",
            "https://storage.test/?x=true&t=1"
        ]
    );
    assert_eq!(end, Ok(()));
}

/// A slot of yours that names one input or another, as a switch says: it names one input at a
/// time, and `or_when_set` reads which one when it decides, with the value.
#[derive(Clone, Copy)]
struct Switched<X, Y>(X, Y, &'static std::sync::atomic::AtomicBool);
impl<C, X: Slot<C, Value = u8>, Y: Slot<C, Value = u8>> Slot<C> for Switched<X, Y> {
    type Value = u8;
    fn get<'a>(&self, call: &'a C) -> Option<&'a u8> {
        if self.2.load(std::sync::atomic::Ordering::SeqCst) {
            self.1.get(call)
        } else {
            self.0.get(call)
        }
    }
    fn set(&self, call: C, value: u8) -> C {
        if self.2.load(std::sync::atomic::Ordering::SeqCst) {
            self.1.set(call, value)
        } else {
            self.0.set(call, value)
        }
    }
    fn input(&self) -> concord_api::page::InputId {
        if self.2.load(std::sync::atomic::Ordering::SeqCst) {
            self.1.input()
        } else {
            self.0.input()
        }
    }
}

static TO_Y_LATER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static TO_X_LATER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// `x` chooses one move, and the switched slot another; the switch turns once the pager is built.
fn switching<C, X, Y>(x: X, y: Y, switch: &'static std::sync::atomic::AtomicBool) -> Paging<C>
where
    C: Call<Value = Vec<u8>>,
    X: Slot<C, Value = u8>,
    Y: Slot<C, Value = u8>,
{
    let paging = by_cursor(x, |_| Some(99))
        .or_when_set(x, by_cursor(x, |_| Some(1)))
        .or_when_set(Switched(x, y, switch), by_cursor(y, |_| Some(2)))
        .has_more(|page| !page.is_empty());
    switch.fetch_xor(true, std::sync::atomic::Ordering::SeqCst);
    paging
}

static TO_Y_ON_PAGE_TWO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The same choices, with a switch that the caller turns between two pages.
fn switched_by_the_caller<C, X, Y>(
    x: X,
    y: Y,
    switch: &'static std::sync::atomic::AtomicBool,
) -> Paging<C>
where
    C: Call<Value = Vec<u8>>,
    X: Slot<C, Value = u8>,
    Y: Slot<C, Value = u8>,
{
    by_cursor(x, |_| Some(99))
        .or_when_set(x, by_cursor(x, |_| Some(1)))
        .or_when_set(Switched(x, y, switch), by_cursor(y, |_| Some(2)))
        .has_more(|page| !page.is_empty())
}

concord_api::api! {
    client Switching {
        base "https://switch.test";
        read Json;
        GET to_y(x?: u8, y?: u8) -> Vec<u8> { query { x; y; } paginate switching(x, y, &TO_Y_LATER); }
        GET to_x(x?: u8, y?: u8) -> Vec<u8> { query { x; y; } paginate switching(x, y, &TO_X_LATER); }
        GET later(x?: u8, y?: u8) -> Vec<u8> {
            query { x; y; }
            paginate switched_by_the_caller(x, y, &TO_Y_ON_PAGE_TWO);
        }
    }
}

async fn walk_switching(to_y: bool) -> (Vec<String>, Result<(), Option<String>>) {
    let script = Script::new().lenient();
    script.answer(200).body("[7]");
    script.answer(200).body("[]");
    let api = Switching::new().with_transport(script.clone());
    let mut pages = if to_y {
        api.to_y().x(5).y(6).pages()
    } else {
        api.to_x().x(5).y(6).pages()
    };
    let end = loop {
        match pages.try_next().await {
            Ok(Some(_)) => {}
            Ok(None) => break Ok(()),
            Err(error) => break Err(error.reason().map(str::to_owned)),
        }
    };
    let urls = script
        .requests()
        .iter()
        .map(|request| request.url().to_string())
        .collect();
    (urls, end)
}

/// Built naming `x`, deciding naming `y`: the call sets two inputs that each choose a move.
#[tokio::test]
async fn a_slot_that_names_another_input_at_the_decision_is_that_input() {
    let (urls, end) = walk_switching(true).await;
    assert_eq!(urls, ["https://switch.test/?x=5&y=6"]);
    assert_eq!(end, Err(Some(TWO_MOVES.to_owned())));
}

/// Built naming `y`, deciding naming `x`: one input, and the first written moves.
#[tokio::test]
async fn a_slot_that_names_the_same_input_at_the_decision_is_one_choice() {
    let (urls, end) = walk_switching(false).await;
    assert_eq!(
        urls,
        [
            "https://switch.test/?x=5&y=6",
            "https://switch.test/?x=1&y=6"
        ]
    );
    assert_eq!(end, Ok(()));
}

/// Naming `x` at the first page and `y` at the second: each decision reads the identity anew, so
/// the second sees two inputs that each choose a move, although the first saw one. The conflict
/// is found before `has_more` ends the walk at the empty page.
#[tokio::test]
async fn a_slot_that_names_another_input_at_a_later_page_is_that_input() {
    use std::sync::atomic::Ordering;
    TO_Y_ON_PAGE_TWO.store(false, Ordering::SeqCst);
    let script = Script::new();
    script.answer(200).body("[7]");
    script.answer(200).body("[]");
    let api = Switching::new().with_transport(script.clone());
    let mut pages = api.later().x(5).y(6).pages();
    assert_eq!(pages.try_next().await.unwrap(), Some(vec![7]));
    TO_Y_ON_PAGE_TWO.store(true, Ordering::SeqCst);
    assert_eq!(pages.try_next().await.unwrap(), Some(vec![]));
    let end = pages
        .try_next()
        .await
        .map_err(|error| error.reason().map(str::to_owned));
    let urls: Vec<String> = script
        .requests()
        .iter()
        .map(|request| request.url().to_string())
        .collect();
    assert_eq!(
        urls,
        [
            "https://switch.test/?x=5&y=6",
            "https://switch.test/?x=1&y=6"
        ]
    );
    assert_eq!(end, Err(Some(TWO_MOVES.to_owned())));
}

// The numbering itself: each input of an endpoint is its position among the inputs of the
// endpoint, those of its parts included, whatever the client and the scopes above it hold.

static NUMBERED: std::sync::Mutex<Vec<concord_api::page::InputId>> =
    std::sync::Mutex::new(Vec::new());

/// A pager that records the identity of each slot it is given, then ends the list.
fn record<C: Call>(ids: &[concord_api::page::InputId]) -> Paging<C> {
    *NUMBERED.lock().unwrap() = ids.to_vec();
    Paging::from_fn(|_: C, _: &concord_api::Answer<C::Value>| None::<C>)
}

concord_api::api! {
    client Numbered(tenant: String) {
        base "https://numbered.test";
        read Json;
        headers { "x-tenant" = tenant; }
        part window(from?: u32, to: u32) { query { from; to; } }
        scope shelf(name: String) {
            path "{name}";
            GET list(a: u8, b?: u8, c?: String, ..window) -> Vec<u8> {
                query { a; b; c; }
                paginate record(&[a.input(), b.input(), c.input(), from.input(), to.input()]);
            }
        }
    }
}

#[tokio::test]
async fn the_identity_of_an_input_is_its_position_in_the_endpoint() {
    use concord_api::page::InputId;
    let script = Script::new();
    script.answer(200).body("[]");
    let api = Numbered::new("t").with_transport(script.clone());
    let mut pages = api.shelf("s").list(1, 2).pages();
    while pages.try_next().await.unwrap().is_some() {}
    assert_eq!(
        *NUMBERED.lock().unwrap(),
        [
            InputId::new(0),
            InputId::new(1),
            InputId::new(2),
            InputId::new(3),
            InputId::new(4)
        ]
    );
}
