import XCTest
import PixPinCore
@testable import PixPinKit

/// Hablar con un documento: que se manda de el, y el mapa con su licencia.
final class HablarConElDocumentoTests: XCTestCase {
    private func largo() -> TextoDelDocumento {
        let hojas = (1 ... 40).map { n in
            "[página \(n)]\n" + (n == 17 ? "La resistencia del concreto será de 210 kg/cm2 en las zapatas.\n" : "")
                + String(repeating: "Relleno de la hoja \(n) sin nada que ver. ", count: 25)
        }
        return .partir(hojas.joined(separator: "\n\n"))
    }

    func testCadaTrozoSabeSuPagina() {
        let t = TextoDelDocumento.partir("[página 1]\nHola\n\n[página 2]\nAdiós\n[hoja Costos]\nArena | 79.5")
        XCTAssertEqual(t.trozos.map(\.sitio), ["página 1", "página 2", "hoja Costos"])
        XCTAssertEqual(t.trozos.map(\.texto), ["Hola", "Adiós", "Arena | 79.5"])
        // Unos corchetes del texto no son una marca.
        XCTAssertEqual(TextoDelDocumento.partir("[nota] algo\n[12]").trozos.count, 1)
        // Un renglon enorme se parte y no se pierde nada.
        let r = TextoDelDocumento.partir(String(repeating: "a", count: 5_000))
        XCTAssertEqual(r.trozos.reduce(0) { $0 + $1.texto.count }, 5_000)
        XCTAssertTrue(r.trozos.allSatisfy { $0.texto.count <= TextoDelDocumento.tope })
    }

    func testVaLoQueVieneACuentoYCabe() {
        let t = largo()
        let (v, entero) = t.para("¿Qué resistencia tiene el concreto de las zapatas?", caben: 6_000)
        XCTAssertFalse(entero)
        XCTAssertTrue(v.contains { $0.sitio == "página 17" && $0.texto.contains("210 kg/cm2") })
        XCTAssertLessThanOrEqual(v.reduce(0) { $0 + $1.texto.count }, 6_000)
        // Por su numero.
        XCTAssertTrue(t.para("¿Qué dice la página 33?", caben: 3_000).trozos.contains { $0.sitio == "página 33" })
        // «Resúmelo»: del principio al final.
        let resumen = t.para("Resúmelo en pocas líneas", caben: 9_000).trozos.map(\.sitio)
        XCTAssertEqual(resumen.first, "página 1")
        XCTAssertGreaterThan(resumen.count, 4)
        XCTAssertTrue(resumen.contains { ["página 38", "página 39", "página 40"].contains($0) })
        // Si cabe, entero.
        XCTAssertTrue(TextoDelDocumento.partir("corto").para("lo que sea", caben: 6_000).entero)
    }

    func testElPedidoLlevaElDocumentoLoHabladoYLaPregunta() {
        let p = ModeloAsistente.pedidoDelDocumento("¿Y en columnas?", largo(),
                                                   historial: [MensajeIa(delUsuario: true, texto: "Resistencia del concreto en zapatas")],
                                                   caben: 6_000)
        // Una pregunta corta se busca con la de antes.
        XCTAssertTrue(p.contains("210 kg/cm2"))
        XCTAssertTrue(p.contains("[página 17]"))
        XCTAssertTrue(p.hasSuffix("PREGUNTA: ¿Y en columnas?"))
        XCTAssertTrue(ModeloAsistente.instruccionesDelDocumento("a.pdf", idioma: "español").contains("a.pdf"))
    }

    func testSeLeenLosFormatosDeMuestra() throws {
        for (f, busca) in [("muestra.pdf", "girasolpdf"), ("muestra.docx", "girasolword"), ("muestra.xlsx", "120"), ("muestra.csv", "")] {
            let u = try carpetaDeMuestras().appendingPathComponent(f)
            XCTAssertTrue(TextoDelDocumento.seLee(u), f)
            let t = try TextoDelDocumento.leer(u)
            XCTAssertTrue(busca.isEmpty || TextoDelDocumento.escrito(t.trozos).contains(busca), f)
        }
        XCTAssertFalse(TextoDelDocumento.seLee(URL(fileURLWithPath: "/a.ifc")))
    }

    func testLaDeLaTiendaNoBuscaEnDuckDuckGo() {
        XCTAssertFalse(VersionDeLaApp.puedeBuscar(en: "html.duckduckgo.com", tienda: true))
        XCTAssertTrue(VersionDeLaApp.puedeBuscar(en: "api.search.brave.com", tienda: true))
        XCTAssertTrue(VersionDeLaApp.puedeBuscar(en: "html.duckduckgo.com", tienda: false))
    }

    func testElMapaVaConSuClaveYSinEllaLaTiendaNoLoOfrece() {
        let abierta = "https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/17/9/5?blankTile=false"
        XCTAssertEqual(MapaDeSatelite.url(abierta, clave: "")?.absoluteString, abierta)
        XCTAssertEqual(MapaDeSatelite.url(abierta, clave: "abc")?.absoluteString,
                       "https://ibasemaps-api.arcgis.com/arcgis/rest/services/World_Imagery/MapServer/tile/17/9/5?blankTile=false&token=abc")
        XCTAssertFalse(MapaDeSatelite.sePuede(tienda: true, clave: ""))
        XCTAssertTrue(MapaDeSatelite.sePuede(tienda: true, clave: "abc"))
        XCTAssertTrue(MapaDeSatelite.sePuede(tienda: false, clave: ""))
    }
}
