// Lo que flota sobre la app se queda los toques de sus tarjetas y deja pasar
// los demas. En iOS 26 la ✕ de los widgets no respondia: el toque se perdia.

@testable import PixPinKit
import SwiftUI
import XCTest

@MainActor
final class VentanaQueDejaPasarTests: XCTestCase {
    func testLaTarjetaSeQuedaSusToquesYLoDemasPasa() async throws {
        let escena = try XCTUnwrap(ArribaUIKit.escena())
        let v = VentanaQueDejaPasar(windowScene: escena)
        v.frame = CGRect(x: 0, y: 0, width: 375, height: 667)
        // Una tarjeta de 200 × 100 en el centro, con un boton y un texto.
        v.poner(
            VStack {
                Button("x") {}.buttonStyle(.plain)
                Text("Hoy")
            }
            .frame(width: 200, height: 100)
            .background(Color.white)
            .seQuedaLosToques()
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .ignoresSafeArea()
        )
        v.isHidden = false
        defer { v.isHidden = true }
        let centro = CGPoint(x: v.bounds.midX, y: v.bounds.midY)
        for _ in 0 ..< 40 where !v.zonas.contienen(centro) {
            v.layoutIfNeeded()
            try await Task.sleep(for: .milliseconds(50))
        }
        XCTAssertNotNil(v.hitTest(centro, with: nil), "el centro de la tarjeta")
        XCTAssertNotNil(v.hitTest(CGPoint(x: centro.x + 80, y: centro.y + 30), with: nil), "su borde")
        XCTAssertNil(v.hitTest(CGPoint(x: 20, y: 40), with: nil), "fuera de la tarjeta")
    }

    func testUnaTarjetaQueSeVaDejaPasar() {
        let z = ZonasTocables()
        let id = UUID()
        z.poner(id, CGRect(x: 10, y: 10, width: 100, height: 100))
        XCTAssertTrue(z.contienen(CGPoint(x: 50, y: 50)))
        XCTAssertFalse(z.contienen(CGPoint(x: 200, y: 50)))
        z.quitar(id)
        XCTAssertFalse(z.contienen(CGPoint(x: 50, y: 50)))
    }
}
