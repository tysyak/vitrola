use std::path::Path;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use crate::error::AudioError;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioSpec {
    pub sample_rate: u32,
    pub channels: usize,
}

/// Pistas decodificadas por completo en memoria (Hi-Fi Core, module 5:
/// "lectura en memoria" bit-perfect antes de la salida RAW por `cpal`).
#[derive(Debug, Clone)]
pub struct DecodedAudio {
    pub spec: AudioSpec,
    /// PCM entrelazado en f32 (rango [-1.0, 1.0]).
    pub samples: Vec<f32>,
}

/// Decodifica `path` (FLAC, WAV, ALAC, MP3, OGG, ...) completo a memoria.
/// Un paquete puntual corrupto se salta en vez de abortar toda la
/// decodificación; solo un archivo totalmente ilegible o sin ninguna pista
/// de audio decodificable produce error.
pub fn decode_file(path: &Path) -> Result<DecodedAudio, AudioError> {
    let file = std::fs::File::open(path).map_err(|e| AudioError::Decode(e.to_string()))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| AudioError::Decode(e.to_string()))?;

    let mut format = probed.format;

    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| AudioError::Decode("no hay una pista de audio decodificable".to_string()))?
        .clone();
    let track_id = track.id;

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| AudioError::Decode(e.to_string()))?;

    let mut spec: Option<AudioSpec> = None;
    let mut sample_buf: Option<SampleBuffer<f32>> = None;
    let mut samples: Vec<f32> = Vec::new();

    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(ref e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break
            }
            Err(SymphoniaError::ResetRequired) => break,
            Err(e) => return Err(AudioError::Decode(e.to_string())),
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                if sample_buf.is_none() {
                    let signal_spec = *decoded.spec();
                    spec = Some(AudioSpec {
                        sample_rate: signal_spec.rate,
                        channels: signal_spec.channels.count(),
                    });
                    sample_buf = Some(SampleBuffer::<f32>::new(
                        decoded.capacity() as u64,
                        signal_spec,
                    ));
                }
                if let Some(buf) = sample_buf.as_mut() {
                    buf.copy_interleaved_ref(decoded);
                    samples.extend_from_slice(buf.samples());
                }
            }
            // Un paquete puntual corrupto no debe tirar abajo la
            // reproducción de todo el archivo.
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(e) => return Err(AudioError::Decode(e.to_string())),
        }
    }

    let spec =
        spec.ok_or_else(|| AudioError::Decode("no se decodificó ningún paquete".to_string()))?;
    Ok(DecodedAudio { spec, samples })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::write_test_wav;

    #[test]
    fn decodes_a_synthetic_wav_into_the_expected_spec() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tone.wav");
        write_test_wav(&path, 44_100, 44_100); // 1 segundo, mono

        let decoded = decode_file(&path).unwrap();
        assert_eq!(decoded.spec.sample_rate, 44_100);
        assert_eq!(decoded.spec.channels, 1);
        assert_eq!(decoded.samples.len(), 44_100);
    }

    #[test]
    fn decoding_a_missing_file_is_a_typed_error_not_a_panic() {
        let result = decode_file(Path::new("/no/existe/track.flac"));
        assert!(result.is_err());
    }

    #[test]
    fn decoding_a_non_audio_file_is_a_typed_error_not_a_panic() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("no-es-audio.wav");
        std::fs::write(&path, b"esto no es un WAV real").unwrap();
        assert!(decode_file(&path).is_err());
    }
}
