//! Preparation playback on the default output or an explicitly selected separate device.

use std::path::Path;
use std::sync::mpsc;

use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::cpal::{DeviceId, StreamError};
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player};
use table_core::audio::open_audio;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::table) struct Output {
    pub id: DeviceId,
    pub name: String,
}

impl Output {
    pub(super) fn list(live_output: Option<&DeviceId>) -> Result<Vec<Self>, String> {
        let host = rodio::cpal::default_host();
        let default = host
            .default_output_device()
            .and_then(|device| device.id().ok())
            .ok_or_else(|| {
                crate::tr!("Общий выход не найден", "Shared output unavailable").to_owned()
            })?;
        let mut devices: Vec<_> = host
            .output_devices()
            .map_err(|error| error.to_string())?
            .filter_map(|device| {
                let id = device.id().ok()?;
                let name = device.description().ok()?.name().to_owned();
                (id != default && live_output != Some(&id)).then_some(Self { id, name })
            })
            .collect();
        devices.sort_by(|a, b| a.name.cmp(&b.name));
        devices.dedup_by(|a, b| a.id == b.id);
        Ok(devices)
    }
}

#[derive(Default)]
pub(in crate::table) struct Preview {
    active: Option<PreviewVoice>,
    errors: Option<mpsc::Receiver<StreamError>>,
}

struct PreviewVoice {
    player: Player,
    _sink: MixerDeviceSink,
    private: Option<DeviceId>,
    gain: f32,
}

impl Preview {
    pub(in crate::table) fn stop(&mut self) {
        self.active = None;
        self.errors = None;
    }

    pub(super) fn play(
        &mut self,
        output: Option<&Output>,
        path: &Path,
        volume: u8,
        live_output: Option<&DeviceId>,
        silent: bool,
    ) -> Result<(), String> {
        self.stop();
        let host = rodio::cpal::default_host();
        let default = host.default_output_device().ok_or_else(|| {
            crate::tr!("Общий выход не найден", "Shared output unavailable").to_owned()
        })?;
        let device = if let Some(output) = output {
            if default.id().map_err(|error| error.to_string())? == output.id
                || live_output == Some(&output.id)
            {
                return Err(crate::tr!(
                    "Выбранный выход стал общим. Выберите другой выход",
                    "The selected output is now shared. Choose a different output"
                )
                .to_owned());
            }
            host.device_by_id(&output.id).ok_or_else(|| {
                crate::tr!(
                    "Приватный выход отключён",
                    "The private output is disconnected"
                )
                .to_owned()
            })?
        } else {
            default
        };
        let decoder = open_audio(path).map_err(|error| error.to_string())?;
        let (report_error, errors) = mpsc::channel();
        let sink = DeviceSinkBuilder::from_device(device)
            .map_err(|error| error.to_string())?
            .with_error_callback(move |error| {
                if error != StreamError::BufferUnderrun {
                    let _ = report_error.send(error);
                }
            })
            .open_stream()
            .map_err(|error| error.to_string())?;
        let player = Player::connect_new(sink.mixer());
        let gain = f32::from(volume) / 100.0;
        player.set_volume(if silent && output.is_none() {
            0.0
        } else {
            gain
        });
        player.append(decoder);
        self.errors = Some(errors);
        self.active = Some(PreviewVoice {
            player,
            _sink: sink,
            private: output.map(|output| output.id.clone()),
            gain,
        });
        Ok(())
    }

    pub(super) fn set_silence(&self, silent: bool) {
        if let Some(voice) = &self.active
            && voice.private.is_none()
        {
            voice
                .player
                .set_volume(if silent { 0.0 } else { voice.gain });
        }
    }

    pub(super) fn stop_if_private_on(&mut self, output: &DeviceId) {
        if self
            .active
            .as_ref()
            .and_then(|voice| voice.private.as_ref())
            == Some(output)
        {
            self.stop();
        }
    }

    pub(in crate::table) fn maintain(&mut self) -> Option<StreamError> {
        if let Some(error) = self
            .errors
            .as_ref()
            .and_then(|errors| errors.try_recv().ok())
        {
            self.stop();
            return Some(error);
        }
        if self
            .active
            .as_ref()
            .is_some_and(|voice| voice.player.empty())
        {
            self.stop();
        }
        None
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn disconnected_preview_device_reports_failure_once_and_can_restart() {
        use rodio::cpal::StreamError;
        let (send, receive) = std::sync::mpsc::channel();
        let mut preview = Preview {
            errors: Some(receive),
            ..Default::default()
        };
        send.send(StreamError::DeviceNotAvailable).unwrap();
        assert_eq!(preview.maintain(), Some(StreamError::DeviceNotAvailable));
        assert!(preview.errors.is_none());
        assert_eq!(preview.maintain(), None);
    }
}
