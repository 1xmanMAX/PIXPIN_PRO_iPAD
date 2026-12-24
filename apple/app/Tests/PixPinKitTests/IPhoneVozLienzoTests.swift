// La app en el iPhone (tanda iPhone, 1-nov), lo puro de la voz, el lienzo,
// los documentos y los pines: la barra del lienzo partida entre lo que se
// ve y el «⋯», el dedo que pinta sin Pencil, los pines que no nacen mas
// grandes que la pantalla y las pestanas de Estudiar la clase.

import CoreGraphics
@testable import PixPinKit
import UIKit
import XCTest

final class IPhoneVozLienzoTests: XCTestCase {
    // MARK: La barra del lienzo

    func testEnUnIPhoneSECabenSieteBotones() {
        // 375 - 2 x 8 de borde = 359: 4 + 7 x 40 + 6 x 4 + 4 = 312; con 8, 356.
        XCTAssertEqual(BotonBarraLienzo.cuantosCaben(en: 359), 8)
        XCTAssertEqual(BotonBarraLienzo.cuantosCaben(en: 312), 7)
        XCTAssertEqual(BotonBarraLienzo.cuantosCaben(en: 311), 6)
        XCTAssertEqual(BotonBarraLienzo.cuantosCaben(en: 0), 0)
    }

    func testLaBarraCompactaNoPierdeNingunBoton() {
        let barra = BotonBarraLienzo.barraIPad
        let (vista, menu) = BotonBarraLienzo.compacta(barra, ancho: 359, extra: 2)
        XCTAssertEqual(vista.count, 6)
        XCTAssertEqual(vista.count + menu.count, barra.count)
        XCTAssertEqual(Set(vista).union(menu), Set(barra))
        // Lo esencial a la vista y en el orden de la barra.
        XCTAssertEqual(vista, [.herramienta("seleccion"), .herramienta("lapiz"), .grupo(.formas), .grupo(.nombrar),
                               .herramienta("borrador"), .deshacer])
        XCTAssertTrue(menu.contains(.rehacer))
        XCTAssertTrue(menu.contains(.figuras))
        XCTAssertFalse(barra.contains(.grupo(.sacar)), "compartir esta arriba")
    }

    func testLaBarraCompactaGuardaElOrden() {
        let barra = BotonBarraLienzo.barraIPad
        let (vista, menu) = BotonBarraLienzo.compacta(barra, ancho: 359, extra: 2)
        let posiciones = vista.compactMap { barra.firstIndex(of: $0) }
        XCTAssertEqual(posiciones, posiciones.sorted())
        let resto = menu.compactMap { barra.firstIndex(of: $0) }
        XCTAssertEqual(resto, resto.sorted())
    }

    func testEnLaCapturaCerrarSiempreSeVe() {
        let barra = BotonBarraLienzo.barraDeCaptura
        let (vista, _) = BotonBarraLienzo.compacta(barra, ancho: 200, extra: 1)
        XCTAssertEqual(vista.first, .herramienta("seleccion"))
        XCTAssertTrue(vista.contains(.salir))
        XCTAssertTrue(vista.contains(.herramienta("lapiz")))
    }

    func testSinSitioTodoVaAlMenu() {
        let barra = BotonBarraLienzo.barraIPad
        let (vista, menu) = BotonBarraLienzo.compacta(barra, ancho: 50, extra: 2)
        XCTAssertTrue(vista.isEmpty)
        XCTAssertEqual(menu, barra)
    }

    // MARK: El dedo sin Pencil

    func testUnDedoPintaYDosMueven() {
        typealias Q = QueHaceElToque
        // Un dedo, el lapiz o el raton empiezan; dos dedos a la vez, no.
        XCTAssertEqual(Q.al(trazando: false, trazaElDedo: false, esDedo: true, dedos: 1), .empieza)
        XCTAssertEqual(Q.al(trazando: false, trazaElDedo: false, esDedo: true, dedos: 2), .nada)
        XCTAssertEqual(Q.al(trazando: false, trazaElDedo: false, esDedo: false, dedos: 1), .empieza)
        // El segundo dedo deja el trazo del primero, pero no el del lapiz (la palma).
        XCTAssertEqual(Q.al(trazando: true, trazaElDedo: true, esDedo: true, dedos: 2), .cancela)
        XCTAssertEqual(Q.al(trazando: true, trazaElDedo: true, esDedo: false, dedos: 1), .releva)
        XCTAssertEqual(Q.al(trazando: true, trazaElDedo: false, esDedo: true, dedos: 1), .nada)
    }

    @MainActor func testElTrazoDelDedoNoBloqueaMoverNiAcercar() {
        let g = GestoDeTinta(target: nil, action: nil)
        let hoja = UIScrollView()
        let pellizco = UIPinchGestureRecognizer()
        hoja.panGestureRecognizer.minimumNumberOfTouches = 2
        g.trazaElDedo = true
        XCTAssertFalse(g.canPrevent(pellizco))
        XCTAssertFalse(g.canPrevent(hoja.panGestureRecognizer))
        // El de un dedo si se lo quita: ese dedo esta pintando.
        XCTAssertTrue(g.canPrevent(UITapGestureRecognizer()))
    }

    func testElDedoPintaEnUnTelefono() {
        XCTAssertTrue(DedoSinLapiz.esTelefono(modelo: "iPhone15,2"))
        XCTAssertTrue(DedoSinLapiz.esTelefono(modelo: "iPod9,1"))
        XCTAssertFalse(DedoSinLapiz.esTelefono(modelo: "iPad13,4"))
        XCTAssertFalse(DedoSinLapiz.esTelefono(modelo: "arm64"))
        XCTAssertFalse(DedoSinLapiz.esTelefono(modelo: ""))
    }

    // MARK: Los pines

    func testUnVideoNoNaceMasAnchoQueElIPhone() {
        let t = ReglasCapa.encogido(CGSize(width: 480, height: 270), area: CGSize(width: 375, height: 667))
        XCTAssertLessThanOrEqual(t.width, 375 * 0.92 + 0.5)
        // Con sus proporciones.
        XCTAssertEqual(t.width / t.height, 480.0 / 270.0, accuracy: 0.02)
    }

    func testEnElIPadNoCambia() {
        let t = CGSize(width: 480, height: 270)
        XCTAssertEqual(ReglasCapa.encogido(t, area: CGSize(width: 1024, height: 768)), t)
        XCTAssertEqual(ReglasCapa.encogido(t, area: .zero), t)
    }

    // MARK: Estudiar la clase

    func testLasPestanasDeLaClase() {
        XCTAssertEqual(PestanaDeClase.allCases, [.texto, .capturas, .marcadores])
        XCTAssertEqual(PestanaDeClase.texto.rotulo(3, 2), "Texto")
        XCTAssertEqual(PestanaDeClase.capturas.rotulo(3, 2), "Fotos · 3")
        XCTAssertEqual(PestanaDeClase.capturas.rotulo(0, 2), "Fotos")
        XCTAssertEqual(PestanaDeClase.marcadores.rotulo(3, 2), "Marcas · 2")
        XCTAssertEqual(PestanaDeClase.marcadores.rotulo(3, 0), "Marcas")
    }
}
