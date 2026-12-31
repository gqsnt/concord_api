concord_api::api! { client C { base "https://span.test"; read concord_api::Json;
problem std::rc::Rc<String>;
GET get(); } }
fn main() {}
