// Los visores en el iPhone, como Android (tanda «como Android», 1-nov): lo
// puro de cuando se ven las barras, donde cae el desplegable de un grupo
// con la barra del lienzo abajo y la medida del 3D.

import CoreGraphics
import PixPinCore
@testable import PixPinKit
import XCTest

final class IPhoneVisoresTests: XCTestCase {
    // MARK: Las barras a la vista

    func testLasBarrasSeEsconden() {
        XCTAssertTrue(BarrasALaVista.visibles(aLaVista: true, enModo: false, cargando: false))
        XCTAssertFalse(BarrasALaVista.visibles(aLaVista: false, enModo: false, cargando: false))
    }

    func testConUnModoOCargandoSeVenSiempre() {
        // Acotando, anotando o con marcos se sale con ellas: no se van.
        XCTAssertTrue(BarrasALaVista.visibles(aLaVista: false, enModo: true, cargando: false))
        XCTAssertTrue(BarrasALaVista.visibles(aLaVista: false, enModo: false, cargando: true))
    }

    // MARK: El desplegable de un grupo

    @MainActor func testElDesplegableVaDebajoSiCabe() {
        // Barra arriba (el iPad): debajo del boton.
        let r = CGRect(x: 10, y: 60, width: 40, height: 40)
        let y = MenuGrupoLienzo.arriba(de: r, filas: 4, alto: 800)
        XCTAssertEqual(y, r.maxY + MedidasBarraLienzo.relleno + MedidasBarraLienzo.bajoLaBarra)
    }

    @MainActor func testConLaBarraAbajoElDesplegableVaEncima() {
        // Barra abajo (el iPhone, 667 de alto): el menu acaba encima del boton.
        let r = CGRect(x: 10, y: 600, width: 40, height: 40)
        let y = MenuGrupoLienzo.arriba(de: r, filas: 4, alto: 667)
        let menu: CGFloat = 4 * MedidasBarraLienzo.filaMenu + 3 + 2 * MedidasBarraLienzo.rellenoMenu
        XCTAssertLessThan(y + menu, r.minY)
        XCTAssertGreaterThanOrEqual(y, 0)
    }

    // MARK: Medir en 3D

    func testLaDistanciaEntreDosPuntos() {
        let a = Punto3d(x: 0, y: 0, z: 0)
        let b = Punto3d(x: 3, y: 4, z: 12)
        XCTAssertEqual(VisorModelo3D.distancia(a, b), 13, accuracy: 1e-9)
        XCTAssertEqual(VisorModelo3D.distancia(b, b), 0, accuracy: 1e-12)
    }
}
