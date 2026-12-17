import Foundation

/// Indícios acústicos locais. Só compara quadros periódicos dentro da mesma fala.
enum Prosodia {
    static func faixa(inicio: Double, fim: Double, total: Int) -> Range<Int>? {
        guard inicio.isFinite, fim.isFinite, fim - inicio >= 0.8, fim - inicio <= 30 else { return nil }
        let de = Int(min(Double(total), max(0, inicio * 16000)))
        let ate = Int(min(Double(total), max(0, fim * 16000)))
        return ate - de >= 12800 ? de..<ate : nil
    }

    static func arquivo(_ pcm: FonteDePCM, inicio: Double, fim: Double, texto: String) -> String? {
        guard let intervalo = faixa(inicio: inicio, fim: fim, total: pcm.quantidade),
              let audio = try? pcm.ler(inicio: intervalo.lowerBound, quantidade: intervalo.count) else { return nil }
        return analisar(audio[...], texto: texto)
    }

    static func reuniao(_ audio: [Float], desde: Int, trecho: (id: String, inicio: Double, fim: Double, texto: String)) -> String? {
        let base = Double(desde) / 16000
        guard let intervalo = faixa(inicio: trecho.inicio - base, fim: trecho.fim - base, total: audio.count) else { return nil }
        return analisar(audio[intervalo], texto: trecho.texto)
    }

    // Autocorrelação normalizada em 40 ms a 4 kHz. Primeiro pico forte entre 80 e 400 Hz.
    private static func quadro(_ audio: ArraySlice<Float>) -> (periodo: Int, energia: Float)? {
        var x = [Float]()
        x.reserveCapacity(160)
        for i in stride(from: audio.startIndex, to: audio.endIndex, by: 4) {
            x.append((audio[i] + audio[i+1] + audio[i+2] + audio[i+3]) / 4)
        }
        let media = x.reduce(0, +) / 160
        for i in x.indices { x[i] -= media }
        let energia = x.reduce(Float(0)) { $0 + $1 * $1 }
        guard energia > 0.004 else { return nil }
        var anterior: Float = 0
        for atraso in 10...51 {
            var produto: Float = 0
            var soma: Float = 0
            for i in atraso..<160 {
                let a = x[i], b = x[i - atraso]
                produto += a * b
                soma += a * a + b * b
            }
            let correlacao = 2 * produto / soma
            if anterior > 0.72 && anterior > correlacao { return (atraso - 1, energia) }
            anterior = correlacao
        }
        return nil
    }

    static func analisar(_ audio: ArraySlice<Float>, texto: String) -> String? {
        guard audio.count >= 12800 else { return nil }
        var periodos = [Int]()
        var energias = [Float]()
        for i in stride(from: audio.startIndex, through: audio.endIndex - 640, by: 1920) {
            if let q = quadro(audio[i..<(i + 640)]) {
                periodos.append(q.periodo)
                energias.append(q.energia)
            }
        }
        guard periodos.count >= 6 else { return nil }
        let n = periodos.count / 3
        let razao = Double(periodos.prefix(n).sorted()[n / 2]) / Double(periodos.suffix(n).sorted()[n / 2])
        var sinais = [String]()
        if razao > 1.2 && razao < 1.8 { sinais.append("tom ascendente") }
        if razao < 1 / 1.2 && razao > 1 / 1.8 { sinais.append("tom descendente") }
        energias.sort()
        if energias[energias.count * 9 / 10] > 6 * energias[energias.count / 2] { sinais.append("picos de volume") }
        let palavras = texto.split(whereSeparator: { $0.isWhitespace }).count
        if palavras >= 5 {
            let ritmo = Double(palavras) * 16000 / Double(audio.count)
            if ritmo >= 3.5 { sinais.append("ritmo rápido") }
            if ritmo <= 1.5 { sinais.append("ritmo lento") }
        }
        return sinais.isEmpty ? nil : sinais.joined(separator: " · ")
    }
}
