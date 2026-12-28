// **Dibujar juntos en una llamada** (SharePlay): dos o mas personas anotan el
// mismo documento, plano o lienzo a la vez, cada una en su iPhone o iPad.
//
// - Quien empieza («⋯» › «Dibujar juntos») manda el documento una vez; a los
//   demas les queda en el chat «Dibujado en llamadas» y se les abre.
// - Desde ahi solo viajan los trazos nuevos, por la propia llamada y cifrados
//   por Apple: no hay servidor. Que cambio y como se junta es del nucleo
//   (`juntos.rs`), y el visor abierto ensena lo que llega.
//
// Pide un permiso que solo da la cuenta de pago (`group-session`): solo sale
// en la version de la App Store.

import GroupActivities
import PixPinCore
import SwiftUI
import UIKit

/// La actividad que se comparte en la llamada.
struct DibujoJuntos: GroupActivity {
    static let activityIdentifier = "io.github.1xmanmax.pindesk.dibujar"
    enum Clase: String, Codable { case documento, plano, lienzo }

    /// Este dibujo, el mismo en todos los aparatos.
    let clave: UUID
    let nombre: String
    let clase: Clase

    var metadata: GroupActivityMetadata {
        var m = GroupActivityMetadata()
        m.title = nombre
        m.subtitle = "Dibujar juntos en PinDesk"
        m.type = .generic
        return m
    }
}

/// Lo que se manda: un trozo de un cambio, o que alguien acaba de abrirlo.
private struct Recado: Codable {
    enum Que: Codable {
        case trozo(id: UUID, i: Int, de: Int, datos: Data)
        case mandamelo
    }
    let que: Que
}

extension Notification.Name {
    /// Llegaron trazos de otra persona a lo que se esta viendo.
    static let pindeskTrazosDeOtro = Notification.Name("pindesk.trazosDeOtro")
}

@MainActor
final class DibujarJuntos: ObservableObject {
    static let compartida = DibujarJuntos()
    static var disponible: Bool { VersionDeLaApp.tienda }
    /// Lo que esperan los visores a guardar una raya: en una llamada, poco,
    /// que los demas la estan esperando.
    static func espera(_ s: TimeInterval) -> TimeInterval { compartida.cuantos == nil ? s : min(s, 0.15) }

    /// Cuantos estan (contando este), o `nil` si no se dibuja con nadie.
    @Published private(set) var cuantos: Int?

    private struct Preparado {
        let actividad: DibujoJuntos
        let sesion: SesionJuntos
        /// El documento que hay que mandar (un lienzo va entero en trazos).
        let documento: URL?
    }

    private var preparado: Preparado?
    private var llamada: GroupSession<DibujoJuntos>?
    private var mensajero: GroupSessionMessenger?
    private var cuaderno: GroupSessionJournal?
    private var sesion: SesionJuntos?
    private var tareas: [Task<Void, Never>] = []
    /// El documento, para avisar a su lector.
    private var ruta: String?
    private var aMedias: [UUID: [Int: Data]] = [:]
    /// Lo que llega se escribe en orden.
    private let cola = DispatchQueue(label: "pindesk.dibujar-juntos", qos: .userInitiated)

    private static let trozo = 48 * 1024
    private static let topeDelDocumento = 95 * 1024 * 1024
    private static let nombreDelChat = "Dibujado en llamadas"
    private static let claveAbiertos = "PinDeskDibujosDeLlamada"

    // MARK: - Empezar

    /// Atiende las llamadas donde se dibuja (al arrancar la app).
    func escuchar() {
        guard Self.disponible else { return }
        Task {
            for await s in DibujoJuntos.sessions() { await entrar(s) }
        }
    }

    static func sePuede(_ visor: Visor?) -> Bool {
        guard disponible else { return false }
        switch visor {
        case let .documento(_, _, chat, _): return chat != nil
        case .plano: return true
        case let .lienzo(_, m, foto): return foto == nil && m?.referencia != nil
        default: return false
        }
    }

    /// «Dibujar juntos» sobre lo que se esta viendo.
    func empezar(_ visor: Visor?) {
        guard let nucleo = EntornoApp.almacenAbierto?.nucleo, let visor else { return }
        let clase: DibujoJuntos.Clase, nombre: String, url: URL?
        var sesion: SesionJuntos?
        switch visor {
        case let .documento(u, titulo, _, _):
            (clase, nombre, url) = (.documento, titulo, u)
            sesion = nucleo.juntosEnDocumento(ruta: u.path)
        case let .plano(u, titulo):
            (clase, nombre, url) = (.plano, titulo, u)
            sesion = nucleo.juntosEnDocumento(ruta: u.path)
        case let .lienzo(chat, m, _):
            (clase, nombre, url) = (.lienzo, m?.texto.isEmpty == false ? m!.texto : "Lienzo", nil)
            sesion = m?.referencia.flatMap { nucleo.juntosEnLienzo(ficha: chat, referencia: $0) }
        default:
            return
        }
        guard let sesion else {
            CuadrosIPad.avisar("Para dibujar juntos, el documento tiene que estar enviado en un chat. Envíalo a uno y ábrelo desde ahí.")
            return
        }
        if let url, Self.peso(url) > Self.topeDelDocumento {
            CuadrosIPad.avisar("Este documento es demasiado grande para mandarlo en una llamada (95 MB como mucho).")
            return
        }
        let a = DibujoJuntos(clave: UUID(), nombre: nombre, clase: clase)
        preparado = Preparado(actividad: a, sesion: sesion, documento: url)
        Task {
            if GroupStateObserver().isEligibleForGroupSession {
                do {
                    _ = try await a.activate()
                } catch {
                    CuadrosIPad.avisar("No se pudo empezar: \(textoDeError(error))")
                }
            } else if let hoja = try? GroupActivitySharingController(a) {
                // Sin llamada: la hoja de Apple para llamar o invitar.
                CuadrosIPad.arriba()?.present(hoja, animated: true)
            }
        }
    }

    private static func peso(_ u: URL) -> Int {
        (try? u.resourceValues(forKeys: [.fileSizeKey]))?.fileSize ?? 0
    }

    func salir() {
        llamada?.leave()
        recoger()
    }

    private func recoger() {
        tareas.forEach { $0.cancel() }
        tareas = []
        (llamada, mensajero, cuaderno, sesion, preparado) = (nil, nil, nil, nil, nil)
        aMedias = [:]
        ruta = nil
        cuantos = nil
    }

    // MARK: - Dentro de la llamada

    private func entrar(_ s: GroupSession<DibujoJuntos>) async {
        let mio = preparado?.actividad.clave == s.activity.clave ? preparado : nil
        if llamada != nil { recoger() }
        preparado = mio
        llamada = s
        let m = GroupSessionMessenger(session: s)
        let c = GroupSessionJournal(session: s)
        (mensajero, cuaderno) = (m, c)
        tareas.append(Task { [weak self] in
            for await estado in s.$state.values {
                if case .invalidated = estado {
                    if self?.llamada === s { self?.recoger() }
                    return
                }
            }
        })
        tareas.append(Task { [weak self] in
            for await v in s.$activeParticipants.values { self?.cuantos = max(v.count, 1) }
        })
        tareas.append(Task { [weak self] in
            for await (recado, contexto) in m.messages(of: Recado.self) {
                self?.llego(recado, de: contexto.source)
            }
        })
        s.join()
        do {
            if let mio {
                sesion = mio.sesion
                ruta = mio.documento?.path
                if let u = mio.documento {
                    let datos = try await Task.detached(priority: .userInitiated) { try Data(contentsOf: u) }.value
                    _ = try await c.add(datos, metadata: u.lastPathComponent)
                }
            } else {
                sesion = try await recibir(s.activity, cuaderno: c)
            }
        } catch is CancellationError {
            return
        } catch {
            guard llamada === s else { return }
            CuadrosIPad.avisar("No se pudo abrir lo que se está dibujando: \(textoDeError(error))")
            salir()
            return
        }
        guard llamada === s, let sesion else { return }
        // Los que ya estaban mandan lo dibujado hasta ahora.
        if mio == nil { try? await m.send(Recado(que: .mandamelo)) }
        tareas.append(Task { [weak self] in
            // Lo que ya habia no es nuevo: quien entra lo pide.
            _ = await Task.detached(priority: .userInitiated) { sesion.cambios() }.value
            while !Task.isCancelled {
                try? await Task.sleep(for: .milliseconds(400))
                let v = await Task.detached(priority: .userInitiated) { sesion.cambios() }.value
                for x in v { await self?.mandar(x, a: .all) }
            }
        })
    }

    private func mandar(_ x: Data, a quien: Participants) async {
        guard let mensajero else { return }
        let id = UUID(), n = max(1, (x.count + Self.trozo - 1) / Self.trozo)
        for i in 0..<n {
            let desde = x.startIndex + i * Self.trozo
            let parte = Data(x[desde..<min(desde + Self.trozo, x.endIndex)])
            try? await mensajero.send(Recado(que: .trozo(id: id, i: i, de: n, datos: parte)), to: quien)
        }
    }

    private func llego(_ r: Recado, de quien: Participant) {
        // Aun abriendo el documento: lo de ahora vendra con `mandamelo`.
        guard let sesion else { return }
        switch r.que {
        case .mandamelo:
            Task {
                let v = await Task.detached(priority: .userInitiated) { sesion.todo() }.value
                for x in v { await mandar(x, a: .only(quien)) }
            }
        case let .trozo(id, i, n, datos):
            guard n > 0, n <= 2000, (0..<n).contains(i) else { return }
            var partes = aMedias[id] ?? [:]
            partes[i] = datos
            guard partes.count == n else {
                aMedias[id] = partes
                return
            }
            aMedias[id] = nil
            let entero = (0..<n).reduce(into: Data()) { $0.append(partes[$1] ?? Data()) }
            let ruta = self.ruta
            cola.async {
                do {
                    guard try sesion.poner(datos: entero) else { return }
                } catch {
                    NSLog("PinDesk: no se pudo poner lo dibujado por otro: %@", "\(error)")
                    return
                }
                DispatchQueue.main.async {
                    NotificationCenter.default.post(name: .pindeskTrazosDeOtro, object: nil)
                    if let ruta { NotificationCenter.default.post(name: .pixpinDocumentoAnotado, object: ruta) }
                }
            }
        }
    }

    // MARK: - Quien recibe

    /// Guarda aqui lo que se dibuja, lo abre y devuelve su sesion.
    private func recibir(_ a: DibujoJuntos, cuaderno: GroupSessionJournal) async throws -> SesionJuntos {
        // La app pudo abrirse por la llamada: sus datos tardan un momento.
        for _ in 0..<50 where EntornoApp.almacenAbierto == nil { try await Task.sleep(for: .milliseconds(200)) }
        guard let almacen = EntornoApp.almacenAbierto else { throw CocoaError(.fileNoSuchFile) }
        let nucleo = almacen.nucleo
        // Si se salio y vuelve a entrar, el mismo.
        var guardados = UserDefaults.standard.dictionary(forKey: Self.claveAbiertos) as? [String: [String]] ?? [:]
        if let v = guardados[a.clave.uuidString], v.count == 2,
           let m = await VentanaDeVisor.buscar(v[1], en: v[0], almacen: almacen),
           let s = await abrir(m, chat: v[0], a, almacen) { return s }
        var chat = almacen.chats.first { $0.nombre == Self.nombreDelChat }?.id
        if chat == nil {
            chat = try await Task.detached(priority: .userInitiated) {
                try nucleo.crearChat(nombre: Self.nombreDelChat).id
            }.value
            await almacen.cargarChats()
        }
        guard let chat else { throw CocoaError(.fileNoSuchFile) }
        let m: MensajeChat
        if a.clase == .lienzo {
            m = try await Task.detached(priority: .userInitiated) {
                try nucleo.crearLienzo(chat: chat, nombre: a.nombre)
            }.value
        } else {
            m = try await documento(a, de: cuaderno, chat: chat, nucleo: nucleo)
        }
        guardados[a.clave.uuidString] = [chat, m.id]
        UserDefaults.standard.set(guardados, forKey: Self.claveAbiertos)
        NotificationCenter.default.post(name: .pixpinTrajoCambios, object: nil)
        guard let s = await abrir(m, chat: chat, a, almacen) else { throw CocoaError(.fileReadCorruptFile) }
        return s
    }

    private func documento(_ a: DibujoJuntos, de cuaderno: GroupSessionJournal, chat: String,
                           nucleo: Nucleo) async throws -> MensajeChat {
        for await lista in cuaderno.attachments {
            guard let x = lista.first else { continue }
            let nombre = (try? await x.loadMetadata(of: String.self)) ?? a.nombre
            let datos = try await x.load(Data.self)
            return try await Task.detached(priority: .userInitiated) {
                // Solo el nombre: viene de otra persona.
                let limpio = (nombre as NSString).lastPathComponent
                let carpeta = FileManager.default.temporaryDirectory.appending(path: "juntos-" + UUID().uuidString)
                try FileManager.default.createDirectory(at: carpeta, withIntermediateDirectories: true)
                defer { try? FileManager.default.removeItem(at: carpeta) }
                let f = carpeta.appending(path: limpio.isEmpty || limpio == ".." ? "documento" : limpio)
                try datos.write(to: f)
                return try nucleo.adjuntar(chat: chat, rutaOrigen: f.path, nombre: limpio)
            }.value
        }
        throw CancellationError()
    }

    private func abrir(_ m: MensajeChat, chat: String, _ a: DibujoJuntos, _ almacen: Almacen) async -> SesionJuntos? {
        let nucleo = almacen.nucleo
        if a.clase == .lienzo {
            guard let r = m.referencia, let s = nucleo.juntosEnLienzo(ficha: chat, referencia: r) else { return nil }
            Navegacion.compartida.abrir(.lienzo(chat: chat, mensaje: m, foto: nil))
            return s
        }
        guard let ruta = m.ruta, let url = await almacen.url(deRuta: ruta, en: chat),
              let s = nucleo.juntosEnDocumento(ruta: url.path) else { return nil }
        self.ruta = url.path
        Navegacion.compartida.abrir(a.clase == .plano ? .plano(url: url, titulo: a.nombre)
            : .documento(url: url, titulo: a.nombre, chat: chat, mensaje: m))
        return s
    }
}

/// «Dibujar juntos» en «⋯» de los visores.
struct BotonDibujarJuntos: View {
    let visor: Visor?
    @ObservedObject private var juntos = DibujarJuntos.compartida

    var body: some View {
        if let n = juntos.cuantos {
            Button { juntos.salir() } label: {
                Label(n > 1 ? "Dejar de dibujar juntos (\(n))" : "Dejar de dibujar juntos",
                      systemImage: "shareplay.slash")
            }
            Divider()
        } else if DibujarJuntos.sePuede(visor) {
            Button { juntos.empezar(visor) } label: {
                Label("Dibujar juntos", systemImage: "shareplay")
            }
            Divider()
        }
    }
}
