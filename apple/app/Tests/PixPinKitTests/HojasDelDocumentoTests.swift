import PDFKit
import PixPinCore
import XCTest
@testable import PixPinKit

/// Las miniaturas: mover, quitar y no imprimir hojas de un documento.
@MainActor
final class HojasDelDocumentoTests: XCTestCase {
    private var dir: URL!

    override func setUpWithError() throws {
        dir = FileManager.default.temporaryDirectory.appendingPathComponent("hojas-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    }

    override func tearDownWithError() throws { try? FileManager.default.removeItem(at: dir) }

    /// Un PDF con una hoja por palabra.
    private func pdf(_ palabras: [String], _ nombre: String = "doc.pdf") throws -> URL {
        let u = dir.appendingPathComponent(nombre)
        try UIGraphicsPDFRenderer(bounds: CGRect(x: 0, y: 0, width: 300, height: 400)).writePDF(to: u) { c in
            for p in palabras {
                c.beginPage()
                (p as NSString).draw(at: CGPoint(x: 20, y: 20), withAttributes: [.font: UIFont.systemFont(ofSize: 30)])
            }
        }
        return u
    }

    private func textos(_ u: URL) -> [String] {
        let d = PDFDocument(url: u)
        return (0 ..< (d?.pageCount ?? 0)).map { d?.page(at: $0)?.string?.trimmingCharacters(in: .whitespacesAndNewlines) ?? "" }
    }

    func testVariasHojasSeMuevenJuntasYEnSuOrden() {
        XCTAssertEqual(ModeloDeHojas.movidas([0, 1, 2, 3, 4], [1, 3], alSitio: 0), [1, 3, 0, 2, 4])
        XCTAssertEqual(ModeloDeHojas.movidas([0, 1, 2, 3, 4], [0], alSitio: 99), [1, 2, 3, 4, 0])
        let m = ModeloDeHojas(documento: dir.appendingPathComponent("a.pdf"), hojas: 5)
        // Arrastrar una hacia delante y soltar es un solo paso.
        m.coger(0)
        m.pasar(sobre: 1)
        m.pasar(sobre: 2)
        XCTAssertEqual(m.estado.orden, [1, 2, 0, 3, 4])
        m.pasar(sobre: 1)
        XCTAssertEqual(m.estado.orden, [0, 1, 2, 3, 4])
        m.pasar(sobre: 4)
        m.soltar()
        XCTAssertEqual(m.estado.orden, [1, 2, 3, 4, 0])
        XCTAssertTrue(m.hayCambios)
        m.deshacer()
        XCTAssertFalse(m.hayCambios)
        XCTAssertFalse(m.sePuedeDeshacer)
        // Las elegidas van con la que se arrastra.
        m.eligiendo = true
        m.tocar(3)
        m.tocar(4)
        m.coger(4)
        m.pasar(sobre: 0)
        m.soltar()
        XCTAssertEqual(m.estado.orden, [3, 4, 0, 1, 2])
        m.quitar()
        XCTAssertEqual(m.estado.orden, [0, 1, 2])
        m.elegirTodas()
        m.quitar()
        XCTAssertEqual(m.estado.orden, [0, 1, 2], "siempre queda alguna")
    }

    func testLasMarcadasNoSeImprimen() throws {
        let u = try pdf(["uno", "dos", "tres"])
        let m = ModeloDeHojas(documento: u, hojas: 3)
        m.eligiendo = true
        m.tocar(1)
        m.alternarImprimir()
        XCTAssertFalse(m.hayCambios, "no hace falta otro PDF")
        XCTAssertEqual(HojasSinImprimir.leer(u, de: 3), [1])
        XCTAssertEqual(HojasSinImprimir.leer(u, de: 4), [], "con otras hojas ya no vale")
        let doc = try XCTUnwrap(PDFDocument(url: u))
        XCTAssertEqual(HojasSinImprimir.sinEllas(doc, [1])?.pageCount, 2)
        XCTAssertNil(HojasSinImprimir.sinEllas(doc, [0, 1]))
        m.alternarImprimir()
        XCTAssertEqual(HojasSinImprimir.leer(u, de: 3), [])
    }

    func testElPdfNuevoLlevaLasHojasEnSuOrdenYElDeAntesNoCambia() async throws {
        let u = try pdf(["uno", "dos", "tres"])
        let antes = try Data(contentsOf: u)
        let doc = try XCTUnwrap(PDFDocument(url: u))
        for origen in [u, nil] {
            let salida = try XCTUnwrap(GuardarHojas.temporal("doc"))
            let bien = await GuardarHojas.escribir(doc, pdf: origen, orden: [2, 0], en: salida)
            XCTAssertTrue(bien)
            XCTAssertEqual(textos(salida), ["tres", "uno"])
            let sitio = await GuardarHojas.colocar(salida, junto: u, chat: nil)
            XCTAssertTrue(sitio?.0.lastPathComponent.hasPrefix("doc (reorganizado)") == true)
        }
        XCTAssertEqual(try Data(contentsOf: u), antes)
        XCTAssertEqual(doc.pageCount, 3)
    }

    func testLosMarcosVanConSuHoja() {
        let v = HojasDelLector(tamanos: [CGSize(width: 100, height: 100), CGSize(width: 100, height: 200)])
        let n = HojasDelLector(tamanos: [CGSize(width: 100, height: 200)])
        let y = Double(v.arriba[1])
        let m = [MarcoDoc(caja: [0, 10, 50, 60]), MarcoDoc(caja: [10, y + 30, 60, y + 90])]
        XCTAssertEqual(GuardarHojas.marcos(m, de: v, a: n, orden: [1]).map(\.caja), [[10, 30, 60, 90]])
    }

    /// La pagina web de un PDF es la del nucleo, con solo las hojas marcadas.
    func testElPdfSeComparteComoPaginaWebDeVerdad() async throws {
        let u = try pdf(["uno", "dos", "tres"], "obra.pdf")
        let nucleo = try Nucleo.abrir(raiz: dir.path, nombreDelAparato: "iPhone de prueba")
        let p = PreparadoCompartir(titulo: "obra")
        PrepararCompartir.anadirPdf(p, u, clave: "v")
        PrepararCompartir.webDePdf(p, u, anotado: true, nucleo: nucleo)
        XCTAssertEqual(p.compartible().formatos.first?.id, IdFormato.web, "la pagina web, la primera")
        let web = try await p.generar(IdFormato.web, claves: ["v|p1", "v|p3"], en: dir.appendingPathComponent("web"))
        let html = try String(contentsOf: XCTUnwrap(web.first), encoding: .utf8)
        XCTAssertEqual(html.components(separatedBy: "class=\"hoja-pdf\"").count - 1, 2)
        XCTAssertNotNil(FotosDePdf(u).foto(pagina: 1, ancho: 600))
        XCTAssertNil(FotosDePdf(u).foto(pagina: 9, ancho: 600))
    }

    func testUnTextoYUnExcelSolosLlevanSuPaginaWeb() async throws {
        let nucleo = try Nucleo.abrir(raiz: dir.path, nombreDelAparato: "iPhone de prueba")
        let md = dir.appendingPathComponent("apuntes.md"), csv = dir.appendingPathComponent("gastos.csv")
        try Data("# Obra\n\nEl **forjado** va el lunes.".utf8).write(to: md)
        try Data("Partida,Importe\nArena,12.5\n".utf8).write(to: csv)
        for (url, dice) in [(md, "forjado"), (csv, "Partida")] {
            let p = PreparadoCompartir(titulo: "x")
            await PrepararCompartir.anadirArchivo(p, url, nucleo: nucleo)
            let web = try await p.generar(IdFormato.web, claves: [], en: dir.appendingPathComponent("s-\(url.pathExtension)"))
            XCTAssertTrue(try String(contentsOf: XCTUnwrap(web.first), encoding: .utf8).contains(dice), url.lastPathComponent)
        }
    }
}
