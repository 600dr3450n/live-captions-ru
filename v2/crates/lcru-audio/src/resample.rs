//! Ресемплинг для движка: движку нужны 16 кГц моно, из loopback приходят 48 кГц.
//!
//! Оконно-синусный фильтр (Ханн, 33 отсчёта), срез 0,92 от меньшей из частот
//! дискретизации. Считается на каждый выходной отсчёт, скорость не проблема:
//! 16 тыс. отсчётов в секунду по 33 умножения.

use std::f32::consts::PI;

fn sinc(x: f32) -> f32 {
    if x.abs() < 1e-6 {
        1.0
    } else {
        let p = PI * x;
        p.sin() / p
    }
}

pub struct Resampler {
    step: f64,
    pos: f64,
    buf: Vec<f32>,
    half: i32,
    fc: f32,
}

impl Resampler {
    pub fn new(in_rate: u32, out_rate: u32) -> Resampler {
        let half = 16i32;
        let fc = (out_rate as f32 / in_rate as f32).min(1.0) * 0.92;
        Resampler {
            step: in_rate as f64 / out_rate as f64,
            pos: 0.0,
            buf: Vec::new(),
            half,
            fc,
        }
    }

    /// Принимает отсчёты входной частоты, дописывает выходные в `out`.
    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        self.buf.extend_from_slice(input);
        loop {
            let base = self.pos.floor() as i64;
            if base + self.half as i64 >= self.buf.len() as i64 {
                break;
            }
            let center = self.pos as f32;
            let mut acc = 0.0f32;
            for k in -self.half..=self.half {
                let idx = base + k as i64;
                if idx < 0 || idx as usize >= self.buf.len() {
                    continue;
                }
                let d = center - idx as f32;
                if d.abs() > self.half as f32 {
                    continue;
                }
                let w = 0.5 * (1.0 + (PI * d / self.half as f32).cos());
                acc += self.buf[idx as usize] * sinc(d * self.fc) * self.fc * w;
            }
            out.push(acc);
            self.pos += self.step;
        }
        let drop = (self.pos.floor() as i64 - self.half as i64 - 1).max(0) as usize;
        if drop > 0 && drop <= self.buf.len() {
            self.buf.drain(..drop);
            self.pos -= drop as f64;
        }
    }
}

/// Сводит многоканальный буфер float к моно (среднее каналов).
pub fn downmix(samples: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return samples.to_vec();
    }
    samples
        .chunks_exact(channels)
        .map(|c| c.iter().sum::<f32>() / channels as f32)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(v: &[f32]) -> f32 {
        (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt()
    }

    #[test]
    fn ratio_48k_to_16k() {
        let mut r = Resampler::new(48_000, 16_000);
        let input: Vec<f32> = (0..48_000).map(|i| (i as f32 * 2.0 * PI as f32 * 440.0 / 48_000.0).sin()).collect();
        let mut out = Vec::new();
        r.process(&input, &mut out);
        assert!(out.len() > 15_900 && out.len() < 16_050, "длина {}", out.len());
        // сигнал не искажён: амплитуда около единицы
        assert!(rms(&out[100..out.len() - 100]) > 0.65 && rms(&out[100..out.len() - 100]) < 0.8, "rms {}", rms(&out));
    }

    #[test]
    fn chunking_does_not_change_output_length() {
        let mut r = Resampler::new(48_000, 16_000);
        let input: Vec<f32> = (0..9_600).map(|i| (i as f32 / 100.0).sin()).collect();
        let mut a = Vec::new();
        r.process(&input, &mut a);
        let mut r2 = Resampler::new(48_000, 16_000);
        let mut b = Vec::new();
        for chunk in input.chunks(1_000) {
            r2.process(chunk, &mut b);
        }
        assert_eq!(a.len(), b.len());
    }

    #[test]
    fn downmix_averages_channels() {
        let out = downmix(&[1.0, 0.0, 0.5, 0.5], 2);
        assert_eq!(out, vec![0.5, 0.5]);
    }
}
