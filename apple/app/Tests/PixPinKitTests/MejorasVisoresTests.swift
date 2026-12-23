// Las mejoras de los visores: la unidad de las medidas, la mira apartada del
// dedo, lo de encima que acompana al plano, quitar y devolver marcos y
// marcadores, y las tareas que se le piden a Siri.

import Foundation
import PixPinCore
@testable import PixPinKit
import XCTest

final class MedidasTests: XCTestCase {
    func testCadaUnidadEscribeSuMedida() {
        XCTAssertEqual(UnidadDeMedida.metros.texto(mm: 3250), "3.25 m")
        XCTAssertEqual(UnidadDeMedida.centimetros.texto(mm: 3250), "325.00 cm")
        XCTAssertEqual(UnidadDeMedida.milimetros.texto(mm: 3250), "3250.00 mm")
        XCTAssertEqual(UnidadDeMedida.pulgadas.texto(mm: 254), "10.00 in")
        XCTAssertEqual(UnidadDeMedida.pies.texto(mm: 304.8), "1.00 ft")
        XCTAssertEqual(UnidadDeMedida.piesYPulgadas.texto(mm: 304.8 * 12 + 25.4 * 3.5), "12'-3 1/2\"")
        XCTAssertEqual(UnidadDeMedida.piesYPulgadas.texto(mm: 12.7), "1/2\"")
        XCTAssertEqual(UnidadDeMedida.piesYPulgadas.texto(mm: 304.8), "1'-0\"")
    }

    func testUnPlanoSinUnidadesNoSeInventaNinguna() {
        XCTAssertEqual(ConversorDeMedida(mmPorUnidad: nil, unidad: .metros).texto(2.5), "2.50")
        XCTAssertEqual(ConversorDeMedida(mmPorUnidad: 1, unidad: .metros).texto(2500), "2.50 m")
        // Un muro de 4 m dibujado en metros.
        XCTAssertEqual(ConversorDeMedida(mmPorUnidad: 1000, unidad: .metros).texto(4), "4.00 m")
        XCTAssertEqual(ConversorDeMedida(mmPorUnidad: 1000, unidad: .centimetros).texto(4), "400.00 cm")
    }

    @MainActor
    func testDeFabricaEnMetrosYSeRecuerdaPorPlano() throws {
        let suite = "medidas-\(UUID().uuidString)"
        let cajon = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { cajon.removePersistentDomain(forName: suite) }
        let m = MedidasDePlanos(cajon: cajon)
        XCTAssertEqual(m.unidad, .metros)
        m.unidad = .pulgadas
        m.ponerDibujado(.metros, ruta: "/una/planta.dwg")
        let otra = MedidasDePlanos(cajon: cajon)
        XCTAssertEqual(otra.unidad, .pulgadas)
        // La carpeta puede cambiar (una instalacion nueva); el plano, no.
        XCTAssertEqual(otra.dibujado("/otra/planta.dwg"), .metros)
        XCTAssertNil(otra.dibujado("/otra/alzado.dwg"))
        otra.ponerDibujado(nil, ruta: "/una/planta.dwg")
        XCTAssertNil(MedidasDePlanos(cajon: cajon).dibujado("/una/planta.dwg"))
    }
}

final class MiraYCapaTests: XCTestCase {
    func testElAsaDeUnPuntoEstaDondeIriaElDedo() {
        let p = CGPoint(x: 100, y: 100)
        let a = VistaPlanoMetal.asaDe(p)
        // El dedo, abajo a la derecha de la mira.
        XCTAssertEqual(a, CGPoint(x: 134, y: 152))
        XCTAssertEqual(VistaPlanoMetal.asaBajo(CGPoint(x: 140, y: 150), puntos: [.zero, p]), 1)
        XCTAssertNil(VistaPlanoMetal.asaBajo(p, puntos: [p]), "tocar el punto mismo no lo coge")
    }

    func testLoDeEncimaAcompanaAlPlanoYSeRehaceSiSeEstiraMucho() throws {
        let t = CGSize(width: 400, height: 800), medio = CGPoint(x: 200, y: 400)
        let c = CamaraPlano(centroX: 0, centroY: 0, px: 1)
        XCTAssertEqual(CapaEncimaPlano.acompanar(de: c, a: c, centro: medio, en: t), .identity)
        let cerca = CamaraPlano(centroX: 0, centroY: 0, px: 0.8)
        let m = try XCTUnwrap(CapaEncimaPlano.acompanar(de: c, a: cerca, centro: CGPoint(x: 210, y: 390), en: t))
        XCTAssertEqual(m.a, 1.25, accuracy: 1e-9)
        XCTAssertEqual(m.tx, 10)
        XCTAssertEqual(m.ty, -10)
        XCTAssertNil(CapaEncimaPlano.acompanar(de: c, a: CamaraPlano(centroX: 0, centroY: 0, px: 0.4), centro: medio, en: t))
        XCTAssertNil(CapaEncimaPlano.acompanar(de: c, a: c, centro: CGPoint(x: 350, y: 400), en: t))
    }

    func testLaInsigniaDeUnMarcador() {
        XCTAssertEqual(FilaDeVisor.emoji(de: "⭐️"), "⭐️")
        XCTAssertEqual(FilaDeVisor.emoji(de: ""), "📍")
        XCTAssertEqual(FilaDeVisor.emoji(de: "Eje 3"), "📍")
    }
}

final class QuitarYDevolverTests: XCTestCase {
    private func fichero() throws -> URL {
        let c = FileManager.default.temporaryDirectory.appendingPathComponent("pixpin-quitar-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: c, withIntermediateDirectories: true)
        addTeardownBlock { try? FileManager.default.removeItem(at: c) }
        return c.appendingPathComponent("anot-x.vistas.json")
    }

    @MainActor
    func testUnMarcadorQuitadoVuelveASuSitio() throws {
        let f = try fichero()
        let m = MarcadoresDeVista(fichero: f)
        for e in ["⭐️", "🔴", "✅"] { m.poner(x: 1, y: 2, ancho: 30, alto: 20, nombre: e) }
        let volver = try XCTUnwrap(m.quitar(en: 1))
        XCTAssertEqual(m.lista.map(\.nombre), ["⭐️", "✅"])
        volver()
        XCTAssertEqual(MarcadoresDeVista(fichero: f).lista.map(\.nombre), ["⭐️", "🔴", "✅"])
        XCTAssertNil(m.quitar(en: 9))
    }

    @MainActor
    func testUnMarcadorDelModeloVuelveASuSitio() throws {
        let f = try fichero()
        let m = MarcadoresDeVista(fichero: f)
        let a = m.poner3d(estado: ["dist": 1.0], nombre: "⭐️")
        let b = m.poner3d(estado: ["dist": 2.0])
        let quitado = m.del3d[0]
        m.quitar3d(a)
        XCTAssertEqual(m.del3d.map(\.id), [b])
        m.devolver3d(id: quitado.id, nombre: quitado.nombre, estado: quitado.estado, en: 0)
        XCTAssertEqual(MarcadoresDeVista(fichero: f).del3d.map(\.id), [a, b])
        XCTAssertEqual(MarcadoresDeVista(fichero: f).del3d.first?.nombre, "⭐️")
    }
}

/// Los puntos con su simbolo y la leyenda, nada mas abrir (salian al primer
/// toque).
final class PuntosAlAbrirTests: XCTestCase {
    @MainActor
    func testLosPuntosYLaLeyendaEstanDesdeElPrincipio() throws {
        let raiz = FileManager.default.temporaryDirectory.appendingPathComponent("puntos-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: raiz, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: raiz) }
        let nucleo = try Nucleo.abrir(raiz: raiz.path, nombreDelAparato: "iPad")
        let url = raiz.appendingPathComponent("puntos.csv")
        try "1,1000.0,2000.0,100.0,EJ\n2,1008.0,2001.5,100.2,BC\n3,1016.0,2003.0,100.4,TN\n"
            .write(to: url, atomically: true, encoding: .utf8)
        let r = try nucleo.abrirReplanteo(ruta: url.path, nombre: "puntos.csv")
        let m = ModeloReplanteo(r: r, nombre: "puntos.csv", url: url, nucleo: nucleo)
        defer { m.cerrar() }
        XCTAssertEqual(m.puntos.count, 3)
        XCTAssertEqual(m.leyenda.count, 3)
    }
}

final class SiriTareasTests: XCTestCase {
    private func suelta(_ t: String, _ cuando: Date?) -> AccionesApp.TareaSuelta {
        AccionesApp.TareaSuelta(id: t, texto: t, lista: "Inbox", cuando: cuando, chat: "c", mensaje: "m", indice: 0, crudo: t)
    }

    func testPrimeroLasQueTienenHoraYHoySoloLasDeHoy() {
        let ahora = Calendar.current.startOfDay(for: Date()).addingTimeInterval(10 * 3600)
        let t = [suelta("sin hora", nil), suelta("mañana", ahora.addingTimeInterval(86_400)),
                 suelta("hoy", ahora.addingTimeInterval(3600)), suelta("se pasó", ahora.addingTimeInterval(-90_000))]
        XCTAssertEqual(AccionesApp.enOrden(t, hoy: false, ahora: ahora).map(\.texto), ["se pasó", "hoy", "mañana", "sin hora"])
        XCTAssertEqual(AccionesApp.enOrden(t, hoy: true, ahora: ahora).map(\.texto), ["se pasó", "hoy"])
    }

    func testLoQueSiriDice() {
        XCTAssertEqual(MisTareas.frase([], soloHoy: true), "No tienes tareas pendientes para hoy.")
        XCTAssertEqual(MisTareas.frase([suelta("Comprar", nil)], soloHoy: false), "Tienes una tarea:\nComprar")
        let seis = (1 ... 6).map { suelta("t\($0)", nil) }
        XCTAssertTrue(MisTareas.frase(seis, soloHoy: false).hasSuffix("y 1 más"))
    }

    func testLosIconosLlevanElFormatoEscrito() {
        XCTAssertEqual(IconoDeFormato.rotulo("Planta baja.dwg"), "DWG")
        XCTAssertEqual(IconoDeFormato.rotulo("Memoria.pdf"), "PDF")
    }
}
