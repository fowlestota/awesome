use std::error::Error;
use std::sync::Arc;

use glam::Vec2;
use winit::window::Window;

use super::canvas::Color;
use super::painter::{Layer, Painter};

/// A [`Painter`] that presents to a window.
pub struct Renderer {
    window: Arc<Window>,
    instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    painter: Painter,
}

impl Renderer {
    pub fn new(window: Arc<Window>) -> Result<Self, Box<dyn Error>> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window.clone())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;

        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("the graphics adapter cannot draw to this window")?;
        // Prefer a non-sRGB format so colors blend as authored.
        let formats = surface.get_capabilities(&adapter).formats;
        if let Some(format) = formats.into_iter().find(|f| f.remove_srgb_suffix() == *f) {
            config.format = format;
        }
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);

        let painter = Painter::new(device, queue, config.format);
        Ok(Self {
            window,
            instance,
            surface,
            config,
            painter,
        })
    }

    /// For creating textures.
    pub fn painter(&mut self) -> &mut Painter {
        &mut self.painter
    }

    /// The window size in logical pixels.
    pub fn size(&self) -> Vec2 {
        let size = Vec2::new(self.config.width as f32, self.config.height as f32);
        size / self.window.scale_factor() as f32
    }

    /// Call when the window's physical size changes.
    pub fn resize(&mut self, width: u32, height: u32) {
        // A minimized window has no area, which a surface can't be.
        if width == 0 || height == 0 {
            return;
        }
        let max = self.painter.device.limits().max_texture_dimension_2d;
        self.config.width = width.min(max);
        self.config.height = height.min(max);
        self.surface.configure(&self.painter.device, &self.config);
    }

    /// Draws and presents one frame.
    ///
    /// Returns `false` if no frame could be drawn right now, for example
    /// because the window is hidden. Try again a little later.
    pub fn render(&mut self, clear: Color, layers: &[Layer]) -> Result<bool, Box<dyn Error>> {
        use wgpu::CurrentSurfaceTexture as Frame;

        let frame = match self.surface.get_current_texture() {
            Frame::Success(frame) | Frame::Suboptimal(frame) => frame,
            Frame::Timeout | Frame::Occluded => return Ok(false),
            Frame::Outdated => {
                self.surface.configure(&self.painter.device, &self.config);
                return Ok(false);
            }
            Frame::Lost => {
                self.surface = self.instance.create_surface(self.window.clone())?;
                self.surface.configure(&self.painter.device, &self.config);
                return Ok(false);
            }
            Frame::Validation => return Err("could not get the next frame".into()),
        };

        let view = frame.texture.create_view(&Default::default());
        let size = self.size();
        self.painter.paint(&view, size, clear, layers);
        self.window.pre_present_notify();
        self.painter.queue.present(frame);
        Ok(true)
    }
}
