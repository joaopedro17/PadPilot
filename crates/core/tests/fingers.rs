use padpilot_core::fingers::{Area, ButtonLine, Finger, Fingers, Job, Phase, Side};
use padpilot_core::stick::Point;
use padpilot_core::touchpad::{PadSize, RawContact};

const PAD: PadSize = PadSize {
    width_mm: 120.0,
    height_mm: 60.0,
};

fn line(side: Side) -> ButtonLine {
    ButtonLine {
        side,
        buttons: 6,
        width_mm: 16.0,
        bigger: None,
    }
}

fn area(side: Side, x: f32, y: f32) -> Area {
    line(side).places(PAD).area_at(Point { x, y }, PAD)
}

fn down(id: u32, x: f32, y: f32) -> RawContact {
    RawContact {
        id,
        tip: true,
        palm: false,
        position: Point { x, y },
    }
}

fn up(id: u32, x: f32, y: f32) -> RawContact {
    RawContact {
        tip: false,
        ..down(id, x, y)
    }
}

/// Feeds one frame, with the line on the left.
fn frame(fingers: &mut Fingers, contacts: &[RawContact]) -> Vec<(u32, Job, Phase)> {
    fingers
        .frame(contacts, |at| line(Side::Left).places(PAD).area_at(at, PAD))
        .iter()
        .map(|finger: &Finger| (finger.id, finger.job, finger.phase))
        .collect()
}

#[test]
fn the_line_runs_along_the_chosen_edge_from_end_to_end() {
    // Side, a point on the first button, a point on the last button.
    let cases = [
        (Side::Left, (0.0, 0.0), (15.9, 60.0)),
        (Side::Right, (120.0, 0.0), (104.1, 60.0)),
        (Side::Top, (0.0, 0.0), (120.0, 15.9)),
        (Side::Bottom, (0.0, 60.0), (120.0, 44.1)),
    ];
    for (side, first, last) in cases {
        assert_eq!(area(side, first.0, first.1), Area::Button(0), "{side:?}");
        assert_eq!(area(side, last.0, last.1), Area::Button(5), "{side:?}");
        assert_eq!(area(side, 60.0, 30.0), Area::Character, "{side:?}");
    }
}

#[test]
fn everything_past_the_line_is_character_control() {
    assert_eq!(area(Side::Left, 16.0, 30.0), Area::Character);
    assert_eq!(area(Side::Right, 103.9, 30.0), Area::Character);
    assert_eq!(area(Side::Top, 60.0, 16.0), Area::Character);
    assert_eq!(area(Side::Bottom, 60.0, 43.9), Area::Character);
}

#[test]
fn the_buttons_share_the_line_equally() {
    // 60 mm for 6 buttons: 10 mm each.
    assert_eq!(area(Side::Left, 5.0, 9.9), Area::Button(0));
    assert_eq!(area(Side::Left, 5.0, 10.0), Area::Button(1));
    assert_eq!(area(Side::Left, 5.0, 35.0), Area::Button(3));
    // 120 mm for 6 buttons: 20 mm each.
    assert_eq!(area(Side::Top, 39.9, 5.0), Area::Button(1));
    assert_eq!(area(Side::Top, 40.0, 5.0), Area::Button(2));
}

#[test]
fn fewer_buttons_are_longer() {
    let three = ButtonLine {
        buttons: 3,
        ..line(Side::Left)
    };
    let at = |y| three.places(PAD).area_at(Point { x: 5.0, y }, PAD);
    assert_eq!(at(19.9), Area::Button(0));
    assert_eq!(at(20.0), Area::Button(1));
    assert_eq!(at(59.0), Area::Button(2));
}

#[test]
fn a_position_outside_the_stated_size_still_lands_on_the_nearest_button() {
    assert_eq!(area(Side::Left, -1.0, -1.0), Area::Button(0));
    assert_eq!(area(Side::Left, 5.0, 61.0), Area::Button(5));
}

#[test]
fn a_finger_gets_its_job_from_where_it_lands() {
    let mut fingers = Fingers::default();
    assert_eq!(
        frame(&mut fingers, &[down(1, 80.0, 30.0), down(2, 5.0, 25.0)]),
        [
            (1, Job::Character, Phase::Landed),
            (2, Job::Button(2), Phase::Landed)
        ]
    );
}

#[test]
fn sliding_across_the_line_does_not_change_the_job() {
    let mut fingers = Fingers::default();
    frame(&mut fingers, &[down(1, 80.0, 30.0), down(2, 5.0, 5.0)]);
    assert_eq!(
        frame(&mut fingers, &[down(1, 5.0, 30.0), down(2, 80.0, 30.0)]),
        [
            (1, Job::Character, Phase::Down),
            (2, Job::Button(0), Phase::Down)
        ]
    );
}

#[test]
fn a_finger_reports_where_it_is_now() {
    let mut fingers = Fingers::default();
    frame(&mut fingers, &[down(1, 80.0, 30.0)]);
    let moved = fingers.frame(&[down(1, 82.0, 31.0)], |_| Area::Character);
    assert_eq!(moved[0].at, Point { x: 82.0, y: 31.0 });
    assert_eq!(fingers.all()[0].at, Point { x: 82.0, y: 31.0 });
}

#[test]
fn fingers_lift_in_any_order() {
    for (first, second) in [(1, 2), (2, 1)] {
        let mut fingers = Fingers::default();
        let start = [down(1, 80.0, 30.0), down(2, 5.0, 5.0)];
        frame(&mut fingers, &start);
        let stays = start[second as usize - 1];

        let after = frame(&mut fingers, &[up(first, 50.0, 5.0), stays]);
        assert_eq!(after.len(), 2);
        for (id, _, phase) in after {
            let expected = if id == first {
                Phase::Lifted
            } else {
                Phase::Down
            };
            assert_eq!(phase, expected, "finger {id} when {first} lifts");
        }

        let last = frame(&mut fingers, &[up(second, 50.0, 5.0)]);
        assert_eq!(last.len(), 1);
        assert_eq!((last[0].0, last[0].2), (second, Phase::Lifted));
        assert_eq!(frame(&mut fingers, &[]), []);
    }
}

#[test]
fn a_finger_missing_from_the_frame_counts_as_lifted_where_it_was_last_seen() {
    let mut fingers = Fingers::default();
    frame(&mut fingers, &[down(1, 80.0, 30.0), down(2, 5.0, 5.0)]);
    let after = fingers.frame(&[down(1, 81.0, 30.0)], |_| Area::Character);
    assert_eq!(after[1].phase, Phase::Lifted);
    assert_eq!(after[1].at, Point { x: 5.0, y: 5.0 });
    assert_eq!(
        frame(&mut fingers, &[down(1, 81.0, 30.0)]),
        [(1, Job::Character, Phase::Down)]
    );
}

#[test]
fn a_second_finger_in_the_character_area_is_ignored_until_it_lifts() {
    let mut fingers = Fingers::default();
    frame(&mut fingers, &[down(1, 80.0, 30.0)]);
    let both = [down(1, 80.0, 30.0), down(2, 100.0, 30.0)];
    assert_eq!(
        frame(&mut fingers, &both)[1],
        (2, Job::Ignored, Phase::Landed)
    );
    // The first one lifts: the other does not take over.
    frame(&mut fingers, &[down(2, 100.0, 30.0)]);
    assert_eq!(
        frame(&mut fingers, &[down(2, 100.0, 30.0)]),
        [(2, Job::Ignored, Phase::Down)]
    );
}

#[test]
fn a_new_finger_can_run_the_character_in_the_frame_where_the_last_one_lifts() {
    let mut fingers = Fingers::default();
    frame(&mut fingers, &[down(1, 80.0, 30.0)]);
    // Lift first, so whoever reads the list in order ends with the new finger.
    assert_eq!(
        frame(&mut fingers, &[down(2, 90.0, 30.0), up(1, 80.0, 30.0)]),
        [
            (1, Job::Character, Phase::Lifted),
            (2, Job::Character, Phase::Landed)
        ]
    );
}

#[test]
fn a_finger_that_lands_again_with_the_same_id_gets_a_new_job() {
    let mut fingers = Fingers::default();
    frame(&mut fingers, &[down(1, 80.0, 30.0)]);
    frame(&mut fingers, &[up(1, 80.0, 30.0)]);
    assert_eq!(
        frame(&mut fingers, &[down(1, 5.0, 5.0)]),
        [(1, Job::Button(0), Phase::Landed)]
    );
}

#[test]
fn a_finger_that_never_touched_down_is_not_followed() {
    let mut fingers = Fingers::default();
    assert_eq!(frame(&mut fingers, &[up(1, 80.0, 30.0)]), []);
}
