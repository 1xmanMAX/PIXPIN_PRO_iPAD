import PixPinCore
import UIKit
import XCTest
@testable import PixPinKit

@MainActor
final class MesaIPadTests: XCTestCase {
    func testUnaColeccionNuevaSeAbreYSeGuardanSusFilas() throws {
        let raiz = FileManager.default.temporaryDirectory.appendingPathComponent("mesa-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: raiz) }
        let nucleo = try Nucleo.abrir(raiz: raiz.path, nombreDelAparato: "iPad")
        let m = ModeloMesa(mesa: nucleo.mesa(locale: "es"))
        XCTAssertNil(m.tabla)
        // De entrada, solo las del sistema (chats, tareas...).
        XCTAssertTrue(m.colecciones.allSatisfy(\.sistema))
        m.crearColeccion()
        XCTAssertNotNil(m.elegida)
        m.nuevaFila("Plano E-01")
        m.nuevaFila("Acta de obra")
        XCTAssertEqual(m.tabla?.filas.count, 2)
        m.buscarFila = "plano"
        XCTAssertEqual(m.tabla?.filas.map(\.titulo), ["Plano E-01"])
        m.buscarFila = ""
        let acta = try XCTUnwrap(m.tabla?.filas.first { $0.titulo == "Acta de obra" })
        m.borrar(acta.id)
        XCTAssertEqual(m.tabla?.filas.count, 1)
        m.deshacer()
        XCTAssertEqual(m.tabla?.filas.count, 2)
        // Caso negativo: sin coleccion elegida no hay nada que cambiar.
        m.elegir(nil)
        m.nuevaFila("Suelta")
        XCTAssertNil(m.tabla)
        // La propia va delante de las del sistema.
        XCTAssertEqual(m.colecciones.first?.sistema, false)
        XCTAssertEqual(m.colecciones.first?.filas, 2)
    }

    func testUnaPlantillaDeSerieTraeSusFilas() throws {
        let m = ModeloMesa(mesa: MesaMac.nueva())
        XCTAssertEqual(m.plantillas.count, 7)
        XCTAssertEqual(m.gruposDePlantillas.count, 2)
        m.crearDeSerie(try XCTUnwrap(m.plantillas.first).id)
        XCTAssertEqual(m.tabla?.nombre, m.plantillas.first?.nombre)
        XCTAssertFalse(try XCTUnwrap(m.tabla).filas.isEmpty)
        // Caso negativo: una plantilla que no existe no crea nada.
        let antes = m.colecciones.count
        m.crearDeSerie("no-existe")
        XCTAssertEqual(m.colecciones.count, antes)
    }

    func testUnaPlantillaPropiaSeGuardaYSeUsa() throws {
        let raiz = FileManager.default.temporaryDirectory.appendingPathComponent("mesa-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: raiz) }
        let nucleo = try Nucleo.abrir(raiz: raiz.path, nombreDelAparato: "iPad")
        let m = ModeloMesa(mesa: nucleo.mesa(locale: "es"))
        // Caso negativo: sin coleccion abierta no se guarda nada.
        m.guardarComoPlantilla(conFilas: true)
        XCTAssertTrue(m.propias.isEmpty)
        m.crearColeccion()
        m.nuevaFila("Cemento")
        m.guardarComoPlantilla(conFilas: true)
        let mia = try XCTUnwrap(m.propias.first)
        XCTAssertEqual(mia.filas, 1)
        XCTAssertNotNil(m.aviso)
        m.elegir(nil)
        m.crearDePropia(mia.id)
        XCTAssertEqual(m.tabla?.filas.map(\.titulo), ["Cemento"])
        m.borrarPlantilla(mia.id)
        XCTAssertTrue(m.propias.isEmpty)
    }

    func testLasColeccionesDelSistemaLlevanDibujo() throws {
        let raiz = FileManager.default.temporaryDirectory.appendingPathComponent("mesa-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: raiz) }
        let nucleo = try Nucleo.abrir(raiz: raiz.path, nombreDelAparato: "iPad")
        let sistema = nucleo.mesa(locale: "es").colecciones().filter(\.sistema)
        XCTAssertFalse(sistema.isEmpty)
        for c in sistema {
            let s = try XCTUnwrap(IconoDeColeccion.simbolo(c.icono), c.nombre)
            XCTAssertNotNil(UIImage(systemName: s), s)
        }
        XCTAssertNil(IconoDeColeccion.simbolo("🗂"))
    }

    func testLaZonaMarcadaSeRecortaEnPixeles() throws {
        let formato = UIGraphicsImageRendererFormat()
        formato.scale = 2
        let foto = UIGraphicsImageRenderer(size: CGSize(width: 100, height: 80), format: formato).image { c in
            UIColor.red.setFill()
            c.fill(CGRect(x: 0, y: 0, width: 100, height: 80))
        }
        let cg = try XCTUnwrap(foto.cgImage)
        let r = try XCTUnwrap(MarcarZonaIPad.recortar(cg, CGRect(x: 10, y: 10, width: 40, height: 20), escala: 2))
        XCTAssertEqual([r.width, r.height], [80, 40])
        let j = try XCTUnwrap(MarcarZonaIPad.jpeg(r))
        XCTAssertEqual([j.ancho, j.alto], [80, 40])
        // Casos negativos: un toque suelto y fuera de la foto.
        XCTAssertNil(MarcarZonaIPad.recortar(cg, CGRect(x: 10, y: 10, width: 3, height: 3), escala: 2))
        XCTAssertNil(MarcarZonaIPad.recortar(cg, CGRect(x: 400, y: 400, width: 40, height: 40), escala: 2))
    }
}
