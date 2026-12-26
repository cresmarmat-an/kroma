//! Draws into a window.

use std::collections::HashSet;

use kroma_core::text::TextEngine;

use crate::Scene;
use crate::gpu::{self, Gpu, RenderError};
use crate::renderer::Renderer;

/// What became of a frame.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Shown {
    /// It is on its way to the screen.
    Yes,
    /// The window had just changed. Drawing again will work.
    TryAgain,
    /// Nobody can see the window, so there is no point in drawing.
    Hidden,
    /// The graphics driver is gone. Make a new renderer.
    Lost,
}

/// Draws scenes into one window.
pub struct WindowRenderer {
    renderer: Renderer,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// Complaints about shaders that were printed already.
    said: HashSet<String>,
}

impl WindowRenderer {
    /**
        Connects a window to a GPU. `display` is the connection to the window system, which OpenGL
        on Linux needs.
    */
    pub fn new(
        window: impl Into<wgpu::SurfaceTarget<'static>>,
        display: Option<Box<dyn wgpu::wgt::WgpuHasDisplayHandle>>,
        width: u32,
        height: u32,
    ) -> Result<Self, RenderError> {
        let instance = gpu::start(display);
        let surface = instance
            .create_surface(window)
            .map_err(|error| no_surface(&instance, &error))?;
        let gpu = Gpu::connect(&instance, Some(&surface))?;

        let abilities = surface.get_capabilities(&gpu.adapter);
        /*
            Colors are blended in sRGB values, so the window must take them as they are. A format
            that converts them again would wash everything out.
        */
        let format = abilities
            .formats
            .iter()
            .copied()
            .find(|format| PLAIN_FORMATS.contains(format))
            .or_else(|| {
                abilities
                    .formats
                    .first()
                    .map(|format| format.remove_srgb_suffix())
            })
            .ok_or_else(|| RenderError::NoSurface("it offers no color format".into()))?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            // One frame ahead is the least there is, and the least delay after a click.
            desired_maximum_frame_latency: 1,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: Vec::new(),
        };
        surface.configure(&gpu.device, &config);
        Ok(Self {
            renderer: Renderer::new(gpu, format),
            surface,
            config,
            said: HashSet::new(),
        })
    }

    /// Tells the renderer the window's new size in physical pixels.
    pub fn resize(&mut self, width: u32, height: u32) {
        let limit = self.renderer.gpu.device.limits().max_texture_dimension_2d;
        let (width, height) = (width.clamp(1, limit), height.clamp(1, limit));
        if (width, height) != (self.config.width, self.config.height) {
            (self.config.width, self.config.height) = (width, height);
            self.surface
                .configure(&self.renderer.gpu.device, &self.config);
        }
    }

    /// Draws a scene. `before_showing` runs right before the frame is handed to the screen.
    pub fn draw(
        &mut self,
        scene: Scene,
        engine: &mut dyn TextEngine,
        before_showing: impl FnOnce(),
    ) -> Shown {
        use wgpu::CurrentSurfaceTexture as Current;
        if self.renderer.gpu.is_lost() {
            return Shown::Lost;
        }
        let texture = match self.surface.get_current_texture() {
            Current::Success(texture) | Current::Suboptimal(texture) => texture,
            Current::Outdated | Current::Validation => {
                self.surface
                    .configure(&self.renderer.gpu.device, &self.config);
                return Shown::TryAgain;
            }
            Current::Timeout => return Shown::TryAgain,
            Current::Occluded => return Shown::Hidden,
            Current::Lost => return Shown::Lost,
        };
        self.renderer.draw(scene, engine, &texture.texture);
        for complaint in self.renderer.complaints() {
            if !self.said.contains(complaint) {
                eprintln!("kroma: {complaint}");
                self.said.insert(complaint.clone());
            }
        }
        before_showing();
        self.renderer.gpu.queue.present(texture);
        Shown::Yes
    }

    /// Throws the connection to the GPU away, as if the driver had crashed.
    pub fn lose(&self) {
        self.renderer.gpu.lose();
    }

    /// The name of the graphics adapter in use, and how Kroma talks to it.
    pub fn adapter(&self) -> String {
        let info = self.renderer.gpu.adapter.get_info();
        format!("{} ({})", info.name, info.backend)
    }
}

/// Without any driver the window is refused first, but that isn't what is wrong.
fn no_surface(instance: &wgpu::Instance, error: &wgpu::CreateSurfaceError) -> RenderError {
    let adapters = gpu::wait(instance.enumerate_adapters(wgpu::Backends::all()));
    if adapters.is_empty() {
        RenderError::NoAdapter("no driver answered".to_owned())
    } else {
        RenderError::NoSurface(error.to_string())
    }
}

const PLAIN_FORMATS: [wgpu::TextureFormat; 2] = [
    wgpu::TextureFormat::Bgra8Unorm,
    wgpu::TextureFormat::Rgba8Unorm,
];
