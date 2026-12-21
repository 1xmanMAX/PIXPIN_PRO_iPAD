// El riel de los visores: los tres de siempre y los marcos de la hoja de
// calculo y de la pagina web.

import PDFKit
import SwiftUI
import XCTest
@testable import PixPinKit

@MainActor
final class RielIPadTests: XCTestCase {
    func testLosTresDeSiempreEnSuOrden() {
        XCTAssertEqual(TresDelRiel<EmptyView, EmptyView>.visibles(segunCatalogo: false),
                       [Disponible.rielMarcador, Disponible.rielLapiz, Disponible.rielMarco])
    }

    func testLosMarcosDeLaPaginaComoSvg() {
        let s = SvgDeTintaIPad.marcos([MarcoDoc(caja: [10, 20, 110, 70]), MarcoDoc(caja: [1, 2])])
        XCTAssertTrue(s.contains("x='10.0' y='20.0' width='100.0' height='50.0'"), s)
        XCTAssertTrue(s.contains(">1</text>"))
        XCTAssertFalse(s.contains(">2</text>"), "sin sus cuatro numeros no se pinta")
    }

    func testLasFilasDeUnTrozo() {
        XCTAssertEqual(TrozoDeHoja.tramo(desde: 0, hasta: 60, alto: 30, cuantas: 10), 0..<2)
        XCTAssertEqual(TrozoDeHoja.tramo(desde: 45, hasta: 61, alto: 30, cuantas: 10), 1..<3)
        XCTAssertEqual(TrozoDeHoja.tramo(desde: -50, hasta: 5, alto: 30, cuantas: 10), 0..<1)
        XCTAssertEqual(TrozoDeHoja.tramo(desde: 900, hasta: 990, alto: 30, cuantas: 10), 10..<10)
    }

    /// Una pagina de 200 x 400: arriba blanca y, de 100 a 200, negra.
    func testLaPaginaSeRecortaASusMarcos() throws {
        var hoja = CGRect(x: 0, y: 0, width: 200, height: 400)
        let datos = NSMutableData()
        let ctx = try XCTUnwrap(CGContext(consumer: XCTUnwrap(CGDataConsumer(data: datos as CFMutableData)),
                                          mediaBox: &hoja, nil))
        ctx.beginPDFPage(nil)
        ctx.setFillColor(UIColor.black.cgColor)
        ctx.fill(CGRect(x: 0, y: 200, width: 200, height: 100))
        ctx.endPDFPage()
        ctx.closePDF()
        let doc = try XCTUnwrap(PDFDocument(data: datos as Data))
        // En una ventana de 100 de ancho la pagina va al doble.
        let pdf = try XCTUnwrap(RecortarPaginaWeb.pdf([CGRect(x: 0, y: 55, width: 40, height: 40),
                                                       CGRect(x: 0, y: 0, width: 40, height: 40)],
                                                      de: doc, anchoCss: 100))
        let cortado = try XCTUnwrap(PDFDocument(data: pdf))
        XCTAssertEqual(cortado.pageCount, 2)
        let negra = try XCTUnwrap(cortado.page(at: 0)), blanca = try XCTUnwrap(cortado.page(at: 1))
        XCTAssertEqual(negra.bounds(for: .mediaBox).size, CGSize(width: 80, height: 80))
        XCTAssertLessThan(gris(negra), 0.1)
        XCTAssertGreaterThan(gris(blanca), 0.9)
    }

    private func gris(_ p: PDFPage) -> CGFloat {
        let c = CGContext(data: nil, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 1,
                          space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue)
        c?.setFillColor(gray: 1, alpha: 1)
        c?.fill(CGRect(x: 0, y: 0, width: 1, height: 1))
        c?.translateBy(x: -40, y: -40)
        guard let c, let b = c.data else { return .nan }
        p.draw(with: .mediaBox, to: c)
        return CGFloat(b.load(as: UInt8.self)) / 255
    }
}
