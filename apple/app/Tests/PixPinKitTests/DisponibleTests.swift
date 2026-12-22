// **Que funciones se ven** (8-nov-2026): en la edicion completa todo, como
// antes; en la restringida, el catalogo de fabrica de Android y Windows.

import PixPinCore
@testable import PixPinKit
import XCTest

@MainActor
final class DisponibleTests: XCTestCase {
    override func setUp() { Disponible.abiertoEnPruebas = false }
    override func tearDown() { Disponible.abiertoEnPruebas = true }

    func testLaEdicionEsLaDeEdicionTxt() {
        XCTAssertTrue(["completa", "restringida"].contains(edicionDePindesk()))
        XCTAssertEqual(Disponible.completa, edicionDePindesk() == "completa")
        XCTAssertGreaterThanOrEqual(idsDeFunciones().count, 25)
    }

    func testEnLaCompletaTodoSeVeYLaRejillaEsLaDeSiempre() throws {
        try XCTSkipUnless(Disponible.completa, "solo en la edicion completa")
        for id in idsDeFunciones() {
            XCTAssertTrue(Disponible.ve(id), id)
            XCTAssertTrue(Disponible.puede(id), id)
        }
        let textos = textosDeFunciones(locale: "es-ES")
        let v = EntradaDeFunciones.visibles(textos)
        // Las del nucleo y, al final, Mesa.
        XCTAssertEqual(v.count, textos.mosaicos.count + 1)
        XCTAssertEqual(v.last?.accion, .mesa)
        XCTAssertEqual(rejillaDeFuncionesCon(ancho: 390, alto: 700, cuantos: UInt32(textos.mosaicos.count)),
                       rejillaDeFunciones(ancho: 390, alto: 700))
    }

    func testEnLaRestringidaSoloLoDeFabrica() throws {
        try XCTSkipIf(Disponible.completa, "solo en la edicion restringida")
        XCTAssertTrue(Disponible.ve(Disponible.visores))
        XCTAssertTrue(Disponible.ve(Disponible.tareas))
        XCTAssertFalse(Disponible.ve(Disponible.chats))
        XCTAssertFalse(Disponible.ve(Disponible.rielLapiz))
        // Tareas, el color del tema y «Abrir un archivo»; el asistente esta
        // oculto de fabrica desde la revision 3 del catalogo.
        let v = EntradaDeFunciones.visibles(textosDeFunciones(locale: "es-ES")).map(\.accion)
        XCTAssertEqual(v, [.nucleo(.tareas), .nucleo(.color), .abrir])
    }
}
