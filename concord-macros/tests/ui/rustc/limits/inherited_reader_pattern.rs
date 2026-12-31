mod patterns {
    #[allow(non_camel_case_types)]
    pub struct zone;
}

use patterns::*;

concord_api::api! {
    client Service(key: u8) {
        base "https://example.invalid";
        read (|zone: &u8| concord_api::Json)(key);

        scope zone {
            GET get() -> u8 { status { 2xx { body } => { body } } }
        }
    }
}

fn main() {}
