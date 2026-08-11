//! Utilidades compartidas *solo para tests* (`#[cfg(test)]` en lib.rs): no
//! hay fixtures binarios en el repo, se sintetiza un WAV PCM mínimo pero
//! válido al vuelo, así `lofty` (tags) y `symphonia` (decodificación)
//! tienen un archivo real que leer sin depender de assets externos.

use std::path::Path;

pub fn write_test_wav(path: &Path, sample_rate: u32, num_samples: u32) {
    let num_channels: u16 = 1;
    let bits_per_sample: u16 = 16;
    let byte_rate = sample_rate * u32::from(num_channels) * u32::from(bits_per_sample) / 8;
    let block_align = num_channels * bits_per_sample / 8;
    let data_size = num_samples * u32::from(block_align);

    let mut buf = Vec::with_capacity(44 + data_size as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_size).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&num_channels.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&block_align.to_le_bytes());
    buf.extend_from_slice(&bits_per_sample.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_size.to_le_bytes());

    // Onda senoidal de 440Hz a volumen bajo: contenido de audio real, no silencio.
    for i in 0..num_samples {
        let t = i as f32 / sample_rate as f32;
        let sample = (t * 440.0 * std::f32::consts::TAU).sin() * f32::from(i16::MAX) * 0.2;
        buf.extend_from_slice(&(sample as i16).to_le_bytes());
    }

    std::fs::write(path, buf).expect("escribir el WAV de prueba no debería fallar");
}
