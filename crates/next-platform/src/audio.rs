//! Microphone capture, as a stream of PCM frames the recognizer consumes.

use std::sync::Arc;

use next_core::service::{NextError, NextResult};
use tokio::sync::mpsc::Receiver;

/// What the recognizer expects: 16-bit signed mono PCM. Vosk and whisper.cpp both want 16 kHz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormat {
    pub sample_rate: u32,
    pub channels: u16,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            sample_rate: 16_000,
            channels: 1,
        }
    }
}

/// A live capture. Dropping it stops the microphone, which is what makes the listener cancel-safe.
pub struct AudioStream {
    frames: Receiver<Vec<i16>>,
    format: AudioFormat,
    /// Kept only to be dropped with the stream: this is what releases the device.
    _handle: Box<dyn Send + Sync>,
}

impl AudioStream {
    /// Wraps a frame channel and whatever handle has to outlive it.
    pub fn new(frames: Receiver<Vec<i16>>, format: AudioFormat, handle: Box<dyn Send + Sync>) -> Self {
        Self {
            frames,
            format,
            _handle: handle,
        }
    }

    pub fn format(&self) -> AudioFormat {
        self.format
    }

    /// The next frame of samples, or `None` once the capture has stopped.
    pub async fn next_frame(&mut self) -> Option<Vec<i16>> {
        self.frames.recv().await
    }
}

/// Opens the microphone.
pub trait AudioCapture: Send + Sync {
    /// Starts capturing at `format`, or as close as the device allows (the actual format comes back in
    /// [`AudioStream::format`], and the recognizer resamples when it differs).
    fn start(&self, format: AudioFormat) -> NextResult<AudioStream>;

    /// True when this build can actually record.
    fn is_available(&self) -> bool {
        true
    }
}

/// No microphone: every build without the `audio` feature, and the tests.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoAudioCapture;

impl AudioCapture for NoAudioCapture {
    fn start(&self, _format: AudioFormat) -> NextResult<AudioStream> {
        Err(NextError::ServiceUnavailable(
            "Capture audio indisponible dans cette version de l'application.".into(),
        ))
    }

    fn is_available(&self) -> bool {
        false
    }
}

/// The capture this build offers.
pub fn default_capture() -> Arc<dyn AudioCapture> {
    #[cfg(feature = "audio")]
    {
        Arc::new(cpal_capture::CpalCapture)
    }
    #[cfg(not(feature = "audio"))]
    {
        Arc::new(NoAudioCapture)
    }
}

#[cfg(feature = "audio")]
mod cpal_capture {
    //! Microphone capture through `cpal`, which speaks AAudio/Oboe on Android and the usual APIs
    //! elsewhere. The web build never opens a capture of its own: the browser's recognizer opens one.

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{SampleFormat, StreamConfig};
    use next_core::service::{NextError, NextResult};
    use tokio::sync::mpsc;

    use super::{AudioCapture, AudioFormat, AudioStream};

    /// How many frames may queue up before the oldest are dropped: about two seconds of audio.
    const FRAME_QUEUE: usize = 64;

    pub struct CpalCapture;

    impl AudioCapture for CpalCapture {
        fn start(&self, wanted: AudioFormat) -> NextResult<AudioStream> {
            let host = cpal::default_host();
            let device = host
                .default_input_device()
                .ok_or_else(|| NextError::ServiceUnavailable("Aucun microphone disponible sur cet appareil.".into()))?;
            let supported = device
                .default_input_config()
                .map_err(|e| NextError::ServiceUnavailable(format!("Microphone inutilisable : {e}")))?;

            // Ask for the wanted rate when the device supports it, otherwise take its own and let the
            // recognizer resample.
            let config = StreamConfig {
                channels: 1.max(supported.channels().min(wanted.channels)),
                sample_rate: supported.sample_rate(),
                buffer_size: cpal::BufferSize::Default,
            };
            let format = AudioFormat {
                sample_rate: config.sample_rate.0,
                channels: config.channels,
            };
            let channels = config.channels as usize;

            let (tx, rx) = mpsc::channel::<Vec<i16>>(FRAME_QUEUE);
            let on_error = |e| log::warn!("microphone stream error: {e}");

            let stream = match supported.sample_format() {
                SampleFormat::I16 => device.build_input_stream(
                    &config,
                    move |data: &[i16], _| {
                        let _ = tx.try_send(downmix_i16(data, channels));
                    },
                    on_error,
                    None,
                ),
                SampleFormat::F32 => device.build_input_stream(
                    &config,
                    move |data: &[f32], _| {
                        let _ = tx.try_send(downmix_f32(data, channels));
                    },
                    on_error,
                    None,
                ),
                other => {
                    return Err(NextError::ServiceUnavailable(format!(
                        "Format audio non pris en charge par cet appareil ({other})."
                    )))
                }
            }
            .map_err(|e| NextError::ServiceUnavailable(format!("Impossible d'ouvrir le microphone : {e}")))?;

            stream
                .play()
                .map_err(|e| NextError::ServiceUnavailable(format!("Impossible de démarrer le microphone : {e}")))?;

            Ok(AudioStream::new(rx, format, Box::new(SendStream(stream))))
        }
    }

    /// Averages the channels into one, which is what the recognizer wants.
    fn downmix_i16(data: &[i16], channels: usize) -> Vec<i16> {
        if channels <= 1 {
            return data.to_vec();
        }
        data.chunks(channels)
            .map(|frame| (frame.iter().map(|s| *s as i32).sum::<i32>() / channels as i32) as i16)
            .collect()
    }

    fn downmix_f32(data: &[f32], channels: usize) -> Vec<i16> {
        data.chunks(channels.max(1))
            .map(|frame| {
                let mean = frame.iter().sum::<f32>() / frame.len() as f32;
                (mean.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
            })
            .collect()
    }

    /// `cpal::Stream` is not `Send` on every backend, yet it is only ever created and dropped here, on
    /// one thread, and never touched in between.
    struct SendStream(cpal::Stream);
    unsafe impl Send for SendStream {}
    unsafe impl Sync for SendStream {}
}
