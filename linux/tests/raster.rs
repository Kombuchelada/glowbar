//! The window's drawing, checked pixel by pixel: first on triangles made by hand, then on
//! what egui really asks for.
#![cfg(feature = "window")]

use egui::epaint::{ClippedPrimitive, ImageDelta, Mesh, Primitive};
use egui::{Color32, ColorImage, Context, RawInput, Rect, TextureId, TextureOptions, TexturesDelta, ViewportId, pos2, vec2};
use glowbar::menu::COLOR_PRESETS;
use glowbar::protocol::{Effect, LightingSettings};
use glowbar::raster::{self, Canvas, Textures};
use glowbar::window::{self, Panel};

const BLACK: u32 = 0x000000;
const WHITE: u32 = 0xFFFFFF;

fn texture(id: u64, size: [usize; 2], texels: Vec<Color32>) -> (TextureId, ImageDelta) {
    (TextureId::Managed(id), ImageDelta::full(ColorImage::new(size, texels), TextureOptions::LINEAR))
}

fn textures(changes: impl IntoIterator<Item = (TextureId, ImageDelta)>) -> Textures {
    let mut textures = Textures::default();
    let mut delta = TexturesDelta::default();
    for (id, change) in changes {
        delta.push(id, change);
    }
    textures.update(&mut delta);
    textures
}

/// The texture every mesh without a picture points at: one white texel.
fn plain() -> Textures {
    textures([texture(0, [1, 1], vec![Color32::WHITE])])
}

/// Paints meshes on a black canvas and returns its rows.
fn painted(width: usize, height: usize, scale: f32, clip: Rect, meshes: Vec<Mesh>, textures: &Textures) -> Vec<Vec<u32>> {
    let primitives: Vec<_> =
        meshes.into_iter().map(|mesh| ClippedPrimitive { clip_rect: clip, primitive: Primitive::Mesh(mesh) }).collect();
    let mut pixels = vec![0x123456; width * height];
    raster::paint(&mut Canvas { width, height, pixels: &mut pixels }, Color32::BLACK, &primitives, textures, scale);
    pixels.chunks(width).map(<[u32]>::to_vec).collect()
}

fn rectangle(rect: Rect, color: Color32) -> Mesh {
    let mut mesh = Mesh::default();
    mesh.add_colored_rect(rect, color);
    mesh
}

const EVERYWHERE: Rect = Rect::EVERYTHING;

#[test]
fn a_pixel_is_painted_when_its_center_is_inside_the_shape_and_the_clip() {
    // Centers are at the halves: the left and top edges pass through the centers of column
    // 1 and row 1, which are in, and the right and bottom edges through those of column 4
    // and row 3, which are out.
    let shape = Rect::from_min_max(pos2(1.5, 1.5), pos2(4.5, 3.5));
    let rows = painted(6, 5, 1.0, EVERYWHERE, vec![rectangle(shape, Color32::WHITE)], &plain());
    let row = |pixels: [u8; 6]| pixels.map(|on| if on == 1 { WHITE } else { BLACK }).to_vec();
    assert_eq!(
        rows,
        [row([0, 0, 0, 0, 0, 0]), row([0, 1, 1, 1, 0, 0]), row([0, 1, 1, 1, 0, 0]), row([0, 0, 0, 0, 0, 0]), row([0, 0, 0, 0, 0, 0])]
    );

    // The clip takes the first column of it and the last row away.
    let clip = Rect::from_min_max(pos2(2.0, 0.0), pos2(6.0, 2.0));
    let rows = painted(6, 5, 1.0, clip, vec![rectangle(shape, Color32::WHITE)], &plain());
    assert_eq!(
        rows,
        [row([0, 0, 0, 0, 0, 0]), row([0, 0, 1, 1, 0, 0]), row([0, 0, 0, 0, 0, 0]), row([0, 0, 0, 0, 0, 0]), row([0, 0, 0, 0, 0, 0])]
    );

    // Shapes and clips are in points: on a display with two pixels to the point, each
    // covers twice as many pixels each way. A shape off the canvas's edge is cut there.
    let rows =
        painted(6, 5, 2.0, EVERYWHERE, vec![rectangle(Rect::from_min_max(pos2(1.0, 0.5), pos2(9.0, 2.0)), Color32::WHITE)], &plain());
    assert_eq!(
        rows,
        [row([0, 0, 0, 0, 0, 0]), row([0, 0, 1, 1, 1, 1]), row([0, 0, 1, 1, 1, 1]), row([0, 0, 1, 1, 1, 1]), row([0, 0, 0, 0, 0, 0])]
    );
}

#[test]
fn triangles_that_share_an_edge_paint_no_pixel_twice_and_miss_none() {
    // Half-covering white over black comes to mid grey once, and lighter if laid on twice.
    let veil = Color32::from_rgba_premultiplied(128, 128, 128, 128);
    const ONCE: u32 = 0x808080;

    // A square is two triangles, joined along a diagonal that runs through pixel centers.
    let rows = painted(8, 8, 1.0, EVERYWHERE, vec![rectangle(Rect::from_min_max(pos2(1.0, 1.0), pos2(7.0, 7.0)), veil)], &plain());
    for (y, row) in rows.iter().enumerate() {
        for (x, &pixel) in row.iter().enumerate() {
            let inside = (1..7).contains(&x) && (1..7).contains(&y);
            assert_eq!(pixel, if inside { ONCE } else { BLACK }, "pixel {x},{y}");
        }
    }

    // A fan, as a rounded shape is made of: every triangle shares the corner in the middle,
    // which is the center of a pixel, and an edge with each neighbor.
    let rim = [(0.0, 0.0), (5.0, 0.0), (9.0, 0.0), (9.0, 4.5), (9.0, 9.0), (4.5, 9.0), (0.0, 9.0), (0.0, 3.0)];
    let mut fan = Mesh::default();
    fan.colored_vertex(pos2(4.5, 4.5), veil);
    for (x, y) in rim {
        fan.colored_vertex(pos2(x, y), veil);
    }
    for corner in 0..rim.len() as u32 {
        fan.add_triangle(0, 1 + corner, 1 + (corner + 1) % rim.len() as u32);
    }
    let rows = painted(9, 9, 1.0, EVERYWHERE, vec![fan], &plain());
    assert!(rows.iter().flatten().all(|&pixel| pixel == ONCE), "{rows:06X?}");
}

#[test]
fn an_edge_at_any_slant_splits_each_row_between_its_two_triangles() {
    let veil = Color32::from_rgba_premultiplied(128, 128, 128, 128);
    // Edges that run through pixel centers at slants no binary fraction hits exactly: the
    // two triangles work the crossing out from opposite ends and still have to agree on it.
    // The last three are ones where working it out from the edge's other end comes to a
    // different pixel.
    for (across, down) in [(3.0, 9.0), (9.0, 3.0), (-5.0, 15.0), (11.0, 33.0), (-26.0, 22.0), (-28.0, 26.0), (-32.0, 28.0)] {
        for start in [0.5, 1.5, 2.5, 6.5] {
            let (top, bottom) = (pos2(20.0 + start, 0.5), pos2(20.0 + start + across, 0.5 + down));
            let mut pair = Mesh::default();
            // One triangle off to the lower left of the edge, the other to the upper right.
            for corner in [top, bottom, pos2(0.0, 30.0), pos2(48.0, -30.0)] {
                pair.colored_vertex(corner, veil);
            }
            pair.add_triangle(0, 1, 2);
            pair.add_triangle(1, 0, 3);
            let rows = painted(48, 34, 1.0, EVERYWHERE, vec![pair], &plain());
            for (y, row) in rows.iter().enumerate() {
                assert!(
                    row.iter().all(|&pixel| pixel == BLACK || pixel == 0x808080),
                    "a pixel painted twice in row {y} of slant {across}/{down} from {start}: {row:06X?}"
                );
                // Beside the edge the triangles meet, so what's painted of the row is one run.
                // The first row is only the point they both start from.
                if (1.0..down).contains(&(y as f32)) {
                    let painted: Vec<usize> = (0..row.len()).filter(|&x| row[x] != BLACK).collect();
                    let gaps = painted.windows(2).filter(|pair| pair[1] != pair[0] + 1).count();
                    assert!(
                        !painted.is_empty() && gaps == 0,
                        "a pixel missed in row {y} of slant {across}/{down} from {start}: {row:06X?}"
                    );
                }
            }
        }
    }
}

#[test]
fn colors_shade_between_corners_and_let_what_is_under_them_show() {
    // Dark at the left corners and light at the right ones, as the edge of every rounded
    // shape fades out: each pixel across is lighter than the last.
    let mut fade = Mesh::default();
    for (x, y, color) in [(0.0, 0.0, Color32::BLACK), (8.0, 0.0, Color32::WHITE), (0.0, 2.0, Color32::BLACK), (8.0, 2.0, Color32::WHITE)] {
        fade.colored_vertex(pos2(x, y), color);
    }
    fade.add_triangle(0, 1, 2);
    fade.add_triangle(2, 1, 3);
    let rows = painted(8, 2, 1.0, EVERYWHERE, vec![fade], &plain());
    for row in &rows {
        assert!(row.windows(2).all(|pair| pair[0] < pair[1]) && row[0] < 0x202020 && row[7] > 0xE0E0E0, "{row:06X?}");
    }

    // Half-covering black over white leaves half the white.
    let under = rectangle(Rect::from_min_max(pos2(0.0, 0.0), pos2(2.0, 1.0)), Color32::WHITE);
    let over = rectangle(Rect::from_min_max(pos2(1.0, 0.0), pos2(3.0, 1.0)), Color32::from_rgba_premultiplied(0, 0, 0, 128));
    assert_eq!(painted(3, 1, 1.0, EVERYWHERE, vec![under, over], &plain()), [[WHITE, 0x7F7F7F, BLACK]]);
}

#[test]
fn a_texture_tints_what_is_drawn_with_it() {
    let clear = Color32::TRANSPARENT;
    let half = Color32::from_rgba_premultiplied(128, 128, 128, 128);
    // Drawn texel for pixel, as text is: each pixel is its texel, in the color asked for.
    let glyph = textures([texture(7, [3, 1], vec![Color32::WHITE, half, clear])]);
    let orange = Color32::from_rgb(255, 66, 0);
    let mut mesh = Mesh::with_texture(TextureId::Managed(7));
    mesh.add_rect_with_uv(Rect::from_min_max(pos2(1.0, 0.0), pos2(4.0, 1.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), orange);
    assert_eq!(painted(5, 1, 1.0, EVERYWHERE, vec![mesh], &glyph), [[BLACK, 0xFF4200, 0x802100, BLACK, BLACK]]);

    // Stretched, as the dot beside the status is: the pixels between two texels shade from
    // one to the other.
    let disc = textures([texture(7, [2, 1], vec![Color32::BLACK, Color32::WHITE])]);
    let mut mesh = Mesh::with_texture(TextureId::Managed(7));
    mesh.add_rect_with_uv(
        Rect::from_min_max(pos2(0.0, 0.0), pos2(8.0, 1.0)),
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    let row = &painted(8, 1, 1.0, EVERYWHERE, vec![mesh], &disc)[0];
    assert_eq!((row[0], row[7]), (BLACK, WHITE));
    assert!(row.windows(2).all(|pair| pair[0] <= pair[1]) && row[3] > BLACK && row[4] < WHITE, "{row:06X?}");
}

#[test]
fn a_texture_can_be_patched_and_outlives_the_pass_that_frees_it() {
    let id = TextureId::Managed(7);
    let whole = |textures: &Textures| {
        let mut mesh = Mesh::with_texture(id);
        mesh.add_rect_with_uv(
            Rect::from_min_max(pos2(0.0, 0.0), pos2(2.0, 2.0)),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        painted(2, 2, 1.0, EVERYWHERE, vec![mesh], textures)
    };
    let mut textures = textures([texture(7, [2, 2], vec![Color32::BLACK; 4])]);
    assert_eq!(whole(&textures), [[BLACK, BLACK], [BLACK, BLACK]]);

    // The font's texture grows a glyph at a time: a patch changes its own texels only.
    let mut delta = TexturesDelta::default();
    delta.push(id, ImageDelta::partial([1, 1], ColorImage::new([1, 1], vec![Color32::WHITE]), TextureOptions::LINEAR));
    textures.update(&mut delta);
    assert!(delta.is_empty(), "what was applied is taken out");
    assert_eq!(whole(&textures), [[BLACK, BLACK], [BLACK, WHITE]]);

    // The pass that frees a texture may still draw with it. The next one can't.
    delta.free(id);
    textures.update(&mut delta);
    assert_eq!(whole(&textures), [[BLACK, BLACK], [BLACK, WHITE]]);
    textures.update(&mut delta);
    assert_eq!(whole(&textures), [[BLACK, BLACK], [BLACK, BLACK]], "nothing is drawn with a texture that's gone");
}

/// Lays out and paints a whole pass of egui's, as the window does.
fn drawn(size: egui::Vec2, scale: f32, mut ui: impl FnMut(&mut egui::Ui)) -> Vec<Vec<u32>> {
    let context = Context::default();
    let mut textures = Textures::default();
    let (width, height) = ((size.x * scale) as usize, (size.y * scale) as usize);
    let mut pixels = vec![0; width * height];
    // Twice, as a window is drawn more than once: the second pass patches the font texture.
    for _ in 0..2 {
        let mut input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)), ..Default::default() };
        input.viewports.entry(ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
        let mut output = context.run_ui(input, &mut ui);
        textures.update(&mut output.textures_delta);
        let primitives = context.tessellate(output.shapes, output.pixels_per_point);
        raster::paint(&mut Canvas { width, height, pixels: &mut pixels }, Color32::BLACK, &primitives, &textures, output.pixels_per_point);
    }
    pixels.chunks(width).map(<[u32]>::to_vec).collect()
}

#[test]
fn text_is_drawn_where_egui_puts_it() {
    let mut label = Rect::NOTHING;
    let rows = drawn(vec2(120.0, 40.0), 1.0, |ui| {
        label = ui
            .put(
                Rect::from_min_size(pos2(10.0, 10.0), vec2(100.0, 20.0)),
                egui::Label::new(egui::RichText::new("Glowbar").color(Color32::WHITE)),
            )
            .rect;
    });
    let brightness = |pixel: u32| pixel & 0xFF;
    let (mut lit_inside, mut lit_outside) = (0, 0);
    for (y, row) in rows.iter().enumerate() {
        for (x, &pixel) in row.iter().enumerate() {
            if brightness(pixel) > 128 {
                *if label.contains(pos2(x as f32 + 0.5, y as f32 + 0.5)) { &mut lit_inside } else { &mut lit_outside } += 1;
            }
        }
    }
    // Seven letters' worth of strokes, and nothing but the letters.
    assert!((40..600).contains(&lit_inside), "{lit_inside} bright pixels in the label");
    assert_eq!(lit_outside, 0);
}

#[test]
fn the_panel_shows_each_named_color_as_a_disc_of_its_own() {
    let size = window::size();
    let settings = LightingSettings::new(Effect::StaticColor);
    for scale in [1.0, 2.0] {
        let mut panel = Panel::new(settings);
        let rows = drawn(size, scale, |ui| {
            panel.ui(ui);
        });
        // A color's disc is 22 points across, less the hairline around its rim.
        let disc = (std::f32::consts::PI * 10.0 * 10.0 * scale * scale) as usize;
        for (name, color) in COLOR_PRESETS {
            let fill = u32::from(color.red) << 16 | u32::from(color.green) << 8 | u32::from(color.blue);
            let filled = rows.iter().flatten().filter(|&&pixel| pixel == fill).count();
            // A color is also wherever the strip of hues passes through it, and red is the
            // strip's round end.
            let most = disc * 2;
            // White is also what's drawn on the chosen effect's tile, and the chosen color
            // shows again in the square beside the hex field and on the strip's handle.
            let most = if name == "White" || color == settings.color { most * 2 } else { most };
            assert!((disc * 3 / 4..=most).contains(&filled), "{filled} pixels of {name} at scale {scale}, for a disc of {disc}");
        }
    }
}
