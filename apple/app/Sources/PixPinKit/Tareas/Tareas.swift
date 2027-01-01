// Tareas: las listas de tareas de TODOS los chats en una ventana, como la de
// Windows. No hay una segunda copia: cada lista es la mini-app `tareas` de
// un mensaje del chat y marcar reescribe ese mensaje (en el nucleo de Rust,
// con `mini::alternar`), que es lo que viaja al movil al sincronizar.
//
// El formato no tiene fecha de vencimiento: la unica fecha es la de
// creacion (`➕ AAAA-MM-DD`). Por eso lo pendiente se agrupa por lo que
// lleva esperando (hoy, esta semana, este mes, mas, sin fecha), la mas vieja
// arriba como en Windows; lo hecho va aparte y plegado.
//
// Lo que si puede llevar una tarea es **la hora de recordarla** (`⏰`, A4):
// se ve en su fila y se pone o se quita con su menu («Recordarmelo» de
// Windows). Va dentro de su texto, asi que viaja; la hace sonar el vigia
// (`Recordatorios`).
//
// **Tres vistas** (Windows 5139e5d, 25-oct-2026): Tarjetas (cada lista con
// sus cuadrados y la foto de fondo), Kanban (una columna por lista) y
// Horario (el calendario semanal de las clases, `VistaHorarioIPad`, con las
// tareas con hora como chapitas). La Lista se quito; quien la tenia abre
// en las tarjetas. Lo puro de las vistas (su palabra, su atajo, donde va
// cada cosa del horario) es del nucleo (`vista_tareas.rs`).
//
// En el iPad, el modelo es el del Mac (sin AppKit ni los pines de tareas,
// que en el iPad no flotan encima de otras apps); la vista es
// `VistaTareas.swift`. Ojo: `VistaTareas` en PixPinKit es esa vista; la
// eleccion del nucleo (`PixPinCore.VistaTareas`) aqui se llama
// `VistaDeTareas`.
//
// **Lo tachado se queda en su sitio** (Windows 8ce1927, 1-nov-2026): marcar
// se guarda al momento, pero la vista no se mueve bajo el raton (lo recien
// tachado sigue arriba, tachado; lo destachado sigue en «Hechas»; el orden
// de las listas y sus tareas, quieto) hasta salir de Tareas: cerrar o
// minimizar la ventana, volver a pedirla, otra vista u otra busqueda
// (`TareasQuietas`, `pindesk_ui::tareas_quietas` por el nucleo).
//
// **Las asignaturas, con su lista** (Windows 71bf70f): la lista de cada
// asignatura del horario sale con su color y aunque este vacia; cada
// encabezado tiene su «+» (lo apuntado va a esa lista) y el libro de la
// caja elige entre el Inbox, las asignaturas y todas las demas listas
// (`destinosDeTareas`).

import Foundation
import PixPinCore
import SwiftUI

/// Una tarea con su lista, para ensenarla fuera de ella.
public struct TareaConLista: Identifiable, Hashable {
    public let lista: ListaTareas
    public let tarea: Tarea
    public var id: String { "\(lista.chat)/\(lista.mensaje)/\(tarea.indice)" }
}

/// Las tareas pendientes de un grupo.
public struct GrupoPendiente: Identifiable {
    public let grupo: GrupoDeTareas
    public let tareas: [TareaConLista]
    public var id: GrupoDeTareas { grupo }
}

/// Un grupo de lo pendiente por lo que lleva esperando.
public enum GrupoDeTareas: Int, CaseIterable, Identifiable, Comparable {
    case masDeUnMes, esteMes, estaSemana, hoy, sinFecha

    public var id: Int { rawValue }

    public var titulo: String {
        switch self {
        case .masDeUnMes: "Más de un mes"
        case .esteMes: "Este mes"
        case .estaSemana: "Esta semana"
        case .hoy: "Hoy"
        case .sinFecha: "Sin fecha"
        }
    }

    /// El grupo de una tarea por los dias que lleva.
    public static func de(_ t: Tarea) -> GrupoDeTareas {
        guard let d = t.dias else { return .sinFecha }
        switch d {
        case 0: return .hoy
        case 1...7: return .estaSemana
        case 8...31: return .esteMes
        default: return .masDeUnMes
        }
    }

    public static func < (a: GrupoDeTareas, b: GrupoDeTareas) -> Bool { a.rawValue < b.rawValue }
}

@MainActor
public final class ModeloTareas: ObservableObject {
    @Published public private(set) var listas: [ListaTareas] = []
    /// Ya hay una relectura esperando a Jev (`releerTrasJev`).
    private var esperandoAJev = false
    @Published public private(set) var error: String?
    @Published public private(set) var cargado = false
    /// Lo ultimo borrado, para «Deshacer» (⌘Z).
    @Published public private(set) var borrada: TareaConLista?
    /// Lo que se busca (texto, `#etiqueta`, «hoy»); vacio: todo. Busca en
    /// la tarea, su lista y su chat, como Windows (`grupos`).
    @Published public var busqueda = "" {
        didSet { if busqueda != oldValue { reagrupar() } }
    }
    /// **Lo que se ve en Tarjetas y Kanban** (`tarjetas::agrupar` de
    /// Windows, en el nucleo): cada lista con algo que sale, su pendiente
    /// ordenado, sus hechas y su color.
    @Published public private(set) var grupos: [GrupoTareas] = []
    /// **Los grupos archivados** (Windows b8d50fb9, Android 0.280–0.284):
    /// los de un solo uso terminados o vacios, fuera del tablero.
    @Published public private(set) var archivadas: [ListaTareas] = []
    /// El aviso de lo que se acaba de archivar (o de lo que volvio), con
    /// las listas que devuelve su «Deshacer».
    @Published public private(set) var avisoGrupo: (texto: String, deshacer: [ListaTareas])?
    /// La clave (`chat/mensaje`) del grupo que se mira en el tablero: vacio,
    /// no se archiva mientras se mira; al elegir otro, se repasa otra vez.
    public var elegida: String? {
        didSet { if elegida != oldValue, cargado { Task { await cargar() } } }
    }
    /// El ultimo clic que cambio las listas: lo que se iria tras el espera
    /// el respiro (`respiro_de_grupos_ms`), por si fue sin querer.
    private var ultimoToque: Date?
    private var turnoAvisoGrupo = UUID()

    let nucleo: Nucleo
    /// Lo que no se mueve bajo el raton mientras se mira (Windows 8ce1927):
    /// lo recien tachado y el orden, quietos hasta salir de Tareas.
    private let quietas = TareasQuietas.nuevas()

    /// Solo las de este chat (las tareas dentro de un chat).
    let soloChat: String?

    public init(nucleo: Nucleo, soloChat: String? = nil) {
        self.nucleo = nucleo
        self.soloChat = soloChat
    }

    private func deAqui(_ v: [ListaTareas]) -> [ListaTareas] {
        soloChat.map { c in v.filter { $0.chat == c } } ?? v
    }

    /// El nucleo, para leer fuera del hilo principal (las asignaturas).
    var nucleoParaLeer: Nucleo { nucleo }

    /// Lo pendiente de todas las listas por grupos, la mas vieja arriba (y
    /// a igual fecha, el orden de su lista), como `orden_de_pendiente` de
    /// Windows.
    public var pendientesPorGrupo: [GrupoPendiente] {
        var grupos: [GrupoDeTareas: [TareaConLista]] = [:]
        for l in listas {
            for t in l.tareas where !t.hecha && encaja(t) {
                grupos[GrupoDeTareas.de(t), default: []].append(TareaConLista(lista: l, tarea: t))
            }
        }
        return GrupoDeTareas.allCases.compactMap { g in
            guard let v = grupos[g], !v.isEmpty else { return nil }
            let ordenadas = v.sorted { a, b in
                let fa = a.tarea.creada ?? "", fb = b.tarea.creada ?? ""
                if fa != fb { return fa < fb }
                return a.tarea.indice < b.tarea.indice
            }
            return GrupoPendiente(grupo: g, tareas: ordenadas)
        }
    }

    /// Lo hecho, en el orden de sus listas.
    public var hechas: [TareaConLista] {
        listas.flatMap { l in l.tareas.filter(\.hecha).filter(encaja).map { TareaConLista(lista: l, tarea: $0) } }
    }

    /// Si una tarea encaja con lo buscado: todas las palabras, sin tildes
    /// ni mayusculas, en su texto o en su lista.
    public func encaja(_ t: Tarea) -> Bool {
        // Las subtareas van dentro de su tarea (Windows a0d35a83).
        t.nivel == 0 && ModeloTareas.encaja(t.crudo, busqueda)
    }

    nonisolated static func encaja(_ texto: String, _ busqueda: String) -> Bool {
        let opciones: String.CompareOptions = [.caseInsensitive, .diacriticInsensitive]
        return busqueda.split(separator: " ").allSatisfy { texto.range(of: $0, options: opciones) != nil }
    }

    /// Las listas que se ven (las de lo buscado), con sus tareas filtradas.
    public var listasFiltradas: [ListaTareas] {
        guard !busqueda.trimmingCharacters(in: .whitespaces).isEmpty else { return listas }
        return listas.compactMap { l in
            var x = l
            x.tareas = l.tareas.filter(encaja)
            return x.tareas.isEmpty ? nil : x
        }
    }

    private func reagrupar() {
        grupos = quietas.grupos(listas: listas, busqueda: busqueda, desfaseMs: desfaseLocalMs())
    }

    /// **Se sale de Tareas** (cerrar, minimizar, volver a pedirla, otra
    /// vista): lo tachado se va a «Hechas» y todo se vuelve a ordenar.
    public func soltarQuietas() {
        quietas.soltar()
        reagrupar()
    }

    /// La lista de un grupo.
    public func lista(de g: GrupoTareas) -> ListaTareas? {
        let i = Int(g.lista)
        return listas.indices.contains(i) ? listas[i] : nil
    }

    /// Las tareas de un grupo por sus numeros (los `indice` del documento).
    public func tareas(_ indices: [UInt32], de l: ListaTareas) -> [Tarea] {
        indices.compactMap { i in l.tareas.first { $0.indice == i && $0.nivel == 0 } }
    }

    /// **Anade una subtarea** dentro de `t` (Windows a0d35a83).
    public func anadirSubtarea(_ t: TareaConLista, _ texto: String) async {
        ultimoToque = Date()
        let limpio = texto.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !limpio.isEmpty else { return }
        let (chat, lista, i, crudo) = (t.lista.chat, t.lista.mensaje, t.tarea.indice, t.tarea.crudo)
        _ = await cambiar(chat: chat) {
            try $0.anadirSubtarea(chat: chat, lista: lista, madre: i, crudo: crudo, texto: limpio)
        }
    }

    /// Sube o baja una subtarea entre sus hermanas.
    public func moverSubtarea(_ t: TareaConLista, arriba: Bool) async {
        ultimoToque = Date()
        let (chat, lista, i, crudo) = (t.lista.chat, t.lista.mensaje, t.tarea.indice, t.tarea.crudo)
        _ = await cambiar(chat: chat) {
            try $0.moverSubtarea(chat: chat, lista: lista, indice: i, crudo: crudo, arriba: arriba)
        }
    }

    /// La lista de una clave (`chat/mensaje`, `Lista::clave` de Windows).
    public func lista(clave: String) -> ListaTareas? {
        listas.first { "\($0.chat)/\($0.mensaje)" == clave }
    }

    /// Hace un cambio en el nucleo y relee; si la lista cambio fuera, lo
    /// dice.
    private func cambiar(chat: String, _ hacer: @escaping @Sendable (Nucleo) throws -> Bool) async -> Bool {
        let nucleo = self.nucleo
        var aviso: String?
        var hecho = false
        do {
            hecho = try await Task.detached(priority: .userInitiated) { try hacer(nucleo) }.value
            if hecho {
                NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
                NotificationCenter.default.post(name: .pixpinTareasCambiadas, object: chat)
            } else {
                aviso = "La lista cambió: se ha vuelto a leer"
            }
        } catch {
            aviso = "\(error)"
        }
        await cargar()
        if let aviso { error = aviso }
        return hecho
    }

    /// **Corrige el texto** de una tarea (F2), entendido como al apuntarla.
    public func editar(_ t: TareaConLista, a nuevo: String) async {
        ultimoToque = Date()
        let limpio = nuevo.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !limpio.isEmpty, limpio != t.tarea.texto else { return }
        let (chat, lista, i, crudo, d) = (t.lista.chat, t.lista.mensaje, t.tarea.indice, t.tarea.crudo, desfaseLocalMs())
        _ = await cambiar(chat: chat) {
            try $0.editarTarea(chat: chat, lista: lista, indice: i, crudo: crudo, nuevo: limpio, desfaseMs: d)
        }
    }

    /// **Borra** una tarea; se puede deshacer hasta el siguiente borrado.
    public func borrar(_ t: TareaConLista) async {
        ultimoToque = Date()
        let (chat, lista, i, crudo) = (t.lista.chat, t.lista.mensaje, t.tarea.indice, t.tarea.crudo)
        quietas.quitar(clave: "\(chat)/\(lista)", crudo: crudo)
        if await cambiar(chat: chat, { try $0.borrarTarea(chat: chat, lista: lista, indice: i, crudo: crudo) }) {
            borrada = t
        }
    }

    /// Vuelve a poner lo ultimo borrado en su sitio.
    public func deshacer() async {
        ultimoToque = Date()
        guard let t = borrada else { return }
        borrada = nil
        let (chat, lista, i, crudo, hecha) = (t.lista.chat, t.lista.mensaje, t.tarea.indice, t.tarea.crudo, t.tarea.hecha)
        _ = await cambiar(chat: chat) {
            try $0.devolverTarea(chat: chat, lista: lista, indice: i, crudo: crudo, hecha: hecha)
            return true
        }
    }

    /// **Pasa una tarea a otra lista** («Mover a…», o soltarla en otra
    /// columna del Kanban).
    public func mover(_ t: TareaConLista, a destino: ListaTareas) async {
        ultimoToque = Date()
        guard destino.mensaje != t.lista.mensaje || destino.chat != t.lista.chat else { return }
        let (chat, lista, i, crudo) = (t.lista.chat, t.lista.mensaje, t.tarea.indice, t.tarea.crudo)
        let (aChat, aLista) = (destino.chat, destino.mensaje)
        quietas.quitar(clave: "\(chat)/\(lista)", crudo: crudo)
        if await cambiar(chat: chat, {
            try $0.moverTarea(chat: chat, lista: lista, indice: i, crudo: crudo, aChat: aChat, aLista: aLista)
        }) {
            NotificationCenter.default.post(name: .pixpinTareasCambiadas, object: aChat)
        }
    }

    /// Las asignaturas del horario (donde tambien se puede apuntar).
    public var asignaturas: [String] { nucleo.nombresDeAsignaturas(desfaseMs: desfaseLocalMs()) }

    /// Lo pendiente con hora (`⏰`) de todas las listas, para las chapitas
    /// de la semana del Horario (sin lo buscado: la semana es entera).
    public var conHora: [TareaConLista] {
        listas.flatMap { l in
            l.tareas.filter { !$0.hecha && $0.recuerda != nil }.map { TareaConLista(lista: l, tarea: $0) }
        }
    }

    /// La lista de tareas de una asignatura del horario, si ya tiene.
    public func listaDeAsignatura(_ nombre: String) -> ListaTareas? {
        nucleo.listaDeAsignatura(listas: listas, asignatura: nombre)
    }

    /// Fija la tarea en la pantalla (su pin, encima de PixPin).
    public func pinear(_ t: TareaConLista) {
        PinesDeTareasIPad.compartidos.abrir(t, nucleo: nucleo)
    }

    /// La tarea de un id (`chat/lista/indice`), para soltarla en el Kanban.
    public func tarea(id: String) -> TareaConLista? {
        for l in listas {
            for t in l.tareas where TareaConLista(lista: l, tarea: t).id == id {
                return TareaConLista(lista: l, tarea: t)
            }
        }
        return nil
    }

    public func cargar() async {
        let nucleo = self.nucleo
        let desfase = desfaseLocalMs()
        do {
            // Con la prioridad de Jev (sin clave, como siempre).
            let todas = try await Task.detached(priority: .userInitiated) {
                try nucleo.tareasConJev(desfaseMs: desfase)
            }.value
            repasarGrupos(todas)
            reagrupar()
            error = nil
        } catch {
            self.error = "\(error)"
        }
        cargado = true
        releerTrasJev()
    }

    /// **Repasa los grupos** (`Nucleo.repasar_grupos`): separa lo archivado
    /// y archiva los de un solo uso terminados o vacios. Tras un clic espera
    /// el respiro y vuelve a mirar; al irse uno, el aviso con «Deshacer».
    private func repasarGrupos(_ todas: [ListaTareas]) {
        let respiro = Double(respiroDeGruposMs()) / 1000
        let reciente = ultimoToque.map { Date().timeIntervalSince($0) < respiro } ?? false
        guard let r = try? nucleo.repasarGrupos(listas: todas, elegida: elegida, esperar: reciente) else {
            listas = deAqui(todas)
            return
        }
        listas = deAqui(r.visibles)
        archivadas = deAqui(r.archivadas)
        if r.espera {
            Task { [weak self] in
                try? await Task.sleep(nanoseconds: UInt64(respiro * 1_000_000_000) + 50_000_000)
                await self?.cargar()
            }
        } else if let n = r.nombreArchivada {
            let clave = r.archivadaVacia ? "kanban-vacio-archivado" : "kanban-terminado-archivado"
            let vuelven = r.archivadas.filter { r.recienArchivadas.contains("\($0.chat)/\($0.mensaje)") }
            avisarGrupo(Lengua.t(clave, ["nombre": n]), deshacer: vuelven)
        } else if let n = r.nombreVuelta {
            avisarGrupo(Lengua.t("kanban-vuelto", ["nombre": n]), deshacer: [])
        }
    }

    private func avisarGrupo(_ texto: String, deshacer: [ListaTareas]) {
        avisoGrupo = (texto, deshacer)
        let turno = UUID()
        turnoAvisoGrupo = turno
        Task { [weak self] in
            try? await Task.sleep(nanoseconds: 6_000_000_000)
            if self?.turnoAvisoGrupo == turno { self?.avisoGrupo = nil }
        }
    }

    /// El «Deshacer» del aviso: lo archivado vuelve al tablero.
    public func deshacerArchivo() async {
        let vuelven = avisoGrupo?.deshacer ?? []
        avisoGrupo = nil
        try? nucleo.gruposRecuperar(listas: vuelven)
        await cargar()
    }

    /// «Recuperar» un grupo archivado.
    public func recuperar(_ l: ListaTareas) async {
        try? nucleo.gruposRecuperar(listas: [l])
        avisarGrupo(Lengua.t("kanban-recuperado", ["nombre": l.titulo]), deshacer: [])
        await cargar()
    }

    /// Si el grupo es de un solo uso.
    public func deUnUso(_ l: ListaTareas) -> Bool {
        nucleo.grupoDeUnUso(chat: l.chat, mensaje: l.mensaje, guardados: l.guardados)
    }

    /// Lo pone de un solo uso o de varios usos.
    public func ponerUso(_ l: ListaTareas, uno: Bool) async {
        try? nucleo.grupoPonerUso(chat: l.chat, mensaje: l.mensaje, guardados: l.guardados, uno: uno)
        await cargar()
    }

    /// **Crea un grupo** en «Mensajes guardados»: su clave, o nada (y el
    /// aviso de por que) si el nombre no vale.
    public func nuevoGrupo(_ escrito: String, uno: Bool) -> String? {
        do {
            let r = try nucleo.nuevoGrupo(escrito: escrito, uno: uno)
            if let f = r.fallo {
                avisarGrupo(Lengua.t(f), deshacer: [])
                return nil
            }
            avisarGrupo(Lengua.t("kanban-grupo-creado", ["nombre": r.nombre]), deshacer: [])
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
            return r.clave
        } catch {
            self.error = "\(error)"
            return nil
        }
    }

    /// «Archivar ahora».
    public func archivar(_ l: ListaTareas) async {
        try? nucleo.grupoArchivar(lista: l)
        avisarGrupo(Lengua.t("kanban-archivado", ["nombre": l.titulo]), deshacer: [l])
        await cargar()
    }

    /// Mientras Jev mira la prioridad de las tareas (en el nucleo, en su
    /// hilo), se relee cada poco para ensenar lo que llega.
    private func releerTrasJev() {
        guard jevPreguntandoTareas(), !esperandoAJev else { return }
        esperandoAJev = true
        Task { [weak self] in
            try? await Task.sleep(nanoseconds: 3_000_000_000)
            guard let self else { return }
            self.esperandoAJev = false
            await self.cargar()
        }
    }

    /// Pone una tarea como hecha o pendiente en su mensaje. Si la lista
    /// cambio fuera (el numero ya es otra tarea), no se toca y se relee.
    public func marcar(_ t: TareaConLista, hecha: Bool) async {
        ultimoToque = Date()
        let nucleo = self.nucleo
        let (chat, mensaje, indice, crudo) = (t.lista.chat, t.lista.mensaje, t.tarea.indice, t.tarea.crudo)
        // El aviso se pone DESPUES de releer: `cargar` limpia el error al
        // leer bien, y el usuario tiene que saber que su clic no se aplico.
        var aviso: String?
        do {
            let hecho = try await Task.detached(priority: .userInitiated) {
                try nucleo.marcarTarea(chat: chat, mensaje: mensaje, indice: indice, crudo: crudo, hecha: hecha)
            }.value
            if hecho {
                // Se guarda ya; lo que se queda quieto es la vista.
                quietas.marcar(clave: "\(chat)/\(mensaje)", crudo: crudo, hecha: hecha)
                NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
                // Las tareas, al instante a los otros aparatos.
                NotificationCenter.default.post(name: .pixpinTareasCambiadas, object: chat)
            } else {
                aviso = "La lista cambió: se ha vuelto a leer"
            }
        } catch {
            aviso = "\(error)"
        }
        await cargar()
        if let aviso { error = aviso }
    }

    /// **Pone o quita la hora de recordar** una tarea (`nil` la quita).
    /// Como al marcar, si la lista cambio fuera no se toca y se relee.
    public func recordar(_ t: TareaConLista, en cuando: Date?) async {
        let nucleo = self.nucleo
        let (chat, mensaje, indice, crudo) = (t.lista.chat, t.lista.mensaje, t.tarea.indice, t.tarea.crudo)
        let local = cuando.map(milisegundosLocales)
        var aviso: String?
        do {
            let hecho = try await Task.detached(priority: .userInitiated) {
                try nucleo.ponerHoraTarea(chat: chat, lista: mensaje, indice: indice, crudo: crudo,
                                          cuandoLocalMs: local)
            }.value
            if hecho {
                // Al vigia (que relee al oirlo) y a los otros aparatos.
                NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
                NotificationCenter.default.post(name: .pixpinTareasCambiadas, object: chat)
            } else {
                aviso = "La lista cambió: se ha vuelto a leer"
            }
        } catch {
            aviso = "\(error)"
        }
        await cargar()
        if let aviso { error = aviso }
    }

    /// **La hora y la forma** de una tarea que ya esta.
    func ponerAviso(_ t: TareaConLista, _ a: AvisoElegido) async {
        await ponerNivel(t, a.forma.rawValue)
        await recordar(t, en: a.cuando)
        avisarGrupo(a.frase(), deshacer: [])
    }

    /// Como avisa ahora.
    func formaDe(_ t: TareaConLista) -> ComoAvisa? {
        guard t.tarea.recuerda != nil else { return nil }
        return (try? nucleo.nivelDeTarea(chat: t.lista.chat, lista: t.lista.mensaje, indice: t.tarea.indice)).map(ComoAvisa.init(nivel:))
    }

    /// **Como avisa** una tarea con hora (Windows ad70080e): 1 tarjeta,
    /// 2 llamada, 3 escalonado. Solo en este equipo; el vigia lo relee.
    public func ponerNivel(_ t: TareaConLista, _ nivel: UInt8) async {
        ultimoToque = Date()
        let nucleo = self.nucleo
        let (chat, lista, indice) = (t.lista.chat, t.lista.mensaje, t.tarea.indice)
        let hecho = await Task.detached(priority: .userInitiated) {
            (try? nucleo.ponerNivelDeTarea(chat: chat, lista: lista, indice: indice, nivel: nivel)) == true
        }.value
        if hecho {
            NotificationCenter.default.post(name: .pixpinTareasCambiadas, object: chat)
        }
    }

    /// Apunta una tarea en el Inbox de «Mensajes guardados», con sus
    /// imagenes (pegadas o soltadas en la caja) si las hay.
    public func apuntar(_ texto: String, imagenes: [URL] = [], asignatura: String = "",
                        en destino: ListaTareas? = nil) async {
        await apuntar(texto, imagenes: imagenes, asignatura: asignatura, en: destino, aviso: nil)
    }

    /// Lo mismo, y con `aviso` le pone la hora y la forma de avisar.
    func apuntar(_ texto: String, imagenes: [URL], asignatura: String, en destino: ListaTareas?,
                 aviso: AvisoElegido?) async {
        ultimoToque = Date()
        let limpio = texto.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !limpio.isEmpty || !imagenes.isEmpty else { return }
        let rutas = imagenes.map(\.path)
        let nucleo = self.nucleo
        let desfase = desfaseLocalMs()
        do {
            let (chat, mensaje, soloChat) = (destino?.chat, destino?.mensaje, soloChat)
            let lista = try await Task.detached(priority: .userInitiated) { () throws -> ListaTareas in
                if let chat, let mensaje {
                    // La lista abierta desde el chat (Windows `apuntar_en`).
                    return try nucleo.apuntarTareaConImagenesEn(chat: chat, mensaje: mensaje, texto: limpio,
                                                                imagenes: rutas, desfaseMs: desfase)
                }
                // Dentro de un chat, en el.
                if let soloChat {
                    return try nucleo.apuntarTareaEnElChat(chat: soloChat, texto: limpio, imagenes: rutas, desfaseMs: desfase)
                }
                if asignatura.isEmpty {
                    return try nucleo.apuntarTareaConImagenes(texto: limpio, imagenes: rutas, desfaseMs: desfase)
                }
                return try nucleo.apuntarEnAsignatura(asignatura: asignatura, texto: limpio, imagenes: rutas,
                                                      desfaseMs: desfase)
            }.value
            error = nil
            // La recien apuntada es la ultima de su lista. La forma antes que
            // la hora: el vigia lee las dos al oir el cambio.
            if let aviso, let t = lista.tareas.max(by: { $0.indice < $1.indice }) {
                let local = milisegundosLocales(aviso.cuando), nivel = aviso.forma.rawValue
                try await Task.detached(priority: .userInitiated) {
                    _ = try nucleo.ponerNivelDeTarea(chat: lista.chat, lista: lista.mensaje, indice: t.indice, nivel: nivel)
                    _ = try nucleo.ponerHoraTarea(chat: lista.chat, lista: lista.mensaje, indice: t.indice, crudo: t.crudo,
                                                  cuandoLocalMs: local)
                }.value
                avisarGrupo(aviso.frase(), deshacer: [])
            }
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
            NotificationCenter.default.post(name: .pixpinTareasCambiadas, object: lista.chat)
        } catch {
            self.error = "\(error)"
        }
        await cargar()
    }
}

// MARK: - Las vistas

/// La vista de Tareas que elige el nucleo (`PixPinCore.VistaTareas`:
/// tarjetas, kanban u horario); `VistaTareas` en PixPinKit es la seccion.
public typealias VistaDeTareas = PixPinCore.VistaTareas

/// Lo que el iPad ensena de cada vista en la barra (la palabra que se
/// guarda y el atajo los da el nucleo, `pixpin_ui::vista_tareas`).
public extension VistaDeTareas {
    /// En el orden del conmutador.
    static let todas: [VistaDeTareas] = [.kanban, .horario]

    var rotulo: String {
        switch self {
        case .kanban: "Kanban"
        case .horario: "Horario"
        }
    }

    /// La letra del atajo, que con el teclado del iPad va con ⌃⌘, como en
    /// el Mac (en Windows es Ctrl+T, Ctrl+K y Ctrl+H).
    var letraAtajo: Character { Character(vistaTareasAtajo(vista: self).lowercased()) }

    /// «Kanban · ⌃⌘K», la pista del conmutador (`tareas5-vista-*`).
    var pista: String {
        let nombre = self == .kanban ? "Tablero Kanban" : rotulo
        return nombre
    }
}
