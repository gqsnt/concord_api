concord_api::api! {
    client Workshop { base "https://workshop.test"; read Reader; part fragment() { middleware Layer; } GET fetch(..fragment); }
}
fn main() {}
