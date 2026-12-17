//! Decodificação de arquivos para PCM 16 kHz mono (porta da leitura de `AudioLancamento.swift`).
//! Vídeo e áudio de celular (mp4, mov, m4a) vão pelo Media Foundation do Windows, que traz os
//! codecs do sistema; wav, flac e mp3 vão pelo Symphonia (Rust puro). Se o Media Foundation
//! falhar, o Symphonia tenta (AAC em MP4 ele também lê).
use std::{fs::File, path::Path};

use symphonia::core::{
    audio::SampleBuffer, codecs::DecoderOptions, errors::Error as ErroSym, formats::FormatOptions,
    io::MediaSourceStream, meta::MetadataOptions, probe::Hint,
};

use crate::audio::Reamostrador;

pub type Erro = Box<dyn std::error::Error + Send + Sync>;

pub const SUPORTADOS: &[&str] = &[
    "wav", "flac", "mp3", "m4a", "mp4", "mov", "aac", "opus", "ogg", "oga",
];

pub fn extensao(caminho: &Path) -> String {
    caminho
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

pub fn suportado(caminho: &Path) -> bool {
    SUPORTADOS.contains(&extensao(caminho).as_str())
}

/// Lê o arquivo inteiro e devolve PCM 16 kHz mono.
pub fn decodificar(caminho: &Path) -> Result<Vec<f32>, Erro> {
    let ext = extensao(caminho);
    if matches!(ext.as_str(), "mp4" | "mov" | "m4a") {
        match crate::nativo::midia::decodificar(caminho) {
            Ok(pcm) => return Ok(pcm),
            Err(e) => {
                crate::caminhos::nota(format!("media foundation falhou ({e}); tentando symphonia"))
            }
        }
    }
    symphonia(caminho, &ext)
}

/// Mistura canais intercalados em mono.
pub fn para_mono(intercalado: &[f32], canais: usize) -> Vec<f32> {
    if canais <= 1 {
        return intercalado.to_vec();
    }
    intercalado
        .chunks(canais)
        .map(|q| q.iter().sum::<f32>() / canais as f32)
        .collect()
}

fn symphonia(caminho: &Path, ext: &str) -> Result<Vec<f32>, Erro> {
    let fonte = MediaSourceStream::new(Box::new(File::open(caminho)?), Default::default());
    let mut dica = Hint::new();
    dica.with_extension(ext);
    let sondado = symphonia::default::get_probe().format(
        &dica,
        fonte,
        &FormatOptions {
            enable_gapless: matches!(ext, "opus" | "ogg" | "oga"),
            ..Default::default()
        },
        &MetadataOptions::default(),
    )?;
    let mut formato = sondado.format;
    let faixa = formato
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)
        .ok_or("o arquivo não tem faixa de áudio")?;
    let id = faixa.id;
    if faixa.codec_params.codec == symphonia::core::codecs::CODEC_TYPE_OPUS {
        let canais = faixa
            .codec_params
            .channels
            .ok_or("Opus sem canais")?
            .count();
        // Em um Ogg de uma página, o demuxer pode confundir o preenchimento
        // final com o atraso inicial. OpusHead traz o pré-descarte exato.
        let cabecalho = faixa
            .codec_params
            .extra_data
            .as_deref()
            .filter(|d| d.starts_with(b"OpusHead") && d.len() >= 12)
            .ok_or("Opus sem cabeçalho")?;
        let descarte = u16::from_le_bytes([cabecalho[10], cabecalho[11]]) as usize;
        let fim = faixa.codec_params.n_frames.unwrap_or(u64::MAX);
        return opus(&mut *formato, id, canais, descarte, fim);
    }
    let mut decodificador =
        symphonia::default::get_codecs().make(&faixa.codec_params, &DecoderOptions::default())?;
    let mut reamostrar: Option<Reamostrador> = None;
    let mut saida = Vec::new();
    loop {
        let pacote = match formato.next_packet() {
            Ok(p) => p,
            Err(ErroSym::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(ErroSym::ResetRequired) => break,
            Err(e) => return Err(e.into()),
        };
        if pacote.track_id() != id {
            continue;
        }
        match decodificador.decode(&pacote) {
            Ok(bloco) => {
                let spec = *bloco.spec();
                let mut amostras = SampleBuffer::<f32>::new(bloco.capacity() as u64, spec);
                amostras.copy_interleaved_ref(bloco);
                let mono = para_mono(amostras.samples(), spec.channels.count());
                let r = reamostrar.get_or_insert_with(|| Reamostrador::new(spec.rate));
                saida.extend(r.processar(&mono));
            }
            // Pacote corrompido: pula, como o AVFoundation faz.
            Err(ErroSym::DecodeError(_)) => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Ok(saida)
}

/// Ogg Opus usa o relógio de 48 kHz inclusive para mensagens gravadas em outras taxas.
fn opus(
    formato: &mut dyn symphonia::core::formats::FormatReader,
    id: u32,
    canais: usize,
    mut descarte: usize,
    mut restantes: u64,
) -> Result<Vec<f32>, Erro> {
    let mut decoder = opus_decoder::OpusDecoder::new(48_000, canais)?;
    let mut bloco = vec![0.0; decoder.max_frame_size_per_channel() * canais];
    let mut reamostrar = Reamostrador::new(48_000);
    let mut saida = Vec::new();
    loop {
        let pacote = match formato.next_packet() {
            Ok(p) => p,
            Err(ErroSym::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e.into()),
        };
        if pacote.track_id() != id || pacote.buf().is_empty() {
            continue;
        }
        let quadros = decoder.decode_float(pacote.buf(), &mut bloco, false)?;
        let inicio = descarte.min(quadros);
        descarte -= inicio;
        let fim = restantes.min(quadros as u64) as usize;
        restantes -= fim as u64;
        if inicio < fim {
            let mono = para_mono(&bloco[inicio * canais..fim * canais], canais);
            saida.extend(reamostrar.processar(&mono));
        }
    }
    Ok(saida)
}

#[cfg(test)]
mod testes_opus {
    use super::*;

    #[test]
    fn mensagem_de_voz_ogg_opus() {
        let pasta = tempfile::tempdir().unwrap();
        for extensao in ["opus", "ogg", "oga"] {
            let arquivo = pasta.path().join(format!("audio.{extensao}"));
            std::fs::write(&arquivo, include_bytes!("../tests/tom-440hz.opus")).unwrap();
            assert!(suportado(&arquivo));
            let pcm = decodificar(&arquivo).unwrap();
            assert!(pcm.len().abs_diff(8000) < 32, "{}", pcm.len());
            assert!(pcm.iter().all(|x| x.is_finite()));
            assert!(pcm.iter().any(|x| x.abs() > 0.05));
        }
    }
}
