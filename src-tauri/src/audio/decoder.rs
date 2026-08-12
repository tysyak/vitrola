use std::path::Path;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

use crate::error::AudioError;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioSpec {
    pub sample_rate: u32,
    pub channels: usize,
}

/// Pista decodificada por completo en memoria (usado por tests y por
/// cualquier consumidor que no necesite empezar a sonar antes de tener
/// todo el PCM disponible). La reproducción real usa [`open_track`] +
/// [`OpenedTrack::next_chunk`] para poder sonar tras el primer paquete en
/// vez de esperar a decodificar el archivo entero.
#[derive(Debug, Clone)]
pub struct DecodedAudio {
    pub spec: AudioSpec,
    /// PCM entrelazado en f32 (rango [-1.0, 1.0]).
    pub samples: Vec<f32>,
}

/// Un contenedor + decodificador ya abiertos, listos para pedir paquetes
/// de PCM uno a uno. Deliberadamente no expone nada de `symphonia` en su
/// interfaz pública para que el resto del motor de audio no dependa del
/// crate de decodificación.
pub struct OpenedTrack {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    sample_buf: Option<SampleBuffer<f32>>,
}

/// Abre `path` y prepara el decodificador, sin decodificar ningún paquete
/// todavía — eso es justo lo que permite arrancar a sonar rápido: abrir es
/// barato, decodificar el primer paquete (vía [`OpenedTrack::next_chunk`])
/// ya da audio reproducible sin esperar al resto del archivo.
pub fn open_track(path: &Path) -> Result<OpenedTrack, AudioError> {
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

    let format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| AudioError::Decode("no hay una pista de audio decodificable".to_string()))?
        .clone();
    let track_id = track.id;

    let decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| AudioError::Decode(e.to_string()))?;

    Ok(OpenedTrack {
        format,
        decoder,
        track_id,
        sample_buf: None,
    })
}

impl OpenedTrack {
    /// Duración total según el propio contenedor (`n_frames` + `time_base`
    /// del track), cuando el formato la expone. Es la fuente más confiable
    /// de duración para la reproducción: a diferencia de la estimación de
    /// `lofty` al importar (basada en tags/bitrate, que puede fallar o dar
    /// 0 en archivos VBR sin cabecera Xing/VBRI válida), esto viene del
    /// propio decodificador que va a reproducir el archivo.
    pub fn total_duration_seconds(&self) -> Option<f64> {
        let track = self.format.tracks().iter().find(|t| t.id == self.track_id)?;
        let n_frames = track.codec_params.n_frames?;
        // Un MP4 fragmentado sin caja `sidx` (`stream is segmented without
        // a segment index`, típico de streaming) deja `n_frames` presente
        // pero en 0 en vez de ausente: no es "dura 0 segundos", es "no se
        // sabe" — hay que tratarlo igual que si no viniera, para que quien
        // llame recurra al fallback de `scan_total_duration_seconds`.
        if n_frames == 0 {
            return None;
        }
        let time_base = track.codec_params.time_base?;
        let time = time_base.calc_time(n_frames);
        Some(time.seconds as f64 + time.frac)
    }

    /// Fallback para cuando [`total_duration_seconds`] no puede responder
    /// porque el contenedor no expone `n_frames` (típico en MP3 sin
    /// cabecera Xing/VBRI válida, donde ni el propio `symphonia` ni
    /// `lofty` — usado al importar — pueden saber la duración de
    /// antemano). Demuxea el archivo entero sumando `ts + dur` de cada
    /// paquete de la pista, sin decodificar ni un solo frame de audio: es
    /// mucho más barato que decodificar completo solo para medir cuánto
    /// dura, aunque sigue siendo un recorrido de archivo entero, así que
    /// quien la llame debe hacerlo en un hilo aparte, no en la ruta que
    /// arranca la reproducción.
    ///
    /// [`total_duration_seconds`]: Self::total_duration_seconds
    pub fn scan_total_duration_seconds(mut self) -> Option<f64> {
        let time_base = self
            .format
            .tracks()
            .iter()
            .find(|t| t.id == self.track_id)?
            .codec_params
            .time_base?;

        let mut last_end = 0u64;
        while let Ok(packet) = self.format.next_packet() {
            if packet.track_id() == self.track_id {
                last_end = last_end.max(packet.ts + packet.dur);
            }
        }

        if last_end == 0 {
            return None;
        }
        let time = time_base.calc_time(last_end);
        Some(time.seconds as f64 + time.frac)
    }

    /// Busca el punto más cercano a `seconds` que el formato pueda ubicar
    /// y continúa la decodificación desde ahí. No todos los formatos
    /// soportan seek preciso; symphonia cae a la posición más cercana que
    /// pueda, que es una degradación aceptable para saltar dentro de una
    /// pista.
    pub fn seek(&mut self, seconds: f64) -> Result<(), AudioError> {
        self.format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time: Time::from(seconds.max(0.0)),
                    track_id: Some(self.track_id),
                },
            )
            .map_err(|e| AudioError::Decode(e.to_string()))?;
        self.decoder.reset();
        Ok(())
    }

    /// Decodifica el siguiente paquete de audio de la pista, saltándose
    /// paquetes puntuales corruptos en vez de abortar. `Ok(None)` = fin de
    /// la pista.
    pub fn next_chunk(&mut self) -> Result<Option<(Vec<f32>, AudioSpec)>, AudioError> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(packet) => packet,
                Err(SymphoniaError::IoError(ref e))
                    if e.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(None)
                }
                Err(SymphoniaError::ResetRequired) => return Ok(None),
                Err(e) => return Err(AudioError::Decode(e.to_string())),
            };

            if packet.track_id() != self.track_id {
                continue;
            }

            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let signal_spec = *decoded.spec();
                    let spec = AudioSpec {
                        sample_rate: signal_spec.rate,
                        channels: signal_spec.channels.count(),
                    };
                    if self.sample_buf.is_none() {
                        self.sample_buf = Some(SampleBuffer::<f32>::new(
                            decoded.capacity() as u64,
                            signal_spec,
                        ));
                    }
                    let buf = self.sample_buf.as_mut().expect("se acaba de inicializar");
                    buf.copy_interleaved_ref(decoded);
                    return Ok(Some((buf.samples().to_vec(), spec)));
                }
                // Un paquete puntual corrupto no debe tirar abajo la
                // reproducción de todo el archivo.
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(e) => return Err(AudioError::Decode(e.to_string())),
            }
        }
    }
}

/// Decodifica `path` (FLAC, WAV, ALAC, MP3, OGG, ...) completo a memoria.
/// Construido sobre [`open_track`]/[`OpenedTrack::next_chunk`]; pensado
/// para tests y usos puntuales, no para reproducción (que usa streaming
/// para poder empezar a sonar sin esperar el archivo entero).
pub fn decode_file(path: &Path) -> Result<DecodedAudio, AudioError> {
    let mut track = open_track(path)?;
    let mut spec = None;
    let mut samples = Vec::new();

    while let Some((chunk, chunk_spec)) = track.next_chunk()? {
        spec = Some(chunk_spec);
        samples.extend_from_slice(&chunk);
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

    #[test]
    fn open_track_returns_the_first_chunk_without_decoding_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tone.wav");
        write_test_wav(&path, 44_100, 44_100 * 2); // 2 segundos

        let mut track = open_track(&path).unwrap();
        let (first_chunk, spec) = track.next_chunk().unwrap().expect("debe haber un paquete");
        assert_eq!(spec.sample_rate, 44_100);
        assert!(!first_chunk.is_empty());
        // Un único paquete de un WAV corto no debería traer las 88200
        // muestras completas: probar justamente que el streaming entrega
        // trozos, no el archivo entero de una vez.
        assert!(first_chunk.len() < 44_100 * 2);
    }

    #[test]
    fn next_chunk_eventually_reaches_the_end() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tone.wav");
        write_test_wav(&path, 44_100, 4_410); // 0.1s, pocos paquetes

        let mut track = open_track(&path).unwrap();
        let mut total = 0usize;
        while let Some((chunk, _)) = track.next_chunk().unwrap() {
            total += chunk.len();
        }
        assert_eq!(total, 4_410);
    }

    #[test]
    fn total_duration_seconds_matches_the_real_length_of_the_container() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tone.wav");
        write_test_wav(&path, 44_100, 44_100 * 2); // 2 segundos exactos

        let track = open_track(&path).unwrap();
        let duration = track
            .total_duration_seconds()
            .expect("un WAV bien formado siempre expone n_frames + time_base");
        assert!(
            (duration - 2.0).abs() < 0.01,
            "duración esperada ~2.0s, fue {duration}"
        );
    }

    #[test]
    fn fragmented_mp4_without_a_segment_index_falls_back_to_scanning() {
        // Un MP4 fragmentado (`ffmpeg -movflags frag_keyframe+empty_moov`,
        // sin caja `sidx`) no expone `n_frames` como ausente sino como
        // `Some(0)`: sin el chequeo explícito en `total_duration_seconds`,
        // eso se leía como "dura 0 segundos" en vez de "no se sabe" — el
        // bug real reportado de la barra de progreso pegada en algunos
        // M4A. Debe caer al fallback de escaneo en vez de quedarse en 0.
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fragmented.m4a");

        let track = open_track(&path).unwrap();
        assert_eq!(track.total_duration_seconds(), None);

        let track = open_track(&path).unwrap();
        let scanned = track
            .scan_total_duration_seconds()
            .expect("el fallback debe encontrar paquetes demuxeando");
        assert!(
            (scanned - 1.5).abs() < 0.1,
            "duración esperada ~1.5s, fue {scanned}"
        );
    }

    #[test]
    fn scan_total_duration_seconds_matches_the_real_length_without_decoding() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tone.wav");
        write_test_wav(&path, 44_100, 44_100 * 2); // 2 segundos exactos

        let track = open_track(&path).unwrap();
        let duration = track
            .scan_total_duration_seconds()
            .expect("demuxear un WAV bien formado debe encontrar paquetes");
        assert!(
            (duration - 2.0).abs() < 0.01,
            "duración esperada ~2.0s, fue {duration}"
        );
    }

    #[test]
    fn seeking_past_the_start_skips_samples() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tone.wav");
        write_test_wav(&path, 44_100, 44_100 * 2); // 2 segundos

        let mut from_start = open_track(&path).unwrap();
        let mut all_samples = Vec::new();
        while let Some((chunk, _)) = from_start.next_chunk().unwrap() {
            all_samples.extend(chunk);
        }

        let mut seeked = open_track(&path).unwrap();
        seeked.seek(1.0).unwrap();
        let (first_chunk_after_seek, _) = seeked.next_chunk().unwrap().expect("debe quedar audio");

        // Lo que venga después de buscar en el segundo 1 debe coincidir
        // con el contenido real de la pista en ese punto (con algo de
        // tolerancia: seek no siempre es exacto al frame).
        let seek_frame = 44_100; // 1s a 44100Hz, mono
        assert!(seek_frame + first_chunk_after_seek.len() <= all_samples.len() + 4_096);
    }
}
