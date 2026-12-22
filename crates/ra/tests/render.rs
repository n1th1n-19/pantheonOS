// One test per file: Slint's platform can be set once per process.

#[test]
fn placeholder_draws_the_time_in_the_embedded_font() {
    let (w, h) = (360, 800);
    let mut frame = ra::still(w, h, "12:34");
    assert_eq!(frame.len(), w * h);
    assert!(
        frame.iter().all(|p| p.0 >> 24 == 0xff),
        "every pixel is opaque"
    );
    let lit = frame.iter().filter(|p| p.0 & 0xff > 0x80).count();
    assert!(lit > 500, "the time is drawn, {lit} bright pixels");
    // the background stays black at the corners
    assert_eq!(frame[0].0, 0xff00_0000);
    assert_eq!(frame.pop().unwrap().0, 0xff00_0000);
}
