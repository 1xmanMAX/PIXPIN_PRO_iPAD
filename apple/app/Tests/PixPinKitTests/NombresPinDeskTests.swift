// **La segunda fase del nombre en el iPad/iPhone** (docs/formato-pindesk.md
// de Windows; lo mismo que el Mac 70dc999): lo que se escribe con el nombre
// nuevo y lo de antes que se sigue aceptando (la extension, los enlaces, los
// pedidos, Bonjour) y la mudanza de la carpeta de datos dentro del
// contenedor de la app, sin perder nada.

import Foundation
import PixPinCore
import XCTest
@testable import PixPinKit

final class NombresPinDeskTests: XCTestCase {
    // MARK: La extension

    func testElProyectoSeEscribePindeskYSeAbrenLosDos() {
        XCTAssertEqual(PaqueteProyecto.nombre("Obra"), "Obra.pindesk")
        XCTAssertTrue(PaqueteProyecto.es(URL(fileURLWithPath: "/a/Obra.pindesk")))
        XCTAssertTrue(PaqueteProyecto.es(URL(fileURLWithPath: "/a/Obra.PIXPIN")))
        // Casos negativos: lo de la fase B y lo que no es un proyecto.
        XCTAssertFalse(PaqueteProyecto.es(URL(fileURLWithPath: "/a/foto.pixpin2d")))
        XCTAssertFalse(PaqueteProyecto.es(URL(fileURLWithPath: "/a/plano.pdf")))
        XCTAssertEqual(AbrirFicheroDeFuera.destino(de: URL(fileURLWithPath: "/a/b.pindesk")), .proyecto)
        XCTAssertEqual(AbrirFicheroDeFuera.destino(de: URL(fileURLWithPath: "/a/b.pixpin")), .proyecto)
    }

    // MARK: Bonjour

    func testSeAnunciaYSeBuscaConElTipoNuevoYElDeAntes() {
        XCTAssertEqual(tipoDeAntes(tipo: tipoDeServicio()), "_pixpin._tcp")
        XCTAssertEqual(tipoDeAntes(tipo: tipoDeServicioEnvio()), "_pixpinenvio._tcp")
        XCTAssertEqual(tipoDeAntes(tipo: tipoDeServicioRecibir()), "_pixpinrecibe._tcp")
        XCTAssertEqual(tipoDeAntes(tipo: tipoDeServicioChat()), "_pixpinchat._tcp")
        // Casos negativos: uno que ya es de antes, o ajeno, no tiene otro.
        XCTAssertNil(tipoDeAntes(tipo: "_pixpin._tcp"))
        XCTAssertNil(tipoDeAntes(tipo: "_http._tcp"))
        // Los ocho tipos estan en NSBonjourServices (iOS no deja buscar ni
        // anunciar los que no esten).
        let servicios = Bundle.main.object(forInfoDictionaryKey: "NSBonjourServices") as? [String]
        if let servicios {
            for t in ["_pindesk._tcp", "_pindeskenvio._tcp", "_pindeskrecibe._tcp", "_pindeskchat._tcp",
                      "_pixpin._tcp", "_pixpinenvio._tcp", "_pixpinrecibe._tcp", "_pixpinchat._tcp"] {
                XCTAssertTrue(servicios.contains(t), t)
            }
        }
    }

    // MARK: Enlaces y pedidos

    func testLosEnlacesNuevosYLosDeAntesSeEntienden() throws {
        XCTAssertEqual(Enlaces.enlace("tarea", [("texto", "yeso")]), "pindesk://tarea?texto=yeso")
        for url in ["pindesk://tarea?texto=yeso", "PinDesk://atajo/tarea?texto=yeso",
                    "pixpinmax://tarea?texto=yeso", "pixpin://atajo/tarea?texto=yeso"] {
            XCTAssertTrue(Enlaces.esEnlace(url), url)
            XCTAssertEqual(try Enlaces.partir(url).verbo, "tarea", url)
            XCTAssertEqual(try Enlaces.partir(url).campos["texto"], "yeso", url)
        }
        // Caso negativo: otro esquema no es nuestro.
        XCTAssertFalse(Enlaces.esEnlace("https://pindesk.app/tarea"))
        // Los dos esquemas los declara el Info.plist.
        let tipos = Bundle.main.object(forInfoDictionaryKey: "CFBundleURLTypes") as? [[String: Any]]
        if let tipos {
            let esquemas = tipos.flatMap { $0["CFBundleURLSchemes"] as? [String] ?? [] }
            XCTAssertTrue(esquemas.contains("pindesk"))
            XCTAssertTrue(esquemas.contains("pixpinmax"))
        }
    }

    func testElPedidoSeEscribeConPindeskYSeLeenLosDos() throws {
        let p = Pedido("capturar")
        XCTAssertTrue(p.json.contains(#""pindesk":1"#), p.json)
        XCTAssertFalse(p.json.contains("pixpin"), p.json)
        XCTAssertEqual(try Pedido.de(json: p.json), p)
        XCTAssertEqual(try Pedido.de(json: #"{"pixpin":1,"accion":"capturar"}"#), p)
        // Con los dos, manda `pindesk`.
        XCTAssertEqual(try Pedido.de(json: #"{"pindesk":1,"pixpin":7,"accion":"capturar"}"#), p)
        XCTAssertThrowsError(try Pedido.de(json: #"{"pindesk":2,"pixpin":1,"accion":"capturar"}"#)) { e in
            XCTAssertEqual((e as? FalloOrden)?.codigo, FalloOrden.Codigo.version)
        }
        // Caso negativo: sin ninguno no es un pedido nuestro.
        XCTAssertThrowsError(try Pedido.de(json: #"{"accion":"capturar"}"#))
    }

    // MARK: La carpeta de datos

    private func carpetaTemporal() throws -> URL {
        let d = FileManager.default.temporaryDirectory
            .appendingPathComponent("pindesk-mudanza-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
        return d
    }

    /// Lo que hace `CarpetaDeDatos` al abrir la app actualizada, sobre una
    /// carpeta como el Application Support del contenedor.
    func testLaCarpetaDeAntesSeMudaUnaVezConTodoDentro() throws {
        let base = try carpetaTemporal()
        defer { try? FileManager.default.removeItem(at: base) }
        let vieja = base.appendingPathComponent("PixPinMax", isDirectory: true)
        let proyecto = vieja.appendingPathComponent("proyectos/p1", isDirectory: true)
        try FileManager.default.createDirectory(at: proyecto, withIntermediateDirectories: true)
        try Data("hola".utf8).write(to: proyecto.appendingPathComponent("nota.md"))
        try Data("idioma = \"es\"\n".utf8).write(to: vieja.appendingPathComponent("pixpinmax.toml"))

        let m = mudarCarpetaDeDatos(base: base.path)
        XCTAssertEqual(m.quePaso, .movida)
        let nueva = URL(fileURLWithPath: m.carpeta, isDirectory: true)
        XCTAssertEqual(nueva.lastPathComponent, "PinDesk")
        XCTAssertEqual(try String(contentsOf: nueva.appendingPathComponent("proyectos/p1/nota.md"), encoding: .utf8), "hola")
        // Los ajustes pasan a `pindesk.toml`, con lo de siempre dentro.
        XCTAssertEqual(try String(contentsOf: nueva.appendingPathComponent("pindesk.toml"), encoding: .utf8), "idioma = \"es\"\n")
        // Otra vez: ya esta, no se toca.
        let otra = mudarCarpetaDeDatos(base: base.path)
        XCTAssertEqual(otra.quePaso, .nada)
        XCTAssertEqual(otra.carpeta, m.carpeta)
    }

    func testSinDatosDeAntesEsLaNueva() throws {
        let base = try carpetaTemporal()
        defer { try? FileManager.default.removeItem(at: base) }
        let m = mudarCarpetaDeDatos(base: base.path)
        XCTAssertEqual(m.quePaso, .nada)
        XCTAssertEqual(URL(fileURLWithPath: m.carpeta).lastPathComponent, "PinDesk")
        // Caso negativo: con la nueva ya hecha, la de antes no se toca.
        let vieja = base.appendingPathComponent("PixPinMax", isDirectory: true)
        try FileManager.default.createDirectory(at: URL(fileURLWithPath: m.carpeta), withIntermediateDirectories: true)
        try FileManager.default.createDirectory(at: vieja, withIntermediateDirectories: true)
        try Data("x".utf8).write(to: vieja.appendingPathComponent("algo"))
        XCTAssertEqual(mudarCarpetaDeDatos(base: base.path).quePaso, .nada)
        XCTAssertTrue(FileManager.default.fileExists(atPath: vieja.appendingPathComponent("algo").path))
    }
}
