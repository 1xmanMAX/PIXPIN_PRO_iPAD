// El estado de la app: el nucleo de Rust abierto sobre la carpeta de datos,
// la lista de chats y las paginas de mensajes que se ven.
//
// Rendimiento (§4bis del plan):
// - todo lo que toca el disco va FUERA del hilo principal (`Task.detached`
//   con prioridad `.utility`), y solo el resultado vuelve al principal;
// - los mensajes se piden por paginas (`pagina`), nunca el chat entero;
// - ante presion de memoria se sueltan las paginas que no se ven y se
//   vacian las caches del nucleo.

import Foundation
import ImageIO
import PixPinCore
import UIKit
import UniformTypeIdentifiers

/// Donde viven los datos de PinDesk en este iPad: la misma estructura que
/// `%APPDATA%\PinDesk` en Windows (`proyectos/`, `sincro/`...), dentro de
/// la caja de arena de la app (Application Support, que no ve la app
/// Archivos ni se toca a mano). Hasta nov-2026 era `PixPinMax`: la primera
/// vez que se pide se muda (`CarpetaDeDatos`, como el Mac 70dc999).
public func carpetaDeDatos() -> URL {
    CarpetaDeDatos.elegida
}

/// **La mudanza de `PixPinMax` a `PinDesk`**, una vez y antes de abrir
/// ningun fichero, como `pindesk_sistema::nombre::migrar_al_arrancar` de
/// Windows (docs/formato-pindesk.md): renombrar (dentro del contenedor de la
/// app es la misma unidad); si no se puede, copiar a `PinDesk.migrando` y
/// renombrar, dejando la vieja con sus datos; en los dos casos
/// `MOVIDO-A-PINDESK.txt` en la vieja; si falla, se sigue con la vieja.
/// `pixpinmax.toml` pasa a `pindesk.toml`. Lo hace el nucleo
/// (`mudarCarpetaDeDatos`); aqui solo se recuerda el resultado. Lo que hay
/// dentro va con rutas relativas (`PeticionVentana.guardar`), asi que nada
/// apunta a la ruta de antes. No cambian el Llavero (`PixPinMax.*`), el App
/// Group ni su buzon (`BuzonCompartido`), ni el identificador de la app.
enum CarpetaDeDatos {
    /// Application Support de la caja de arena.
    static var base: URL {
        FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
    }

    /// La de esta ejecucion. `static let`: se calcula (y se muda) una sola
    /// vez, aunque la pidan varios hilos a la vez.
    static let elegida: URL = {
        let m = mudarCarpetaDeDatos(base: base.path)
        switch m.quePaso {
        case .movida, .copiada:
            NSLog("PinDesk: los datos pasaron a %@", m.carpeta)
        case .fallo:
            NSLog("PinDesk: no se pudieron pasar los datos a PinDesk (%@); se sigue con la carpeta de antes", m.detalle)
        case .nada:
            break
        }
        return URL(fileURLWithPath: m.carpeta, isDirectory: true)
    }()
}

/// El nombre de este iPad para los demas del grupo. Desde iOS 16 el sistema
/// solo da «iPad» (el nombre de verdad pide un permiso especial), asi que se
/// guarda el que el usuario ponga en Aparatos; hasta entonces, «iPad».
@MainActor
public func nombreDeEsteAparato() -> String {
    if let propio = UserDefaults.standard.string(forKey: "pixpin.nombreDelAparato"), !propio.isEmpty {
        return propio
    }
    return UIDevice.current.name
}

/// «iPad» o «iPhone» (para «Este iPad» / «Este iPhone»): es del aparato, no
/// del ancho de la ventana.
@MainActor
public func claseDeEsteAparato() -> String {
    UIDevice.current.userInterfaceIdiom == .phone ? "iPhone" : "iPad"
}

/// Lo que el `Almacen` avisa a otras partes de la app sin depender de ellas:
/// el asistente contesta lo que llega a su chat y los PDF se aligeran. Las
/// pone la app al arrancar; sin ellas, no pasa nada.
@MainActor
public enum GanchosAlmacen {
    /// Mensajes recien puestos en un chat (por si el asistente contesta).
    public static var alEnviar: (([MensajeChat], String, Almacen) -> Void)?
    /// Un PDF recien adjuntado (por si hay que aligerarlo).
    public static var alEntrarPdf: ((URL, Nucleo) -> Void)?
}

@MainActor
public final class Almacen: ObservableObject {
    /// Cuantos mensajes trae cada pagina: los que caben en una ventana alta
    /// con margen para desplazarse sin esperar.
    public nonisolated static let tamPagina: UInt32 = 60
    /// **Lo de antes se trae detras, de una vez** (como Android y Telegram,
    /// que tienen el chat entero en memoria): al subir ya esta, sin rueda.
    /// Un chat mas largo sigue por tandas de estas, mucho antes de llegar.
    public nonisolated static let tamTanda: UInt64 = 2000

    @Published public private(set) var chats: [FichaChat] = []
    @Published public private(set) var error: String?
    /// Los mensajes cargados de cada chat abierto (solo los de las paginas
    /// pedidas), del mas antiguo al mas nuevo.
    @Published public private(set) var mensajes: [String: [MensajeChat]] = [:]
    /// Cuantos tiene cada chat en total (para saber si quedan mas antiguos).
    @Published public private(set) var totales: [String: UInt64] = [:]

    public let nucleo: Nucleo
    private var desde: [String: UInt64] = [:]
    /// Cada vez que se carga un chat desde cero (abrirlo o saltar a un
    /// mensaje) sube su turno: lo que llegue de una carga anterior se tira.
    private var turnos: [String: Int] = [:]
    /// Cuantas veces ha cambiado aqui cada chat: lo leido antes de un cambio ya
    /// no vale (pisaba, por ejemplo, la hora recien puesta).
    private var cambios: [String: Int] = [:]
    /// Chats pidiendo ya lo de despues (para no pedirlo dos veces).
    private var cargandoPosteriores: Set<String> = []
    private var cargandoAnteriores: Set<String> = []
    /// El chat que se esta viendo: no se suelta al faltar memoria.
    private var alFrente: String?
    /// Rutas ya resueltas (`chat` + `ruta` del mensaje -> fichero). Pocas
    /// y pequenas; se sueltan al aligerar.
    private var rutas: [String: URL] = [:]
    private var vigiaMemoria: DispatchSourceMemoryPressure?
    /// Si ya se miro que el chat «Asistente» existe.
    private var asistenteAsegurado = false

    public init(raiz: URL = carpetaDeDatos(), nombreDelAparato: String? = nil) throws {
        try FileManager.default.createDirectory(at: raiz, withIntermediateDirectories: true)
        nucleo = try Nucleo.abrir(raiz: raiz.path, nombreDelAparato: nombreDelAparato ?? nombreDeEsteAparato())
        // Un archivar que se corto se termina o se deshace (Windows 0.25.21).
        try? nucleo.repasarChatsArchivados()
        vigilarMemoria()
    }

    /// **El chat «Asistente» existe siempre**, como «Mensajes guardados»
    /// (Windows lo crea al abrir la ventana de los chats). Una vez.
    ///
    /// **Uno solo en todos los aparatos** (Windows, 22-oct): `chatAsistente`
    /// junta antes los que hayan llegado de otros aparatos en el mas antiguo
    /// y le pone la marca que viaja; tras cada vuelta de sincronizar lo hace
    /// el nucleo solo.
    public func asegurarAsistente() async {
        guard !asistenteAsegurado else { return }
        asistenteAsegurado = true
        let nucleo = self.nucleo
        let cambio = await Task.detached(priority: .utility) { () -> Bool in
            let antes = (try? nucleo.chats().filter { $0.esAsistente || $0.nombre == "Asistente" }.count) ?? 0
            _ = try? nucleo.chatAsistente()
            // Nacio, o se juntaron varios: la lista cambio.
            return antes != 1
        }.value
        if cambio { await cargarChats() }
    }

    /// Relee la lista de chats.
    public func cargarChats() async {
        let nucleo = self.nucleo
        do {
            let lista = try await Task.detached(priority: .utility) { try nucleo.chats() }.value
            chats = lista
            error = nil
        } catch {
            self.error = "\(error)"
        }
    }

    /// La ultima pagina de un chat (lo mas nuevo), sustituyendo lo cargado.
    public func abrir(chat: String) async {
        let nucleo = self.nucleo
        // Lo que llegue suelto de otro aparato («Enviar a…») va a este chat.
        if let ficha = chats.first(where: { $0.id == chat }) {
            nucleo.ponerAlFrente(frente: .chat(id: ficha.id, nombre: ficha.nombre))
        }
        alFrente = chat
        let turno = nuevoTurno(chat)
        let cambio = cambios[chat]
        // Releer (tras sincronizar, al volver) no quita lo de antes que ya
        // estaba cargado: quien leia arriba sigue donde estaba.
        let hasta = quedanPosteriores(chat: chat) ? nil : desde[chat]
        do {
            let pagina = try await Task.detached(priority: .userInitiated) {
                let ultima = try nucleo.ultimosMensajes(chat: chat, cuantos: Almacen.tamPagina)
                guard let hasta, hasta < ultima.desde else { return ultima }
                return try Almacen.tramo(nucleo, chat, desde: hasta, hasta: ultima.total)
            }.value
            guard turno == turnos[chat] else { return }
            guard cambio == cambios[chat] else { return await abrir(chat: chat) }
            if mensajes[chat] != pagina.mensajes { mensajes[chat] = pagina.mensajes }
            totales[chat] = pagina.total
            desde[chat] = pagina.desde
        } catch {
            self.error = "\(error)"
        }
    }

    /// Ya no hay ningun chat delante (se cerro la ventana): lo que llegue
    /// suelto va a «Mensajes guardados».
    public func nadaAlFrente() {
        alFrente = nil
        nucleo.ponerAlFrente(frente: .nada)
    }

    /// Si quedan mensajes mas antiguos que los cargados.
    public func quedanAnteriores(chat: String) -> Bool {
        (desde[chat] ?? 0) > 0
    }

    /// Los mensajes de `desde` a `hasta` (el nucleo da como mucho 500 de
    /// una vez).
    nonisolated static func tramo(_ nucleo: Nucleo, _ chat: String, desde: UInt64, hasta: UInt64) throws -> PaginaMensajes {
        var todo = try nucleo.mensajes(chat: chat, desde: desde, cuantos: UInt32(min(hasta - min(desde, hasta), 500)))
        while true {
            let sigue = todo.desde + UInt64(todo.mensajes.count)
            guard sigue < hasta else { return todo }
            let otra = try nucleo.mensajes(chat: chat, desde: sigue, cuantos: UInt32(min(hasta - sigue, 500)))
            guard !otra.mensajes.isEmpty else { return todo }
            todo.mensajes += otra.mensajes
            todo.total = otra.total
        }
    }

    /// Desde que mensaje esta cargado un chat.
    func inicioCargado(_ chat: String) -> UInt64 { desde[chat] ?? 0 }

    /// La tanda anterior a lo cargado (detras de la primera pagina, y al
    /// acercarse a lo mas viejo cargado).
    public func cargarAnteriores(chat: String) async {
        guard let inicio = desde[chat], inicio > 0, cargandoAnteriores.insert(chat).inserted else { return }
        defer { cargandoAnteriores.remove(chat) }
        let nucleo = self.nucleo
        let pedir = inicio - min(Almacen.tamTanda, inicio)
        do {
            let pagina = try await Task.detached(priority: .userInitiated) {
                try Almacen.tramo(nucleo, chat, desde: pedir, hasta: inicio)
            }.value
            // Si mientras tanto se cargo otra cosa (un salto), no se pega.
            guard desde[chat] == inicio else { return }
            NotificationCenter.default.post(name: .pindeskEntranAntes, object: chat)
            mensajes[chat] = pagina.mensajes + (mensajes[chat] ?? [])
            desde[chat] = pagina.desde
            totales[chat] = pagina.total
        } catch {
            self.error = "\(error)"
        }
    }

    /// Escribe una nota y la anade al final de lo cargado.
    @discardableResult
    public func escribir(nota: String, en chat: String) async -> MensajeChat? {
        let texto = nota.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !texto.isEmpty else { return nil }
        let nucleo = self.nucleo
        do {
            let m = try await Task.detached(priority: .userInitiated) {
                try nucleo.escribirNota(chat: chat, texto: texto, respondeA: nil)
            }.value
            if quedanPosteriores(chat: chat) {
                // Se veia una pagina del medio (un salto): a la ultima.
                await abrir(chat: chat)
                NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
            } else {
                anadir([m], en: chat)
            }
            return m
        } catch {
            self.error = "\(error)"
            return nil
        }
    }

    /// Crea un proyecto (un chat nuevo).
    public func crearChat(nombre: String) async {
        let nucleo = self.nucleo
        do {
            _ = try await Task.detached(priority: .userInitiated) { try nucleo.crearChat(nombre: nombre) }.value
            Compra.apuntar(.proyecto)
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
            await cargarChats()
        } catch {
            self.error = "\(error)"
        }
    }

    /// **Borra un proyecto** (a la papelera de PixPin, con su lapida), como
    /// «Borrar» de la lista de proyectos de Windows: la proxima vez que se
    /// sincronice se borra tambien en los otros aparatos (preguntando en
    /// «¿Qué sincronizar?»). «Mensajes guardados» no se borra.
    public func borrarProyecto(_ chat: String) async {
        let nucleo = self.nucleo
        do {
            let quitado = try await Task.detached(priority: .userInitiated) {
                try nucleo.borrarProyecto(ficha: chat)
            }.value
            if quitado {
                mensajes[chat] = nil
                totales[chat] = nil
                NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
            }
            await cargarChats()
        } catch {
            self.error = "\(error)"
        }
    }

    /// **Archiva** los chats `ids` (Windows 0.25.21, Android 0.286): salen
    /// de la lista, del buscador, del asistente y de la sincronizacion, y
    /// quedan comprimidos en un solo archivo de este Mac. Devuelve el aviso.
    public func archivar(_ ids: [String]) async -> String {
        let nucleo = self.nucleo
        let aviso: String
        do {
            let r = try await Task.detached(priority: .userInitiated) { try nucleo.archivarChats(ids: ids) }.value
            for id in r.hechos {
                mensajes[id] = nil
                totales[id] = nil
            }
            var partes: [String] = []
            if !r.hechos.isEmpty { partes.append(Lengua.t("arc-hecho", ["n": r.hechos.count])) }
            if r.saltados > 0 { partes.append(Lengua.t("arc-saltados", ["n": Int(r.saltados)])) }
            aviso = partes.joined(separator: " · ")
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
        } catch {
            aviso = Lengua.t("arc-no-se-pudo", ["error": "\(error)"])
        }
        await cargarChats()
        return aviso
    }

    /// **Desarchiva** `ids`: vuelven tal cual a la lista. Devuelve el aviso.
    public func desarchivar(_ ids: [String]) async -> String {
        let nucleo = self.nucleo
        let aviso: String
        do {
            let r = try await Task.detached(priority: .userInitiated) { try nucleo.desarchivarChats(ids: ids) }.value
            aviso = Lengua.t("arc-desarchivado", ["n": r.hechos.count])
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
        } catch {
            aviso = Lengua.t("arc-no-se-pudo-desarchivar", ["error": "\(error)"])
        }
        await cargarChats()
        return aviso
    }

    /// Un lienzo nuevo en el chat (su `.excalidraw` vacio y su mensaje
    /// `DIBUJO`, como en Windows), anadido al final de lo cargado.
    @discardableResult
    public func crearLienzo(en chat: String) async -> MensajeChat? {
        let nucleo = self.nucleo
        do {
            let m = try await Task.detached(priority: .userInitiated) {
                try nucleo.crearLienzo(chat: chat, nombre: nil)
            }.value
            Compra.apuntar(.cosa)
            anadir([m], en: chat)
            return m
        } catch {
            self.error = "\(error)"
            return nil
        }
    }

    // MARK: Ficheros en el chat

    /// Adjunta ficheros (soltados o pegados) a un chat: cada uno se COPIA
    /// dentro del proyecto con su mensaje (`IMAGEN`, `VOZ` o `ARCHIVO`, como
    /// en Windows) y se anade al final de lo cargado. La copia va fuera del
    /// hilo principal. Uno que falle no se lleva los demas: se dice en
    /// `error` y siguen. Las carpetas no se adjuntan.
    @discardableResult
    public func adjuntar(urls: [URL], en chat: String) async -> [MensajeChat] {
        let origenes = urls.compactMap { u -> String? in
            // Un `file:///.file/id=...` (referencia) pasa a ruta de verdad.
            let url = u.standardizedFileURL
            return url.isFileURL ? url.path : nil
        }
        guard !origenes.isEmpty else { return [] }
        let nucleo = self.nucleo
        let (hechos, fallo) = await Task.detached(priority: .userInitiated) { () -> ([MensajeChat], String?) in
            var hechos: [MensajeChat] = []
            var fallo: String?
            for ruta in origenes {
                do {
                    // Un `.excalidraw` (de Windows, del movil, de
                    // excalidraw.com) entra como lienzo del chat, no como
                    // un archivo que solo se ve en Vista Rapida: lo mismo
                    // que al abrirlo desde otra app (`AbrirFicheroDeFuera`).
                    if let lienzo = try Almacen.lienzoDeFichero(ruta, en: chat, nucleo: nucleo) {
                        hechos.append(lienzo)
                        continue
                    }
                    // Una foto HEIC (la camara del iPhone y el iPad) entra
                    // en PNG, como desde Fotos o pegada: el nucleo solo
                    // tiene por foto lo que entienden Windows y Android, y
                    // la HEIC quedaba como un archivo sin su burbuja.
                    if let png = Almacen.pngDeHeic(ruta) {
                        defer { try? FileManager.default.removeItem(at: png.deletingLastPathComponent()) }
                        hechos.append(try nucleo.adjuntar(chat: chat, rutaOrigen: png.path, nombre: nil))
                        continue
                    }
                    hechos.append(try nucleo.adjuntar(chat: chat, rutaOrigen: ruta, nombre: nil))
                } catch {
                    fallo = "\((ruta as NSString).lastPathComponent): \(error)"
                }
            }
            return (hechos, fallo)
        }.value
        anadir(hechos, en: chat)
        error = fallo
        // Una foto al chat «Asistente» (o con `@asistente`) se contesta.
        GanchosAlmacen.alEnviar?(hechos, chat, self)
        // Los PDF se aligeran despues, en segundo plano (si esta encendido).
        for m in hechos where (m.nombre as NSString).pathExtension.lowercased() == "pdf" {
            if let r = m.ruta, let u = await url(deRuta: r, en: chat) {
                GanchosAlmacen.alEntrarPdf?(u, nucleo)
            }
        }
        Compra.apuntar(.cosa, hechos.count)
        return hechos
    }

    /// **Una foto HEIC/HEIF pasada a PNG** con el mismo nombre, en una
    /// carpeta temporal suya (quien llama la borra). `nil` si no es HEIC o
    /// no se lee. Bloquea: fuera del hilo principal.
    nonisolated static func pngDeHeic(_ ruta: String) -> URL? {
        let ext = (ruta as NSString).pathExtension.lowercased()
        guard ext == "heic" || ext == "heif",
              let datos = try? Data(contentsOf: URL(fileURLWithPath: ruta)), let png = pngDe(datos) else { return nil }
        let carpeta = FileManager.default.temporaryDirectory
            .appendingPathComponent("pixpin-heic-\(UUID().uuidString)", isDirectory: true)
        let base = ((ruta as NSString).lastPathComponent as NSString).deletingPathExtension
        let destino = carpeta.appendingPathComponent((base.isEmpty ? "foto" : base) + ".png")
        do {
            try FileManager.default.createDirectory(at: carpeta, withIntermediateDirectories: true)
            try png.write(to: destino)
            return destino
        } catch {
            try? FileManager.default.removeItem(at: carpeta)
            return nil
        }
    }

    /// **Un `.excalidraw` como lienzo nuevo del chat** (`DIBUJO` con ese
    /// dibujo), con el nombre del fichero. `nil` si no es un `.excalidraw`
    /// o el nucleo no lo lee (entonces entra como un archivo cualquiera).
    /// Bloquea: fuera del hilo principal.
    nonisolated static func lienzoDeFichero(_ ruta: String, en chat: String, nucleo: Nucleo) throws -> MensajeChat? {
        guard (ruta as NSString).pathExtension.lowercased() == "excalidraw",
              (try? Lienzo.deFichero(ruta: ruta)) != nil else { return nil }
        let datos = try Data(contentsOf: URL(fileURLWithPath: ruta))
        let nombre = ((ruta as NSString).lastPathComponent as NSString).deletingPathExtension
        let m = try nucleo.crearLienzo(chat: chat, nombre: nombre.isEmpty ? nil : nombre)
        guard let r = m.ruta else { return m }
        let destino = try nucleo.rutaAbsoluta(chat: chat, rutaRelativa: r)
        try datos.write(to: URL(fileURLWithPath: destino), options: .atomic)
        return m
    }

    /// Adjunta una imagen que no es un fichero (pegada o soltada desde otra
    /// app). Se llama `pegado-<hora>.<ext>` como en Windows; un TIFF (lo
    /// que suele dejar el portapapeles del Mac) se guarda como PNG, que es
    /// lo que entienden Windows y Android. Todo fuera del hilo principal.
    @discardableResult
    public func adjuntar(datos: Data, formato: String, en chat: String) async -> MensajeChat? {
        let nucleo = self.nucleo
        let resultado = await Task.detached(priority: .userInitiated) { () -> Result<MensajeChat, Error> in
            var bytes = datos
            var ext = formato.lowercased()
            if ext == "tif" || ext == "tiff" || ext == "heic" || ext == "heif" || ext.isEmpty,
               let png = pngDe(bytes) {
                bytes = png
                ext = "png"
            }
            let cuando = Int64(Date().timeIntervalSince1970 * 1000)
            let carpeta = FileManager.default.temporaryDirectory
                .appendingPathComponent("pixpin-pegado-\(UUID().uuidString)", isDirectory: true)
            defer { try? FileManager.default.removeItem(at: carpeta) }
            do {
                try FileManager.default.createDirectory(at: carpeta, withIntermediateDirectories: true)
                let fichero = carpeta.appendingPathComponent("pegado-\(cuando).\(ext)")
                try bytes.write(to: fichero)
                return .success(try nucleo.adjuntar(chat: chat, rutaOrigen: fichero.path, nombre: nil))
            } catch {
                return .failure(error)
            }
        }.value
        switch resultado {
        case let .success(m):
            anadir([m], en: chat)
            error = nil
            GanchosAlmacen.alEnviar?([m], chat, self)
            Compra.apuntar(.cosa)
            return m
        case let .failure(e):
            error = "\(e)"
            return nil
        }
    }

    /// Un mensaje que cambio (el texto de una nota de voz) en lo cargado.
    func sustituir(_ m: MensajeChat, en chat: String) {
        cambios[chat, default: 0] += 1
        guard let i = mensajes[chat]?.firstIndex(where: { $0.id == m.id }) else { return }
        mensajes[chat]?[i] = m
        NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
    }

    /// **Borra mensajes de un chat** (`Nucleo.borrarMensajes`, como Borrar
    /// en el chat de Windows): se quitan del cuaderno con su marca para que
    /// la sincronizacion no los traiga otra vez, y el fichero de un archivo,
    /// una foto o una voz se borra con ellos. Despues se quitan de lo
    /// cargado y se relee la lista de chats (su ultima linea cambio).
    /// Devuelve cuantos se quitaron. El disco, fuera del hilo principal.
    @discardableResult
    public func borrar(mensajes ids: [String], en chat: String) async -> UInt32 {
        guard !ids.isEmpty else { return 0 }
        let nucleo = self.nucleo
        let hecho = await Task.detached(priority: .userInitiated) { () -> Result<UInt32, Error> in
            Result { try nucleo.borrarMensajes(chat: chat, ids: ids) }
        }.value
        switch hecho {
        case let .success(n):
            cambios[chat, default: 0] += 1
            let quitados = Set(ids)
            // Las rutas resueltas de los que se fueron ya no llevan a nada.
            for m in mensajes[chat] ?? [] where quitados.contains(m.id) {
                if let r = m.ruta { rutas[chat + "\u{0}" + r] = nil }
            }
            let antes = mensajes[chat]?.count ?? 0
            mensajes[chat] = Almacen.sin(quitados, en: mensajes[chat] ?? [])
            let fuera = UInt64(antes - (mensajes[chat]?.count ?? 0))
            if let t = totales[chat] {
                // Lo borrado que no estaba cargado tambien cuenta.
                totales[chat] = t - min(t, max(fuera, UInt64(n)))
            }
            error = nil
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
            await cargarChats()
            return n
        case let .failure(e):
            error = "No se pudo borrar: \(e)"
            return 0
        }
    }

    /// Lo cargado sin los mensajes `ids`, en el mismo orden.
    nonisolated static func sin(_ ids: Set<String>, en lista: [MensajeChat]) -> [MensajeChat] {
        lista.filter { !ids.contains($0.id) }
    }

    /// Para las extensiones de otros ficheros (voz): dice o borra el error.
    func ponerError(_ texto: String?) {
        error = texto
    }

    func anadir(_ nuevos: [MensajeChat], en chat: String) {
        guard !nuevos.isEmpty else { return }
        cambios[chat, default: 0] += 1
        if quedanPosteriores(chat: chat) {
            // Se ve una pagina del medio (un salto): lo nuevo va al final
            // del chat, asi que se vuelve a la ultima pagina.
            Task { await abrir(chat: chat) }
        } else {
            mensajes[chat, default: []].append(contentsOf: nuevos)
            totales[chat, default: 0] += UInt64(nuevos.count)
        }
        // La sincronizacion sola cuenta sus 5 s de calma desde aqui.
        NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
    }

    // MARK: Saltar a un mensaje

    private func nuevoTurno(_ chat: String) -> Int {
        let t = (turnos[chat] ?? 0) &+ 1
        turnos[chat] = t
        return t
    }

    /// Si quedan mensajes mas nuevos que los cargados (tras un salto).
    public func quedanPosteriores(chat: String) -> Bool {
        guard let inicio = desde[chat], let total = totales[chat] else { return false }
        return inicio + UInt64(mensajes[chat]?.count ?? 0) < total
    }

    /// **Carga la pagina que contiene el mensaje de `posicion`** (0 el mas
    /// antiguo), con el en medio, sustituyendo lo cargado. Dos cruces del
    /// puente: el total (la ultima pagina de un mensaje, del indice en
    /// cache) y la pagina.
    public func abrir(chat: String, en posicion: UInt64) async {
        let nucleo = self.nucleo
        if let ficha = chats.first(where: { $0.id == chat }) {
            nucleo.ponerAlFrente(frente: .chat(id: ficha.id, nombre: ficha.nombre))
        }
        let turno = nuevoTurno(chat)
        do {
            let pagina = try await Task.detached(priority: .userInitiated) { () throws -> PaginaMensajes in
                let total = try nucleo.ultimosMensajes(chat: chat, cuantos: 1).total
                let v = ventanaDeSalto(posicion: posicion, total: total, tam: UInt64(Almacen.tamPagina))
                return try nucleo.mensajes(chat: chat, desde: v.desde, cuantos: v.cuantos)
            }.value
            guard turno == turnos[chat] else { return }
            mensajes[chat] = pagina.mensajes
            totales[chat] = pagina.total
            desde[chat] = pagina.desde
        } catch {
            self.error = "\(error)"
        }
    }

    /// La pagina siguiente a lo cargado (al bajar tras un salto).
    public func cargarPosteriores(chat: String) async {
        guard quedanPosteriores(chat: chat), !cargandoPosteriores.contains(chat),
              let inicio = desde[chat], let total = totales[chat] else { return }
        cargandoPosteriores.insert(chat)
        defer { cargandoPosteriores.remove(chat) }
        let hasta = inicio + UInt64(mensajes[chat]?.count ?? 0)
        let cuantos = UInt32(min(UInt64(Almacen.tamPagina), total - hasta))
        let turno = turnos[chat]
        let nucleo = self.nucleo
        do {
            let pagina = try await Task.detached(priority: .userInitiated) {
                try nucleo.mensajes(chat: chat, desde: hasta, cuantos: cuantos)
            }.value
            // Solo si lo cargado sigue siendo lo mismo.
            guard turno == turnos[chat], desde[chat] == inicio,
                  inicio + UInt64(mensajes[chat]?.count ?? 0) == hasta else { return }
            mensajes[chat, default: []].append(contentsOf: pagina.mensajes)
            totales[chat] = pagina.total
        } catch {
            self.error = "\(error)"
        }
    }

    /// El fichero de una `ruta` de mensaje (o de una foto de un lienzo) si
    /// ya se resolvio antes. No cruza el puente.
    public func urlResuelta(deRuta ruta: String, en chat: String) -> URL? {
        rutas[chat + "\u{0}" + ruta]
    }

    /// El fichero de una `ruta` de mensaje en este Mac (`Nucleo.rutaAbsoluta`,
    /// fuera del hilo principal la primera vez). `nil` si no se puede
    /// resolver aqui (una ruta de otro aparato). No mira si existe.
    public func url(deRuta ruta: String, en chat: String) async -> URL? {
        let clave = chat + "\u{0}" + ruta
        if let hecha = rutas[clave] { return hecha }
        let nucleo = self.nucleo
        let absoluta = await Task.detached(priority: .userInitiated) {
            try? nucleo.rutaAbsoluta(chat: chat, rutaRelativa: ruta)
        }.value
        guard let absoluta else { return nil }
        let url = URL(fileURLWithPath: absoluta)
        rutas[clave] = url
        return url
    }

    /// Un dibujo del chat (la `referencia` de un `DIBUJO`) listo para pintar
    /// y sus fotos con su fichero: leer el JSON, el bufer y las rutas va
    /// todo junto fuera del hilo principal, en tres cruces del puente.
    public func dibujo(_ referencia: String, en chat: String) async -> DibujoDelChat? {
        let nucleo = self.nucleo
        let hecho = await Task.detached(priority: .userInitiated) { () -> Result<DibujoDelChat, Error> in
            do {
                let lienzo = try nucleo.abrirLienzo(chat: chat, dibujo: referencia)
                let leido = try leerLienzo(lienzo.planoParaVer())
                var fotos: [UInt64: URL] = [:]
                for f in try nucleo.imagenesDelLienzo(chat: chat, lienzo: lienzo) {
                    fotos[f.idObjeto] = URL(fileURLWithPath: f.ruta)
                }
                return .success(DibujoDelChat(lienzo: leido, fotos: fotos))
            } catch {
                return .failure(error)
            }
        }.value
        switch hecho {
        case let .success(d): return d
        case .failure: return nil
        }
    }

    /// **Las fotos del chat, medidas por delante** (como Android,
    /// `HuecoDeLaFoto`): donde esta cada una y lo que mide, fuera del hilo
    /// principal y las del final primero. La que entra al subir pinta su
    /// caja exacta y nada salta.
    func prepararFotos(chat: String) async {
        let faltan = (mensajes[chat] ?? []).reversed().compactMap { m -> String? in
            guard m.clase == "IMAGEN", let ruta = m.ruta, rutas[chat + "\u{0}" + ruta] == nil else { return nil }
            return ruta
        }
        guard !faltan.isEmpty else { return }
        let nucleo = self.nucleo
        for i in stride(from: 0, to: faltan.count, by: 100) {
            let trozo = Array(faltan[i ..< min(i + 100, faltan.count)])
            let hechas = await Task.detached(priority: .utility) { () -> [String: URL] in
                var hechas: [String: URL] = [:]
                for ruta in trozo {
                    guard let absoluta = try? nucleo.rutaAbsoluta(chat: chat, rutaRelativa: ruta) else { continue }
                    let url = URL(fileURLWithPath: absoluta)
                    _ = Miniaturas.compartidas.medida(url)
                    hechas[ruta] = url
                }
                return hechas
            }.value
            for (ruta, url) in hechas { rutas[chat + "\u{0}" + ruta] = url }
            if Task.isCancelled { return }
        }
    }

    /// Suelta lo que no se ve: deja solo la ultima pagina del chat
    /// `visible` y vacia las caches del nucleo.
    public func aligerar(visible: String?) {
        let visible = visible ?? alFrente
        for (chat, lista) in mensajes where chat != visible {
            _ = lista
            mensajes[chat] = nil
            desde[chat] = nil
            turnos[chat] = nil
        }
        rutas = [:]
        nucleo.vaciarCaches()
    }

    /// El aviso del sistema de que falta memoria: se aligera sin esperar.
    private func vigilarMemoria() {
        let fuente = DispatchSource.makeMemoryPressureSource(eventMask: [.warning, .critical], queue: .main)
        fuente.setEventHandler { [weak self] in
            MainActor.assumeIsolated { self?.aligerar(visible: nil) }
            Miniaturas.compartidas.vaciar()
        }
        fuente.resume()
        vigiaMemoria = fuente
    }
}

/// Un dibujo del chat leido: el lienzo y el fichero de cada foto por su
/// `id_objeto` (el de las ordenes del bufer).
public struct DibujoDelChat {
    public var lienzo: LienzoLeido
    public var fotos: [UInt64: URL]
}

/// Pasa una imagen de cualquier formato que entienda ImageIO (TIFF, HEIC...)
/// a PNG, que es lo que entienden Windows y Android.
nonisolated func pngDe(_ datos: Data) -> Data? {
    guard let fuente = CGImageSourceCreateWithData(datos as CFData, nil),
          let imagen = CGImageSourceCreateImageAtIndex(fuente, 0, nil) else { return nil }
    let salida = NSMutableData()
    guard let destino = CGImageDestinationCreateWithData(salida, UTType.png.identifier as CFString, 1, nil) else { return nil }
    CGImageDestinationAddImage(destino, imagen, nil)
    return CGImageDestinationFinalize(destino) ? salida as Data : nil
}
