use cpal::traits::{DeviceTrait, HostTrait};
use cpal::{DeviceId, SampleFormat, StreamConfig};
use serde::{Deserialize, Serialize};

use crate::error::AudioError;

use super::decoder::AudioSpec;

/// Dispositivo de salida listado en Ajustes. `id` es el identificador
/// estable de `cpal` (persiste entre reinicios y reconexiones en ALSA y
/// WASAPI, los dos backends de los sistemas soportados) y es lo único que
/// se guarda en `app_settings`; `name` es solo para mostrar en el selector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputDeviceInfo {
    pub id: String,
    pub name: String,
}

/// Dispositivo de salida por defecto del host. Ausencia de hardware de
/// audio (headless/CI) es un `AudioError` recuperable, no un panic: esta
/// función se llama al iniciar reproducción, no al arrancar la app.
pub fn default_output_device() -> Result<cpal::Device, AudioError> {
    cpal::default_host()
        .default_output_device()
        .ok_or(AudioError::NoOutputDevice)
}

/// Dispositivos de salida disponibles, para que el usuario elija uno
/// explícito en Ajustes en vez del default del sistema. Si el host no
/// puede enumerarlos (entorno sin subsistema de audio, headless/CI) se
/// devuelve una lista vacía en vez de un error — mismo criterio que
/// `usb::detect::list_usb_devices` para no romper la UI en un entorno sin
/// hardware de audio. Funciona igual en Windows (WASAPI) y Linux (ALSA):
/// `cpal` abstrae el backend.
pub fn list_output_devices() -> Vec<OutputDeviceInfo> {
    let Ok(devices) = cpal::default_host().output_devices() else {
        return Vec::new();
    };
    devices
        .filter_map(|d| {
            let id = d.id().ok()?.to_string();
            let name = d
                .description()
                .ok()
                .map(|desc| desc.name().to_string())
                .unwrap_or_else(|| id.clone());
            Some(OutputDeviceInfo { id, name })
        })
        .collect()
}

/// Dispositivo de salida a usar: el que coincide con el `id` guardado en
/// `preferred` si todavía está conectado, o el default del sistema si no se
/// pidió ninguno en particular o el guardado ya no existe (p. ej. un DAC
/// USB desconectado desde la última vez que se eligió).
pub fn resolve_output_device(preferred: Option<&str>) -> Result<cpal::Device, AudioError> {
    if let Some(id) = preferred.and_then(|s| s.parse::<DeviceId>().ok()) {
        if let Some(device) = cpal::default_host().device_by_id(&id) {
            return Ok(device);
        }
    }
    default_output_device()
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

    #[test]
    fn list_output_devices_never_panics_regardless_of_host_audio() {
        let _ = list_output_devices();
    }

    #[test]
    fn resolve_output_device_falls_back_to_default_when_preferred_is_absent() {
        // No podemos garantizar qué hardware hay, pero si hay un default,
        // pedir un id inventado debe caer en él en vez de fallar.
        if let Ok(default) = default_output_device() {
            let Ok(default_id) = default.id() else { return };
            let resolved = resolve_output_device(Some("alsa:no-existe-vitrola-test")).unwrap();
            assert_eq!(resolved.id().unwrap(), default_id);
        }
    }

    #[test]
    fn resolve_output_device_uses_the_preferred_id_when_available() {
        if let Some(info) = list_output_devices().into_iter().next() {
            let resolved = resolve_output_device(Some(&info.id)).unwrap();
            assert_eq!(resolved.id().unwrap().to_string(), info.id);
        }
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
