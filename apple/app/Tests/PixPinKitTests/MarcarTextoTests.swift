// Marcar el texto leyendo (el Mac 245b68c, Windows a5b3c24 y a4fd8c8): lo
// puro de la barrita del iPad y del iPhone (`BarritaMarcarIPad.swift`), la
// eleccion de la lectura seguida y que una marca queda en la tinta con el
// grupo `marca-texto-<ms>`, como en Windows y el Mac (asi viaja).

import CoreGraphics
import Foundation
import PixPinCore
@testable import PixPinKit
import XCTest

final class MarcarTextoTests: XCTestCase {
    /// Los tiradores de lo elegido: en su borde, con sitio para el dedo; y
    /// cerca del borde de la pantalla la hoja sigue sola.
    @MainActor
    func testLosTiradoresDeLoElegido() {
        let caja = CGRect(x: 100, y: 200, width: 80, height: 20)
        let (a, b) = (TiradorDeTexto(fin: false), TiradorDeTexto(fin: true))
        XCTAssertTrue(a.isHidden)
        a.poner(en: caja)
        b.poner(en: caja)
        XCTAssertFalse(a.isHidden)
        XCTAssertEqual(a.frame.midX, 100)
        XCTAssertEqual(b.frame.midX, 180)
        XCTAssertEqual(a.frame.midY, caja.midY)
        XCTAssertGreaterThanOrEqual(b.frame.height, 44)
        XCTAssertTrue(b.point(inside: CGPoint(x: b.bounds.maxX - 2, y: 20), with: nil))
        XCTAssertFalse(b.point(inside: CGPoint(x: 2, y: 20), with: nil), "lo de dentro es del texto")
        XCTAssertEqual(TiradorEnLaMano.empuje(400, alto: 800), 0)
        XCTAssertLessThan(TiradorEnLaMano.empuje(10, alto: 800), 0)
        XCTAssertGreaterThan(TiradorEnLaMano.empuje(795, alto: 800), 0)
    }

    // MARK: La barrita

    func testLaBarritaTieneLosBotonesDelPinEnSuOrden() {
        let b = disponerBarritaDeMarcar(eleccion: CajaDeMarca(x0: 300, y0: 300, x1: 500, y1: 320),
                                        ancho: 1024, alto: 768, escala: 1)
        XCTAssertEqual(b.botones.map(\.que),
                       Array(repeating: "color", count: 5) + ["copiar"] + CuentasMarcar.marcas + ["quitar"])
        // Encima de lo elegido, sin salirse.
        XCTAssertLessThan(b.y + b.alto, 300)
        XCTAssertGreaterThanOrEqual(b.x, 0)
        XCTAssertLessThanOrEqual(b.x + b.ancho, 1024)
        XCTAssertEqual(coloresDeMarcar().count, 5)
        XCTAssertEqual(ColoresDeMarcar.todos.count, 5)
    }

    func testEnElIPhoneVaEnDosFilasQueCaben() {
        let b = disponerBarritaDeMarcar(eleccion: CajaDeMarca(x0: 40, y0: 300, x1: 200, y1: 320),
                                        ancho: 375, alto: 667, escala: 1)
        XCTAssertLessThanOrEqual(b.ancho, 340)
        let filas = CuentasMarcar.filasCompactas(b.botones)
        XCTAssertEqual(filas.count, 2)
        XCTAssertEqual(filas[0].map(\.que), Array(repeating: "color", count: 5) + ["copiar"])
        XCTAssertEqual(filas[1].map(\.que), CuentasMarcar.marcas + ["quitar"])
        // Cada fila, con los anchos de `BarritaMarcarAbajo`, cabe en 340.
        for f in filas {
            let ancho = f.reduce(CGFloat(16)) { $0 + ($1.que == "color" ? 34 : 42) + 2 }
            XCTAssertLessThanOrEqual(ancho, 340)
        }
        // Caso negativo: sin botones, ninguna fila.
        XCTAssertTrue(CuentasMarcar.filasCompactas([]).isEmpty)
    }

    @MainActor func testElModeloPoneYQuitaLaBarrita() {
        let m = ModeloMarcar()
        XCTAssertEqual(m.color, colorInicialDeMarcar())
        m.poner(zona: CGRect(x: 300, y: 300, width: 200, height: 20), en: CGSize(width: 1024, height: 768))
        XCTAssertTrue(m.visible)
        // Lo de arriba (la pastilla) no se usa: con 120 reservados y lo
        // elegido pegado a ella, la barrita va debajo.
        m.poner(zona: CGRect(x: 300, y: 130, width: 200, height: 20), en: CGSize(width: 1024, height: 768),
                arriba: 120)
        XCTAssertGreaterThanOrEqual(m.barrita?.y ?? 0, 120)
        // Caso negativo: lo elegido fuera de la vista, o nada, la quita.
        m.poner(zona: CGRect(x: 300, y: 900, width: 200, height: 20), en: CGSize(width: 1024, height: 768))
        XCTAssertFalse(m.visible)
        m.poner(zona: CGRect(x: 300, y: 300, width: 200, height: 20), en: CGSize(width: 1024, height: 768))
        m.poner(zona: nil, en: CGSize(width: 1024, height: 768))
        XCTAssertNil(m.barrita)
    }

    func testCajasYZonas() {
        let r = CGRect(x: 10, y: 20, width: 30, height: 40)
        XCTAssertEqual(CuentasMarcar.rect(CuentasMarcar.caja(r)), r)
        // Una caja al reves se endereza.
        XCTAssertEqual(CuentasMarcar.rect(CajaDeMarca(x0: 40, y0: 60, x1: 10, y1: 20)), r)
        XCTAssertEqual(CuentasMarcar.abarca([r, CGRect(x: 100, y: 0, width: 10, height: 10)]),
                       CGRect(x: 10, y: 0, width: 100, height: 60))
        XCTAssertNil(CuentasMarcar.abarca([]))
        XCTAssertEqual(CuentasMarcar.visible(CGRect(x: -10, y: 5, width: 30, height: 10), en: CGSize(width: 100, height: 100)),
                       CGRect(x: 0, y: 5, width: 20, height: 10))
        XCTAssertNil(CuentasMarcar.visible(CGRect(x: 200, y: 5, width: 30, height: 10), en: CGSize(width: 100, height: 100)))
    }

    // MARK: Elegir en la lectura seguida

    func testLaPalabraDeUnaLetra() {
        let t = "Hola, señor García"
        XCTAssertEqual(CuentasMarcar.palabra(en: t, letra: 1), NSRange(location: 0, length: 4))
        XCTAssertEqual(CuentasMarcar.palabra(en: t, letra: 8), NSRange(location: 6, length: 5))
        XCTAssertEqual(CuentasMarcar.palabra(en: t, letra: 17), NSRange(location: 12, length: 6))
        // Caso negativo: en el espacio tras la coma no hay palabra (rango vacio).
        XCTAssertEqual(CuentasMarcar.palabra(en: t, letra: 5).length, 0)
        XCTAssertEqual(CuentasMarcar.palabra(en: "", letra: 3), NSRange(location: 0, length: 0))
    }

    func testLosRangosDeLoElegido() {
        let largos = [10, 0, 8, 12]
        let conTexto = [true, false, true, true]
        let v = CuentasMarcar.rangos(desde: (0, 4), hasta: (3, 5), largos: largos, conTexto: conTexto)
        XCTAssertEqual(v.map { $0.0 }, [0, 2, 3])
        XCTAssertEqual(v.map { $0.1 }, [NSRange(location: 4, length: 6), NSRange(location: 0, length: 8),
                                    NSRange(location: 0, length: 5)])
        // Al reves da lo mismo.
        let r = CuentasMarcar.rangos(desde: (3, 5), hasta: (0, 4), largos: largos, conTexto: conTexto)
        XCTAssertEqual(r.map { $0.1 }, v.map { $0.1 })
        // Dentro de un trozo.
        XCTAssertEqual(CuentasMarcar.rangos(desde: (2, 1), hasta: (2, 3), largos: largos, conTexto: conTexto).map { $0.1 },
                       [NSRange(location: 1, length: 2)])
        // Caso negativo: el mismo sitio, o fuera, no elige nada.
        XCTAssertTrue(CuentasMarcar.rangos(desde: (2, 3), hasta: (2, 3), largos: largos, conTexto: conTexto).isEmpty)
        XCTAssertTrue(CuentasMarcar.rangos(desde: (9, 0), hasta: (9, 3), largos: largos, conTexto: conTexto).isEmpty)
    }

    func testArrastrarDesdeUnaPalabra() {
        let palabra = (10, 15)
        XCTAssertTrue(CuentasMarcar.estirar(palabra: palabra, hasta: 30) == (10, 30))
        XCTAssertTrue(CuentasMarcar.estirar(palabra: palabra, hasta: 2) == (15, 2))
        XCTAssertTrue(CuentasMarcar.estirar(palabra: palabra, hasta: 12) == (10, 15))
    }

    // MARK: La nota se abre leyendo

    func testLaNotaSeAbreLeyendo() {
        XCTAssertTrue(EstiloDeNotaIPad.abrirLeyendo("# Tema 3\nalgo", markdown: true))
        // Caso negativo: vacia o un .txt, escribiendo.
        XCTAssertFalse(EstiloDeNotaIPad.abrirLeyendo("  \n", markdown: true))
        XCTAssertFalse(EstiloDeNotaIPad.abrirLeyendo("algo", markdown: false))
    }

    // MARK: La marca en la tinta (el formato de Windows)

    func testUnaMarcaVaALaTintaConSuGrupoYSeDeshace() throws {
        let carpeta = FileManager.default.temporaryDirectory
            .appendingPathComponent("pixpin-marcar-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: carpeta, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: carpeta) }
        let ruta = carpeta.appendingPathComponent("hoja.excalidraw").path
        let ed = try EditorLienzo.deFichero(ruta: ruta, crear: true)
        let renglones = [CajaDeMarca(x0: 100, y0: 100, x1: 300, y1: 120),
                         CajaDeMarca(x0: 100, y0: 130, x1: 200, y1: 150)]
        let grupo = grupoDeMarcaNuevo()
        XCTAssertTrue(grupo.hasPrefix("marca-texto-"))
        XCTAssertTrue(ed.marcarTexto(marca: "resaltar", color: 0, cajas: renglones, deMarca: nil, grupo: grupo))
        // Un toque en el segundo renglon elige la marca entera.
        XCTAssertEqual(ed.marcaDeTextoEn(x: 150, y: 140, holgura: 2), grupo)
        XCTAssertEqual(ed.cajasDeMarca(grupo: grupo).count, 2)
        XCTAssertEqual(ed.sondasDeMarca(grupo: grupo).count, 2)
        // Se guarda como dibujo normal, con su grupo.
        XCTAssertTrue(try ed.guardar())
        let guardado = try String(contentsOfFile: ruta, encoding: .utf8)
        XCTAssertTrue(guardado.contains(grupo))
        // Deshacer la quita entera (un paso).
        XCTAssertTrue(ed.deshacer())
        XCTAssertNil(ed.marcaDeTextoEn(x: 150, y: 140, holgura: 2))
        XCTAssertTrue(ed.rehacer())
        // Quitar la elegida.
        XCTAssertTrue(ed.marcarTexto(marca: nil, color: 0, cajas: [], deMarca: grupo, grupo: grupoDeMarcaNuevo()))
        XCTAssertNil(ed.marcaDeTextoEn(x: 150, y: 140, holgura: 2))
        // Caso negativo: sin nada elegido ni marca, no cambia nada.
        XCTAssertFalse(ed.marcarTexto(marca: "tachar", color: 0, cajas: [], deMarca: nil, grupo: grupoDeMarcaNuevo()))
    }
}
