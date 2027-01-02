import PDFKit
import PixPinCore
import XCTest
@testable import PixPinKit

/// Los marcadores con nombre y los vinculos entre zonas.
@MainActor
final class VinculosYMarcadoresTests: XCTestCase {
    private func zona(_ par: String, llegada: Bool, vuelta: Bool = false, hoja: UInt32 = 0,
                      _ c: (Float, Float, Float, Float)) -> ZonaVinculada {
        ZonaVinculada(par: par, llegada: llegada, vuelta: vuelta, x0: c.0, y0: c.1, x1: c.2, y1: c.3, hoja: hoja)
    }

    func testElNombreVaConElEmoticonoYOrdenaLaLista() {
        let e = NombreDeMarca.poner("Tema 10", a: "⭐")
        XCTAssertEqual(NombreDeMarca.partes(e).emoji, "⭐")
        XCTAssertEqual(NombreDeMarca.partes(e).nombre, "Tema 10")
        XCTAssertEqual(NombreDeMarca.poner("", a: e), "⭐")
        let filas = [
            FilaDeVisor.marcador("1", e, sitio: "Página 1"),
            FilaDeVisor.marcador("2", "🔖", sitio: "Página 2"),
            FilaDeVisor.marcador("3", NombreDeMarca.poner("tema 2", a: "📌"), sitio: "Página 3"),
        ]
        XCTAssertEqual(filas.map(\.titulo), ["Tema 10", "Página 2", "tema 2"])
        XCTAssertEqual(filas.map(\.detalle), ["Página 1", "", "Página 3"])
        XCTAssertEqual(filas[0].insignia, "⭐")
        XCTAssertEqual(NombreDeMarca.orden(filas, porNombre: false), [0, 1, 2])
        XCTAssertEqual(NombreDeMarca.orden(filas, porNombre: true), [2, 0, 1])
        // El de un plano del PC, que llevaba el nombre suelto.
        let vieja = FilaDeVisor.marcador("4", "Fachada", sitio: "Vista 1")
        XCTAssertEqual(vieja.titulo, "Fachada")
        XCTAssertEqual(NombreDeMarca.partes(NombreDeMarca.poner("Patio", a: "Fachada")).emoji, "📍")
    }

    func testCadaZonaLlevaALaDeSuHojaYDeIdaSoloLaSalida() {
        let a = zona("v1", llegada: false, (0, 0, 10, 10)), b = zona("v1", llegada: true, (50, 50, 60, 60))
        let c = CGRect(x: 0, y: 0, width: 10, height: 10)
        // La hoja 0 tiene las dos; la 1, solo la salida.
        let e = EnlacesDelPdf(hojas: [[(zona: a, caja: c), (zona: b, caja: c)], [(zona: a, caja: c)]])
        XCTAssertEqual(e.destino(de: a, hoja: 0), "v1-b-0")
        XCTAssertEqual(e.destino(de: a, hoja: 1), "v1-b-0")
        XCTAssertNil(e.destino(de: b, hoja: 0))
        // Sin la otra, no hay enlace roto.
        XCTAssertNil(EnlacesDelPdf(hojas: [[(zona: a, caja: c)]]).destino(de: a, hoja: 0))
    }

    func testLlegarAUnaZonaNiLaCortaNiLaDejaComoUnaMota() {
        let vista = CGSize(width: 400, height: 800)
        let z = { (c: CGRect, ahora: CGFloat) in CuentasDeVinculo.zoom(caja: c, vista: vista, ahora: ahora, entre: 0.05 ... 30) }
        XCTAssertEqual(z(CGRect(x: 0, y: 0, width: 200, height: 100), 1), 1, accuracy: 0.001)
        XCTAssertLessThan(z(CGRect(x: 0, y: 0, width: 1000, height: 100), 1), 0.4)
        XCTAssertEqual(z(CGRect(x: 0, y: 0, width: 10, height: 10), 1), 10, accuracy: 0.001)
    }

    func testElPdfSaleConSusEnlacesEntreHojas() throws {
        let datos = NSMutableData()
        let consumidor = try XCTUnwrap(CGDataConsumer(data: datos as CFMutableData))
        let ctx = try XCTUnwrap(CGContext(consumer: consumidor, mediaBox: nil, nil))
        for _ in 0 ..< 2 {
            var r = CGRect(x: 0, y: 0, width: 700, height: 900)
            ctx.beginPage(mediaBox: &r)
            ctx.endPage()
        }
        ctx.closePDF()
        let doc = try XCTUnwrap(PDFDocument(data: datos as Data))
        let zonas = [zona("v1", llegada: false, vuelta: true, hoja: 0, (200, 200, 600, 300)),
                     zona("v1", llegada: true, vuelta: true, hoja: 1, (200, 1000, 600, 1200))]
        let url = try XCTUnwrap(SalidaDocumentoIPad.pdfConTinta(doc, nombre: "v", vinculos: zonas) { _, _ in nil })
        defer { SalidaDocumentoIPad.olvidar(url) }
        let hecho = try XCTUnwrap(PDFDocument(url: url))
        for (i, otra) in [(0, 1), (1, 0)] {
            let p = try XCTUnwrap(hecho.page(at: i))
            XCTAssertEqual(p.annotations.count, 1, "hoja \(i)")
            let a = try XCTUnwrap(p.annotations.first)
            let d = try XCTUnwrap((a.action as? PDFActionGoTo)?.destination ?? a.destination)
            XCTAssertEqual(d.page.map { hecho.index(for: $0) }, otra)
        }
        // La de la hoja 1: (200, 200) a 700/1400 puntos por unidad, desde abajo.
        let r = try XCTUnwrap(hecho.page(at: 0)?.annotations.first?.bounds)
        XCTAssertEqual(r.minX, 100, accuracy: 2)
        XCTAssertEqual(r.maxY, 800, accuracy: 2)
        XCTAssertEqual(r.width, 200, accuracy: 3)
    }

    func testPonerDosZonasLasVinculaYUnToqueLleva() throws {
        let ruta = FileManager.default.temporaryDirectory.appendingPathComponent("vinculos-\(UUID().uuidString).excalidraw")
        defer { try? FileManager.default.removeItem(at: ruta) }
        let m = ModeloEditorLienzo(editor: try EditorLienzo.deFichero(ruta: ruta.path, crear: true), titulo: "")
        let v = m.vinculos
        var llegadas: [ZonaVinculada] = []
        v.irA = { llegadas.append($0) }
        v.poner(vuelta: false)
        v.marcar(.vinculo(x0: 0, y0: 0, x1: 50, y1: 50, elemento: nil, puesto: nil), en: m.editor, hoja: 0)
        XCTAssertNotNil(v.primera)
        XCTAssertTrue(m.editor.vinculos().isEmpty)
        v.marcar(.vinculo(x0: 200, y0: 200, x1: 260, y1: 260, elemento: nil, puesto: nil), en: m.editor, hoja: 0)
        XCTAssertNil(v.primera)
        let puestas = m.editor.vinculos()
        XCTAssertEqual(puestas.map(\.llegada), [false, true])
        XCTAssertTrue(v.seguir(puestas[0]))
        XCTAssertFalse(v.seguir(puestas[1]), "de ida, no vuelve")
        XCTAssertEqual(llegadas.map(\.llegada), [true])
        // Tocarla con la herramienta la elige; de ida y vuelta, las dos llevan.
        v.marcar(.vinculo(x0: 0, y0: 0, x1: 50, y1: 50, elemento: nil, puesto: puestas[0].par), en: m.editor, hoja: 0)
        XCTAssertEqual(v.elegida?.par, puestas[0].par)
        v.poner(vuelta: true)
        XCTAssertEqual(v.elegida?.vuelta, true)
        XCTAssertTrue(v.seguir(m.editor.vinculos()[1]))
        v.quitar()
        XCTAssertTrue(m.editor.vinculos().isEmpty)
    }

    func testLaHerramientaNoSaleDondeNoLlevaANada() throws {
        let ruta = FileManager.default.temporaryDirectory.appendingPathComponent("vinculos-\(UUID().uuidString).excalidraw")
        defer { try? FileManager.default.removeItem(at: ruta) }
        let m = ModeloEditorLienzo(editor: try EditorLienzo.deFichero(ruta: ruta.path, crear: true), titulo: "")
        XCTAssertFalse(m.ocultas.contains("vinculo"))
        m.sitioHerramientas = "pin"
        XCTAssertTrue(m.ocultas.contains("vinculo"))
    }
}
