@testable import PixPinKit
import PixPinCore
import XCTest

/// La IA de Apple como motor del nucleo: lo que se le dice y lo que se ve. El
/// modelo de verdad no esta en el simulador de la CI.
final class IaDeAppleTests: XCTestCase {
    private func m(_ rol: String, _ texto: String, llamadas: [LlamadaDeApple] = [], de id: String? = nil) -> MensajeDeApple {
        MensajeDeApple(rol: rol, texto: texto, foto: nil, llamadas: llamadas, idLlamada: id)
    }

    func testLoHabladoVaDelanteYElPedidoEntero() {
        let v = [m("system", "eres PinDesk"), m("user", "hola"),
                 m("assistant", "", llamadas: [LlamadaDeApple(id: "a1", nombre: "consultar_tareas", argumentos: "{}")]),
                 m("tool", "dos tareas", de: "a1"), m("assistant", "Tienes dos."), m("user", "¿cuáles?")]
        let t = pedidoParaApple(v, letras: 10_000)
        XCTAssertFalse(t.contains("eres PinDesk"), "eso va en las instrucciones")
        XCTAssertTrue(t.contains("Usuario: hola\nResultado de consultar_tareas: dos tareas\nTú: Tienes dos."), t)
        XCTAssertTrue(t.hasSuffix("Ahora: ¿cuáles?"), t)
        // Sin sitio se quita lo mas viejo, nunca lo que se pide.
        let poco = pedidoParaApple(v, letras: 30)
        XCTAssertFalse(poco.contains("hola"))
        XCTAssertTrue(poco.contains("¿cuáles?"))
        XCTAssertEqual(pedidoParaApple([m("user", "hola")], letras: 5), "hola")
        // La llamada empieza ella.
        XCTAssertEqual(pedidoParaApple([m("system", "x")], letras: 100), "Empieza tú.")
    }

    @MainActor func testSiriSabeCuandoSeDespiden() {
        for t in ["No, gracias", "Nada más.", "adiós", "¡Listo!", "Gracias"] { XCTAssertTrue(CharlaConSiri.esDespedida(t), t) }
        for t in ["No sé qué tengo hoy", "apunta comprar pan", "gracias, y qué tengo mañana"] {
            XCTAssertFalse(CharlaConSiri.esDespedida(t), t)
        }
    }

    /// Los resumenes que caben los hace el aparato; lo demas, la nube.
    func testCadaCosaConSuModelo() {
        let todos: (AppleQueContesta) -> Bool = { _ in true }
        XCTAssertEqual(ModeloAsistente.quienDeApple("Resúmelo en pocas líneas", letras: 30_000, hay: todos), .aparato)
        XCTAssertEqual(ModeloAsistente.quienDeApple("Resúmelo en pocas líneas", letras: 300_000, hay: todos), .servidor, "un libro")
        XCTAssertEqual(ModeloAsistente.quienDeApple("¿Qué dice de los plazos?", letras: 3_000, hay: todos), .servidor)
        XCTAssertEqual(ModeloAsistente.quienDeApple("¿Qué dice de los plazos?", letras: 3_000) { $0 == .aparato }, .aparato)
        XCTAssertNil(ModeloAsistente.quienDeApple("Resúmelo", letras: 10) { _ in false })
        let doc = TextoDelDocumento(trozos: (1 ... 10).map { .init(sitio: "página \($0)", texto: String(repeating: "a", count: 1_000)) })
        let partes = doc.enPartes(de: 3_000)
        XCTAssertEqual(partes.map(\.count), [3, 3, 3, 1])
        XCTAssertEqual(partes.flatMap { $0 }, doc.trozos, "sin perder nada")
    }

    func testSinLaIaDeAppleNoSeOfrece() {
        // En la CI no hay modelo: ni tarjeta ni motor, y elegirla no rompe nada.
        guard !EstadoDeLaIaDeApple.hay else { return }
        XCTAssertNil(IaDeAppleIPad.compartida.puede())
        XCTAssertFalse(iaAppleConHerramientas())
        XCTAssertFalse(CabeceraDelAsistente.ofrecidos.contains { $0.id == QuienContesta.apple })
        XCTAssertNotEqual(QuienContesta.elegido("apple"), "apple")
    }
}
