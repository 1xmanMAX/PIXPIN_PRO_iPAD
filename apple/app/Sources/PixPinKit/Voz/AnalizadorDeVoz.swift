// **La transcripcion nativa de iOS 26** (`SpeechAnalyzer` con
// `SpeechTranscriber`): en el aparato, sin limite de un minuto, con puntos y
// con cuando suena cada palabra. El modelo del idioma lo baja iOS solo la
// primera vez (con internet); despues, sin conexion. Sin el (iOS 18, un
// aparato que no lo lleva o un idioma que no tiene), `TranscriptorVoz` usa el
// reconocedor de siempre.

import AVFoundation
import CoreMedia
import Foundation
import PixPinCore
import Speech

enum AnalizadorDeVoz {
    /// Si pasa a texto ese idioma en este aparato.
    static func entiende(_ idioma: Locale) async -> Bool {
        #if compiler(>=6.2)
        if #available(iOS 26.0, *) { return await suIdioma(idioma) != nil }
        #endif
        return false
    }

    /// Pasa `url` a texto, palabra a palabra. `nil`: aqui no se puede.
    static func transcribir(_ url: URL, idioma: Locale) async throws -> TranscriptorVoz.Reconocido? {
        #if compiler(>=6.2)
        if #available(iOS 26.0, *) {
            guard let suyo = await suIdioma(idioma) else { return nil }
            return try await conElAnalizador(url, idioma: suyo)
        }
        #endif
        return nil
    }

    /// Las palabras de un trozo reconocido: lo que va sin tiempo (un punto
    /// suelto) se pega a la de delante.
    static func juntar(_ trozos: [(desde: Double, hasta: Double, texto: String)?], sueltos: [String]) -> [(desde: Double, dura: Double, texto: String)] {
        var v: [(desde: Double, dura: Double, texto: String)] = []
        for (t, suelto) in zip(trozos, sueltos) {
            if let t {
                let texto = t.texto.trimmingCharacters(in: .whitespacesAndNewlines)
                if !texto.isEmpty { v.append((t.desde, max(0.02, t.hasta - t.desde), texto)) }
            } else {
                let texto = suelto.trimmingCharacters(in: .whitespacesAndNewlines)
                if !texto.isEmpty, !v.isEmpty { v[v.count - 1].texto += texto }
            }
        }
        return v
    }

    #if compiler(>=6.2)
    @available(iOS 26.0, *)
    static func suIdioma(_ l: Locale) async -> Locale? {
        guard SpeechTranscriber.isAvailable else { return nil }
        return await SpeechTranscriber.supportedLocale(equivalentTo: l)
    }

    /// Las palabras de un resultado, con cuando suenan y lo seguro que esta.
    @available(iOS 26.0, *)
    static func palabras(_ t: AttributedString) -> [PalabraOida] {
        var trozos: [(desde: Double, hasta: Double, texto: String)?] = []
        var sueltos: [String] = []
        var seguras: [Double] = []
        for run in t.runs {
            let texto = String(t[run.range].characters)
            sueltos.append(texto)
            let hay = !texto.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            if let rango = run[AttributeScopes.SpeechAttributes.TimeRangeAttribute.self] {
                trozos.append((rango.start.seconds, rango.end.seconds, texto))
                if hay { seguras.append(run[AttributeScopes.SpeechAttributes.ConfidenceAttribute.self].map { Double($0) } ?? 0.5) }
            } else {
                trozos.append(nil)
            }
        }
        let v = juntar(trozos, sueltos: sueltos)
        return v.enumerated().map { i, x in
            PalabraOida(desdeMs: Int64((x.desde * 1000).rounded()), hastaMs: Int64(((x.desde + x.dura) * 1000).rounded()),
                        texto: x.texto, pegada: false, confianza: i < seguras.count ? seguras[i] : 0.5)
        }
    }

    @available(iOS 26.0, *)
    private static func conElAnalizador(_ url: URL, idioma: Locale) async throws -> TranscriptorVoz.Reconocido {
        let t = SpeechTranscriber(locale: idioma, transcriptionOptions: [], reportingOptions: [],
                                  attributeOptions: [.audioTimeRange, .transcriptionConfidence])
        if let bajar = try await AssetInventory.assetInstallationRequest(supporting: [t]) {
            try await bajar.downloadAndInstall()
        }
        let fichero = try AVAudioFile(forReading: url)
        let analizador = SpeechAnalyzer(modules: [t])
        // Lo que sale se recoge a la vez que se analiza.
        let recogida = Task { () throws -> TranscriptorVoz.Reconocido in
            var todas: [PalabraOida] = []
            for try await r in t.results { todas += palabras(r.text) }
            return .init(palabras: todas)
        }
        do {
            if let fin = try await analizador.analyzeSequence(from: fichero) {
                try await analizador.finalizeAndFinish(through: fin)
            } else {
                await analizador.cancelAndFinishNow()
            }
        } catch {
            recogida.cancel()
            throw error
        }
        return try await recogida.value
    }
    #endif
}
