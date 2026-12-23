#[test]
fn setup_is_marked_done_next_to_the_owners_settings() {
    assert_eq!(
        gaia::setup_done("/home/pantheon"),
        "/home/pantheon/.config/pantheon/setup-done"
    );
    let conf = thoth::owner_conf("/home/pantheon");
    assert_eq!(
        std::path::Path::new(&gaia::setup_done("/home/pantheon")).parent(),
        std::path::Path::new(&conf).parent()
    );
}
