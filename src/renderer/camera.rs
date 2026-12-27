use glam::Vec2;

/// Maps world space onto the screen.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    /// World position shown at the middle of the screen.
    pub center: Vec2,
    /// Screen pixels per world unit, before the display scale factor.
    pub zoom: f32,
}

impl Camera {
    /// A camera where world coordinates equal screen coordinates, with the
    /// origin at the top left. Useful for backgrounds and UI.
    pub fn screen(size: Vec2) -> Self {
        Self {
            center: size / 2.0,
            zoom: 1.0,
        }
    }

    /// Converts a screen position to a world position.
    pub fn screen_to_world(&self, screen: Vec2, size: Vec2) -> Vec2 {
        self.center + (screen - size / 2.0) / self.zoom
    }

    /// Converts a world position to clip space for a screen of `size`.
    pub(super) fn world_to_clip(self, world: Vec2, size: Vec2) -> Vec2 {
        (world - self.center) * self.zoom * 2.0 / size * Vec2::new(1.0, -1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_camera_maps_corners_to_clip_corners() {
        let size = Vec2::new(800.0, 600.0);
        let camera = Camera::screen(size);
        assert_eq!(camera.world_to_clip(Vec2::ZERO, size), Vec2::new(-1.0, 1.0));
        assert_eq!(camera.world_to_clip(size, size), Vec2::new(1.0, -1.0));
    }

    #[test]
    fn screen_to_world_accounts_for_pan_and_zoom() {
        let camera = Camera {
            center: Vec2::new(10.0, 20.0),
            zoom: 2.0,
        };
        let size = Vec2::new(800.0, 600.0);
        assert_eq!(camera.screen_to_world(size / 2.0, size), camera.center);
        assert_eq!(camera.screen_to_world(size, size), Vec2::new(210.0, 170.0));
    }
}
