// Los visores a pantalla completa mientras se mueven y las herramientas del
// lienzo encima de un documento.

import PixPinCore
@testable import PixPinKit
import UIKit
import XCTest

final class PantallaCompletaTests: XCTestCase {
    // MARK: Moverse y quedarse quieto

    @MainActor func testAlMoverseSeVaYAlPararVuelve() {
        let q = QuietudDelVisor()
        var cambios: [Bool] = []
        let vuelve = expectation(description: "quieto otra vez")
        q.alCambiar = { m in
            cambios.append(m)
            if !m { vuelve.fulfill() }
        }
        XCTAssertFalse(q.moviendo)
        q.movido()
        q.movido()
        XCTAssertTrue(q.moviendo)
        wait(for: [vuelve], timeout: 3)
        XCTAssertFalse(q.moviendo)
        XCTAssertEqual(cambios, [true, false])
    }

    @MainActor func testUnToqueLoDejaVerYa() {
        let q = QuietudDelVisor()
        q.movido()
        q.tocado()
        XCTAssertFalse(q.moviendo)
    }

    // MARK: El hueco de las barras

    @MainActor func testElHuecoDejaElPrincipioALaVista() {
        let s = UIScrollView(frame: CGRect(x: 0, y: 0, width: 300, height: 400))
        s.contentSize = CGSize(width: 300, height: 4000)
        s.ponerHueco(arriba: 100, abajo: 34)
        XCTAssertEqual(s.contentOffset.y, -100)
        // A media lectura no se mueve nada.
        s.contentOffset.y = 900
        s.ponerHueco(arriba: 60, abajo: 34)
        XCTAssertEqual(s.contentOffset.y, 900)
        XCTAssertEqual(s.contentInset.top, 60)
    }

    // MARK: Las tintas sobre un documento

    func testLaBarraDelDocumentoLlevaLasHerramientasDelLienzo() {
        let barra = HerramientasDeTinta.barra
        XCTAssertGreaterThan(barra.count, 6)
        XCTAssertFalse(barra.contains(.piezas))
        XCTAssertFalse(barra.contains(.herramienta("imagen")))
        XCTAssertTrue(HerramientasDeTinta.queNoSirven.isSuperset(of: ["mosaico", "lupa", "laser", "imagen"]))
    }

    func testQueDibujaYQueLlevaTiradores() {
        XCTAssertTrue(HerramientasDeTinta.dibuja("lapiz"))
        XCTAssertFalse(HerramientasDeTinta.dibuja("leer"))
        XCTAssertFalse(HerramientasDeTinta.dibuja("borrador"))
        XCTAssertFalse(HerramientasDeTinta.conTiradores("lapiz"))
        XCTAssertFalse(HerramientasDeTinta.conTiradores("leer"))
        XCTAssertTrue(HerramientasDeTinta.conTiradores("rectangulo"))
    }

    func testElColorDePartida() {
        XCTAssertEqual(HerramientasDeTinta.color(de: "lapiz").r, ColorTinta.todos[0].r)
        XCTAssertEqual(HerramientasDeTinta.color(de: "resaltador").r, ColorTinta.todos[4].r)
    }

    func testCadaCambioDeEstiloConSuClase() {
        XCTAssertEqual(HerramientasDeTinta.clase(.opacidad(valor: 50)), "opacidad")
        XCTAssertEqual(HerramientasDeTinta.clase(.rugosidad(valor: 1)), "rugosidad")
    }
}
