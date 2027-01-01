#![allow(unreachable_code, unused_braces, clippy::needless_return)]
::concord_api::api! {
    client Returns {
        base "https://returns.test";
        read { return ::concord_api::Json; };
        problem u32 read { return ::concord_api::Json; };
        POST post() { idempotent { return true; }; body { return Ok(::concord_api::json(1)); }; }
        GET page(start?: u32) -> Vec<u32> {
            query { start; }
            paginate { return ::concord_api::by_offset(start).into_fn(); };
        }
        GET arm() -> u32 { status { 404 => { return Ok(17); } } }
    }
}
fn main() { let _ = Returns::new().page().pages(); }
