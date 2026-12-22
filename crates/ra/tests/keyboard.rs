#[test]
fn a_letter_goes_on_the_end() {
    assert_eq!(ra::key("Wi-F", "i"), "Wi-Fi");
}

#[test]
fn space_is_a_key_too() {
    assert_eq!(ra::key("Hey", " "), "Hey ");
}

#[test]
fn backspace_takes_off_the_last_character_even_when_it_is_not_ascii() {
    assert_eq!(ra::key("Zoë", ra::BACKSPACE), "Zo");
    assert_eq!(ra::key("", ra::BACKSPACE), "");
}
