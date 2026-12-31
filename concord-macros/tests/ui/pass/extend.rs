#![deny(warnings)]
mod client {
    concord_api::api! {
        pub client GitHub(key: concord_api::Secret, tenant: String) {
            base "https://api.test";
            headers { "x-key" = key; }
            read concord_api::Json;
            part paging(start?: u32) {
                query { start; }
                paginate concord_api::by_offset(start);
            }
            GET ping();
        }
    }
}

mod projects {
    crate::client::git_hub::extend! {
        in crate::client;
        part language(lang?: String) { query { lang; } }
        pub(crate) scope projects {
            GET list(..paging, ..language) -> Vec<u32> { path "projects"; }
            GET upload() {
                base "https://uploads.test";
                headers { remove "x-key"; "x-tenant" = client.tenant; }
            }
        }
    }
}

fn main() {
    let c = client::GitHub::new("token", "team");
    let _ = c.ping();
    let projects = c.projects();
    let _ = projects.list().start(1).lang("fr").pages();
    let request = projects.upload().request().unwrap();
    assert_eq!(request.headers()["x-tenant"], "team");
    assert!(!request.headers().contains_key("x-key"));
}
