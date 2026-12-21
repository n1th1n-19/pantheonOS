use eos::{BG, INK, Layout, draw, still};

const W: usize = 1080;
const H: usize = 2408;

fn frame(t: f32) -> Vec<u32> {
    let l = Layout::new(W, H);
    let mut buf = vec![BG; W * H];
    draw(&l, t, &mut buf, W);
    buf
}

fn ink_in(buf: &[u32], (x, y, w, h): (usize, usize, usize, usize)) -> usize {
    (y..y + h)
        .flat_map(|r| (x..x + w).map(move |c| r * W + c))
        .filter(|&i| buf[i] != BG)
        .count()
}

#[test]
fn still_is_the_first_frame() {
    let l = Layout::new(W, H);
    assert_eq!(still(&l), frame(0.0));
}

#[test]
fn still_shows_the_mark_but_not_the_word() {
    let l = Layout::new(W, H);
    let s = still(&l);
    assert!(ink_in(&s, l.mark_box()) > 10_000);
    assert_eq!(ink_in(&s, l.word_box()), 0);
}

#[test]
fn word_is_shown_once_it_fades_in() {
    let l = Layout::new(W, H);
    assert!(ink_in(&frame(3.0), l.word_box()) > 1_000);
}

#[test]
fn centre_column_dips_then_stands_again() {
    let l = Layout::new(W, H);
    let (x, y) = l.column_top(2);
    let px = |t: f32| frame(t)[(y + 4) * W + x];
    assert_eq!(px(0.0), INK);
    assert_eq!(px(0.45), BG, "centre column is down at the dip");
    assert_eq!(px(2.0), INK);
}

#[test]
fn nothing_is_drawn_outside_the_region() {
    let l = Layout::new(W, H);
    let (rx, ry, rw, rh) = l.region();
    for t in [0.0, 0.45, 1.2, 3.0, 7.3] {
        let f = frame(t);
        let outside = f.iter().enumerate().filter(|&(i, &p)| {
            let (x, y) = (i % W, i / W);
            p != BG && !(x >= rx && x < rx + rw && y >= ry && y < ry + rh)
        });
        assert_eq!(outside.count(), 0, "t={t}");
    }
}

#[test]
fn hold_ripples_but_returns_to_the_still() {
    let l = Layout::new(W, H);
    let s = still(&l);
    let mark = |f: &[u32]| ink_in(f, l.mark_box());
    // between ripples the mark is exactly the still mark
    assert_eq!(mark(&frame(3.0)), mark(&s));
    assert_ne!(mark(&frame(4.0)), mark(&s), "a ripple runs during the hold");
}

#[test]
fn whole_word_is_drawn() {
    let l = Layout::new(W, H);
    let f = frame(3.0);
    let (x, y, w, h) = l.word_box();
    let left = ink_in(&f, (x, y, w / 8, h));
    let right = ink_in(&f, (x + w - w / 8, y, w / 8, h));
    assert!(left > 50 && right > 50, "left {left} right {right}");
}
