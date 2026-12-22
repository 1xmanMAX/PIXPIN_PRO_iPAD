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

    /// PDFKit la dejaba arriba del todo en el iPad, detras de la pastilla.
    func testAlAbrirLaPrimeraHojaBajaDeLaPastilla() throws {
        let v = PDFViewLectorIPad(frame: CGRect(x: 0, y: 0, width: 1032, height: 1376))
        v.displayMode = .singlePageContinuous
        v.autoScales = true
        v.pastilla = 90
        v.document = try documento(hojas: 6)
        v.layoutIfNeeded()
        let d = try XCTUnwrap(v.hojas)
        d.contentOffset.y = 0
        v.empezarArriba(1)
        XCTAssertEqual(d.contentOffset.y, -90, accuracy: 0.5)
        // Ni unos puntos mas abajo.
        d.contentOffset.y = 18
        v.empezarArriba(1)
        XCTAssertEqual(d.contentOffset.y, -90, accuracy: 0.5)
        // A media lectura no se toca.
        d.contentOffset.y = 700
        v.empezarArriba(1)
        XCTAssertEqual(d.contentOffset.y, 700, accuracy: 0.5)
    }

    /// En una ventana y dejando que PDFKit se coloque del todo.
    func testEnUnaVentanaAcabaDebajoDeLaPastilla() throws {
        let w = UIWindow(frame: CGRect(x: 0, y: 0, width: 1032, height: 1376))
        let c = UIViewController()
        w.rootViewController = c
        w.isHidden = false
        defer { w.isHidden = true }
        let v = PDFViewLectorIPad(frame: CGRect(x: 0, y: 0, width: 400, height: 400))
        v.displayMode = .singlePageContinuous
        v.autoScales = true
        v.pastilla = 58
        v.document = try documento(hojas: 6)
        c.view.addSubview(v)
        v.layoutIfNeeded()
        v.empezarArriba()
        v.frame = c.view.bounds
        RunLoop.main.run(until: Date().addingTimeInterval(3.5))
        let hoja = try XCTUnwrap(v.document?.page(at: 0))
        let b = hoja.bounds(for: v.displayBox)
        let y = v.convert(CGPoint(x: b.minX, y: b.maxY), from: hoja).y
        XCTAssertGreaterThanOrEqual(y, v.tapado - 2)
        XCTAssertLessThan(y, v.tapado + 40)
    }
}
