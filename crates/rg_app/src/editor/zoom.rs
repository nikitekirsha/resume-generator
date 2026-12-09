//! How large the page shows on the desk: a step of the zoom, or the width of the desk.

/// Screen pixels per printed point at actual size: 96 pixels per inch, 72 points per inch.
pub const PIXELS_PER_POINT: f32 = 96. / 72.;
/// The zoom steps the buttons and keys go through; 1 is the printed size.
const STEPS: [f32; 8] = [0.25, 0.5, 0.75, 1., 1.25, 1.5, 2., 3.];
/// The smallest zoom.
const MIN: f32 = 0.25;
/// The largest zoom.
const MAX: f32 = 3.;
/// The room on each side of the page when it fits the desk's width.
pub const SIDE_ROOM: f32 = 32.;
/// Two zooms this close are the same step.
const SAME: f32 = 0.001;

/// The page's zoom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Zoom {
    /// The page fills the desk's width and keeps filling it when the desk changes.
    FitWidth,
    /// A fixed scale; 1 is the printed size.
    Scale(f32),
}

impl Zoom {
    /// The scale this zoom shows a page `page_width` points wide at on a desk `desk_width`
    /// pixels wide.
    pub fn scale(self, desk_width: f32, page_width: f32) -> f32 {
        match self {
            Self::FitWidth => fit_width(desk_width, page_width),
            Self::Scale(scale) => scale,
        }
    }
}

/// The scale at which a page `page_width` points wide fills a desk `desk_width` pixels wide
/// with room on both sides.
pub fn fit_width(desk_width: f32, page_width: f32) -> f32 {
    if page_width <= 0. || desk_width <= 0. {
        return 1.;
    }
    ((desk_width - 2. * SIDE_ROOM) / (page_width * PIXELS_PER_POINT)).clamp(MIN, MAX)
}

/// The next step above `scale`, or the largest zoom.
pub fn step_in(scale: f32) -> f32 {
    STEPS
        .into_iter()
        .find(|step| *step > scale + SAME)
        .unwrap_or(MAX)
}

/// The next step below `scale`, or the smallest zoom.
pub fn step_out(scale: f32) -> f32 {
    STEPS
        .into_iter()
        .rev()
        .find(|step| *step < scale - SAME)
        .unwrap_or(MIN)
}

/// `scale` multiplied by `factor` (a pinch or a wheel turn), within the zoom's limits.
pub fn scaled(scale: f32, factor: f32) -> f32 {
    (scale * factor).clamp(MIN, MAX)
}

/// The zoom as the status bar writes it: "125%".
pub fn percent(scale: f32) -> String {
    format!("{}%", (scale * 100.).round())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zooming_goes_through_the_steps_and_stops_at_the_ends() {
        assert_eq!(step_in(1.), 1.25);
        assert_eq!(step_in(1.1), 1.25);
        assert_eq!(step_in(3.), 3.);
        assert_eq!(step_out(1.), 0.75);
        assert_eq!(step_out(0.8), 0.75);
        assert_eq!(step_out(0.25), 0.25);
    }

    #[test]
    fn fitting_leaves_room_on_both_sides() {
        let page_width = 595.;
        let desk_width = 595. * PIXELS_PER_POINT + 2. * SIDE_ROOM;
        assert!((fit_width(desk_width, page_width) - 1.).abs() < SAME);
        assert_eq!(fit_width(10., page_width), MIN);
        assert_eq!(Zoom::Scale(1.5).scale(desk_width, page_width), 1.5);
    }

    #[test]
    fn a_pinch_stays_within_the_limits() {
        assert_eq!(scaled(2., 2.), MAX);
        assert_eq!(scaled(0.5, 0.1), MIN);
        assert_eq!(percent(1.25), "125%");
    }
}
