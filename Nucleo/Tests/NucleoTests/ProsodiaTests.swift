import XCTest
@testable import Nucleo

final class ProsodiaTests: XCTestCase {
    func testTomRitmoEVolume() async throws {
        let audio: [Float] = (0..<32000).map { i in
            let frequencia = i < 16000 ? 125.0 : 200.0
            let ganho = i < 6400 ? 0.5 : 0.1
            return Float(ganho * sin(2 * Double.pi * frequencia * Double(i) / 16000))
        }
        XCTAssertEqual(Prosodia.analisar(audio[...], texto: "um dois três quatro cinco seis sete oito"),
                       "tom ascendente · picos de volume · ritmo rápido")
        let amb = try Ambiente()
        let doc = UUID().uuidString
        let roteiro = Sintetico.roteiro(["um", "dois", "três", "quatro", "cinco", "seis", "sete", "oito"],
                                        inicio: 0, duracao: 0.25, pausa: 0)
        let processador = ProcessadorDeArquivo(armazem: amb.armazem, reconhecedor: Oraculo(roteiro), identificador: nil)
        let versao = try amb.armazem.criarVersao(documento: doc, nome: "voz.wav", origem: "voz.wav")
        let resultado = try await processador.transcrever(versao: versao, pcm: PCMEmMemoria(amostras: audio), wav: nil)
        XCTAssertEqual(resultado, .publicada)
        let salvo = try XCTUnwrap(amb.reabrir().documento(doc)?.trechos.first)
        XCTAssertEqual(salvo.prosodia, "tom ascendente · picos de volume · ritmo rápido")
        XCTAssertEqual(salvo.texto, "um dois três quatro cinco seis sete oito")
        XCTAssertNil(Prosodia.analisar(audio.prefix(6000), texto: "oi"))
        XCTAssertNil(Prosodia.analisar([Float](repeating: 0, count: 32000)[...], texto: "sem áudio"))
    }
}
