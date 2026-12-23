// **Lo que se le pregunta a Siri**: que hice un dia (el timeline), que tengo
// (tareas con hora, recordatorios, llamadas y clases) y los archivos de los
// chats. Y lo que se apunta sin abrir la app: un momento en el timeline.
// Aqui, los datos y las frases; las intenciones, en
// `Pedidos/IntencionesSiri.swift`.

import Foundation
import PixPinCore

extension AccionesApp {
    /// Un momento del timeline, para decirlo.
    public struct MomentoDicho: Equatable, Sendable {
        public var hora: String
        public var titulo: String
        public var descripcion: String
    }

    /// Algo de la agenda de un dia.
    public struct CosaDeAgenda: Equatable, Sendable {
        public var cuando: Date
        public var titulo: String
        public var donde: String
    }

    /// Un archivo de un chat.
    public struct ArchivoSuelto: Equatable, Sendable, Identifiable {
        public var id: String
        public var nombre: String
        public var chat: String
        public var cuando: Date
        public var ruta: String?
    }

    /// Un momento en el timeline, ahora.
    public func apuntarMomento(_ texto: String) async throws {
        let limpio = texto.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !limpio.isEmpty else { throw Fallo.vacio }
        let nucleo = try self.nucleo()
        let desfase = desfaseLocalMs()
        _ = try await Task.detached(priority: .userInitiated) {
            try nucleo.timelineApuntar(texto: limpio, fotos: [], audio: nil, duracionMs: 0, dicho: nil, cuando: nil,
                                       desfaseMs: desfase)
        }.value
        NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
    }

    /// Los momentos del dia de `fecha`, del primero al ultimo.
    public func momentos(del fecha: Date) async throws -> [MomentoDicho] {
        let nucleo = try self.nucleo()
        let c = Calendar(identifier: .gregorian).dateComponents([.year, .month, .day], from: fecha)
        guard let a = c.year, let m = c.month, let d = c.day else { return [] }
        let desfase = desfaseLocalMs(fecha)
        let pagina = try await Task.detached(priority: .userInitiated) {
            try nucleo.timelineMomentos(anio: Int32(a), mes: UInt8(m), dia: UInt8(d), desfaseMs: desfase,
                                        soloEnMomentos: false, desde: 0, cuantos: 60)
        }.value
        return pagina.momentos.map { MomentoDicho(hora: $0.hora, titulo: $0.titulo, descripcion: $0.descripcion) }
    }

    /// Lo que hay el dia de `fecha`, por su hora: tareas, recordatorios,
    /// llamadas y clases.
    public func agenda(del fecha: Date) async throws -> [CosaDeAgenda] {
        let nucleo = try self.nucleo()
        let desfase = desfaseLocalMs()
        let (puestos, clases) = try await Task.detached(priority: .userInitiated) {
            (try nucleo.recordatorios(desfaseLocalMs: desfase), nucleo.avisosDelHorario(desfaseMs: desfase))
        }.value
        let todo = puestos.filter { $0.intensidad == 0 }.map {
            CosaDeAgenda(cuando: fechaDe(ms: $0.cuandoUtcMs), titulo: Self.sinMarca($0.texto), donde: $0.nombreChat)
        } + clases.map { CosaDeAgenda(cuando: fechaDe(ms: $0.cuandoUtcMs), titulo: $0.nombre, donde: $0.detalle) }
        return todo.filter { Calendar.current.isDate($0.cuando, inSameDayAs: fecha) }.sorted { $0.cuando < $1.cuando }
    }

    /// El texto de un recordatorio sin la marca de tarea.
    nonisolated static func sinMarca(_ t: String) -> String {
        let limpio = t.trimmingCharacters(in: .whitespacesAndNewlines)
        return limpio.hasPrefix("☑") ? limpio.dropFirst().trimmingCharacters(in: .whitespaces) : limpio
    }

    /// Los archivos que casan con `texto` (por su nombre o lo que pone
    /// dentro); vacio, los ultimos.
    public func archivos(_ texto: String, cuantos: UInt32 = 20) async throws -> [ArchivoSuelto] {
        let nucleo = try self.nucleo()
        let desfase = desfaseLocalMs()
        let r = try await Task.detached(priority: .userInitiated) {
            try nucleo.buscarEnTodo(opciones: OpcionesBusqueda(consulta: texto, clases: [.fichero], tope: cuantos,
                                                               diasCaducidad: 0, desfaseMs: desfase), busqueda: nil)
        }.value
        return r.resultados.compactMap { f in
            guard let chat = f.chat, let m = f.mensaje, f.ruta != nil else { return nil }
            return ArchivoSuelto(id: chat + "|" + m, nombre: f.titulo, chat: f.nombreChat, cuando: fechaDe(ms: f.cuando),
                                 ruta: f.ruta)
        }
    }

    /// El archivo de ese id (`chat|mensaje`), si sigue ahi.
    public func archivo(_ id: String) async throws -> ArchivoSuelto? {
        let partes = id.split(separator: "|", maxSplits: 1).map(String.init)
        guard partes.count == 2 else { return nil }
        let nucleo = try self.nucleo()
        let chats = try await proyectos()
        return await Task.detached(priority: .userInitiated) { () -> ArchivoSuelto? in
            guard let i = (try? nucleo.posicionDeMensaje(chat: partes[0], mensaje: partes[1])) ?? nil,
                  let m = (try? nucleo.mensajes(chat: partes[0], desde: i, cuantos: 1))?.mensajes.first, m.id == partes[1],
                  let relativa = m.ruta,
                  let ruta = try? nucleo.rutaAbsoluta(chat: partes[0], rutaRelativa: relativa) else { return nil }
            return ArchivoSuelto(id: id, nombre: m.nombre.isEmpty ? (ruta as NSString).lastPathComponent : m.nombre,
                                 chat: chats.first { $0.id == partes[0] }?.nombre ?? "", cuando: fechaDe(ms: m.cuando), ruta: ruta)
        }.value
    }
}

/// Lo que Siri dice en voz alta (puro, para probarlo).
enum FrasesDeSiri {
    /// Las que caben antes de cansar.
    static let tope = 6

    static func hice(_ momentos: [AccionesApp.MomentoDicho], dia: String) -> String {
        guard !momentos.isEmpty else { return "No hay nada apuntado \(dia) en el timeline." }
        let cuantos = momentos.count == 1 ? "un momento" : "\(momentos.count) momentos"
        let lineas = momentos.prefix(tope).map { m in
            "A las \(m.hora), \(m.titulo.isEmpty ? String(m.descripcion.prefix(80)) : m.titulo)"
        }
        return "Apuntaste \(cuantos) \(dia):\n" + lineas.joined(separator: "\n") + mas(momentos.count)
    }

    static func agenda(_ cosas: [AccionesApp.CosaDeAgenda], sinHora: [String], dia: String) -> String {
        guard !cosas.isEmpty || !sinHora.isEmpty else { return "No tienes nada para \(dia)." }
        let n = cosas.count + sinHora.count
        let lineas = cosas.map { "A las \($0.cuando.formatted(date: .omitted, time: .shortened)), \($0.titulo)" } + sinHora
        let cuantas = n == 1 ? "una cosa" : "\(n) cosas"
        return "Para \(dia) tienes \(cuantas):\n" + lineas.prefix(tope).joined(separator: "\n") + mas(n)
    }

    private static func mas(_ n: Int) -> String { n > tope ? "\ny \(n - tope) más" : "" }
}
