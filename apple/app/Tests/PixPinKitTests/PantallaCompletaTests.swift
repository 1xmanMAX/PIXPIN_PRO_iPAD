// Los visores a pantalla completa mientras se mueven y las herramientas del
// lienzo encima de un documento.

import PixPinCore
import SwiftUI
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

    // MARK: Deslizar para responder sin quitarle el dedo a la lista

    @MainActor func testSoloDeLadoSeDejaDeDesplazar() {
        // De arriba abajo, y en diagonal, es de la lista.
        XCTAssertFalse(PanDeLado.vaDeLado(CGPoint(x: 0, y: 400), .izquierda))
        XCTAssertFalse(PanDeLado.vaDeLado(CGPoint(x: -300, y: -300), .izquierda))
        XCTAssertFalse(PanDeLado.vaDeLado(CGPoint(x: -120, y: 100), .losDos))
        XCTAssertFalse(PanDeLado.vaDeLado(.zero, .losDos))
        // A la izquierda, responder; a la derecha, solo donde valen los dos.
        XCTAssertTrue(PanDeLado.vaDeLado(CGPoint(x: -300, y: 40), .izquierda))
        XCTAssertFalse(PanDeLado.vaDeLado(CGPoint(x: 300, y: 40), .izquierda))
        XCTAssertTrue(PanDeLado.vaDeLado(CGPoint(x: 300, y: 40), .losDos))
    }

    @MainActor func testElGestoDeResponderEsperaALoQueSeDesplazaDeLado() {
        let d = PanDeLado.Delegado(.izquierda)
        let tabla = UIScrollView(frame: CGRect(x: 0, y: 0, width: 200, height: 100))
        tabla.contentSize = CGSize(width: 600, height: 100)
        XCTAssertTrue(d.gestureRecognizer(UIPanGestureRecognizer(), shouldRequireFailureOf: tabla.panGestureRecognizer))
        let chat = UIScrollView(frame: CGRect(x: 0, y: 0, width: 200, height: 100))
        chat.contentSize = CGSize(width: 200, height: 3000)
        XCTAssertFalse(d.gestureRecognizer(UIPanGestureRecognizer(), shouldRequireFailureOf: chat.panGestureRecognizer))
    }

    // MARK: La barra de abajo de la lista de chats

    func testLaBarraSeEscondeBajandoYVuelveSubiendo() {
        let b = SeguidorDeLaBarra()
        func sitio(_ y: CGFloat) -> SeguidorDeLaBarra.Sitio { .init(y: y, tope: 1000) }
        XCTAssertEqual(b.seVe(sitio(0)), true)
        // Despacio, de poco en poco, tambien cuenta.
        XCTAssertNil(b.seVe(sitio(15)))
        XCTAssertEqual(b.seVe(sitio(30)), false)
        XCTAssertNil(b.seVe(sitio(300)))
        XCTAssertNil(b.seVe(sitio(290)))
        XCTAssertEqual(b.seVe(sitio(270)), true)
        // El rebote de abajo no la cambia; arriba del todo, siempre.
        XCTAssertNil(b.seVe(sitio(1020)))
        XCTAssertEqual(b.seVe(sitio(-5)), true)
        // Si todo cabe, siempre.
        XCTAssertEqual(b.seVe(.init(y: 40, tope: 0)), true)
    }

    @MainActor func testCadaAccesoDeLaBarraTieneSuNombre() {
        let h = HuecosDeLaBarra.compartidos
        XCTAssertGreaterThan(h.accesos.count, 6)
        for a in h.accesos {
            XCTAssertNotEqual(Lengua.t(a.corta), a.corta, a.id)
            XCTAssertNotEqual(Lengua.t(a.nombre), a.nombre, a.id)
        }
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

    // MARK: El modo noche del PDF

    /// El color de en medio de `v`, tal como sale en la pantalla.
    @MainActor private func color(de v: UIView) throws -> [CGFloat] {
        let f = UIGraphicsImageRendererFormat()
        f.scale = 1
        f.preferredRange = .standard
        let i = UIGraphicsImageRenderer(bounds: v.bounds, format: f).image { _ in
            v.drawHierarchy(in: v.bounds, afterScreenUpdates: true)
        }
        return try self.color(de: i)
    }

    private func color(de i: UIImage) throws -> [CGFloat] {
        let cg = try XCTUnwrap(i.cgImage)
        let c = try XCTUnwrap(CGContext(data: nil, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
                                        space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        c.draw(cg, in: CGRect(x: -cg.width / 2, y: -cg.height / 2, width: cg.width, height: cg.height))
        let px = try XCTUnwrap(c.data).assumingMemoryBound(to: UInt8.self)
        return (0 ..< 4).map { CGFloat(px[$0]) / 255 }
    }

    /// Lo blanco de una vista de UIKit (como la del PDF) sale en el papel
    /// oscuro, y un rojo sigue siendo rojo.
    @MainActor func testDeNocheSeOscureceLaVistaEntera() throws {
        struct Hoja: UIViewRepresentable {
            let c: UIColor
            func makeUIView(context: Context) -> UIView {
                let v = UIView()
                v.backgroundColor = c
                return v
            }
            func updateUIView(_ v: UIView, context: Context) {}
        }
        func pintada(_ c: UIColor, noche: Bool = true) throws -> [CGFloat] {
            let h = UIHostingController(rootView: Hoja(c: c).modifier(NocheDeLasHojas(activa: noche)).ignoresSafeArea())
            let w = UIWindow(frame: CGRect(x: 0, y: 0, width: 120, height: 120))
            w.rootViewController = h
            w.isHidden = false
            w.layoutIfNeeded()
            RunLoop.main.run(until: Date().addingTimeInterval(0.3))
            defer { w.isHidden = true }
            return try color(de: w)
        }
        // Sin una app de verdad detras no se pinta nada: no hay que mirar.
        guard try pintada(.white, noche: false)[0] > 0.9 else { throw XCTSkip("la ventana no se pinta") }
        let papel = try pintada(.white)
        for k in 0 ..< 3 { XCTAssertEqual(papel[k], TonoHojas.papelOscuro.r, accuracy: 0.06) }
        let tinta = try pintada(.black)
        XCTAssertGreaterThan(tinta[0], 0.8)
        let rojo = try pintada(UIColor(red: 0.8, green: 0.1, blue: 0.1, alpha: 1))
        XCTAssertGreaterThan(rojo[0], rojo[1] + 0.2)
    }

    /// Una pegatina se pinta al reves para que el filtro la deje como era.
    @MainActor func testLaPegatinaVuelveASuColor() throws {
        let quiero: [CGFloat] = [0.7, 0.5, 0.4]
        let f = UIGraphicsImageRendererFormat()
        f.scale = 1
        f.preferredRange = .standard
        let i = UIGraphicsImageRenderer(size: CGSize(width: 8, height: 8), format: f).image { c in
            UIColor(red: quiero[0], green: quiero[1], blue: quiero[2], alpha: 1).setFill()
            c.fill(CGRect(x: 0, y: 0, width: 8, height: 8))
        }
        let v = try color(de: NocheDeLasHojas.alReves(i))
        // Lo mismo que hace el filtro: girar el tono y el contraste.
        let luz = 0.213 * v[0] + 0.715 * v[1] + 0.072 * v[2]
        for k in 0 ..< 3 {
            let sale = (2 * luz - v[k] - 0.5) * CGFloat(NocheDeLasHojas.contraste) + 0.5
            XCTAssertEqual(sale, quiero[k], accuracy: 0.03)
        }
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
