// Lo que piden Atajos, Siri y Spotlight (App Intents, en
// `apple/xcode/App/Intenciones.swift`): capturar una zona, escribir una
// nota en un proyecto, buscar en todo y sincronizar ahora. Vive aqui, y no
// en las intenciones, para usar el mismo almacen y el mismo sincronizador
// que la app (y para poder probarlo con `swift test`).
//
// La app registra lo suyo al arrancar (`registrar`). Si una intencion llega
// antes (el sistema lanza la app para atenderla), lo que no necesita la
// interfaz abre su propio nucleo sobre la carpeta de datos.

import Foundation
import PixPinCore

@MainActor
public final class AccionesApp {
    public static let compartidas = AccionesApp()

    /// Lo que puede salir mal, en palabras para Atajos y Siri.
    public enum Fallo: Error, LocalizedError, Equatable {
        case sinDatos(String)
        case sinApp
        case vacio
        case cambio
        case sinArchivo
        case topeGratis

        public var errorDescription: String? {
            switch self {
            case let .sinDatos(detalle): return "No se pudo abrir la carpeta de datos de PinDesk: \(detalle)"
            case .sinApp: return "PinDesk aún se está abriendo; inténtalo otra vez en un momento."
            case .sinArchivo: return "Ese archivo no está en este aparato."
            case .vacio: return "No hay nada que escribir."
            case .topeGratis: return "Ya usaste los proyectos de la versión gratis. Abre PinDesk para ver la completa."
            case .cambio: return "La lista cambió mientras tanto; inténtalo otra vez."
            }
        }
    }

    /// Un proyecto, para elegirlo en Atajos.
    public struct Proyecto: Equatable, Sendable {
        public var id: String
        public var nombre: String
    }

    /// Un resultado de buscar, en una linea.
    public struct Encontrado: Equatable, Sendable {
        public var titulo: String
        public var detalle: String
    }

    private weak var almacen: Almacen?
    private weak var sincro: Sincronizador?
    private var capturar: (() -> Void)?
    /// El nucleo propio si la app aun no registro el suyo.
    private var nucleoPropio: Nucleo?

    public init() {}

    /// Con su nucleo (las pruebas).
    init(nucleo: Nucleo) { nucleoPropio = nucleo }

    /// La app dice con que trabaja (una vez, al arrancar).
    public func registrar(almacen: Almacen?, sincro: Sincronizador?, capturar: @escaping () -> Void) {
        self.almacen = almacen
        self.sincro = sincro
        self.capturar = capturar
    }

    /// El nucleo de la app o, si aun no lo hay, uno sobre la carpeta de datos.
    public func nucleo() throws -> Nucleo {
        if let almacen { return almacen.nucleo }
        if let nucleoPropio { return nucleoPropio }
        do {
            let raiz = carpetaDeDatos()
            try FileManager.default.createDirectory(at: raiz, withIntermediateDirectories: true)
            let n = try Nucleo.abrir(raiz: raiz.path, nombreDelAparato: nombreDeEsteAparato())
            nucleoPropio = n
            return n
        } catch {
            throw Fallo.sinDatos("\(error)")
        }
    }

    /// «Capturar zona»: lo mismo que el atajo de teclado.
    public func capturarZona() throws {
        guard let capturar else { throw Fallo.sinApp }
        capturar()
    }

    /// Los proyectos, en el orden de la lista.
    public func proyectos() async throws -> [Proyecto] {
        let nucleo = try self.nucleo()
        return try await Task.detached(priority: .userInitiated) {
            try nucleo.chats().filter { !$0.archivado }.map { Proyecto(id: $0.id, nombre: $0.nombre) }
        }.value
    }

    /// «Nueva nota en proyecto»: una linea al final del chat, como la caja
    /// de escribir. Si el chat se esta viendo, aparece en el acto.
    @discardableResult
    public func escribirNota(_ texto: String, en chat: String) async throws -> MensajeChat {
        let limpio = texto.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !limpio.isEmpty else { throw Fallo.vacio }
        let nucleo = try self.nucleo()
        let m = try await Task.detached(priority: .userInitiated) {
            try nucleo.escribirNota(chat: chat, texto: limpio, respondeA: nil)
        }.value
        if let almacen {
            if almacen.mensajes[chat] != nil {
                almacen.anadir([m], en: chat)
            } else {
                NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
            }
            await almacen.cargarChats()
        }
        return m
    }

    // MARK: Tareas (Siri las hace sin abrir la app)

    /// Una tarea sin hacer, para elegirla o decirla.
    public struct TareaSuelta: Equatable, Sendable, Identifiable {
        /// `chat/lista/numero/crudo`: el crudo dice si sigue siendo esa.
        public var id: String
        public var texto: String
        public var lista: String
        /// Cuando avisa, si tiene hora.
        public var cuando: Date?
        var chat: String
        var mensaje: String
        var indice: UInt32
        var crudo: String
    }

    /// Apunta una tarea: sin proyecto, en el Inbox; con proyecto, en su
    /// ultima lista (o en una nueva «Tareas»). Lo dicho se entiende como al
    /// escribirlo («llamar a Ana mañana a las 5»); `cuando` manda sobre eso.
    /// Devuelve donde quedo.
    public func apuntarTarea(_ texto: String, cuando: Date? = nil, en proyecto: Proyecto? = nil) async throws -> String {
        try await apuntar(texto, cuando: cuando, comoLlamada: false, en: proyecto)
    }

    /// Lo mismo; `comoLlamada`: a su hora suena como si llamaran (nivel 2).
    func apuntar(_ texto: String, cuando: Date?, comoLlamada: Bool, en proyecto: Proyecto? = nil) async throws -> String {
        let limpio = texto.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !limpio.isEmpty else { throw Fallo.vacio }
        let nucleo = try self.nucleo()
        let desfase = desfaseLocalMs()
        let local = cuando.map(milisegundosLocales)
        let moneda = HacerPedidos.moneda
        let (chat, titulo) = try await Task.detached(priority: .userInitiated) { () throws -> (String, String) in
            let lista: (chat: String, mensaje: String, titulo: String)
            let nueva: Tarea?
            if let proyecto {
                let suya = try nucleo.tareas(desfaseMs: desfase).filter { $0.chat == proyecto.id }.max { $0.cuando < $1.cuando }?.mensaje
                let m = try suya ?? nucleo.crearMiniapp(chat: proyecto.id, miniapp: "tareas", titulo: "Tareas", moneda: moneda).id
                let doc = try nucleo.documentoMiniapp(chat: proyecto.id, mensaje: m)
                let entendida = tareaEntendida(texto: limpio, desfaseMs: desfase)
                let otro = miniTareasAnadir(documento: doc, texto: entendida, desfaseMs: desfase)
                guard try nucleo.guardarMiniapp(chat: proyecto.id, mensaje: m, anterior: doc, documento: otro) else {
                    throw Fallo.cambio
                }
                lista = (proyecto.id, m, proyecto.nombre)
                nueva = miniTareasLeer(documento: otro, desfaseMs: desfase).last
            } else {
                let l = try nucleo.apuntarTarea(texto: limpio, desfaseMs: desfase)
                lista = (l.chat, l.mensaje, l.titulo)
                nueva = l.tareas.max { $0.indice < $1.indice }
            }
            if let local, let t = nueva {
                _ = try nucleo.ponerHoraTarea(chat: lista.chat, lista: lista.mensaje, indice: t.indice, crudo: t.crudo,
                                              cuandoLocalMs: local)
            }
            if comoLlamada, let t = nueva {
                _ = try nucleo.ponerNivelDeTarea(chat: lista.chat, lista: lista.mensaje, indice: t.indice, nivel: 2)
            }
            return (lista.chat, lista.titulo)
        }.value
        tareasCambiadas(chat)
        // Sin la app delante nadie mas deja puesta su notificacion.
        await Recordatorios.compartido.programarYa(nucleo: nucleo)
        await DatosDeWidgetsIPad.alDia(nucleo: nucleo)
        return titulo
    }

    /// Las tareas sin hacer: primero las que tienen hora, por orden; luego
    /// las demas. Con `hoy`, solo las que tocan hoy (o se pasaron).
    public func tareasPendientes(hoy: Bool = false) async throws -> [TareaSuelta] {
        let nucleo = try self.nucleo()
        let desfase = desfaseLocalMs()
        let todas = try await Task.detached(priority: .userInitiated) { try nucleo.tareas(desfaseMs: desfase) }.value
        let sueltas = todas.flatMap { l in
            l.tareas.filter { !$0.hecha }.map { t in
                TareaSuelta(id: Self.idDeTarea(l, t),
                            texto: marcasDeTarea(texto: t.crudo, desfaseMs: desfase).titulo,
                            lista: l.titulo.isEmpty ? l.nombreChat : l.titulo,
                            cuando: t.recuerda.map(fechaDeLocales),
                            chat: l.chat, mensaje: l.mensaje, indice: t.indice, crudo: t.crudo)
            }
        }
        return Self.enOrden(sueltas, hoy: hoy)
    }

    nonisolated static func enOrden(_ tareas: [TareaSuelta], hoy: Bool, ahora: Date = Date()) -> [TareaSuelta] {
        let conHora = tareas.filter { $0.cuando != nil }.sorted { $0.cuando! < $1.cuando! }
        guard hoy else { return conHora + tareas.filter { $0.cuando == nil } }
        let manana = Calendar.current.startOfDay(for: ahora).addingTimeInterval(86_400)
        return conHora.filter { $0.cuando! < manana }
    }

    /// Da por hecha una tarea; si la lista cambio entre medias, lo dice.
    public func completar(_ t: TareaSuelta) async throws {
        let nucleo = try self.nucleo()
        let antes = await Set(Recordatorios.puestos(nucleo).map(\.clave))
        let hecho = try await Task.detached(priority: .userInitiated) {
            try nucleo.marcarTarea(chat: t.chat, mensaje: t.mensaje, indice: t.indice, crudo: t.crudo, hecha: true)
        }.value
        guard hecho else { throw Fallo.cambio }
        tareasCambiadas(t.chat)
        await Recordatorios.compartido.programarYa(nucleo: nucleo, antes: antes)
        await DatosDeWidgetsIPad.alDia(nucleo: nucleo)
    }

    /// La del circulo de un widget; si ya no esta tal cual, el widget se
    /// pone al dia y no se toca nada.
    public func completarTarea(id: String) async throws {
        guard let t = try await tareasPendientes().first(where: { $0.id == id }) else {
            return await DatosDeWidgetsIPad.alDia(nucleo: try nucleo())
        }
        try await completar(t)
    }

    /// **Hecho o no hecho**, desde un widget o la pantalla de bloqueo: una
    /// tarea o un mensaje con hora. Lo marcado sigue un dia a la vista, por si
    /// hay que volver atras.
    public func marcarDesdeFuera(id: String, hecho: Bool) async throws {
        let nucleo = try self.nucleo()
        if let m = AtendidosDelWidget.mensaje(de: id) {
            try await marcarMensaje(m, id: id, hecho: hecho, nucleo: nucleo)
        } else {
            try await marcarTarea(id: id, hecha: hecho, nucleo: nucleo)
        }
        await DatosDeWidgetsIPad.alDia(nucleo: nucleo)
    }

    private func marcarTarea(id: String, hecha: Bool, nucleo: Nucleo) async throws {
        let desfase = desfaseLocalMs()
        let listas = try await Task.detached(priority: .userInitiated) { try nucleo.tareas(desfaseMs: desfase) }.value
        for l in listas {
            guard let t = l.tareas.first(where: { Self.idDeTarea(l, $0) == id }) else { continue }
            let antes = await Set(Recordatorios.puestos(nucleo).map(\.clave))
            // Con su hora, para que su tarjeta siga (hecha) donde estaba.
            let aviso = await Task.detached(priority: .userInitiated) { () -> DatosDeWidgets.Aviso? in
                guard hecha else { return nil }
                let rs = (try? nucleo.recordatorios(desfaseLocalMs: desfase)) ?? []
                return DatosDeWidgetsIPad.avisos(rs, clases: [], ahoraMs: 0, listas: listas).first { $0.id == id }
            }.value
            let bien = try await Task.detached(priority: .userInitiated) {
                try nucleo.marcarTarea(chat: l.chat, mensaje: l.mensaje, indice: t.indice, crudo: t.crudo, hecha: hecha)
            }.value
            guard bien else { throw Fallo.cambio }
            AtendidosDelWidget.cambiar {
                if hecha {
                    $0.hechas[id] = milisegundos()
                    if let aviso { $0.poner(aviso) }
                } else {
                    $0.hechas[id] = nil
                }
            }
            tareasCambiadas(l.chat)
            return await Recordatorios.compartido.programarYa(nucleo: nucleo, antes: antes)
        }
    }

    private func marcarMensaje(_ m: (chat: String, mensaje: String, cuando: Int64), id: String, hecho: Bool,
                               nucleo: Nucleo) async throws {
        let antes = await Set(Recordatorios.puestos(nucleo).map(\.clave))
        let desfase = desfaseLocalMs()
        if hecho {
            let aviso = await Task.detached(priority: .userInitiated) { () -> DatosDeWidgets.Aviso? in
                let rs = (try? nucleo.recordatorios(desfaseLocalMs: desfase)) ?? []
                return DatosDeWidgetsIPad.avisos(rs, clases: [], ahoraMs: 0).first { $0.id == id }
            }.value
            _ = try await Task.detached(priority: .userInitiated) {
                try nucleo.olvidarRecordatorio(chat: m.chat, id: m.mensaje)
            }.value
            AtendidosDelWidget.cambiar { a in
                guard var este = aviso ?? a.avisos.first(where: { $0.id == id }) else { return }
                este.hecho = true
                a.poner(este)
            }
        } else if m.cuando > milisegundos() {
            // Aun no llego su hora: vuelve a avisar.
            _ = try await Task.detached(priority: .userInitiated) {
                try nucleo.volverARecordar(chat: m.chat, mensaje: m.mensaje, cuandoUtcMs: m.cuando)
            }.value
            AtendidosDelWidget.cambiar { $0.quitar(id) }
        } else {
            AtendidosDelWidget.cambiar { a in
                guard var este = a.avisos.first(where: { $0.id == id }) else { return }
                este.hecho = false
                a.poner(este)
            }
        }
        NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
        await Recordatorios.compartido.programarYa(nucleo: nucleo, antes: antes)
    }

    nonisolated static func idDeTarea(_ l: ListaTareas, _ t: Tarea) -> String {
        "\(l.chat)/\(l.mensaje)/\(t.indice)/\(t.crudo)"
    }

    private func tareasCambiadas(_ chat: String) {
        NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
        NotificationCenter.default.post(name: .pixpinTareasCambiadas, object: chat)
    }

    /// Un proyecto nuevo, con ese nombre.
    public func crearProyecto(_ nombre: String) async throws -> Proyecto {
        let limpio = nombre.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !limpio.isEmpty else { throw Fallo.vacio }
        guard Compra.deja(.proyecto, callado: true) else { throw Fallo.topeGratis }
        let nucleo = try self.nucleo()
        let f = try await Task.detached(priority: .userInitiated) { try nucleo.crearChat(nombre: limpio) }.value
        Compra.apuntar(.proyecto)
        await almacen?.cargarChats()
        NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
        return Proyecto(id: f.id, nombre: f.nombre)
    }

    /// «Buscar en PixPin»: los primeros resultados, en una linea cada uno.
    public func buscar(_ consulta: String, cuantos: UInt32 = 10) async throws -> [Encontrado] {
        let nucleo = try self.nucleo()
        let pagina = try await Task.detached(priority: .userInitiated) {
            try nucleo.buscar(consulta: consulta, desde: 0, cuantos: cuantos, busqueda: nil)
        }.value
        return pagina.resultados.map { r in
            let titulo = r.clase == .chat || r.titulo.isEmpty ? r.nombreChat : "\(r.nombreChat): \(r.titulo)"
            return Encontrado(titulo: titulo, detalle: r.fragmento)
        }
    }

    /// «Sincronizar ahora» con los aparatos del grupo que contesten.
    /// Devuelve lo que paso, en una frase.
    public func sincronizarAhora() async throws -> String {
        guard let sincro else { throw Fallo.sinApp }
        await sincro.sincronizarAhora()
        if let error = sincro.error { return error }
        return sincro.ultimoResultado ?? "Sincronización hecha."
    }
}
