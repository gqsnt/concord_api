struct Unique;
concord::api! {
    pub client Api {
        base "https://example.test";
        POST save(id: u32, name: Unique, other: std::rc::Rc<String>) {
            query { id; "name" = { let _ = (name, other); 1 }; }
        }
    }
}
fn main() {}
