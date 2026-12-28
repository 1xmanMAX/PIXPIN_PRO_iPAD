// **Hablar con PinDesk por Siri, con la voz de Siri** (el usuario,
// 28-dic-2026). Apple no presta la voz de Siri a las apps
// (`AVSpeechSynthesizer` no la da), pero lo que contesta un atajo lo dice Siri
// con la suya: «Oye Siri, pregunta a PinDesk», se pregunta y sigue la charla,
// sin abrir la app.
//
// Contesta la misma IA que en «Llamar a la IA» (`Nucleo.llamadaIa`): frases
// cortas, recuerda lo dicho y mira las tareas. Lo que se le pide hacer lo hace
// el asistente al acabar, en su chat.

import Foundation
import PixPinCore

@MainActor
final class CharlaConSiri {
    private let nucleo: Nucleo
    private let llamada: LlamadaIa
    private let empezo = Date()

    /// Las vueltas que da como mucho.
    static let vueltas = 12

    static func empezar(nucleo: Nucleo) async throws -> CharlaConSiri {
        ModeloAsistente.instalarLaNube()
        let a = try? nucleo.ajustes()
        let ajustes = AjustesIa(motor: a?.asistenteMotor ?? "", pensar: false,
                                documentosALaNube: a?.asistenteDocumentosALaNube ?? "")
        let idioma = Lengua.catalogo.nombreDelIdioma()
        let (nombre, adios, repite) = (Lengua.t("llamada-ia-nombre"), Lengua.t("llamada-ia-adios"), Lengua.t("llamada-ia-repite"))
        let desfase = desfaseLocalMs()
        let l = try await Task.detached(priority: .userInitiated) {
            try nucleo.llamadaIa(nombre: nombre, recado: nil, laPidio: true, ajustes: ajustes,
                                 idioma: idioma, adios: adios, repite: repite, desfaseMs: desfase)
        }.value
        return CharlaConSiri(nucleo: nucleo, llamada: l)
    }

    private init(nucleo: Nucleo, llamada: LlamadaIa) {
        self.nucleo = nucleo
        self.llamada = llamada
    }

    /// La respuesta entera a `frase`: Siri la dice de una vez.
    func contestar(_ frase: String) async throws -> String {
        let l = llamada
        return try await withCheckedThrowingContinuation { c in
            DispatchQueue.global(qos: .userInitiated).async {
                let juntas = FrasesJuntas()
                l.oir(frase: frase)
                c.resume(with: Result {
                    try l.contestar(frases: juntas)
                    return juntas.texto
                })
            }
        }
    }

    /// Si ya se despidieron.
    func acabada(tras frase: String) -> Bool { llamada.terminada() || Self.esDespedida(frase) }

    static func esDespedida(_ frase: String) -> Bool {
        let t = frase.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: nil)
            .trimmingCharacters(in: CharacterSet.alphanumerics.inverted)
        return ["no", "nada", "nada mas", "no gracias", "gracias", "adios", "listo", "ya esta", "eso es todo", "hasta luego", "chao"]
            .contains(t.replacingOccurrences(of: ",", with: ""))
    }

    /// Al acabar: si se pidio hacer algo, al chat «Asistente», que lo hace. Con
    /// la app cerrada, en cuanto se abra.
    func colgar() async {
        guard llamada.hablo() else { return }
        let (l, segundos) = (llamada, UInt64(max(0, Date().timeIntervalSince(empezo))))
        let pedido = await Task.detached(priority: .utility) { l.alColgar(segundos: segundos) }.value
        guard let pedido else { return }
        if let almacen = HacerPedidos.compartidos.almacenDeLaApp {
            await Self.mandar(pedido, almacen)
        } else {
            UserDefaults.standard.set((UserDefaults.standard.stringArray(forKey: clave) ?? []) + [pedido], forKey: clave)
        }
    }

    private static let clave = "pindesk.siri.porHacer"
    private var clave: String { Self.clave }

    /// Lo que se pidio con la app cerrada.
    static func hacerLoPendiente(_ almacen: Almacen) {
        guard let v = UserDefaults.standard.stringArray(forKey: clave), !v.isEmpty else { return }
        UserDefaults.standard.removeObject(forKey: clave)
        Task { for p in v { await mandar(p, almacen) } }
    }

    static func mandar(_ pedido: String, _ almacen: Almacen) async {
        let nucleo = almacen.nucleo
        guard let chat = try? await Task.detached(operation: { try nucleo.chatAsistente() }).value else { return }
        await almacen.cargarChats()
        if let m = await almacen.escribir(nota: pedido, en: chat.id) {
            _ = AsistenteEnElChat.compartido.alEnviar([m], chat: chat.id, almacen: almacen)
        }
    }
}

/// Las frases de una respuesta, juntas.
private final class FrasesJuntas: FrasesDeLlamada, @unchecked Sendable {
    private let candado = NSLock()
    private var frases: [String] = []
    var texto: String {
        candado.lock()
        defer { candado.unlock() }
        return frases.joined(separator: " ")
    }
    func frase(texto: String) {
        candado.lock()
        frases.append(texto.trimmingCharacters(in: .whitespacesAndNewlines))
        candado.unlock()
    }
    func mirando() {}
}
