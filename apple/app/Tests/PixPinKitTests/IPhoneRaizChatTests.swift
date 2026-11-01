import CoreGraphics
import XCTest
@testable import PixPinKit

/// La raiz y el chat en el iPhone: el argumento de arranque de las capturas,
/// que pestana toca a cada seccion y las medidas de la burbuja estrecha.
final class IPhoneRaizChatTests: XCTestCase {
    func testElArranquePideCadaSeccion() {
        for s in Seccion.allCases {
            let r = Seccion.deArranque(s.rawValue)
            XCTAssertEqual(r?.seccion, s)
            XCTAssertEqual(r?.funciones, false)
        }
    }

    func testFuncionesEsProyectosConSuPestana() {
        let r = Seccion.deArranque("funciones")
        XCTAssertEqual(r?.seccion, .proyectos)
        XCTAssertEqual(r?.funciones, true)
    }

    func testElArranqueNoMiraMayusculasNiTildes() {
        XCTAssertEqual(Seccion.deArranque("Galería")?.seccion, .galeria)
        XCTAssertEqual(Seccion.deArranque(" AJUSTES ")?.seccion, .ajustes)
        XCTAssertEqual(Seccion.deArranque("Funciones")?.funciones, true)
    }

    func testSinArgumentoONombreRaroNoCambiaNada() {
        XCTAssertNil(Seccion.deArranque(nil))
        XCTAssertNil(Seccion.deArranque(""))
        XCTAssertNil(Seccion.deArranque("   "))
        XCTAssertNil(Seccion.deArranque("ventanas"))
    }

    func testLasPrincipalesVanEnSuPestanaYLasDemasEnMas() {
        XCTAssertEqual(PestanaCompacta.de(.proyectos), .seccion(.proyectos))
        XCTAssertEqual(PestanaCompacta.de(.galeria), .seccion(.galeria))
        XCTAssertEqual(PestanaCompacta.de(.tareas), .seccion(.tareas))
        XCTAssertEqual(PestanaCompacta.de(.buscar), .seccion(.buscar))
        for s in [Seccion.timeline, .lecciones, .asistente, .aparatos, .ajustes] {
            XCTAssertEqual(PestanaCompacta.de(s), .mas)
        }
        XCTAssertEqual(PestanaCompacta.de(nil), .mas)
    }

    func testCabenEnLaBarraDePestanas() {
        // Cuatro y «Más»: lo que cabe en la barra de un iPhone sin que iOS
        // ponga su propio «Más».
        XCTAssertLessThanOrEqual(Seccion.principalesCompactas.count + 1, 5)
        // Todas se alcanzan: en su pestana o en «Más».
        XCTAssertEqual(Set(Seccion.allCases.map { PestanaCompacta.de($0) }).count,
                       Seccion.principalesCompactas.count + 1)
    }

    func testSoloAjustesYAparatosTraenSuPila() {
        XCTAssertEqual(Seccion.allCases.filter(\.tienePilaPropia), [.aparatos, .ajustes])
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
