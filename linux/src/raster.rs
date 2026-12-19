//! Draws what egui lays out, on the CPU: triangles with a color at each corner, tinted by a
//! texture (the font's, for the most part), into rows of pixels. The application window
//! shows them with no graphics driver in between, so it opens the same on a desktop, in a
//! virtual machine and over a remote session, and takes a fraction of the memory.
//!
//! A pixel belongs to a triangle when its center is inside. A center exactly on an edge
//! belongs to the triangle to the right of that edge, or below it, and to no other: two
//! triangles that share an edge never both draw a pixel, which would show as a seam wherever
//! the color is translucent.

use std::collections::HashMap;

use egui::epaint::{ClippedPrimitive, ImageDelta, Primitive, Vertex};
use egui::{Color32, ImageData, Rect, TextureId, TexturesDelta};

/// Pixels to draw on: `width` to a row, top row first, each `0x00RRGGBB`.
pub struct Canvas<'a> {
    pub width: usize,
    pub height: usize,
    pub pixels: &'a mut [u32],
}

/// The textures egui has handed over so far.
#[derive(Default)]
pub struct Textures {
    images: HashMap<TextureId, Texture>,
    /// Textures egui is done with, kept for the picture that was being drawn when it said so.
    freed: Vec<TextureId>,
}

struct Texture {
    width: usize,
    height: usize,
    texels: Vec<Color32>,
}

impl Textures {
    /// Takes the textures egui made or changed in one pass out of `delta`, before that pass
    /// is painted, and lets go of the ones it freed in the pass before.
    pub fn update(&mut self, delta: &mut TexturesDelta) {
        for id in self.freed.drain(..) {
            self.images.remove(&id);
        }
        for (id, changes) in delta.set.drain() {
            for change in &changes {
                self.set(id, change);
            }
        }
        self.freed.extend(delta.free.drain());
    }

    fn set(&mut self, id: TextureId, change: &ImageDelta) {
        let ImageData::Color(image) = &change.image;
        let [width, height] = image.resolution();
        let Some([left, top]) = change.pos else {
            self.images.insert(id, Texture { width, height, texels: image.pixels().to_vec() });
            return;
        };
        // A patch of a texture that's already here.
        let Some(texture) = self.images.get_mut(&id) else { return };
        if width == 0 {
            return;
        }
        for (row, patch) in image.pixels().chunks_exact(width).enumerate() {
            let start = (top + row) * texture.width + left;
            if let Some(texels) = texture.texels.get_mut(start..start + width) {
                texels.copy_from_slice(patch);
            }
        }
    }
}

/// One corner of a triangle, in pixels and texels.
#[derive(Clone, Copy)]
struct Corner {
    x: f32,
    y: f32,
    /// Red, green, blue and alpha, each 0–255, the color already multiplied by the alpha.
    color: [f32; 4],
    /// Where in the texture, in texels.
    texel: [f32; 2],
}

/// Which pixels may be drawn on: columns `left..right` of rows `top..bottom`.
struct Clip {
    left: usize,
    right: usize,
    top: usize,
    bottom: usize,
}

/// How a triangle's edge bounds a row of it.
enum Bound {
    /// The row is inside from here rightwards.
    From(f32),
    /// The row is inside up to here.
    Until(f32),
    /// The edge is level, so it bounds rows, not a row.
    Level,
}

/// The first pixel whose center is at or past `position`.
fn first_center_at_or_after(position: f32) -> f32 {
    (position - 0.5).ceil()
}

/// Paints `background` over the whole canvas, and the primitives on it in order.
/// `pixels_per_point` is the size of egui's point in pixels.
pub fn paint(canvas: &mut Canvas<'_>, background: Color32, primitives: &[ClippedPrimitive], textures: &Textures, pixels_per_point: f32) {
    canvas.pixels.fill(u32::from(background.r()) << 16 | u32::from(background.g()) << 8 | u32::from(background.b()));
    if canvas.width == 0 {
        return;
    }
    // A canvas with a ragged last row has that row left out.
    let height = canvas.height.min(canvas.pixels.len() / canvas.width);
    for ClippedPrimitive { clip_rect, primitive } in primitives {
        let Primitive::Mesh(mesh) = primitive else { continue };
        let Some(texture) = textures.images.get(&mesh.texture_id) else { continue };
        let clip = clip(clip_rect, pixels_per_point, canvas.width, height);
        if clip.left >= clip.right || clip.top >= clip.bottom {
            continue;
        }
        let corner = |index: &u32| {
            let Vertex { pos, uv, color } = mesh.vertices.get(*index as usize)?;
            Some(Corner {
                x: pos.x * pixels_per_point,
                y: pos.y * pixels_per_point,
                color: color.to_array().map(f32::from),
                texel: [uv.x * texture.width as f32, uv.y * texture.height as f32],
            })
        };
        for [first, second, third] in mesh.indices.as_chunks::<3>().0 {
            if let (Some(a), Some(b), Some(c)) = (corner(first), corner(second), corner(third)) {
                fill(canvas, &clip, texture, [a, b, c]);
            }
        }
    }
}

fn clip(rect: &Rect, pixels_per_point: f32, width: usize, height: usize) -> Clip {
    // A float turned into an integer stops at the integer's ends, and nothing at zero.
    let pixel = |point: f32, limit: usize| ((point * pixels_per_point).round().max(0.0) as usize).min(limit);
    Clip {
        left: pixel(rect.min.x, width),
        right: pixel(rect.max.x, width),
        top: pixel(rect.min.y, height),
        bottom: pixel(rect.max.y, height),
    }
}

/// How the edge from `p` to `q` bounds the row whose pixel centers are at height `y`, in a
/// triangle whose third corner is `other`.
fn bound(p: Corner, q: Corner, other: Corner, y: f32) -> Bound {
    if p.y == q.y {
        return Bound::Level;
    }
    // Worked out from the upper end whichever triangle asks, so that two triangles sharing
    // the edge get the very same number and split the row between them exactly there.
    let (upper, lower) = if (p.y, p.x) <= (q.y, q.x) { (p, q) } else { (q, p) };
    let slope = (lower.x - upper.x) / (lower.y - upper.y);
    let crossing = |height: f32| upper.x + (height - upper.y) * slope;
    if other.x > crossing(other.y) { Bound::From(crossing(y)) } else { Bound::Until(crossing(y)) }
}

fn fill(canvas: &mut Canvas<'_>, clip: &Clip, texture: &Texture, [a, b, c]: [Corner; 3]) {
    let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
    if area == 0.0 || !area.is_finite() {
        return;
    }
    // How fast a value given at the corners changes from one pixel to the next, across and
    // down.
    let slopes = |at_a: f32, at_b: f32, at_c: f32| {
        let across = ((at_b - at_a) * (c.y - a.y) - (at_c - at_a) * (b.y - a.y)) / area;
        let down = ((at_c - at_a) * (b.x - a.x) - (at_b - at_a) * (c.x - a.x)) / area;
        (across, down)
    };
    let color = [0, 1, 2, 3].map(|channel| (a.color[channel], slopes(a.color[channel], b.color[channel], c.color[channel])));
    let texel = [0, 1].map(|axis| (a.texel[axis], slopes(a.texel[axis], b.texel[axis], c.texel[axis])));
    // Most of what egui draws is one color all over: a fill, and a rounded one is many
    // triangles of it.
    let plain = a.color == b.color && b.color == c.color && a.texel == b.texel && b.texel == c.texel;
    // The texture's color at a point in it, blended from the four texels around the point:
    // a glyph is drawn texel for pixel, but the dot beside the status is one disc stretched
    // to size.
    let texel_at = |column: f32, row: f32| {
        let index = (row.max(0.0) as usize).min(texture.height.saturating_sub(1)) * texture.width
            + (column.max(0.0) as usize).min(texture.width.saturating_sub(1));
        texture.texels.get(index).copied().unwrap_or(Color32::WHITE).to_array().map(f32::from)
    };
    let sample = |[column, row]: [f32; 2]| {
        // Texel centers are at the halves.
        let (left, top) = ((column - 0.5).floor(), (row - 0.5).floor());
        let (across, down) = (column - 0.5 - left, row - 0.5 - top);
        let (upper_left, upper_right) = (texel_at(left, top), texel_at(left + 1.0, top));
        let (lower_left, lower_right) = (texel_at(left, top + 1.0), texel_at(left + 1.0, top + 1.0));
        [0, 1, 2, 3].map(|channel| {
            let upper = upper_left[channel] + (upper_right[channel] - upper_left[channel]) * across;
            let lower = lower_left[channel] + (lower_right[channel] - lower_left[channel]) * across;
            upper + (lower - upper) * down
        })
    };
    let tinted = |color: [f32; 4], texel: [f32; 4]| {
        [0, 1, 2, 3].map(|channel| (color[channel].clamp(0.0, 255.0) * texel[channel] / 255.0 + 0.5) as u32)
    };
    let plain_color = tinted(a.color, sample(a.texel));

    let (highest, lowest) = (a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y));
    let first_row = (first_center_at_or_after(highest).max(0.0) as usize).max(clip.top);
    let end_row = (first_center_at_or_after(lowest).max(0.0) as usize).min(clip.bottom);
    for row in first_row..end_row {
        let y = row as f32 + 0.5;
        let (mut from, mut until) = (f32::NEG_INFINITY, f32::INFINITY);
        for edge in [bound(a, b, c, y), bound(b, c, a, y), bound(c, a, b, y)] {
            match edge {
                Bound::From(x) => from = from.max(x),
                Bound::Until(x) => until = until.min(x),
                Bound::Level => {}
            }
        }
        let start = (first_center_at_or_after(from).max(0.0) as usize).max(clip.left);
        let end = (first_center_at_or_after(until).max(0.0) as usize).min(clip.right);
        let Some(pixels) = canvas.pixels.get_mut(row * canvas.width + start..row * canvas.width + end.max(start)) else { continue };

        if plain {
            match plain_color {
                [red, green, blue, 255] => pixels.fill(red << 16 | green << 8 | blue),
                [_, _, _, 0] => {}
                over => pixels.iter_mut().for_each(|pixel| *pixel = blend(*pixel, over)),
            }
            continue;
        }
        // The value at the center of the row's first pixel, and then a step for each pixel.
        let at_start = |(at_a, (across, down)): (f32, (f32, f32))| at_a + across * (start as f32 + 0.5 - a.x) + down * (y - a.y);
        let (mut color_here, mut texel_here) = (color.map(at_start), texel.map(at_start));
        for pixel in pixels {
            let over = tinted(color_here, sample(texel_here));
            if over[3] != 0 {
                *pixel = blend(*pixel, over);
            }
            for channel in 0..4 {
                color_here[channel] += color[channel].1.0;
            }
            for axis in 0..2 {
                texel_here[axis] += texel[axis].1.0;
            }
        }
    }
}

/// Lays a color over a pixel. The color's red, green and blue are already multiplied by its
/// alpha, as all of egui's are.
fn blend(under: u32, [red, green, blue, alpha]: [u32; 4]) -> u32 {
    let kept = 255 - alpha.min(255);
    let channel = |shift: u32, over: u32| (over + ((under >> shift & 0xFF) * kept + 127) / 255).min(255) << shift;
    channel(16, red) | channel(8, green) | channel(0, blue)
}
