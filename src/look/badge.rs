use super::{
    paint::{Painter, Route, rounded},
    palette::*,
    screen::Screen,
    solids::{State, solid},
};
use crate::catalogue::{self, Signal};
pub fn badge() -> Screen {
    let mut screen = Screen::new(64, 64);
    let (x0, y0, n) = (6, 6, 52);
    for y in 0..n {
        for x in 0..n {
            let back = y < 27;
            let mut c = if back { 66 } else { FLOOR };
            if back && (x + y) % 2 == 0 && y > 18 {
                c = 67;
            }
            if !back && (x + y) % 2 == 0 && y > 42 {
                c = DOT;
            }
            screen.dot(x0 + x, y0 + y, c);
        }
    }
    solid(
        catalogue::spec("oscillator").unwrap(),
        &[2.0, 110.0, 0.55],
        &State::default(),
    )
    .draw(&mut screen, 23.5, 39.0, 10.8, -0.42, 0.46);
    solid(
        catalogue::spec("output").unwrap(),
        &[0.0],
        &State {
            level: Some(0.5),
            ..Default::default()
        },
    )
    .draw(&mut screen, 42.0, 38.5, 12.2, -0.5, 0.46);
    let mut route = Route::default();
    let mut d = 0.0;
    let mut last: Option<(f64, f64)> = None;
    for i in 0..=200 {
        let u = i as f64 / 200.0;
        let q = (
            15.0 + 30.0 * u,
            41.0 + 2.0 * u + 9.0 * (std::f64::consts::PI * u).sin().powf(0.8),
        );
        if let Some(p) = last {
            d += (p.0 - q.0).hypot(p.1 - q.1);
        }
        last = Some(q);
        let w = (rounded(q.0), rounded(q.1));
        if route.dots.last() != Some(&w) {
            route.dots.push(w);
            route.dist.push(d);
        }
    }
    let mut painter = Painter {
        screen: &mut screen,
        time: 0.0,
        zoom: 1.0,
    };
    painter.cable(
        &route,
        &super::paint::Cord {
            signal: Signal::Audio,
            wave: &|ago| 0.5 + 0.5 * (-ago * 24.0).sin(),
            closes_loop: false,
            selected: false,
        },
    );
    for &(x, y) in [route.dots.first().unwrap(), route.dots.last().unwrap()] {
        painter.socket(x, y, Signal::Audio, true, false);
    }
    screen
}
