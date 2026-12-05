use crate::CommandHost;
use std::path::PathBuf;

const NOTIFICATION_SOUND_FILE: &str = "Facets notification.wav";

pub fn notification_sound() -> Option<&'static str> {
    notification_sound_path()
        .is_some_and(|path| path.exists())
        .then_some(NOTIFICATION_SOUND_FILE)
}

fn notification_sound_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| {
        PathBuf::from(home)
            .join("Library/Sounds")
            .join(NOTIFICATION_SOUND_FILE)
    })
}

pub fn facets_notification_sound_save(
    _host: &impl CommandHost,
    request: facets_ipc::NotificationSoundSaveRequestDto,
) -> facets_ipc::NotificationSoundDto {
    if let Some(path) = notification_sound_path() {
        let written = match (request.samples, path.parent()) {
            (Some(samples), Some(folder)) => std::fs::create_dir_all(folder)
                .and_then(|()| std::fs::write(&path, wav(&samples, request.sample_rate))),
            _ => std::fs::remove_file(&path),
        };
        drop(written);
    }
    facets_ipc::NotificationSoundDto {
        file_name: notification_sound().map(str::to_string),
    }
}

fn wav(samples: &[f32], rate: u32) -> Vec<u8> {
    let data = u32::try_from(samples.len() * 2).unwrap_or(u32::MAX);
    let header: [&[u8]; 13] = [
        b"RIFF",
        &(36 + data).to_le_bytes(),
        b"WAVE",
        b"fmt ",
        &16_u32.to_le_bytes(),
        &1_u16.to_le_bytes(),
        &1_u16.to_le_bytes(),
        &rate.to_le_bytes(),
        &(rate * 2).to_le_bytes(),
        &2_u16.to_le_bytes(),
        &16_u16.to_le_bytes(),
        b"data",
        &data.to_le_bytes(),
    ];
    header
        .concat()
        .into_iter()
        .chain(samples.iter().flat_map(|sample| {
            ((sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16).to_le_bytes()
        }))
        .collect()
}
