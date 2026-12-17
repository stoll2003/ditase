//! Indícios acústicos locais. Compara quadros periódicos dentro da mesma fala.
use crate::TrechoNovo;

pub fn faixa(t: &TrechoNovo, desde: usize, total: usize) -> Option<std::ops::Range<usize>> {
    if !(0.8..=30.).contains(&(t.fim - t.inicio)) {
        return None;
    }
    let indice = |s: f64| ((s * 16000.) as usize).saturating_sub(desde).min(total);
    let faixa = indice(t.inicio)..indice(t.fim);
    (faixa.len() >= 12800).then_some(faixa)
}

pub fn reuniao(audio: &[f32], desde: usize, t: &TrechoNovo) -> Option<String> {
    analisar(&audio[faixa(t, desde, audio.len())?], &t.texto)
}

// Autocorrelação normalizada em 40 ms a 4 kHz. Primeiro pico forte entre 80 e 400 Hz.
fn quadro(audio: &[f32]) -> Option<(usize, f32)> {
    let mut x = [0f32; 160];
    for (valor, amostras) in x.iter_mut().zip(audio.as_chunks::<4>().0) {
        *valor = amostras.iter().sum::<f32>() / 4.;
    }
    let media = x.iter().sum::<f32>() / 160.;
    for valor in &mut x {
        *valor -= media;
    }
    let energia = x.iter().map(|a| a * a).sum::<f32>();
    if energia <= 0.004 {
        return None;
    }
    let mut anterior = 0.;
    for atraso in 10..=51 {
        let mut produto = 0.;
        let mut soma = 0.;
        for i in atraso..160 {
            let (a, b) = (x[i], x[i - atraso]);
            produto += a * b;
            soma += a * a + b * b;
        }
        let correlacao = 2. * produto / soma;
        if anterior > 0.72 && anterior > correlacao {
            return Some((atraso - 1, energia));
        }
        anterior = correlacao;
    }
    None
}

pub fn analisar(audio: &[f32], texto: &str) -> Option<String> {
    if audio.len() < 12800 {
        return None;
    }
    let (mut periodos, mut energias): (Vec<_>, Vec<_>) =
        audio.windows(640).step_by(1920).filter_map(quadro).unzip();
    if periodos.len() < 6 {
        return None;
    }
    let n = periodos.len() / 3;
    let fim = periodos.len() - n;
    periodos[..n].sort_unstable();
    periodos[fim..].sort_unstable();
    let razao = periodos[n / 2] as f64 / periodos[fim + n / 2] as f64;
    let mut sinais = Vec::new();
    if razao > 1.2 && razao < 1.8 {
        sinais.push("tom ascendente");
    }
    if razao < 1. / 1.2 && razao > 1. / 1.8 {
        sinais.push("tom descendente");
    }
    energias.sort_by(f32::total_cmp);
    if energias[energias.len() * 9 / 10] > 6. * energias[energias.len() / 2] {
        sinais.push("picos de volume");
    }
    let palavras = texto.split_whitespace().count();
    if palavras >= 5 {
        let ritmo = palavras as f64 * 16000. / audio.len() as f64;
        if ritmo >= 3.5 {
            sinais.push("ritmo rápido");
        }
        if ritmo <= 1.5 {
            sinais.push("ritmo lento");
        }
    }
    (!sinais.is_empty()).then(|| sinais.join(" · "))
}

#[test]
fn tom_ritmo_e_volume() {
    let audio: Vec<f32> = (0..32000)
        .map(|i| {
            let frequencia = if i < 16000 { 125. } else { 200. };
            let ganho = if i < 6400 { 0.5 } else { 0.1 };
            (ganho * (std::f64::consts::TAU * frequencia * i as f64 / 16000.).sin()) as f32
        })
        .collect();
    assert_eq!(
        analisar(&audio, "um dois três quatro cinco seis sete oito").as_deref(),
        Some("tom ascendente · picos de volume · ritmo rápido")
    );
    assert_eq!(analisar(&audio[..6000], "oi"), None);
    assert_eq!(analisar(&[0.; 32000], "sem áudio"), None);
}
