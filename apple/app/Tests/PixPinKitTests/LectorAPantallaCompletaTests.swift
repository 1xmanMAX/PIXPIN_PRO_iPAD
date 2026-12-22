// En el iPhone el PDF llega de borde a borde: las hojas empiezan debajo de la
// pastilla, pasan por detras al leer, y saltar a una no la deja tapada.

@testable import PixPinKit
import PDFKit
import XCTest

@MainActor
final class LectorAPantallaCompletaTests: XCTestCase {
    private func documento(hojas: Int) throws -> PDFDocument {
        let r = UIGraphicsPDFRenderer(bounds: CGRect(x: 0, y: 0, width: 595, height: 842))
        let datos = r.pdfData { c in
            for i in 0 ..< hojas {
                c.beginPage()
                ("Hoja \(i)" as NSString).draw(at: CGPoint(x: 40, y: 40))
            }
        }
        return try XCTUnwrap(PDFDocument(data: datos))
    }

    func testLasHojasEmpiezanBajoLaPastillaYPasanPorDetras() throws {
        let v = PDFViewLectorIPad(frame: CGRect(x: 0, y: 0, width: 375, height: 667))
        v.displayMode = .singlePageContinuous
        v.autoScales = true
        v.pastilla = 100
        v.document = try documento(hojas: 6)
        v.layoutIfNeeded()
        let d = try XCTUnwrap(v.hojas)
        XCTAssertEqual(d.contentInset.top, 100)
        XCTAssertEqual(d.frame.minY, 0, "la vista llega hasta arriba")
        // Saltar a una hoja la deja a la vista, no detras de la pastilla.
        let hoja = try XCTUnwrap(v.document?.page(at: 3))
        v.go(to: hoja)
        let b = hoja.bounds(for: v.displayBox)
        XCTAssertGreaterThanOrEqual(v.convert(CGPoint(x: b.minX, y: b.maxY), from: hoja).y, 98)
        // A pantalla completa del todo, sin hueco.
        v.pastilla = 0
        v.layoutIfNeeded()
        XCTAssertEqual(d.contentInset.top, 0)
    }
}
