use std::collections::HashMap;

use ndarray::{Array1, Array2};
use ort::session::Session;
use ort::value::Tensor;
use serde::Deserialize;

use crate::PiperError;
use crate::PiperResult;

pub const BOS: &str = "^";
pub const EOS: &str = "$";
pub const PAD: &str = "_";

#[derive(Deserialize)]
pub struct AudioConfig {
    pub sample_rate: u32,
}

#[derive(Deserialize)]
pub struct ESpeakConfig {
    pub voice: String,
}

#[derive(Deserialize, Clone)]
pub struct InferenceConfig {
    pub noise_scale: f32,
    pub length_scale: f32,
    pub noise_w: f32,
}

#[derive(Deserialize)]
pub struct ModelConfig {
    pub audio: AudioConfig,
    pub espeak: ESpeakConfig,
    pub inference: InferenceConfig,
    pub num_speakers: u32,
    pub speaker_id_map: HashMap<String, i64>,
    /// Piper models may contain multi-codepoint phonemes (for example the
    /// Romanian diphthong `aɪ`), so keys are strings rather than chars.
    pub phoneme_id_map: HashMap<String, Vec<i64>>,
}

pub fn phonemes_to_ids(config: &ModelConfig, phonemes: &str) -> Vec<i64> {
    let map = &config.phoneme_id_map;
    let pad_id = *map.get(PAD).and_then(|v| v.first()).unwrap_or(&0);
    let bos_id = *map.get(BOS).and_then(|v| v.first()).unwrap_or(&0);
    let eos_id = *map.get(EOS).and_then(|v| v.first()).unwrap_or(&0);

    let chars: Vec<char> = phonemes.chars().collect();
    let max_key_len = map
        .keys()
        .map(|key| key.chars().count())
        .max()
        .unwrap_or(1)
        .max(1);
    let mut ids = Vec::with_capacity((chars.len() + 1) * 2);
    ids.push(bos_id);

    // Longest-match first, so a multi-codepoint phoneme wins over its
    // individual letters. Unknown phonemes are skipped, as upstream does.
    let mut index = 0;
    while index < chars.len() {
        let remaining = chars.len() - index;
        let mut consumed = 0;
        for length in (1..=max_key_len.min(remaining)).rev() {
            let candidate: String = chars[index..index + length].iter().collect();
            if let Some(id) = map.get(&candidate).and_then(|value| value.first()) {
                ids.push(*id);
                ids.push(pad_id);
                consumed = length;
                break;
            }
        }
        index += if consumed == 0 { 1 } else { consumed };
    }

    ids.push(eos_id);
    ids
}

pub fn infer(
    session: &mut Session,
    config: &ModelConfig,
    phonemes: &str,
    noise_scale: f32,
    length_scale: f32,
    noise_w: f32,
    speaker_id: i64,
) -> PiperResult<Vec<f32>> {
    let ids = phonemes_to_ids(config, phonemes);
    let input_len = ids.len();
    let input = Array2::<i64>::from_shape_vec((1, input_len), ids).unwrap();
    let input_lengths = Array1::<i64>::from_iter([input_len as i64]);
    let scales = Array1::<f32>::from_iter([noise_scale, length_scale, noise_w]);

    let input_t = Tensor::<i64>::from_array((
        [1, input_len],
        input.into_raw_vec_and_offset().0.into_boxed_slice(),
    ))
    .unwrap();
    let lengths_t = Tensor::<i64>::from_array((
        [1],
        input_lengths.into_raw_vec_and_offset().0.into_boxed_slice(),
    ))
    .unwrap();
    let scales_t =
        Tensor::<f32>::from_array(([3], scales.into_raw_vec_and_offset().0.into_boxed_slice()))
            .unwrap();

    let outputs = if config.num_speakers > 1 {
        let sid = Array1::<i64>::from_iter([speaker_id]);
        let sid_t =
            Tensor::<i64>::from_array(([1], sid.into_raw_vec_and_offset().0.into_boxed_slice()))
                .unwrap();
        session.run(ort::inputs![input_t, lengths_t, scales_t, sid_t])
    } else {
        session.run(ort::inputs![input_t, lengths_t, scales_t])
    }
    .map_err(|e| PiperError::InferenceError(format!("Inference failed: {}", e)))?;

    let (_, audio) = outputs[0]
        .try_extract_tensor::<f32>()
        .map_err(|e| PiperError::InferenceError(format!("Failed to extract output: {}", e)))?;

    Ok(audio.to_vec())
}
