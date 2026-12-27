use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::Vec2;

use super::font::{self, FontSize};

/// An RGBA color with straight alpha, in sRGB (as you'd pick it in an image
/// editor).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub [f32; 4]);

impl Color {
    pub const WHITE: Self = Self([1.0; 4]);

    /// An opaque color from a `0xRRGGBB` value.
    pub const fn hex(rgb: u32) -> Self {
        Self([
            ((rgb >> 16) & 0xff) as f32 / 255.0,
            ((rgb >> 8) & 0xff) as f32 / 255.0,
            (rgb & 0xff) as f32 / 255.0,
            1.0,
        ])
    }

    pub const fn alpha(self, a: f32) -> Self {
        let [r, g, b, _] = self.0;
        Self([r, g, b, a])
    }
}

/// Handle to a texture created by [`Painter::create_texture`].
///
/// [`Painter::create_texture`]: super::Painter::create_texture
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureId(pub(super) usize);

impl TextureId {
    /// Built-in 1x1 white texture, used to draw untextured shapes.
    pub(super) const WHITE: Self = Self(0);
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(super) struct Vertex {
    pub position: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
    /// 0 for a plain quad or triangle, 1 to cut out the inscribed ellipse.
    pub shape: u32,
}

/// A run of indices that share a texture and so can be drawn in one call.
#[derive(Debug)]
pub(super) struct Batch {
    pub texture: TextureId,
    pub indices: Range<u32>,
}

const QUAD: [u32; 6] = [0, 1, 2, 0, 2, 3];

/// A list of things to draw. Cheap to [`clear`](Canvas::clear) and refill
/// every frame.
#[derive(Debug, Default)]
pub struct Canvas {
    pub(super) vertices: Vec<Vertex>,
    pub(super) indices: Vec<u32>,
    pub(super) batches: Vec<Batch>,
}

impl Canvas {
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
        self.batches.clear();
    }

    /// An axis-aligned rectangle.
    pub fn rect(&mut self, top_left: Vec2, size: Vec2, color: Color) {
        self.gradient_rect(top_left, size, color, color);
    }

    /// A rectangle that fades from `top` to `bottom`.
    pub fn gradient_rect(&mut self, top_left: Vec2, size: Vec2, top: Color, bottom: Color) {
        let corners = quad_corners(top_left + size / 2.0, size, 0.0);
        self.quad(TextureId::WHITE, corners, [top, top, bottom, bottom], 0);
    }

    /// A texture stretched over a `size` rectangle, rotated clockwise by
    /// `rotation` radians about its center and multiplied by `tint`.
    pub fn sprite(
        &mut self,
        texture: TextureId,
        center: Vec2,
        size: Vec2,
        rotation: f32,
        tint: Color,
    ) {
        let corners = quad_corners(center, size, rotation);
        self.quad(texture, corners, [tint; 4], 0);
    }

    pub fn circle(&mut self, center: Vec2, radius: f32, color: Color) {
        self.ellipse(center, Vec2::splat(radius), color);
    }

    pub fn ellipse(&mut self, center: Vec2, radii: Vec2, color: Color) {
        let corners = quad_corners(center, radii * 2.0, 0.0);
        self.quad(TextureId::WHITE, corners, [color; 4], 1);
    }

    /// A line of text in the built-in font.
    pub fn text(&mut self, top_left: Vec2, text: &str, size: FontSize, color: Color) {
        for (x, y) in font::pixels(text, size) {
            self.rect(top_left + Vec2::new(x as f32, y as f32), Vec2::ONE, color);
        }
    }

    /// A straight line segment. Draws nothing if `from == to`.
    pub fn line(&mut self, from: Vec2, to: Vec2, width: f32, color: Color) {
        let side = (to - from).normalize_or_zero().perp() * width / 2.0;
        let corners = [from - side, to - side, to + side, from + side];
        self.quad(TextureId::WHITE, corners, [color; 4], 0);
    }

    pub fn triangle(&mut self, points: [Vec2; 3], color: Color) {
        let vertices = points.map(|p| vertex(p, Vec2::ZERO, color, 0));
        self.push(TextureId::WHITE, &vertices, &[0, 1, 2]);
    }

    /// Corners go top left, top right, bottom right, bottom left.
    fn quad(&mut self, texture: TextureId, corners: [Vec2; 4], colors: [Color; 4], shape: u32) {
        const UVS: [Vec2; 4] = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
        let vertices: [Vertex; 4] =
            std::array::from_fn(|i| vertex(corners[i], UVS[i], colors[i], shape));
        self.push(texture, &vertices, &QUAD);
    }

    fn push(&mut self, texture: TextureId, vertices: &[Vertex], indices: &[u32]) {
        let base = self.vertices.len() as u32;
        let start = self.indices.len() as u32;
        self.vertices.extend_from_slice(vertices);
        self.indices.extend(indices.iter().map(|i| base + i));
        let end = self.indices.len() as u32;

        match self.batches.last_mut() {
            Some(batch) if batch.texture == texture => batch.indices.end = end,
            _ => self.batches.push(Batch {
                texture,
                indices: start..end,
            }),
        }
    }
}

fn vertex(position: Vec2, uv: Vec2, color: Color, shape: u32) -> Vertex {
    Vertex {
        position: position.into(),
        uv: uv.into(),
        color: color.0,
        shape,
    }
}

fn quad_corners(center: Vec2, size: Vec2, rotation: f32) -> [Vec2; 4] {
    let half = size / 2.0;
    let turn = Vec2::from_angle(rotation);
    [
        Vec2::new(-half.x, -half.y),
        Vec2::new(half.x, -half.y),
        Vec2::new(half.x, half.y),
        Vec2::new(-half.x, half.y),
    ]
    .map(|corner| center + turn.rotate(corner))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbors_sharing_a_texture_are_batched_in_order() {
        let mut canvas = Canvas::default();
        let sprite = TextureId(1);
        canvas.rect(Vec2::ZERO, Vec2::ONE, Color::WHITE);
        canvas.circle(Vec2::ZERO, 1.0, Color::WHITE);
        canvas.sprite(sprite, Vec2::ZERO, Vec2::ONE, 0.0, Color::WHITE);
        canvas.triangle([Vec2::ZERO, Vec2::X, Vec2::Y], Color::WHITE);

        let batches: Vec<_> = canvas
            .batches
            .iter()
            .map(|b| (b.texture, b.indices.clone()))
            .collect();
        assert_eq!(
            batches,
            [
                (TextureId::WHITE, 0..12),
                (sprite, 12..18),
                (TextureId::WHITE, 18..21),
            ]
        );
        assert_eq!(canvas.indices[18..], [12, 13, 14]);
    }
}
