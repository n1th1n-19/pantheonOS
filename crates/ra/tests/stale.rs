use ra::{Argb, Stale, copy_rows};

#[test]
fn a_new_buffer_needs_every_row() {
    let mut s = Stale::default();
    let i = s.add_buffer(100);
    assert_eq!(s.take(i), 0..100);
    assert_eq!(s.take(i), 0..0, "taken rows are clean");
}

#[test]
fn damage_reaches_every_buffer_until_each_takes_it() {
    let mut s = Stale::default();
    let (a, b) = (s.add_buffer(100), s.add_buffer(100));
    s.take(a);
    s.take(b);
    s.damage(10..20);
    assert_eq!(s.take(a), 10..20);
    s.damage(50..60);
    assert_eq!(s.take(a), 50..60);
    assert_eq!(s.take(b), 10..60, "b missed both frames");
}

#[test]
fn copy_rows_leaves_other_rows_alone() {
    let frame: Vec<Argb> = (0..6).map(Argb).collect(); // 2 wide, 3 tall
    let mut dst = vec![0xaau8; 6 * 4];
    copy_rows(&mut dst, &frame, 2, 1..2);
    assert_eq!(&dst[..8], &[0xaa; 8]);
    assert_eq!(&dst[8..16], &[2, 0, 0, 0, 3, 0, 0, 0]);
    assert_eq!(&dst[16..], &[0xaa; 8]);
}
