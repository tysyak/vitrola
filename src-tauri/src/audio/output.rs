use cpal::traits::{DeviceTrait, HostTrait};
use cpal::{SampleFormat, StreamConfig};

use crate::error::AudioError;

use super::decoder::AudioSpec;

/// Dispositivo de salida por defecto del host. Ausencia de hardware de
/// audio (headless/CI) es un `AudioError` recuperable, no un panic: esta
/// función se llama al iniciar reproducción, no al arrancar la app.
pub fn default_output_device() -> Result<cpal::Device, AudioError> {
    cpal::default_host()
        .default_output_device()
        .ok_or(AudioError::NoOutputDevice)
}

/// Busca una configuración de salida f32 que soporte exactamente el sample
/// rate y número de canales del archivo decodificado — salida RAW
/// bit-perfect, en vez de dejar que un mezclador genérico resamplee.
pub fn matching_output_config(
    device: &cpal::Device,
    spec: AudioSpec,
) -> Result<StreamConfig, AudioError> {
    let supported = device
        .supported_output_configs()
        .map_err(|e| AudioError::OutputDevice(e.to_string()))?;

    let channels = spec.channels as u16;
    let sample_rate = spec.sample_rate;

    let matching = supported
        .filter(|c| c.channels() == channels && c.sample_format() == SampleFormat::F32)
        .find(|c| c.min_sample_rate() <= sample_rate && sample_rate <= c.max_sample_rate())
        .ok_or_else(|| {
            AudioError::OutputDevice(format!(
                "el dispositivo no soporta {channels} canal(es) a {} Hz en f32",
                spec.sample_rate
            ))
        })?;

    Ok(matching.with_sample_rate(sample_rate).config())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_output_device_never_panics_regardless_of_host_audio() {
        // No podemos garantizar qué hardware de audio hay en el entorno
        // que corre el test; solo que esta función nunca hace panic.
        let _ = default_output_device();
    }

    // En Windows sin ningún dispositivo de audio real (p. ej. una VM sin
    // tarjeta de sonido), el backend WASAPI de `cpal` no devuelve un error
    // al consultar `supported_output_configs()` — hace un access violation
    // real (crash del proceso, no un panic capturable). No hay nada que el
    // código de la app pueda hacer contra eso; se ignora en Windows para no
    // tumbar la suite, igual que ya se hace con los tests que requieren
    // hardware de audio real más abajo.
    #[cfg_attr(windows, ignore)]
    #[test]
    fn matching_output_config_never_panics_for_an_unusual_spec() {
        if let Ok(device) = default_output_device() {
            let absurd_spec = AudioSpec {
                sample_rate: 1,
                channels: 64,
            };
            let _ = matching_output_config(&device, absurd_spec);
        }
    }
}
