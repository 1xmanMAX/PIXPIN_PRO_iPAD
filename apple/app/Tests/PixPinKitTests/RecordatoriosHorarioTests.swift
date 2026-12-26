// El horario de clases semanal y la llamada en el iPad: la rejilla (dias y
// franjas de 15 min), la semana del nucleo editada desde el modelo (con
// deshacer), lo puro de la llamada (volver a llamar, colgar sola) y el
// timbre que se hace aqui para la notificacion.

import Foundation
import PixPinCore
@testable import PixPinKit
import XCTest

@MainActor
final class RecordatoriosHorarioTests: XCTestCase {
    // MARK: La rejilla

    func testLaRejillaRedondeaALaFranjaDe15MinYNoSeSale() {
        let r = ReglasHorario(cuantosDias: 6, anchoDia: 100, altoHora: 60)
        XCTAssertEqual(r.altoTotal, 15 * 60)
        XCTAssertEqual(r.y(8 * 60), 60)
        // 8:29 cae en la franja de las 8:15.
        XCTAssertEqual(r.minuto(enY: 60 + 29), 8 * 60 + 15)
        XCTAssertEqual(r.minutoCercano(enY: 60 + 29), 8 * 60 + 30)
        // Fuera de la rejilla: dentro.
        XCTAssertEqual(r.minuto(enY: -50), ReglasHorario.desde)
        XCTAssertEqual(r.minuto(enY: 99_999), ReglasHorario.hasta - ReglasHorario.paso)
        XCTAssertEqual(r.dia(enX: 250), 2)
        XCTAssertEqual(r.dia(enX: 9_999), 5, "sin domingo, el sabado es el ultimo")
        XCTAssertEqual(r.dia(enX: -3), 0)
        XCTAssertEqual(ReglasHorario.tramo(8 * 60, 10 * 60 + 15), "8:00–10:15")
    }

    func testHoyEsElDiaDelHorario() throws {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = try XCTUnwrap(TimeZone(identifier: "Europe/Madrid"))
        // El 26 de octubre de 2026 es lunes.
        let lunes = try XCTUnwrap(c.date(from: DateComponents(year: 2026, month: 10, day: 26, hour: 9, minute: 40)))
        XCTAssertEqual(ReglasHorario.hoy(lunes, calendario: c), 0)
        XCTAssertEqual(ReglasHorario.hoy(lunes.addingTimeInterval(6 * 86400), calendario: c), 6, "domingo")
        XCTAssertEqual(ReglasHorario.ahora(lunes, calendario: c), 9 * 60 + 40)
    }

    // MARK: La semana del nucleo

    func testLaSemanaSeEditaYSeDeshace() throws {
        let (almacen, raiz) = try almacenTemporalOrganizar("horario")
        defer { try? FileManager.default.removeItem(at: raiz) }
        let m = ModeloSemana(nucleo: almacen.nucleo)
        XCTAssertNil(m.error)
        m.cambiar { _ = $0.anadirAsignatura(escrito: "Geometría @A-12") }
        XCTAssertEqual(m.asignaturas.map(\.nombre), ["Geometría"])
        XCTAssertEqual(m.asignaturas.first?.aula, "A-12")
        // Soltarla el martes a las 8:10: una clase de 1 h desde las 8:00.
        m.cambiar { $0.soltar(asignatura: 0, dia: 1, minuto: 8 * 60 + 10) }
        let b = try XCTUnwrap(m.bloques.first)
        XCTAssertEqual([b.dia, UInt8(b.inicio / 60)], [1, 8])
        XCTAssertEqual(b.fin - b.inicio, 60)
        // Alargarla: en saltos de 15 min.
        m.cambiar { $0.alargar(i: 0, fin: 9 * 60 + 50) }
        XCTAssertEqual(m.bloques.first?.fin, 9 * 60 + 45)
        // Se escribio en horario.md (lo que lee el vigia).
        XCTAssertTrue(m.texto()?.contains("Geometría") == true)
        // Borrar y deshacer.
        m.cambiar(deshacible: "Clase borrada: Geometría") { $0.borrar(i: 0) }
        XCTAssertTrue(m.bloques.isEmpty)
        XCTAssertEqual(m.deshacer, "Clase borrada: Geometría")
        m.hacerDeshacer()
        XCTAssertEqual(m.bloques.count, 1)
        XCTAssertNil(m.deshacer)
        // Caso negativo: repetir la asignatura no la duplica.
        m.cambiar { XCTAssertFalse($0.anadirAsignatura(escrito: "Geometría")) }
        XCTAssertEqual(m.asignaturas.count, 1)
    }

    /// El «+» de «Nueva asignatura» (Windows `Accion::Anadir`, Mac
    /// 2bc4982): la guarda con su aula, le crea su lista de tareas y lo dice;
    /// repetida no anade otra.
    func testAnadirUnaAsignaturaConElMasLeCreaSuLista() throws {
        let (almacen, raiz) = try almacenTemporalOrganizar("horario-mas")
        defer { try? FileManager.default.removeItem(at: raiz) }
        let m = ModeloSemana(nucleo: almacen.nucleo)
        XCTAssertNil(m.anadir("   "), "sin nombre, nada")
        XCTAssertEqual(m.anadir("Geometría @A-12"), "Geometría")
        XCTAssertEqual(m.asignaturas.map(\.aula), ["A-12"])
        XCTAssertEqual(m.aviso, "Arrastra «Geometría» a la semana")
        let listas = try almacen.nucleo.tareas(desfaseMs: 0)
        let lista = almacen.nucleo.listaDeAsignatura(listas: listas, asignatura: "geometria")
        XCTAssertNotNil(lista)
        // La linea nace con el enlace a su lista (Windows 71bf70f, Mac 8885dcd).
        let texto = m.texto() ?? ""
        XCTAssertTrue(texto.contains("## Asignaturas\nAsignatura Geometría @A-12 lista:\(lista?.mensaje ?? "-")\n"), texto)
        // En Tareas, con el color de la asignatura aunque este vacia.
        XCTAssertNotNil(listas.first { $0.mensaje == lista?.mensaje }?.asignatura)
        // Caso negativo: repetida (sin tildes ni mayusculas) no anade otra.
        XCTAssertEqual(m.anadir("GEOMETRIA"), "Geometría")
        XCTAssertEqual(m.asignaturas.count, 1)
        XCTAssertEqual(m.aviso, "«Geometría» ya está en la lista")
        XCTAssertNil(m.error)
    }

    /// Renombrar una asignatura en su ficha renombra su lista, que sigue con
    /// sus tareas (Windows 71bf70f, Mac 8885dcd); a otra que ya esta, nada.
    func testRenombrarUnaAsignaturaRenombraSuLista() throws {
        let (almacen, raiz) = try almacenTemporalOrganizar("horario-renombrar")
        defer { try? FileManager.default.removeItem(at: raiz) }
        let nucleo = almacen.nucleo
        let m = ModeloSemana(nucleo: nucleo)
        XCTAssertEqual(m.anadir("Geometría"), "Geometría")
        _ = try nucleo.apuntarEnAsignatura(asignatura: "Geometría", texto: "compás", imagenes: [], desfaseMs: 0)
        XCTAssertEqual(m.renombrar(0, a: "Dibujo"), .hecho(antes: "Geometría", nombre: "Dibujo"))
        XCTAssertEqual(m.asignaturas.map(\.nombre), ["Dibujo"])
        let listas = try nucleo.tareas(desfaseMs: 0)
        XCTAssertEqual(nucleo.listaDeAsignatura(listas: listas, asignatura: "dibujo")?.tareas.count, 1)
        // Caso negativo: a un nombre que ya esta, nada (y se dice).
        XCTAssertEqual(m.anadir("Física"), "Física")
        XCTAssertEqual(m.renombrar(1, a: "DIBUJO"), .repetida(nombre: "Dibujo"))
        XCTAssertEqual(m.asignaturas.map(\.nombre), ["Dibujo", "Física"])
        XCTAssertEqual(m.aviso, "«Dibujo» ya está en la lista")
        XCTAssertNil(m.error)
    }

    // MARK: La llamada

    func testVolverALlamarYColgarSola() {
        XCTAssertEqual(Llamada.volverEn.map(Llamada.rotulo(deVolver:)), ["5 min", "15 min", "30 min", "1 h", "2 h"])
        let t0 = Date(timeIntervalSince1970: 1000)
        XCTAssertEqual(Llamada.horaDeVolver(t0, minutos: 15), t0.addingTimeInterval(900))
        XCTAssertFalse(Llamada.tocaColgar(.sonando, desde: t0, ahora: t0.addingTimeInterval(44.9), acaboEn: nil))
        XCTAssertTrue(Llamada.tocaColgar(.sonando, desde: t0, ahora: t0.addingTimeInterval(45), acaboEn: nil))
        XCTAssertFalse(Llamada.tocaColgar(.contestada, desde: t0, ahora: t0.addingTimeInterval(500), acaboEn: nil),
                       "mientras suena la nota no cuelga")
        XCTAssertTrue(Llamada.tocaColgar(.contestada, desde: t0, ahora: t0.addingTimeInterval(302), acaboEn: t0.addingTimeInterval(2)),
                      "solo si se queda olvidada")
        XCTAssertFalse(Llamada.tocaColgar(.contestada, desde: t0, ahora: t0.addingTimeInterval(62), acaboEn: t0.addingTimeInterval(2)),
                       "acabado el recado sigue: se puede repetir")
        XCTAssertEqual(Llamada.titulo("  "), "Llamada")
        XCTAssertTrue(Llamada.aunSuena(t0, ahora: t0.addingTimeInterval(60)))
        XCTAssertFalse(Llamada.aunSuena(t0, ahora: t0.addingTimeInterval(11 * 60)), "eso ya es una llamada perdida")
        XCTAssertTrue(Llamada.esDelHorario("horario:3:2026-10-26|123"))
        XCTAssertFalse(Llamada.esDelHorario("m1"))
    }

    /// Una tarea puesta como llamada llama tambien con la app cerrada (antes,
    /// un aviso mudo); sus avisos previos y las de tarjeta, no.
    func testLaTareaComoLlamadaLlevaTimbreConLaAppCerrada() throws {
        func puesto(_ nivel: UInt8, id: String = "tarea:l:1") -> RecordatorioPuesto {
            RecordatorioPuesto(RecordatorioMac(chat: "c", nombreChat: "Obra", id: id, cuandoUtcMs: 1_800_000_000_000,
                                               texto: "Llamar a Ana", tarea: TareaRecordada(lista: "l", indice: 2),
                                               nivel: nivel, intensidad: 0), desfaseHoy: 0)
        }
        XCTAssertFalse(puesto(1).llamada)
        XCTAssertTrue(puesto(2).llamada)
        XCTAssertTrue(puesto(3).llamada)
        XCTAssertFalse(puesto(3, id: "tarea-aviso:15:1:2:x").llamada)
        let a = AvisosRecordatorio.aviso(de: puesto(4))
        XCTAssertEqual(a.categoria, .llamada)
        XCTAssertEqual(a.sonido, TonoLlamada.nombre)
        // Los botones de la alarma llevan lo que hace falta para contestarla.
        let datos = AlarmaDeLlamada.leido(AlarmaDeLlamada.escrito(a.datos))
        XCTAssertEqual(datos, a.datos)
        XCTAssertEqual(AvisosRecordatorio.tarea(de: datos), TareaRecordada(lista: "l", indice: 2))
        XCTAssertEqual(datos[AvisosRecordatorio.claveNombreChat], "Obra")
        XCTAssertNotNil(datos[AvisosRecordatorio.claveConVoz])
        // La misma llamada, la misma alarma; a otra hora, otra.
        let t = Date(timeIntervalSince1970: 1_800_000_000)
        XCTAssertEqual(AlarmaDeLlamada.idDe(clave: a.id, cuando: t), AlarmaDeLlamada.idDe(clave: a.id, cuando: t))
        XCTAssertNotEqual(AlarmaDeLlamada.idDe(clave: a.id, cuando: t),
                          AlarmaDeLlamada.idDe(clave: a.id, cuando: t.addingTimeInterval(60)))
    }

    func testElAvisoDeUnaLlamadaLlevaElTimbreYElNombre() {
        var r = RecordatorioPuesto(chat: Recordatorios.chatHorario, id: "horario:1", cuando: Date(timeIntervalSince1970: 50),
                                   texto: "Física")
        r.llamada = true
        let a = AvisosRecordatorio.aviso(de: r)
        XCTAssertEqual(a.categoria, .llamada)
        XCTAssertEqual(a.sonido, TonoLlamada.nombre)
        XCTAssertEqual(a.titulo, "Llamada entrante")
        XCTAssertEqual(a.texto, "Física")
        XCTAssertEqual(a.datos[Llamada.claveNombre], "Física")
        XCTAssertEqual(CategoriaAviso.llamada.acciones, [.posponer])
        XCTAssertEqual(CategoriaAviso.llamada.alPulsar, .abrir)
        // Un recordatorio de siempre sigue igual.
        let normal = AvisosRecordatorio.aviso(de: RecordatorioPuesto(chat: "c", id: "m", cuando: Date(), texto: "x"))
        XCTAssertEqual(normal.categoria, .recordatorio)
        XCTAssertNil(normal.sonido)
    }

    func testElTimbreEsUnWavDeMenosDe30Segundos() {
        XCTAssertEqual(TonoLlamada.envolvente(0.2), 1)
        XCTAssertEqual(TonoLlamada.envolvente(0.5), 0, "el silencio de en medio")
        XCTAssertEqual(TonoLlamada.envolvente(0.8), 1)
        XCTAssertEqual(TonoLlamada.envolvente(2.0), 0)
        XCTAssertEqual(TonoLlamada.envolvente(3.2), 1, "otra vez, cada 3 s")
        XCTAssertLessThan(TonoLlamada.envolvente(0.001), 1, "sube sin chasquido")
        let d = TonoLlamada.wav(segundos: 1, muestrasPorSegundo: 8000)
        XCTAssertEqual(d.count, 44 + 8000 * 2)
        XCTAssertEqual(String(decoding: d.prefix(4), as: UTF8.self), "RIFF")
        XCTAssertEqual(String(decoding: d[8 ..< 12], as: UTF8.self), "WAVE")
        XCTAssertLessThan(TonoLlamada.segundos, 30)
    }

    /// Los tonos de PinDesk: suenan, no saturan y vibran con el mismo ritmo.
    func testLosTonosDePinDesk() {
        for t in TonoDeAviso.allCases where t != .sistema {
            let m = Sintetizador.muestras(t.golpes, timbre: t.timbre, segundos: 1.5, porSegundo: 8000)
            XCTAssertEqual(m.count, 12_000)
            XCTAssertEqual(m.map(abs).max() ?? 0, 0.89, accuracy: 0.01, t.nombre)
            XCTAssertGreaterThanOrEqual(Vibrador.eventos(t.golpes).count, t.golpes.count)
            XCTAssertEqual(Vibrador.eventos(t.golpes).first?.relativeTime, 0)
        }
        XCTAssertTrue(TonoDeAviso.sistema.golpes.isEmpty)
        XCTAssertNil(TonoDeAviso.sistema.preparar())
        let d = Sintetizador.wav([0, 1, -1], porSegundo: 8000)
        XCTAssertEqual(d.count, 44 + 6)
        XCTAssertEqual(String(decoding: d.prefix(4), as: UTF8.self), "RIFF")
        // El timbre cabe entero en cada vuelta de tres segundos.
        for t in TimbreDeLlamada.allCases {
            XCTAssertLessThan((t.golpes.last.map { $0.en + $0.largo }) ?? 0, TimbreDeLlamada.vuelta)
        }
    }

    func testDeslizarParaContestar() {
        XCTAssertTrue(DeslizarParaContestar.contesta(240, impulso: 240, recorrido: 300))
        XCTAssertTrue(DeslizarParaContestar.contesta(120, impulso: 500, recorrido: 300), "un tirón rápido")
        XCTAssertFalse(DeslizarParaContestar.contesta(120, impulso: 150, recorrido: 300))
        XCTAssertFalse(DeslizarParaContestar.contesta(10, impulso: 900, recorrido: 300), "un roce no contesta")
    }

    /// Lo que dice el boton de la hoja de la hora y la forma.
    func testComoAvisaUnaTarea() throws {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = .current
        let ahora = try XCTUnwrap(c.date(from: DateComponents(year: 2026, month: 12, day: 24, hour: 7)))
        XCTAssertTrue(AvisoElegido.momento(ahora.addingTimeInterval(1860), ahora: ahora, calendario: c).hasPrefix("hoy a las "))
        XCTAssertTrue(AvisoElegido.momento(ahora.addingTimeInterval(86_400), ahora: ahora, calendario: c).hasPrefix("mañana a las "))
        XCTAssertTrue(AvisoElegido.momento(ahora.addingTimeInterval(5 * 86_400), ahora: ahora, calendario: c).hasPrefix("el "))
        XCTAssertTrue(AvisoElegido(cuando: ahora, forma: .voz).boton(ahora: ahora).hasPrefix("Llamarme hoy"))
        XCTAssertTrue(AvisoElegido(cuando: ahora, forma: .notificacion).boton(ahora: ahora).hasPrefix("Recordarme hoy"))
        XCTAssertEqual([1, 2, 3, 4].map { ComoAvisa(nivel: $0) }, [.notificacion, .llamada, .llamada, .voz])
    }
}
