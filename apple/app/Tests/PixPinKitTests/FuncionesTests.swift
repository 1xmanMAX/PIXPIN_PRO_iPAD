// La pestana Funciones de la seccion Proyectos (`FuncionesDeLaLista.swift`,
// Windows 2e0da60 y 768b73f; la del Mac): los mosaicos en el orden de
// Windows, la rejilla de la lista de siempre y el teclado, por el puente de
// verdad.

import Foundation
import PixPinCore
@testable import PixPinKit
import XCTest

@MainActor
final class FuncionesTests: XCTestCase {
    func testLosMosaicosVanEnElOrdenDeWindowsConSusTextos() {
        let es = textosDeFunciones(locale: "es-ES")
        XCTAssertEqual(es.mosaicos.map(\.funcion),
                       [.grabar, .lienzo, .cuadernoDelLienzo, .tareas, .timeline, .horario, .galeria, .figuras,
                        .cuadernos, .color])
        XCTAssertEqual(es.interruptorFunciones, "Funciones")
        XCTAssertEqual(es.mosaicos[1].titulo, "Nuevo lienzo")
        // Cada icono es uno de los trazados de Windows.
        for m in es.mosaicos {
            XCTAssertNotNil(TrazadosMaterial.todos[m.icono], m.icono)
        }
        // Caso negativo: en ingles no sale el espanol.
        XCTAssertEqual(textosDeFunciones(locale: "en-US").mosaicos[5].titulo, "Timetable")
    }

    /// **Cada mosaico abre lo suyo** (Mac 99d1dbe; el usuario: «pulsar
    /// Grabar reunion abre Figuras»): el titulo que se ve, la funcion que hay
    /// en su caja (por el punto, como el toque) y la accion van atados.
    func testCadaMosaicoAbreLoSuyoDondeSeVe() {
        let esperado: [(String, AccionDeFuncion)] = [
            ("Grabar reunión", .grabarClase),
            ("Nuevo lienzo", .nuevoLienzo),
            // Las de Windows 0.24.6-0.24.8 (Mac 4b9e783, 6366624).
            ("Cuaderno de hojas", .cuadernoDeHojas),
            ("Tareas", .ventana(IdVentana.tareas)),
            ("Timeline", .ventana(IdVentana.timeline)),
            ("Horario", .vistaDeTareas(.horario)),
            ("Capturas", .ventana(IdVentana.galeria)),
            ("Figuras", .figuras),
            ("Cuadernos", .cuadernos),
            ("Color del tema", .colorDelTema),
        ]
        let es = textosDeFunciones(locale: "es-ES")
        XCTAssertEqual(es.mosaicos.map(\.titulo), esperado.map(\.0))
        for (ancho, alto) in [(UInt32(320), UInt32(700)), (900, 700), (320, 300)] {
            let g = rejillaDeFunciones(ancho: ancho, alto: alto)
            XCTAssertEqual(g.mosaicos.count, esperado.count)
            for (i, caja) in g.mosaicos.enumerated() {
                let (x, y) = (caja.x + Int32(caja.ancho / 2), caja.y + Int32(caja.alto / 2))
                let f = funcionEnElPunto(ancho: ancho, alto: alto, x: x, y: y)
                XCTAssertEqual(f, es.mosaicos[i].funcion, "\(esperado[i].0) en \(ancho)x\(alto)")
                XCTAssertEqual(f.map(AccionDeFuncion.de), esperado[i].1, esperado[i].0)
                XCTAssertEqual(funcionEnElPunto(ancho: ancho, alto: alto, x: caja.x, y: caja.y), f)
            }
        }
        // Caso negativo: Grabar no es Figuras ni en el rincon de la columna.
        XCTAssertNotEqual(AccionDeFuncion.de(.grabar), .figuras)
        XCTAssertNil(funcionEnElPunto(ancho: 320, alto: 700, x: 2, y: 2))
    }

    func testLaRejillaYElTeclado() {
        // Con diez mosaicos (Windows quito «Abrir un archivo», 11-dic) caben con su detalle a 900.
        let g = rejillaDeFunciones(ancho: 320, alto: 900)
        XCTAssertEqual(g.columnas, 2)
        XCTAssertTrue(g.conDetalle)
        XCTAssertEqual(g.mosaicos.count, 10)
        let r = teclaEnFunciones(elegida: nil, tecla: .abajo, columnas: g.columnas)
        XCTAssertEqual(r.elegida, 0)
        XCTAssertEqual(teclaEnFunciones(elegida: 5, tecla: .hacer, columnas: 2).hacer, .horario)
        XCTAssertTrue(teclaEnFunciones(elegida: 5, tecla: .escape, columnas: 2).volver)
    }

    /// El mosaico Horario (y el pedido `ventana horario`) lleva a Tareas y
    /// deja pedida su vista Horario.
    func testElHorarioAbreTareasEnSuVista() {
        let nav = Navegacion.compartida
        let antes = nav.seccion
        defer {
            nav.seccion = antes
            VistaTareas.vistaPedida = nil
        }
        nav.seccion = .proyectos
        VistaTareas.abrir(vista: .horario)
        XCTAssertEqual(nav.seccion, .tareas)
        XCTAssertEqual(VistaTareas.vistaPedida, .horario)
        XCTAssertEqual(vistaTareasDeTexto(texto: VistaPedidaDeTareas.horario.rawValue), .horario)
    }
}
