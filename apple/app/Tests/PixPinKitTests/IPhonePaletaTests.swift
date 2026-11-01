// Los colores de `Paleta.v2` y de las ventanitas de la voz siguen al modo
// del sistema (1-nov): de noche los de Windows, de dia sus pares claros.

import SwiftUI
import UIKit
@testable import PixPinKit
import XCTest

final class IPhonePaletaTests: XCTestCase {
    /// El `0xRRGGBB` y la transparencia de un color en un modo.
    private func hex(_ color: Color, _ estilo: UIUserInterfaceStyle) -> (UInt32, CGFloat) {
        let resuelto = UIColor(color).resolvedColor(with: UITraitCollection(userInterfaceStyle: estilo))
        var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
        resuelto.getRed(&r, green: &g, blue: &b, alpha: &a)
        let v = (UInt32((r * 255).rounded()) << 16) | (UInt32((g * 255).rounded()) << 8) | UInt32((b * 255).rounded())
        return (v, a)
    }

    func testFondoDeNocheEsElDeWindowsYDeDiaElClaro() {
        XCTAssertEqual(hex(Paleta.v2.fondo, .dark).0, 0x1C1C1E)
        XCTAssertEqual(hex(Paleta.v2.fondo, .light).0, 0xF2F2F7)
        XCTAssertEqual(hex(Paleta.v2.texto, .dark).0, 0xF5F5F7)
        XCTAssertEqual(hex(Paleta.v2.texto, .light).0, 0x1C1C1E)
        XCTAssertEqual(hex(Paleta.v2.acento, .light).0, 0x007AFF)
    }

    func testLaLineaLlevaSuTransparenciaEnCadaModo() {
        let noche = hex(Paleta.v2.linea, .dark)
        let dia = hex(Paleta.v2.linea, .light)
        XCTAssertEqual(noche.0, 0xFFFFFF)
        XCTAssertEqual(noche.1, 0.07, accuracy: 0.01)
        XCTAssertEqual(dia.0, 0x000000)
        XCTAssertEqual(dia.1, 0.08, accuracy: 0.01)
    }

    func testLasVentanitasDeLaVozCambianDeFondo() {
        XCTAssertEqual(hex(ColoresVoz.fondo, .dark).0, 0x121316)
        XCTAssertNotEqual(hex(ColoresVoz.fondo, .light).0, 0x121316)
    }
}
