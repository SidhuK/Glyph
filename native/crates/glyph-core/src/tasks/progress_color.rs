const COLOR_STOPS: [(f32, [f32; 3]); 6] = [
    (0.0, [251.0, 75.0, 75.0]),
    (0.25, [255.0, 168.0, 121.0]),
    (0.5, [255.0, 193.0, 99.0]),
    (0.75, [254.0, 255.0, 92.0]),
    (0.9, [74.0, 222.0, 128.0]),
    (1.0, [59.0, 130.0, 246.0]),
];

pub fn progress_color(ratio: f32) -> [u8; 3] {
    let end = COLOR_STOPS
        .iter()
        .position(|(stop, _)| ratio <= *stop)
        .unwrap_or(COLOR_STOPS.len() - 1);
    let (from_stop, from) = COLOR_STOPS[end.saturating_sub(1)];
    let (to_stop, to) = COLOR_STOPS[end];
    let span = to_stop - from_stop;
    let local = if span > 0.0 {
        ((ratio - from_stop) / span).clamp(0.0, 1.0)
    } else {
        1.0
    };
    std::array::from_fn(|channel| {
        (from[channel] + (to[channel] - from[channel]) * local).round() as u8
    })
}

#[cfg(test)]
mod tests {
    use super::progress_color;

    #[test]
    fn blends_between_stops() {
        assert_eq!(progress_color(-1.0), [251, 75, 75]);
        assert_eq!(progress_color(0.5), [255, 193, 99]);
        assert_eq!(progress_color(0.375), [255, 181, 110]);
        assert_eq!(progress_color(2.0), [59, 130, 246]);
    }
}
