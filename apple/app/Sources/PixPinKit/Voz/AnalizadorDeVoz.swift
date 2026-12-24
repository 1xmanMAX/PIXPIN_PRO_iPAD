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
    private static func suIdioma(_ l: Locale) async -> Locale? {
        guard SpeechTranscriber.isAvailable else { return nil }
        return await SpeechTranscriber.supportedLocale(equivalentTo: l)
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
            var segmentos: [SegmentoVoz] = []
            var suma = 0.0, cuantas = 0
            for try await r in t.results {
                var trozos: [(desde: Double, hasta: Double, texto: String)?] = []
                var sueltos: [String] = []
                for run in r.text.runs {
                    let texto = String(r.text[run.range].characters)
                    sueltos.append(texto)
                    if let rango = run[AttributeScopes.SpeechAttributes.TimeRangeAttribute.self] {
                        trozos.append((rango.start.seconds, rango.end.seconds, texto))
                    } else {
                        trozos.append(nil)
                    }
                    if let c = run[AttributeScopes.SpeechAttributes.ConfidenceAttribute.self] {
                        suma += Double(c)
                        cuantas += 1
                    }
                }
                segmentos += TranscriptorVoz.segmentos(juntar(trozos, sueltos: sueltos))
            }
            return .init(segmentos: segmentos, confianza: cuantas > 0 ? suma / Double(cuantas) : 0)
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
