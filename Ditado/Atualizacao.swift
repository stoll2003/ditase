import AppKit
import CryptoKit

@MainActor
enum Atualizacao {
    private static var consultando = false
    private static let canal = "https://github.com/stoll2003/ditase/releases"
    private static let nome = "Dita.se-mac-arm64.dmg"

    private struct Manifesto: Decodable {
        let version: String
    }

    static func procurar() async throws -> String {
        guard !consultando else { return "Já há uma consulta em andamento." }
        consultando = true
        defer { consultando = false }
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = 30
        let sessao = URLSession(configuration: config)
        defer { sessao.finishTasksAndInvalidate() }

        func obter(_ caminho: String) async throws -> Data {
            guard let url = URL(string: canal + caminho) else { throw URLError(.badURL) }
            let (dados, resposta) = try await sessao.data(from: url)
            guard (resposta as? HTTPURLResponse)?.statusCode == 200,
                  resposta.url?.scheme == "https" else { throw URLError(.badServerResponse) }
            return dados
        }

        let manifesto = try await obter("/latest/download/latest.json")
        let nova = try JSONDecoder().decode(Manifesto.self, from: manifesto).version
        guard let atual = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String,
              nova.wholeMatch(of: /[0-9]+\.[0-9]+\.[0-9]+/) != nil else { throw URLError(.cannotParseResponse) }
        guard nova.compare(atual, options: .numeric) == .orderedDescending else {
            return "Você já tem a versão mais recente."
        }

        let alerta = NSAlert()
        alerta.messageText = "Baixar o Dita.se \(nova)?"
        alerta.informativeText = "Você tem a versão \(atual). O instalador será verificado e aberto no Finder."
        alerta.addButton(withTitle: "Baixar")
        alerta.addButton(withTitle: "Depois")
        guard alerta.runModal() == .alertFirstButtonReturn else { return "Download adiado." }

        let base = "/download/v\(nova)/"
        let somas = try await obter(base + "SHA256SUMS.txt")
        let imagem = try await obter(base + nome)
        let hash = SHA256.hash(data: imagem).map { String(format: "%02x", $0) }.joined()
        let confere = String(decoding: somas, as: UTF8.self).split(whereSeparator: \.isNewline).contains {
            $0.split(whereSeparator: \.isWhitespace).map(String.init) == [hash, nome]
        }
        guard confere else { return "O instalador falhou na verificação de integridade. Tente novamente." }
        let pasta = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: pasta, withIntermediateDirectories: true)
        let arquivo = pasta.appendingPathComponent(nome)
        try imagem.write(to: arquivo, options: .atomic)
        guard NSWorkspace.shared.open(arquivo) else { throw URLError(.cannotOpenFile) }
        return "Encerre o Dita.se e arraste a nova versão para Aplicativos no Finder."
    }
}
