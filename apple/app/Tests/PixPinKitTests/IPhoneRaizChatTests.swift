import CoreGraphics
import XCTest
@testable import PixPinKit

/// La raiz y el chat en el iPhone: el argumento de arranque de las capturas,
/// la pila de la pantalla principal (como Android) y las medidas de la
/// burbuja estrecha.
final class IPhoneRaizChatTests: XCTestCase {
    func testElArranquePideCadaPantalla() {
        // Las empujadas desde Funciones: con Funciones debajo.
        for s in [Seccion.tareas, .galeria, .timeline, .lecciones] {
            XCTAssertEqual(Seccion.deArranque(s.rawValue), PedidoDeArranque(seccion: s, funciones: true))
        }
        XCTAssertEqual(Seccion.deArranque("aparatos"), PedidoDeArranque(seccion: .aparatos))
        XCTAssertEqual(Seccion.deArranque("ajustes"), PedidoDeArranque(seccion: .ajustes))
        XCTAssertEqual(Seccion.deArranque("proyectos"), PedidoDeArranque())
    }

    func testLosNombresNuevosDeLasCapturas() {
        XCTAssertEqual(Seccion.deArranque("funciones"), PedidoDeArranque(funciones: true))
        XCTAssertEqual(Seccion.deArranque("chat"), PedidoDeArranque(chat: .primero))
        XCTAssertEqual(Seccion.deArranque("buscar-abierto"), PedidoDeArranque(buscando: true))
        // «buscar» es la lupa abierta (ya no hay pantalla de Buscar).
        XCTAssertEqual(Seccion.deArranque("buscar"), PedidoDeArranque(buscando: true))
        // El Asistente es un chat de la lista.
        XCTAssertEqual(Seccion.deArranque("asistente"), PedidoDeArranque(chat: .asistente))
    }

    func testElArranqueNoMiraMayusculasNiTildes() {
        XCTAssertEqual(Seccion.deArranque("Galería")?.seccion, .galeria)
        XCTAssertEqual(Seccion.deArranque(" AJUSTES ")?.seccion, .ajustes)
        XCTAssertEqual(Seccion.deArranque("Funciones")?.funciones, true)
        XCTAssertEqual(Seccion.deArranque("Buscar-Abierto")?.buscando, true)
    }

    func testSinArgumentoONombreRaroNoCambiaNada() {
        XCTAssertNil(Seccion.deArranque(nil))
        XCTAssertNil(Seccion.deArranque(""))
        XCTAssertNil(Seccion.deArranque("   "))
        XCTAssertNil(Seccion.deArranque("ventanas"))
    }

    func testBuscarYAsistenteSeReconducen() {
        XCTAssertEqual(Seccion.buscar.reconducida, PedidoDeArranque(buscando: true))
        XCTAssertEqual(Seccion.asistente.reconducida, PedidoDeArranque(chat: .asistente))
        for s in Seccion.allCases where s != .buscar && s != .asistente {
            XCTAssertNil(s.reconducida, "\(s)")
        }
    }

    func testSeEmpujanLasDeFuncionesYAjustesYAparatosTraenSuPila() {
        XCTAssertEqual(Seccion.allCases.filter(\.seEmpuja), [.galeria, .timeline, .tareas, .lecciones, .mesa])
        XCTAssertEqual(Seccion.allCases.filter(\.tienePilaPropia), [.aparatos, .ajustes])
        // Nada es las dos cosas.
        XCTAssertTrue(Seccion.allCases.allSatisfy { !($0.seEmpuja && $0.tienePilaPropia) })
    }

    func testLasEmpujadasTraenSuCabeceraConElVolver() {
        // Todas las de Funciones esconden la barra del sistema: el «‹» va en
        // su `Cabecera`, sin titulo repetido.
        for s in Seccion.allCases where s.seEmpuja {
            XCTAssertTrue(s.traeCabeceraPropia, "\(s)")
        }
        // Ajustes y Aparatos llevan su barra (en su hoja).
        XCTAssertFalse(Seccion.ajustes.traeCabeceraPropia)
        XCTAssertFalse(Seccion.aparatos.traeCabeceraPropia)
    }

    func testLaPilaSaleDelChatYLaSeccion() {
        XCTAssertEqual(PasoPrincipal.camino(seccion: .proyectos, chat: nil), [])
        XCTAssertEqual(PasoPrincipal.camino(seccion: nil, chat: "a"), [.chat("a")])
        XCTAssertEqual(PasoPrincipal.camino(seccion: .tareas, chat: nil), [.seccion(.tareas)])
        // Del chat a Tareas: Tareas encima del chat.
        XCTAssertEqual(PasoPrincipal.camino(seccion: .tareas, chat: "a"), [.chat("a"), .seccion(.tareas)])
        // Ajustes y Aparatos van en su hoja, no en la pila.
        XCTAssertEqual(PasoPrincipal.camino(seccion: .ajustes, chat: "a"), [.chat("a")])
        XCTAssertEqual(PasoPrincipal.camino(seccion: .aparatos, chat: nil), [])
    }

    func testVolverAtrasDejaLoQueQuedaEnLaPila() {
        let todo = PasoPrincipal.camino(seccion: .tareas, chat: "a")
        let e1 = PasoPrincipal.estado(de: Array(todo.dropLast()))
        XCTAssertEqual(e1.seccion, .proyectos)
        XCTAssertEqual(e1.chat, "a")
        let e0 = PasoPrincipal.estado(de: [])
        XCTAssertEqual(e0.seccion, .proyectos)
        XCTAssertNil(e0.chat)
        let e2 = PasoPrincipal.estado(de: todo)
        XCTAssertEqual(e2.seccion, .tareas)
        XCTAssertEqual(e2.chat, "a")
    }

    @MainActor
    func testUnaFuncionSeEmpujaEncimaDeFunciones() {
        let nav = Navegacion()
        nav.abrirFuncion(.galeria)
        XCTAssertEqual(nav.seccion, .galeria)
        XCTAssertTrue(nav.enFunciones)
        nav.atender(PedidoDeArranque(buscando: true))
        XCTAssertEqual(nav.seccion, .proyectos)
        XCTAssertFalse(nav.enFunciones)
        XCTAssertTrue(nav.buscando)
        nav.atender(PedidoDeArranque(chat: .asistente))
        XCTAssertEqual(nav.chatPedido, .asistente)
    }

    func testLaBurbujaEnElIPhoneNoPasaDel86PorCiento() {
        // iPhone SE: 375 menos los 12 + 12 de los lados.
        let ancho = MedidasChatCompacto.anchoBurbuja(anchoChat: 351, f: 1)
        XCTAssertEqual(ancho, 351 * 0.86, accuracy: 0.01)
        // Ancho de sobra: la de siempre (560 por la escala).
        XCTAssertEqual(MedidasChatCompacto.anchoBurbuja(anchoChat: 2000, f: 1), 560)
        XCTAssertEqual(MedidasChatCompacto.anchoBurbuja(anchoChat: 2000, f: 1.5), 840)
        // Sin medir aun: la de siempre.
        XCTAssertEqual(MedidasChatCompacto.anchoBurbuja(anchoChat: 0, f: 1), 560)
    }

    func testLaFotoCabeEnLaBurbuja() {
        // Sin tope (el iPad): el lado de siempre.
        XCTAssertEqual(MedidasChatCompacto.ladoFoto(escala: 1, tope: .infinity), 260)
        // En el iPhone a 150 %, no se sale de la burbuja.
        let tope = MedidasChatCompacto.anchoBurbuja(anchoChat: 351, f: 1.5)
        let lado = MedidasChatCompacto.ladoFoto(escala: 1.5, tope: tope)
        XCTAssertLessThanOrEqual(lado, tope)
        XCTAssertGreaterThanOrEqual(lado, 120)
        // En el iPad, a la escala que sea, como siempre.
        XCTAssertEqual(MedidasChatCompacto.ladoFoto(escala: 2, tope: 560 * 2), 520)
    }
}
