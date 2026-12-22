use ra::Touch;
use slint::LogicalPosition;
use slint::platform::{PointerEventButton, WindowEvent};

fn at(x: f32, y: f32) -> LogicalPosition {
    LogicalPosition::new(x, y)
}

#[test]
fn first_finger_presses_where_it_lands() {
    let mut t = Touch::default();
    assert_eq!(
        t.down(4, 10.0, 20.0),
        vec![
            WindowEvent::PointerMoved {
                position: at(10.0, 20.0)
            },
            WindowEvent::PointerPressed {
                position: at(10.0, 20.0),
                button: PointerEventButton::Left
            },
        ]
    );
}

#[test]
fn moving_finger_moves_the_pointer_and_lifting_releases_where_it_left() {
    let mut t = Touch::default();
    t.down(4, 10.0, 20.0);
    assert_eq!(
        t.motion(4, 30.0, 40.0),
        vec![WindowEvent::PointerMoved {
            position: at(30.0, 40.0)
        }]
    );
    assert_eq!(
        t.up(4),
        vec![
            WindowEvent::PointerReleased {
                position: at(30.0, 40.0),
                button: PointerEventButton::Left
            },
            WindowEvent::PointerExited,
        ]
    );
}

#[test]
fn second_finger_is_ignored() {
    let mut t = Touch::default();
    t.down(1, 10.0, 20.0);
    assert!(t.down(2, 50.0, 50.0).is_empty());
    assert!(t.motion(2, 60.0, 60.0).is_empty());
    assert!(t.up(2).is_empty());
    assert_eq!(t.motion(1, 11.0, 21.0).len(), 1);
}

#[test]
fn a_new_first_finger_works_after_the_old_one_lifts() {
    let mut t = Touch::default();
    t.down(1, 10.0, 20.0);
    t.up(1);
    assert_eq!(t.down(2, 5.0, 5.0).len(), 2);
}

#[test]
fn cancel_leaves_without_a_click() {
    let mut t = Touch::default();
    t.down(1, 10.0, 20.0);
    assert_eq!(t.cancel(), vec![WindowEvent::PointerExited]);
    assert!(t.up(1).is_empty());
}
