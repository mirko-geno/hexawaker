use std::{io, time::Duration};

use image::RgbImage;
use v4l::{
    buffer::Type,
    device::Device,
    io::traits::CaptureStream,
    video::Capture,
    prelude::*
};

use crate::config::CameraConfig;

const BUFFERS: u32 = 4;
const TIMEOUT: Duration = Duration::from_secs(5);


/// Camera that opens on demand and reopens itself after a failure.
pub struct Camera {
    config: CameraConfig,
    stream: Option<MmapStream<'static>>,
    failing: bool,
}

impl Camera {
    pub fn new(config: CameraConfig) -> Self {
        Self { config, stream: None, failing: false }
    }

    /// Returns a current frame, or `None` if the camera is not working. After an error
    /// the device is closed and the next call tries to open it again.
    pub fn capture(&mut self) -> Option<RgbImage> {
        match self.try_capture() {
            Ok(image) => {
                if self.failing {
                    eprintln!("Camera working again");
                }
                self.failing = false;
                Some(image)
            }
            Err(error) => {
                if !self.failing {
                    eprintln!("Camera error, retrying: {error}");
                }
                self.failing = true;
                self.close();
                None
            }
        }
    }

    pub fn close(&mut self) {
        self.stream = None;
    }

    fn try_capture(&mut self) -> io::Result<RgbImage> {
        let stream = match &mut self.stream {
            Some(stream) => stream,
            None => self.stream.insert(open(&self.config)?),
        };

        // The buffers were filled right after the previous capture, so they are old by now
        for _ in 0..BUFFERS {
            stream.next()?;
        }

        let (buffer, metadata) = stream.next()?;
        let frame = &buffer[..metadata.bytesused as usize];
        debug_println!("Captured frame: {} bytes", frame.len());

        image::load_from_memory_with_format(frame, image::ImageFormat::Jpeg)
            .map(|image| image.to_rgb8())
            .map_err(io::Error::other)
    }
}


fn open(config: &CameraConfig) -> io::Result<MmapStream<'static>> {
    let device = Device::with_path(&config.device)?;

    let mjpg = v4l::FourCC::new(b"MJPG");
    let mut format = device.format()?;
    format.width = config.width;
    format.height = config.height;
    format.fourcc = mjpg;

    // The driver answers with what it actually chose
    let format = device.set_format(&format)?;
    if format.fourcc != mjpg {
        return Err(io::Error::other("the camera does not support MJPG"));
    }
    eprintln!("Camera opened at {}x{}", format.width, format.height);

    let mut stream = MmapStream::with_buffers(&device, Type::VideoCapture, BUFFERS)?;
    stream.set_timeout(TIMEOUT);
    Ok(stream)
}
