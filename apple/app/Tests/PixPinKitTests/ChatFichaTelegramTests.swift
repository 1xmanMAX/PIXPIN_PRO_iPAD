// La ficha del chat al estilo Telegram (Windows 99f918a, 2439c5c, 8c92ba4 y
// bd8ac36; Mac `CajaDelChatTests`): sin la pestana de los proyectos (Mac 99d1dbe), las
// fotos de las notas ricas en «Fotos», lo mas nuevo primero, los meses, las
// negritas de lo buscado y el teclado. Y la mezcla del motor de audio de
// Windows por la que graban ahora la voz y la clase (`Voz/MezclaVoz.swift`).

import AVFoundation
import Foundation
import PixPinCore
@testable import PixPinKit
import XCTest

private func carpetaFicha(_ nombre: String) throws -> URL {
    let u = FileManager.default.temporaryDirectory
        .appendingPathComponent("pixpin-ficha-\(nombre)-\(UUID().uuidString)", isDirectory: true)
    try FileManager.default.createDirectory(at: u, withIntermediateDirectories: true)
    return u
}

final class ChatFichaTelegramTests: XCTestCase {
    // MARK: Lo del nucleo

    func testLaFichaSeAbreEnLaGaleriaSinProyectos() throws {
        // Sin la pestana «Proyectos» (Windows e16087a, Mac 99d1dbe): la
        // primera con algo, y en un chat sin hojas, «Todo».
        let carpeta = try carpetaFicha("sin-proyectos")
        defer { try? FileManager.default.removeItem(at: carpeta) }
        let nucleo = try Nucleo.abrir(raiz: carpeta.path, nombreDelAparato: "iPad")
        let chat = try nucleo.crearChat(nombre: "Casa Lima").id
        _ = try nucleo.crearChat(nombre: "Puente Sur")
        _ = try nucleo.escribirNota(chat: chat, texto: "hola", respondeA: nil)
        let f = try nucleo.fichaDelChat(chat: chat, actual: nil)
        XCTAssertNotEqual(f.primera, .galeria, "sin hojas, la galeria no sale")
        XCTAssertEqual(f.pestanas.first?.seccion, f.primera)
        // Caso negativo: ninguna pestana lista los otros proyectos.
        let todo = try nucleo.cosasDeLaFicha(chat: chat, seccion: .todo, buscado: "puente")
        XCTAssertTrue(todo.isEmpty)
    }

    func testLasFotosDeUnaNotaRicaSalenEnFotosConSuNombre() throws {
        let carpeta = try carpetaFicha("notas")
        defer { try? FileManager.default.removeItem(at: carpeta) }
        let nucleo = try Nucleo.abrir(raiz: carpeta.path, nombreDelAparato: "iPad")
        let chat = try nucleo.crearChat(nombre: "Obra").id
        _ = try nucleo.escribirNota(chat: chat, texto: "# Obra\n\n![planta|300](pixpin:files/a.png)\n\n![](pixpin:files/b.png)",
                                    respondeA: nil)
        let fotos = try nucleo.cosasDeLaFicha(chat: chat, seccion: .fotos, buscado: "")
        XCTAssertEqual(fotos.map(\.foto), [0, 1])
        XCTAssertEqual(fotos.first?.alt, "planta", "sin el ancho del editor")
        XCTAssertEqual(TextosFicha.nombre(fotos[0]), "planta")
        // Caso negativo: la foto no esta en el aparato y no es un enlace.
        XCTAssertNil(fotos.first?.rutaFoto)
        XCTAssertNil(fotos.first?.enlace)
        XCTAssertNotEqual(ModeloFichaDelChat.clave(fotos[0]), ModeloFichaDelChat.clave(fotos[1]))
    }

    func testLoMasNuevoVaPrimero() throws {
        let carpeta = try carpetaFicha("orden")
        defer { try? FileManager.default.removeItem(at: carpeta) }
        let nucleo = try Nucleo.abrir(raiz: carpeta.path, nombreDelAparato: "iPad")
        let chat = try nucleo.crearChat(nombre: "Orden").id
        _ = try nucleo.escribirNota(chat: chat, texto: "primera", respondeA: nil)
        _ = try nucleo.escribirNota(chat: chat, texto: "segunda", respondeA: nil)
        let todo = try nucleo.cosasDeLaFicha(chat: chat, seccion: .todo, buscado: "")
        XCTAssertEqual(todo.map(\.mensaje.texto), ["segunda", "primera"])
    }

    // MARK: Lo de Swift

    func testLosTextosYLosMeses() {
        // Sin la pestana «Proyectos» (Windows e16087a): la galeria va delante.
        XCTAssertEqual(TextosFicha.rotulo(.galeria), "Galería")
        XCTAssertEqual(TextosFicha.vacia(.galeria), "Las hojas del proyecto saldrán aquí")
        XCTAssertNil(TextosFicha.clase("NOTA"), "una nota es solo su texto")
        XCTAssertEqual(TextosFicha.clase("CROQUIS"), "CROQUIS")
        var c = DateComponents()
        c.year = 2026
        c.month = 10
        c.day = 25
        c.hour = 12
        let octubre = Int64(Calendar.current.date(from: c)!.timeIntervalSince1970 * 1000)
        c.month = 11
        let noviembre = Int64(Calendar.current.date(from: c)!.timeIntervalSince1970 * 1000)
        XCTAssertEqual(TextosFicha.rotuloDelMes(octubre), "Octubre de 2026")
        XCTAssertEqual(TextosFicha.claveDelMes(noviembre) - TextosFicha.claveDelMes(octubre), 1)
        // Lo mas nuevo arriba: noviembre, noviembre, octubre son dos meses.
        let meses = ModeloFichaDelChat.agrupar(cuando: [noviembre, noviembre, octubre])
        XCTAssertEqual(meses.map(\.desde), [0, 2])
        XCTAssertEqual(meses.map(\.hasta), [2, 3])
        XCTAssertTrue(ModeloFichaDelChat.agrupar(cuando: []).isEmpty)
        // Lo buscado, en negrita; sin nada buscado, nada que marcar.
        XCTAssertEqual(negritasDeLaFicha(texto: "Casa Lima", buscado: "lima").first?.inicio, 5)
        XCTAssertTrue(negritasDeLaFicha(texto: "Casa Lima", buscado: "").isEmpty)
        XCTAssertEqual(duracionEnLaFicha(ms: 7_000), "0:07")
        // Cuantas hay, bajo el nombre.
        XCTAssertEqual(TextosFicha.cuantas(.musica, 107), "107 audios")
        XCTAssertEqual(TextosFicha.cuantas(.archivos, 1), "1 archivo")
    }

    @MainActor
    func testElTecladoCambiaDePestanaYEscCierra() throws {
        let carpeta = try carpetaFicha("teclado")
        defer { try? FileManager.default.removeItem(at: carpeta) }
        let almacen = try Almacen(raiz: carpeta)
        let m = ModeloFichaDelChat(chat: "nada", almacen: almacen)
        var cerrada = false
        m.alCerrar = { cerrada = true }
        // Sin pestanas leidas, ← → no van a ningun sitio, pero son suyas.
        XCTAssertTrue(m.tecla(.derecha))
        XCTAssertFalse(cerrada)
        // Con la lupa, ← → son de su caja y Esc la apaga sin cerrar.
        m.buscando = true
        XCTAssertFalse(m.tecla(.izquierda))
        XCTAssertTrue(m.tecla(.escape))
        XCTAssertFalse(m.buscando)
        XCTAssertFalse(cerrada)
        // Sin foco ni previa, Esc cierra.
        XCTAssertTrue(m.tecla(.escape))
        XCTAssertTrue(cerrada)
    }

    // MARK: La mezcla del motor de audio

    func testLaMezclaDelNucleoVaAlRelojYNoSaleAntesDeEmpezar() throws {
        let m = try MezclaDeAudio.nueva(fuentes: [FuenteDeMezcla(papel: .microfono, muestreo: 44_100, canales: 2)],
                                        muestreo: 48_000)
        XCTAssertEqual(m.empujar(fuente: 0, muestras: [Float](repeating: 0.25, count: 882 * 2), canales: 2,
                                 separadas: true), 882)
        let primero = m.mezclar()
        XCTAssertEqual(primero.posicion, 0)
        XCTAssertTrue(primero.muestras.isEmpty)
        XCTAssertEqual(m.llevadoMs(), 0)
        // Caso negativo: una fuente que no existe no entra.
        XCTAssertEqual(m.empujar(fuente: 7, muestras: [0, 0], canales: 1, separadas: false), 0)
        XCTAssertThrowsError(try MezclaDeAudio.nueva(fuentes: [], muestreo: 48_000))
        // En pausa el medidor no se mueve.
        m.pausar(pausa: true)
        XCTAssertEqual(m.nivel(), 0)
    }

    /// La grabadora de Apple: los picos de su medidor, y las palabras del
    /// reconocedor con su punto pegado.
    func testLaGrabadoraYLasPalabras() {
        XCTAssertEqual(MicrofonoNativo.amplitud(dB: 0), 1)
        XCTAssertEqual(MicrofonoNativo.amplitud(dB: -20), 0.1, accuracy: 0.001)
        XCTAssertEqual(MicrofonoNativo.amplitud(dB: -160), 0)
        var p = RepartoPicos(muestreo: 48_000)
        p.pico(100)
        p.pico(200)
        XCTAssertEqual(p.terminar(), [100, 200])
        let v = AnalizadorDeVoz.juntar([(0, 0.4, "Hola"), nil, (0.5, 0.9, " mundo"), nil], sueltos: ["Hola", ",", " mundo", "."])
        XCTAssertEqual(v.map(\.texto), ["Hola,", "mundo."])
        XCTAssertEqual(v[1].desde, 0.5)
        let ps = [PalabraQueSuena(inicio: 0, fin: 4, desdeMs: 0, hastaMs: 400), PalabraQueSuena(inicio: 5, fin: 10, desdeMs: 500, hastaMs: 900)]
        let t = TextoAlSonar.texto([ParrafoDeVoz(ms: 0, texto: "Hola mundo", palabras: ps)], ms: 600)
        XCTAssertEqual(String(t.characters), "Hola mundo")
        XCTAssertEqual(t.runs.filter { $0.backgroundColor != nil }.map { String(t[$0.range].characters) }, ["mundo"])
    }
}
