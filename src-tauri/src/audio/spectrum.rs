use std::sync::{Arc, Mutex};

use rustfft::num_complex::Complex32;
use rustfft::{Fft, FftPlanner};

const FFT_SIZE: usize = 1024;
pub const BAR_COUNT: usize = 32;

/// Analizador de espectro en tiempo real: se alimenta desde el callback de
/// salida de `cpal` con los frames que se están reproduciendo de verdad
/// (silencio si está en pausa), acumula una ventana deslizante y recalcula
/// un FFT cada vez que se llena, publicando `BAR_COUNT` barras normalizadas
/// en `output` para que el frontend las lea sondeando `AudioPlayer::spectrum()`.
///
/// El cálculo corre dentro del callback de audio (hilo de tiempo real de
/// `cpal`): un FFT de 1024 puntos tarda del orden de microsegundos, muy por
/// debajo del presupuesto típico de un buffer de audio, así que no
/// introduce glitches perceptibles.
pub struct SpectrumAnalyzer {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    ring: Vec<f32>,
    write_pos: usize,
    filled: usize,
    output: Arc<Mutex<Vec<f32>>>,
}

impl SpectrumAnalyzer {
    pub fn new(output: Arc<Mutex<Vec<f32>>>) -> Self {
        let fft = FftPlanner::new().plan_fft_forward(FFT_SIZE);
        // Ventana de Hann: reduce el "spectral leakage" de analizar un
        // trozo finito de una señal continua.
        let window = (0..FFT_SIZE)
            .map(|i| {
                0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE - 1) as f32).cos()
            })
            .collect();
        Self {
            fft,
            window,
            ring: vec![0.0; FFT_SIZE],
            write_pos: 0,
            filled: 0,
            output,
        }
    }

    /// Mezcla `data` (entrelazado, `channels` canales) a mono y lo
    /// acumula en la ventana deslizante; cada vez que se completa una
    /// ventana de `FFT_SIZE` frames, recalcula el espectro y lo publica.
    pub fn feed(&mut self, data: &[f32], channels: usize) {
        if channels == 0 {
            return;
        }
        for frame in data.chunks(channels) {
            let mono = frame.iter().sum::<f32>() / channels as f32;
            self.ring[self.write_pos] = mono;
            self.write_pos = (self.write_pos + 1) % FFT_SIZE;
            self.filled += 1;
            if self.filled >= FFT_SIZE {
                self.filled = 0;
                self.compute();
            }
        }
    }

    fn compute(&self) {
        let mut buffer: Vec<Complex32> = (0..FFT_SIZE)
            .map(|i| {
                // El ring buffer es circular; `write_pos` apunta a la
                // muestra más vieja (la próxima a sobreescribirse), así que
                // arrancar ahí recorre la ventana en orden cronológico.
                let idx = (self.write_pos + i) % FFT_SIZE;
                Complex32::new(self.ring[idx] * self.window[i], 0.0)
            })
            .collect();
        self.fft.process(&mut buffer);

        let half = FFT_SIZE / 2; // la mitad superior es el espejo (Nyquist)
        let bins_per_bar = (half / BAR_COUNT).max(1);
        let mut bars = vec![0.0f32; BAR_COUNT];
        for (bar, chunk) in bars.iter_mut().zip(buffer[..half].chunks(bins_per_bar)) {
            let magnitude = chunk.iter().map(|c| c.norm()).fold(0.0f32, f32::max);
            // Compresión logarítmica aproximada (no es una escala de dB
            // calibrada): solo evita que un único pico aplaste el resto de
            // barras al dibujarlas.
            *bar = ((1.0 + magnitude).ln() / 6.0).clamp(0.0, 1.0);
        }

        *self.output.lock().unwrap_or_else(|p| p.into_inner()) = bars;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine_wave(freq: f32, sample_rate: f32, len: usize) -> Vec<f32> {
        (0..len)
            .map(|i| (2.0 * std::f32::consts::PI * freq * i as f32 / sample_rate).sin())
            .collect()
    }

    #[test]
    fn a_high_pitched_tone_lights_up_a_bar_in_the_upper_half() {
        let output = Arc::new(Mutex::new(Vec::new()));
        let mut analyzer = SpectrumAnalyzer::new(Arc::clone(&output));

        // 15 kHz a 44.1 kHz cae en el bin ~348 de 512 -> barra ~21 de 32.
        let samples = sine_wave(15_000.0, 44_100.0, FFT_SIZE);
        analyzer.feed(&samples, 1);

        let bars = output.lock().unwrap().clone();
        assert_eq!(bars.len(), BAR_COUNT);

        let (loudest_bar, _) = bars
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .unwrap();
        assert!(
            loudest_bar > BAR_COUNT / 2,
            "se esperaba la barra más alta en la mitad superior, fue {loudest_bar}"
        );
    }

    #[test]
    fn silence_produces_near_zero_bars() {
        let output = Arc::new(Mutex::new(Vec::new()));
        let mut analyzer = SpectrumAnalyzer::new(Arc::clone(&output));
        analyzer.feed(&vec![0.0f32; FFT_SIZE], 1);

        let bars = output.lock().unwrap().clone();
        assert!(bars.iter().all(|&b| b < 0.05));
    }

    #[test]
    fn feeding_fewer_frames_than_the_window_does_not_publish_yet() {
        let output = Arc::new(Mutex::new(Vec::new()));
        let mut analyzer = SpectrumAnalyzer::new(Arc::clone(&output));
        analyzer.feed(&vec![1.0f32; FFT_SIZE / 2], 1);

        assert!(output.lock().unwrap().is_empty());
    }

    #[test]
    fn stereo_input_is_mixed_down_to_mono_without_misaligning_the_window() {
        let output = Arc::new(Mutex::new(Vec::new()));
        let mut analyzer = SpectrumAnalyzer::new(Arc::clone(&output));

        let mono = sine_wave(1_000.0, 44_100.0, FFT_SIZE);
        let mut stereo = Vec::with_capacity(FFT_SIZE * 2);
        for s in mono {
            stereo.push(s);
            stereo.push(s); // mismo contenido en ambos canales
        }

        analyzer.feed(&stereo, 2);
        assert_eq!(output.lock().unwrap().len(), BAR_COUNT);
    }
}
