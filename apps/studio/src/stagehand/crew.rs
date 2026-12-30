//! Crew cap. All geometry uses the same 24-unit grid as the Studio icons.
use super::{Canvas, MINT, P, p};
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
pub(crate) enum State {
    Idle,
    Working,
    Review,
    Error,
}

pub(crate) fn draw(c: &mut Canvas, origin: P, size: f32, time: f32, state: State, reduced: bool) {
    let scale = size / 24.;
    let width = 1.9 * scale;
    let t = if reduced { 0. } else { time };
    let phase = TAU * t / 1.15;
    let shake = t.rem_euclid(3.);
    let dx = if matches!(state, State::Error) && shake < 0.48 {
        -(shake * TAU / 0.24).sin()
    } else {
        0.
    };
    let dy = if matches!(state, State::Working) {
        -phase.sin().powi(2)
    } else {
        0.
    };
    let point = |x, y| origin + p((x + dx) * scale, (y + dy) * scale);
    let mut stroke = |x, y, u, v| c.line(point(x, y), point(u, v), width, MINT);

    // Shift the crown and face left to leave space for a right-only visor.
    let mut last = (3., 9.);
    for i in 1..=12 {
        let angle = i as f32 * TAU / 24.;
        let next = (11. - 8. * angle.cos(), 9. - 6.5 * angle.sin());
        stroke(last.0, last.1, next.0, next.1);
        last = next;
    }
    stroke(3., 9., 22., 9.);
    stroke(3., 9., 3., 13.);
    stroke(19., 9., 19., 13.);
    last = (3., 13.);
    for i in 1..=12 {
        let angle = i as f32 * TAU / 24.;
        let next = (11. - 8. * angle.cos(), 13. + 8. * angle.sin());
        stroke(last.0, last.1, next.0, next.1);
        last = next;
    }

    match state {
        State::Idle => {
            let blink = (1. - (t.rem_euclid(5.) - 4.7).abs() * 10.).max(0.);
            for x in [8.5, 13.5] {
                stroke(x, 13. + blink, x, 15.5 - blink);
            }
        }
        State::Working => {
            let travel = 1.6 * phase.sin();
            for x in [7.5 + travel, 12. + travel] {
                stroke(x, 16., x + 2., 14.);
                stroke(x + 2., 14., x, 12.);
            }
        }
        State::Review => {
            let y = 13. - 0.425 * (1. - (TAU * t / 2.).cos());
            stroke(8., y, 9., y);
            stroke(13., y, 14., y);
            stroke(10., y + 3., 12., y + 3.);
        }
        State::Error => {
            stroke(9., 12., 13., 16.);
            stroke(13., 12., 9., 16.);
        }
    }
}

pub(crate) fn badge(studio: &super::Studio, c: &mut Canvas, origin: P) {
    let st = &studio.stagehand;
    let state = if st.pending.is_some() {
        State::Working
    } else if !st.error.is_empty() {
        State::Error
    } else if st.draft.is_some() {
        State::Review
    } else {
        State::Idle
    };
    draw(c, origin, 16., studio.time, state, studio.reduced);
}
