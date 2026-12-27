import PixPinCore
import UIKit
import XCTest
@testable import PixPinKit

/// Lo comun del sistema: el buzon del App Group, las ventanas de los
/// visores, los ficheros que llegan de fuera, las acciones rapidas y los
/// widgets.
final class SistemaTests: XCTestCase {
    private var raiz: URL!

    override func setUpWithError() throws {
        raiz = FileManager.default.temporaryDirectory.appendingPathComponent("buzon-\(UUID().uuidString)", isDirectory: true)
    }

    override func tearDownWithError() throws {
        try? FileManager.default.removeItem(at: raiz)
    }

    // MARK: El buzon

    func testLaListaDeProyectosVaYVuelveYSeOrdenaComoEnWindows() throws {
        let p = [
            ProyectoCompartido(id: "a", nombre: "Casa Rosales", tocado: 5, esGuardados: false),
            ProyectoCompartido(id: "g", nombre: "Mensajes guardados", tocado: 1, esGuardados: true),
            ProyectoCompartido(id: "t", nombre: "Tesis", tocado: 9, esGuardados: false),
        ]
        try BuzonCompartido.escribirProyectos(p, en: raiz)
        let leidos = BuzonCompartido.leerProyectos(en: raiz)
        XCTAssertEqual(Set(leidos), Set(p))
        // Guardados primero; luego lo ultimo tocado.
        XCTAssertEqual(BuzonCompartido.ordenados(leidos).map(\.id), ["g", "t", "a"])
        // Buscar sin mirar mayusculas ni tildes.
        XCTAssertEqual(BuzonCompartido.ordenados(leidos, buscando: "ROSÁLES").map(\.id), ["a"])
        XCTAssertEqual(BuzonCompartido.ordenados(leidos, buscando: "   ").count, 3)
    }

    func testSinListaNoHayProyectos() {
        XCTAssertTrue(BuzonCompartido.leerProyectos(en: raiz).isEmpty)
    }

    func testLosNombresNoChocanNiSeSalenDeLaCarpeta() {
        XCTAssertEqual(BuzonCompartido.nombreLibre("foto.png", usados: []), "foto.png")
        XCTAssertEqual(BuzonCompartido.nombreLibre("foto.png", usados: ["Foto.png", "foto (2).png"]), "foto (3).png")
        XCTAssertEqual(BuzonCompartido.nombreLibre("notas", usados: ["notas"]), "notas (2)")
        XCTAssertFalse(BuzonCompartido.nombreLibre("../../a/b:c.pdf", usados: []).contains("/"))
        XCTAssertFalse(BuzonCompartido.nombreLibre(".oculto", usados: []).hasPrefix("."))
        XCTAssertEqual(BuzonCompartido.nombreLibre("  ", usados: []), "archivo")
        XCTAssertLessThanOrEqual(BuzonCompartido.nombreLibre(String(repeating: "x", count: 300) + ".pdf", usados: []).count, 120)
    }

    func testLaNotaJuntaComentarioYTextosSinRepetir() {
        var e = EntregaCompartida(chat: "a", nombreDelChat: "Casa", comentario: " Mira esto ",
                                  textos: ["Mira esto", "https://ejemplo.es", ""], ficheros: [], creada: 0)
        XCTAssertEqual(BuzonCompartido.textoDeLaNota(e), "Mira esto\nhttps://ejemplo.es")
        e.comentario = ""
        e.textos = ["  "]
        XCTAssertNil(BuzonCompartido.textoDeLaNota(e))
    }

    @MainActor
    func testSinGrupoLoCompartidoVaPorElPortapapeles() throws {
        let pb = UIPasteboard.withUniqueName()
        defer { UIPasteboard.remove(withName: pb.name) }
        // Caso negativo: lo copiado por otra app no se toca.
        pb.string = "hola"
        XCTAssertFalse(BuzonCompartido.delPortapapeles(pb, a: raiz))
        XCTAssertEqual(pb.string, "hola")
        let c = try BuzonCompartido.nuevaEntrega(en: raiz)
        let n1 = try c.anadir(datos: Data("uno".utf8), nombre: "a.txt")
        let n2 = try c.anadir(datos: Data("dos".utf8), nombre: "b.txt")
        let e = EntregaCompartida(chat: "", nombreDelChat: "Mensajes guardados", comentario: "nota",
                                  textos: ["https://ejemplo.es"], ficheros: [n1, n2], creada: 1)
        XCTAssertTrue(try BuzonCompartido.alPortapapeles(c, e, en: pb))
        c.tirar()
        XCTAssertTrue(BuzonCompartido.delPortapapeles(pb, a: raiz))
        let llegada = try XCTUnwrap(BuzonCompartido.entregasPendientes(en: raiz).first)
        XCTAssertEqual(llegada.entrega, e)
        let dir = llegada.carpeta.appendingPathComponent(BuzonCompartido.carpetaFicheros)
        XCTAssertEqual(try String(contentsOf: dir.appendingPathComponent("b.txt"), encoding: .utf8), "dos")
        // No se recoge dos veces.
        XCTAssertFalse(BuzonCompartido.delPortapapeles(pb, a: raiz))
    }

    func testElGrupoSeLeeDelPerfilConQueSeFirmo() throws {
        let plist = try PropertyListSerialization.data(
            fromPropertyList: ["Entitlements": ["com.apple.security.application-groups": ["group.io.github.1xmanmax.pixpin.EQUIPO"]]],
            format: .xml, options: 0)
        let perfil = Data([0x30, 0x82, 0xFF]) + plist + Data([0x00, 0xA0])
        XCTAssertEqual(BuzonCompartido.grupos(delPerfil: perfil), ["group.io.github.1xmanmax.pixpin.EQUIPO"])
        XCTAssertTrue(BuzonCompartido.grupos(delPerfil: Data("nada".utf8)).isEmpty)
    }

    func testUnaEntregaSoloSeRecogeCuandoEstaAcabada() throws {
        let c = try BuzonCompartido.nuevaEntrega(en: raiz)
        let n1 = try c.anadir(datos: Data("hola".utf8), nombre: "nota.txt")
        let n2 = try c.anadir(datos: Data("otra".utf8), nombre: "nota.txt")
        XCTAssertEqual(n1, "nota.txt")
        XCTAssertEqual(n2, "nota (2).txt")
        // A medias (sin `entrega.json`): no se recoge.
        XCTAssertTrue(BuzonCompartido.entregasPendientes(en: raiz).isEmpty)
        let e = EntregaCompartida(chat: "a", nombreDelChat: "Casa", comentario: "", textos: [], ficheros: [n1, n2], creada: 1)
        try c.cerrar(e)
        let pendientes = BuzonCompartido.entregasPendientes(en: raiz)
        XCTAssertEqual(pendientes.count, 1)
        XCTAssertEqual(pendientes.first?.entrega, e)
        // Apartada no se reintenta sola; «Reintentar» la devuelve.
        BuzonCompartido.apartar(pendientes[0].carpeta)
        XCTAssertTrue(BuzonCompartido.entregasPendientes(en: raiz).isEmpty)
        XCTAssertEqual(BuzonCompartido.cuantasApartadas(en: raiz), 1)
        BuzonCompartido.reintentarApartadas(en: raiz)
        XCTAssertEqual(BuzonCompartido.entregasPendientes(en: raiz).count, 1)
        BuzonCompartido.quitar(pendientes[0].carpeta)
        XCTAssertTrue(BuzonCompartido.entregasPendientes(en: raiz).isEmpty)
    }

    func testLoAMediasViejoSeBorra() throws {
        let c = try BuzonCompartido.nuevaEntrega(en: raiz)
        _ = BuzonCompartido.entregasPendientes(en: raiz, ahora: Date())
        XCTAssertTrue(FileManager.default.fileExists(atPath: c.url.path), "lo reciente se deja: la extension puede estar escribiendo")
        _ = BuzonCompartido.entregasPendientes(en: raiz, ahora: Date().addingTimeInterval(2 * 86_400))
        XCTAssertFalse(FileManager.default.fileExists(atPath: c.url.path))
    }

    func testLosWidgetsVanYVuelven() throws {
        let w = DatosDeWidgets(escrita: 3, capturas: [.init(miniatura: "a.jpg", nombre: "Captura", cuando: 2)],
                               tareasDeHoy: [.init(titulo: "Llamar", proyecto: "Casa", hecha: false)],
                               avisos: [.init(titulo: "Obra", donde: "Casa", cuando: 5, clase: .mensaje)],
                               textos: .init(titulo: "Avisos", nada: "Nada", vencidas: "Vencidas"))
        try BuzonCompartido.escribirWidgets(w, en: raiz)
        XCTAssertEqual(BuzonCompartido.leerWidgets(en: raiz), w)
    }

    @MainActor
    func testSeOfrecenLosProyectosSinArchivadosNiAsistente() {
        func ficha(_ id: String, archivado: Bool = false, asistente: Bool = false) -> FichaChat {
            FichaChat(id: id, nombre: id, tocado: 0, resumen: "", hojas: 0, sinLeer: 0,
                      esGuardados: false, esAsistente: asistente, archivado: archivado, foto: nil)
        }
        let ofrecidos = RecogedorCompartido.proyectos(de: [ficha("a"), ficha("b", archivado: true), ficha("c", asistente: true)])
        XCTAssertEqual(ofrecidos.map(\.id), ["a"])
    }

    @MainActor
    func testElResumenDeLoRecogido() {
        var r = RecogedorCompartido.Resumen()
        XCTAssertNil(r.texto)
        r.anadir(proyecto: "Casa", ficheros: 2, nota: true)
        r.anadir(proyecto: "Casa", ficheros: 1, nota: false)
        XCTAssertEqual(r.texto, "Llegó a «Casa»: 3 archivos y 1 nota.")
        r.fallos = 1
        XCTAssertTrue(r.texto?.contains("no se pudo") == true)
    }

    // MARK: Ventanas

    func testLaPeticionDeVentanaGuardaRutasRelativasALaCarpetaDeDatos() throws {
        let datos = URL(fileURLWithPath: "/var/datos/PixPinMax", isDirectory: true)
        let dentro = datos.appendingPathComponent("proyectos/abc/plano.dwg")
        XCTAssertEqual(PeticionVentana.guardar(dentro, datos: datos), "proyectos/abc/plano.dwg")
        XCTAssertEqual(PeticionVentana.url(de: "proyectos/abc/plano.dwg", datos: datos).path, dentro.path)
        XCTAssertEqual(PeticionVentana.guardar(URL(fileURLWithPath: "/tmp/x.pdf"), datos: datos), "/tmp/x.pdf")
        XCTAssertEqual(PeticionVentana.url(de: "/tmp/x.pdf", datos: datos).path, "/tmp/x.pdf")

        let p = PeticionVentana(.plano(url: dentro, titulo: "Planta baja"), datos: datos)
        XCTAssertEqual(p.clase, .plano)
        XCTAssertEqual(p.ruta, "proyectos/abc/plano.dwg")
        XCTAssertEqual(p.nombre, "Planta baja")
        let vuelta = try JSONDecoder().decode(PeticionVentana.self, from: JSONEncoder().encode(p))
        XCTAssertEqual(vuelta, p)
        XCTAssertEqual(PeticionVentana(clase: .nota).nombre, "Nota")
    }

    // MARK: Ficheros de fuera

    func testCadaFicheroDeFueraVaASuSitio() {
        let landxml = Data("<?xml version=\"1.0\"?>\n<LandXML xmlns=\"http://www.landxml.org/schema/LandXML-1.2\">".utf8)
        XCTAssertEqual(AbrirFicheroDeFuera.destino(de: URL(fileURLWithPath: "/a/b.excalidraw")), .lienzo)
        XCTAssertEqual(AbrirFicheroDeFuera.destino(de: URL(fileURLWithPath: "/a/b.pixpin")), .proyecto)
        XCTAssertEqual(AbrirFicheroDeFuera.destino(de: URL(fileURLWithPath: "/a/b.PIXPIN2D")), .dibujoAntiguo)
        XCTAssertEqual(AbrirFicheroDeFuera.destino(de: URL(fileURLWithPath: "/a/b.landxml")), .terreno)
        XCTAssertEqual(AbrirFicheroDeFuera.destino(de: URL(fileURLWithPath: "/a/b.xml"), cabeza: landxml), .terreno)
        XCTAssertEqual(AbrirFicheroDeFuera.destino(de: URL(fileURLWithPath: "/a/b.xml"), cabeza: Data("<rss>".utf8)), .visor)
        XCTAssertEqual(AbrirFicheroDeFuera.destino(de: URL(fileURLWithPath: "/a/b.md")), .visor)
        XCTAssertEqual(AbrirFicheroDeFuera.destino(de: URL(fileURLWithPath: "/a/b.rvt")), .visor)
        XCTAssertFalse(AbrirFicheroDeFuera.esLandXML(nil))
    }

    // MARK: Acciones rapidas

    @MainActor
    func testLasAccionesRapidasSonLasDelPlist() {
        XCTAssertEqual(AccionesRapidas.Accion.allCases.count, 4)
        XCTAssertEqual(AccionesRapidas.Accion.nota.pedido?.accion, "nota_nueva")
        XCTAssertEqual(AccionesRapidas.Accion.buscar.pedido?.texto("cual"), "buscar")
        XCTAssertEqual(AccionesRapidas.Accion.sincronizar.pedido?.accion, "sincronizar")
        XCTAssertNil(AccionesRapidas.Accion.capturar.pedido)
        XCTAssertFalse(AccionesRapidas.hacer("otra.cosa"))
    }

    // MARK: Widgets

    func testLasTareasDeHoy() {
        let dia: Int64 = 86_400_000
        let hoy: Int64 = 1_760_000_000_000 / dia * dia
        func t(_ i: UInt32, _ texto: String, hecha: Bool = false, recuerda: Int64? = nil, dias: UInt32? = nil) -> Tarea {
            Tarea(indice: i, crudo: texto, texto: texto, hecha: hecha, recuerda: recuerda, creada: nil, dias: dias, imagenes: [])
        }
        let lista = ListaTareas(chat: "c", nombreChat: "Casa", guardados: false, mensaje: "m", titulo: "Tareas",
                                cuando: 0, esInbox: false, tareas: [
                                    t(0, "apuntada hoy", dias: 0),
                                    t(1, "a las diez", recuerda: hoy + 10 * 3_600_000),
                                    t(2, "a las ocho", recuerda: hoy + 8 * 3_600_000),
                                    t(3, "mañana", recuerda: hoy + dia + 1),
                                    t(4, "hecha", hecha: true, dias: 0),
                                    t(5, "vieja", dias: 9),
                                ], pendientes: 5, asignatura: nil)
        // Las que llevan hora salen con los avisos.
        let hechas = DatosDeWidgetsIPad.tareasDeHoy([lista])
        XCTAssertEqual(hechas.map(\.titulo), ["apuntada hoy"])
        XCTAssertEqual(hechas.first?.proyecto, "Casa")
        // Con lo que hace falta para completarla desde el widget.
        XCTAssertEqual(hechas.first?.id, AccionesApp.idDeTarea(lista, lista.tareas.first { $0.texto == "apuntada hoy" }!))
    }

    func testLosAvisosDelWidgetVanPorSuHora() {
        let ahora: Int64 = 1_760_000_000_000, hora: Int64 = 3_600_000
        func r(_ texto: String, _ cuando: Int64, tarea: Bool = true, nivel: UInt8 = 1, intensidad: UInt8 = 0) -> RecordatorioMac {
            RecordatorioMac(chat: "c", nombreChat: "Casa", id: texto, cuandoUtcMs: cuando, texto: texto,
                            tarea: tarea ? TareaRecordada(lista: "l", indice: 0) : nil, nivel: nivel, intensidad: intensidad)
        }
        let avisos = DatosDeWidgetsIPad.avisos([
            r("☑ mañana", ahora + 24 * hora),
            r("☑ vencida", ahora - hora),
            r("mensaje que ya sonó", ahora - hora, tarea: false, nivel: 0),
            r("☑ previo", ahora + 1, intensidad: 2),
            r("mensaje", ahora + hora, tarea: false, nivel: 0),
        ], clases: [], ahoraMs: ahora)
        XCTAssertEqual(avisos.map(\.titulo), ["vencida", "mensaje", "mañana"])
        XCTAssertEqual(avisos.map(\.clase), [.tarea, .mensaje, .tarea])
    }

    /// Lo que suena sigue en su tarjeta hasta que se marca; con otra hora, ya
    /// no es lo de antes.
    func testLoQueSonoSigueEnElWidgetHastaMarcarlo() {
        let ahora: Int64 = 1_760_000_000_000
        func lista(hecha: Bool, recuerda: Int64?) -> ListaTareas {
            ListaTareas(chat: "c", nombreChat: "Casa", guardados: false, mensaje: "m", titulo: "Tareas", cuando: 0, esInbox: false,
                        tareas: [Tarea(indice: 0, crudo: "Llamar a Ana", texto: "Llamar a Ana", hecha: hecha, recuerda: recuerda,
                                       creada: nil, dias: 0, imagenes: [])], pendientes: hecha ? 0 : 1, asignatura: nil)
        }
        var a = AtendidosDelWidget()
        a.poner(.init(titulo: "Llamar a Ana", donde: "Casa", cuando: ahora - 1000, clase: .tarea, id: "c/m/0/", llamada: true))
        let sigue = a.juntar([], listas: [lista(hecha: false, recuerda: nil)], ahoraMs: ahora)
        XCTAssertEqual(sigue.map(\.id), ["c/m/0/Llamar a Ana"])
        XCTAssertEqual(sigue.first?.hecho, false)
        XCTAssertEqual(sigue.first?.llamada, true)
        XCTAssertEqual(a.juntar([], listas: [lista(hecha: true, recuerda: nil)], ahoraMs: ahora).first?.hecho, true)
        XCTAssertTrue(a.juntar([], listas: [lista(hecha: false, recuerda: ahora)], ahoraMs: ahora).isEmpty, "se le puso otra hora")
        XCTAssertTrue(a.juntar([], listas: [], ahoraMs: ahora).isEmpty, "se borro")
        XCTAssertTrue(a.juntar([], listas: [lista(hecha: false, recuerda: nil)], ahoraMs: ahora + 2 * 86_400_000).isEmpty)
        let id = AtendidosDelWidget.idDeMensaje("c", "m9", 5)
        XCTAssertEqual(AtendidosDelWidget.mensaje(de: id)?.mensaje, "m9")
        XCTAssertNil(AtendidosDelWidget.mensaje(de: "c/m/0/aviso"))
    }

    func testLaListaDelWidgetVaPorHoraYDejaLoRecienMarcado() {
        func t(_ i: UInt32, _ x: String, hecha: Bool = false, recuerda: Int64? = nil) -> Tarea {
            Tarea(indice: i, crudo: x, texto: x, hecha: hecha, recuerda: recuerda, creada: nil, dias: 3, imagenes: [])
        }
        let l = ListaTareas(chat: "c", nombreChat: "Casa", guardados: false, mensaje: "m", titulo: "Tareas", cuando: 0, esInbox: false,
                            tareas: [t(0, "sin hora"), t(1, "tarde", recuerda: 9_000_000), t(2, "hecha antes", hecha: true),
                                     t(3, "recien hecha", hecha: true), t(4, "pronto", recuerda: 5_000_000)],
                            pendientes: 3, asignatura: nil)
        let w = DatosDeWidgetsIPad.lista([l], hechas: ["c/m/3/recien hecha"])
        XCTAssertEqual(w.map(\.titulo), ["pronto", "tarde", "sin hora", "recien hecha"])
        XCTAssertEqual(w.map(\.hecha), [false, false, false, true])
    }

    func testLoProximoEnVivoEsLoDeLaHoraQueViene() {
        let ahora = Date(timeIntervalSince1970: 1_760_000_000)
        func a(_ t: String, _ s: Double, hecho: Bool? = nil) -> DatosDeWidgets.Aviso {
            .init(titulo: t, donde: "", cuando: Int64((ahora.timeIntervalSince1970 + s) * 1000), clase: .tarea, id: t, hecho: hecho)
        }
        XCTAssertEqual(ActividadesEnVivo.proximo([a("hecho", 60, hecho: true), a("luego", 1200), a("antes", 600), a("paso", -5)],
                                                 ahora: ahora)?.titulo, "antes")
        XCTAssertNil(ActividadesEnVivo.proximo([a("mañana", 86_400)], ahora: ahora))
        // La lista: los de una semana, en orden y sin lo hecho.
        XCTAssertEqual(ActividadesEnVivo.lista([a("tarde", 50_000), a("ya", 60, hecho: true), a("pronto", 600), a("lejos", 900_000)],
                                               ahora: ahora).map(\.titulo), ["pronto", "tarde"])
    }

    /// Hecho y no hecho desde el widget, de verdad: la tarea se tacha, su
    /// tarjeta sigue y se puede volver atras.
    @MainActor
    func testHechoYNoHechoDesdeElWidget() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("widget-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let nucleo = try Nucleo.abrir(raiz: dir.path, nombreDelAparato: "iPhone de prueba")
        let acciones = AccionesApp(nucleo: nucleo)
        _ = try await acciones.apuntar("Llamar a Ana", cuando: Date().addingTimeInterval(7200), comoLlamada: true)
        let textos = DatosDeWidgets.Textos(titulo: "", nada: "", vencidas: "")
        let buzon = try XCTUnwrap(raiz)
        func datos() throws -> DatosDeWidgets {
            _ = DatosDeWidgetsIPad.escribir(nucleo: nucleo, textos: textos, en: buzon)
            return try XCTUnwrap(BuzonCompartido.leerWidgets(en: buzon))
        }
        let antes = try datos()
        let id = try XCTUnwrap(antes.avisos.first?.id)
        XCTAssertEqual(antes.avisos.first?.llamada, true)
        XCTAssertEqual(antes.lista?.first?.llamada, true)
        XCTAssertEqual(antes.pendientes, 1)
        try await acciones.marcarDesdeFuera(id: id, hecho: true)
        let hecho = try datos()
        XCTAssertEqual(hecho.avisos.map(\.hecho), [true])
        XCTAssertEqual(hecho.lista?.map(\.hecha), [true])
        XCTAssertEqual(hecho.pendientes, 0)
        try await acciones.marcarDesdeFuera(id: id, hecho: false)
        let vuelta = try datos()
        XCTAssertEqual(vuelta.avisos.count, 1)
        XCTAssertNotEqual(vuelta.avisos.first?.hecho, true)
        XCTAssertEqual(vuelta.pendientes, 1)
    }
}
