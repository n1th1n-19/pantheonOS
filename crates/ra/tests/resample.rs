use ra::Resample;

#[test]
fn nothing_to_show_before_the_first_sample() {
    assert_eq!(Resample::default().at(10.0), None);
}

#[test]
fn one_sample_is_shown_as_it_is() {
    let mut r = Resample::default();
    r.push(100.0, 10.0, 20.0);
    assert_eq!(r.at(103.0), Some((10.0, 20.0)));
}

#[test]
fn a_time_between_two_samples_gets_the_point_between_them() {
    let mut r = Resample::default();
    r.push(100.0, 0.0, 0.0);
    r.push(108.0, 80.0, 8.0);
    assert_eq!(r.at(102.0), Some((20.0, 2.0)));
}

#[test]
fn past_the_last_sample_it_predicts_at_most_half_the_sample_gap() {
    let mut r = Resample::default();
    r.push(100.0, 0.0, 0.0);
    r.push(108.0, 80.0, 0.0);
    assert_eq!(r.at(110.0), Some((100.0, 0.0)), "2 ms ahead: predicted");
    assert_eq!(r.at(114.0), Some((120.0, 0.0)), "capped at 4 ms ahead");
}

#[test]
fn a_finger_that_stopped_is_shown_where_it_stopped() {
    let mut r = Resample::default();
    r.push(100.0, 0.0, 0.0);
    r.push(108.0, 80.0, 0.0);
    assert_eq!(
        r.at(117.0),
        Some((80.0, 0.0)),
        "no sample for a whole gap: no prediction"
    );
}

#[test]
fn samples_far_apart_are_not_blended() {
    let mut r = Resample::default();
    r.push(100.0, 0.0, 0.0);
    r.push(160.0, 60.0, 0.0);
    assert_eq!(r.at(130.0), Some((60.0, 0.0)));
}

#[test]
fn clear_forgets_the_last_finger() {
    let mut r = Resample::default();
    r.push(100.0, 5.0, 5.0);
    r.clear();
    assert_eq!(r.at(100.0), None);
}
