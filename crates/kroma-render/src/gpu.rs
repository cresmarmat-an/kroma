//! Finds a GPU, and falls back to drawing on the processor when there is none.

use std::fmt;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

/// Why nothing can be drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum RenderError {
    /// The computer offers no way to draw, not even a slow one.
    NoAdapter(String),
    /// The graphics driver refused to start.
    NoDevice(String),
    /// The driver started, but broke down again and again.
    KeepsFailing,
    /// The window can't be drawn to.
    NoSurface(String),
    /// Reading a picture back from the GPU failed.
    NoReadback(String),
    /// A shader of the app has a mistake in it.
    BadShader(String),
}

/// What usually mends a driver that doesn't work.
const ADVICE: &str = "Installing or updating the graphics driver usually helps";

impl fmt::Display for RenderError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NoAdapter(cause) => {
                write!(formatter, "this computer can't draw. {ADVICE}. ({cause})")
            }
            Self::NoDevice(cause) => {
                write!(
                    formatter,
                    "the graphics driver didn't start. {ADVICE}. ({cause})"
                )
            }
            Self::KeepsFailing => {
                write!(
                    formatter,
                    "the graphics driver keeps breaking down. {ADVICE}"
                )
            }
            Self::NoSurface(cause) => {
                write!(
                    formatter,
                    "the window can't be drawn to. {ADVICE}. ({cause})"
                )
            }
            Self::NoReadback(cause) => write!(formatter, "the picture can't be read: {cause}"),
            Self::BadShader(cause) => formatter.write_str(cause),
        }
    }
}

impl std::error::Error for RenderError {}

/// The system's connection to the screen, if there is one.
pub(crate) type Display = Option<Box<dyn wgpu::wgt::WgpuHasDisplayHandle>>;

/**
    Starts the GPU library. On Windows, only Direct3D can let what is behind a window show, and
    only in a way that has to be chosen here.
*/
pub(crate) fn start(display: Display, see_through: bool) -> wgpu::Instance {
    let mut options = wgpu::InstanceDescriptor::new_without_display_handle();
    options.display = display;
    if cfg!(target_os = "windows") && see_through {
        options.backends = wgpu::Backends::DX12;
        options.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
    }
    if cfg!(target_abi = "sim") {
        /*
            The library tries out a rare feature when it starts, and an iPhone simulator ends the
            app for that. This flag leaves the feature alone, and Kroma never needs it.
        */
        options.flags |= wgpu::InstanceFlags::STRICT_WEBGPU_COMPLIANCE;
    }
    wgpu::Instance::new(options)
}

/// A working connection to a GPU. A clone is the same connection.
#[derive(Clone)]
pub(crate) struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    lost: Arc<AtomicBool>,
}

impl Gpu {
    /// Connects to the best adapter that can show `surface`, or to any if there is none.
    pub fn connect(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface>,
    ) -> Result<Self, RenderError> {
        let request = |force_fallback_adapter| {
            wait(instance.request_adapter(&wgpu::RequestAdapterOptions {
                // UI is light work. A laptop's saving GPU does it and leaves the battery alone.
                power_preference: wgpu::PowerPreference::LowPower,
                force_fallback_adapter,
                compatible_surface: surface,
                apply_limit_buckets: false,
            }))
        };
        let adapter = request(false)
            .or_else(|_| request(true))
            .map_err(|error| RenderError::NoAdapter(error.to_string()))?;
        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let (device, queue) = wait(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("kroma"),
            required_limits: limits,
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..wgpu::DeviceDescriptor::default()
        }))
        .map_err(|error| RenderError::NoDevice(error.to_string()))?;

        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        device.set_device_lost_callback(move |_, _| flag.store(true, Ordering::Release));
        let flag = lost.clone();
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            if let wgpu::Error::Validation { description, .. } = &error {
                // That is a mistake in Kroma, and no new start would mend it.
                if cfg!(debug_assertions) {
                    panic!("{description}");
                }
            } else {
                // The memory is full or the driver is in trouble. A new start may help.
                flag.store(true, Ordering::Release);
            }
            eprintln!("kroma: {error}");
        }));
        Ok(Self {
            adapter,
            device,
            queue,
            lost,
        })
    }

    /// Throws the connection away, to try out what happens then.
    pub fn lose(&self) {
        self.device.destroy();
        self.lost.store(true, Ordering::Release);
    }

    /// Whether the driver was updated, crashed or unplugged, so everything has to be made anew.
    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }
}

struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// Runs a future to its end on this thread.
pub(crate) fn wait<T>(future: impl Future<Output = T>) -> T {
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(result) => return result,
            Poll::Pending => thread::park(),
        }
    }
}
