//! The tray icon, drawn here so nothing has to be installed for it: a light bar seen end on,
//! filled when the bar is lit and hollow when it's off or the monitor isn't connected.

/// One square image, `size` pixels a side: ARGB, 4 bytes a pixel, top row first.
pub struct Pixmap {
    pub size: usize,
    pub argb: Vec<u8>,
}

/// The icon at the sizes panels ask for.
pub fn pixmaps(lit: bool) -> Vec<Pixmap> {
    [16, 22, 24, 32, 48, 64].into_iter().map(|size| draw(size, lit)).collect()
}

/// How much of a pixel lies inside a shape whose edge is `distance` pixels away (negative
/// inside).
fn coverage(distance: f32) -> f32 {
    (0.5 - distance).clamp(0.0, 1.0)
}

fn draw(size: usize, lit: bool) -> Pixmap {
    let scale = size as f32;
    let center = scale / 2.0;
    // A capsule: every point within `radius` of a horizontal line `2 * half_length` long.
    let (half_length, radius) = (scale * 0.27, scale * 0.17);
    // A dark rim keeps the white shape visible on a light panel.
    let rim = (scale / 20.0).max(0.8);
    let wall = (scale / 11.0).max(1.4);

    let mut argb = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let (dx, dy) = ((x as f32 + 0.5 - center).abs(), (y as f32 + 0.5 - center).abs());
            let distance = (dx - half_length).max(0.0).hypot(dy) - radius;
            let body = coverage(distance);
            // The unlit bar is a ring: the same shape with its middle taken out, and a rim
            // on the inside edge too.
            let (hollow, inner_rim) = if lit { (0.0, 0.0) } else { (coverage(distance + wall), coverage(distance + wall + rim)) };
            let white = body - hollow;
            let dark = 0.6 * ((coverage(distance - rim) - body) + (hollow - inner_rim));
            let alpha = white + dark;
            let level = if alpha > 0.0 { white / alpha } else { 0.0 };
            let channel = (level * 255.0).round() as u8;
            argb.extend([(alpha.min(1.0) * 255.0).round() as u8, channel, channel, channel]);
        }
    }
    Pixmap { size, argb }
}
