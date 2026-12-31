//! Draws into a window.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use kroma_core::text::TextEngine;

use crate::Scene;
use crate::gpu::{self, Display, Gpu, RenderError};
use crate::renderer::{Canvas, Renderer};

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

/// The window to draw into.
pub struct Target<W> {
    /// The window itself.
    pub window: W,
    /// The connection to the window system, which OpenGL on Linux needs.
    pub display: Display,
    /// How large the window is, in physical pixels.
    pub size: (u32, u32),
    /// Whether what is behind the window shows where nothing is drawn, as far as that works.
    pub see_through: bool,
}

/// A connection to the GPU, and everything on it that windows can use together.
struct Connection {
    instance: wgpu::Instance,
    see_through: bool,
    format: wgpu::TextureFormat,
    renderer: RefCell<Renderer>,
}

/// Draws scenes into one window.
pub struct WindowRenderer {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    canvas: Canvas,
    connection: Rc<Connection>,
    /// Complaints about shaders that were printed already.
    said: HashSet<String>,
}

impl Drop for WindowRenderer {
    fn drop(&mut self) {
        self.connection.renderer.borrow_mut().forget(&self.canvas);
    }
}

impl WindowRenderer {
    /**
        Connects a window to a GPU. If it can, it shares the connection of one of the `others`,
        which saves memory and time.
    */
    pub fn new<'a, W: Into<wgpu::SurfaceTarget<'static>> + Clone>(
        target: Target<W>,
        others: impl IntoIterator<Item = &'a Self>,
    ) -> Result<Self, RenderError> {
        let Target {
            window,
            display,
            size,
            see_through,
        } = target;
        for other in others {
            let fits = other.connection.see_through == see_through || !cfg!(target_os = "windows");
            if !fits || other.is_lost() {
                continue;
            }
            // If this doesn't work, a connection of its own may.
            let Ok(surface) = other.connection.instance.create_surface(window.clone()) else {
                continue;
            };
            let gpu = other.connection.renderer.borrow().gpu.clone();
            let config = configuration(&surface, &gpu, size, see_through)
                .ok()
                .filter(|config| config.format == other.connection.format);
            if let Some(config) = config {
                return Ok(Self::on(other.connection.clone(), surface, config));
            }
        }
        let instance = gpu::start(display, see_through);
        let connected = Self::connect(instance, window.clone(), size, see_through);
        if connected.is_err() && cfg!(target_os = "windows") && see_through {
            // A window with a black background is better than none.
            return Self::connect(gpu::start(None, false), window, size, see_through);
        }
        connected
    }

    fn connect(
        instance: wgpu::Instance,
        window: impl Into<wgpu::SurfaceTarget<'static>>,
        size: (u32, u32),
        see_through: bool,
    ) -> Result<Self, RenderError> {
        let surface = instance
            .create_surface(window)
            .map_err(|error| no_surface(&instance, &error))?;
        let gpu = Gpu::connect(&instance, Some(&surface))?;
        let config = configuration(&surface, &gpu, size, see_through)?;
        let connection = Connection {
            instance,
            see_through,
            format: config.format,
            renderer: RefCell::new(Renderer::new(gpu, config.format)),
        };
        Ok(Self::on(Rc::new(connection), surface, config))
    }

    fn on(
        connection: Rc<Connection>,
        surface: wgpu::Surface<'static>,
        config: wgpu::SurfaceConfiguration,
    ) -> Self {
        surface.configure(&connection.renderer.borrow().gpu.device, &config);
        Self {
            surface,
            config,
            canvas: Canvas::new(),
            connection,
            said: HashSet::new(),
        }
    }

    /// Tells the renderer the window's new size in physical pixels.
    pub fn resize(&mut self, width: u32, height: u32) {
        let device = &self.connection.renderer.borrow().gpu.device;
        let limit = device.limits().max_texture_dimension_2d;
        let (width, height) = (width.clamp(1, limit), height.clamp(1, limit));
        if (width, height) != (self.config.width, self.config.height) {
            (self.config.width, self.config.height) = (width, height);
            self.surface.configure(device, &self.config);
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
        let mut renderer = self.connection.renderer.borrow_mut();
        if renderer.gpu.is_lost() {
            return Shown::Lost;
        }
        let texture = match self.surface.get_current_texture() {
            Current::Success(texture) | Current::Suboptimal(texture) => texture,
            Current::Outdated | Current::Validation => {
                self.surface.configure(&renderer.gpu.device, &self.config);
                return Shown::TryAgain;
            }
            Current::Timeout => return Shown::TryAgain,
            Current::Occluded => return Shown::Hidden,
            Current::Lost => return Shown::Lost,
        };
        renderer.draw(scene, engine, &texture.texture, &mut self.canvas);
        for complaint in renderer.complaints() {
            if !self.said.contains(complaint) {
                eprintln!("kroma: {complaint}");
                self.said.insert(complaint.clone());
            }
        }
        before_showing();
        renderer.gpu.queue.present(texture);
        Shown::Yes
    }

    /// Throws the connection to the GPU away, as if the driver had crashed.
    pub fn lose(&self) {
        self.connection.renderer.borrow().gpu.lose();
    }

    /// Whether the driver is gone, for this window and all others on the same connection.
    fn is_lost(&self) -> bool {
        self.connection.renderer.borrow().gpu.is_lost()
    }

    /// Whether the system gets to know where nothing is drawn, so what is behind can show there.
    pub fn is_see_through(&self) -> bool {
        self.config.alpha_mode == wgpu::CompositeAlphaMode::PreMultiplied
    }

    /// The name of the graphics adapter in use, and how Kroma talks to it.
    pub fn adapter(&self) -> String {
        let info = self.connection.renderer.borrow().gpu.adapter.get_info();
        let shows = if self.is_see_through() {
            ", see-through"
        } else {
            ""
        };
        format!("{} ({}{shows})", info.name, info.backend)
    }
}

fn configuration(
    surface: &wgpu::Surface,
    gpu: &Gpu,
    (width, height): (u32, u32),
    see_through: bool,
) -> Result<wgpu::SurfaceConfiguration, RenderError> {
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
    // Kroma's colors are already dimmed by their opacity, which is what this one expects.
    let shows_behind = wgpu::CompositeAlphaMode::PreMultiplied;
    let alpha_mode = if see_through && abilities.alpha_modes.contains(&shows_behind) {
        shows_behind
    } else {
        wgpu::CompositeAlphaMode::Auto
    };
    Ok(wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        color_space: wgpu::SurfaceColorSpace::Auto,
        width: width.max(1),
        height: height.max(1),
        present_mode: wgpu::PresentMode::AutoVsync,
        // One frame ahead is the least there is, and the least delay after a click.
        desired_maximum_frame_latency: 1,
        alpha_mode,
        view_formats: Vec::new(),
    })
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
