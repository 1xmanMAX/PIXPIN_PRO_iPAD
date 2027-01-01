// La navegacion de la app (iPhone y iPad): que pantalla se ve, que chat
// esta abierto y que visor cubre la pantalla.
//
// Como Android (`ListaDeChats.kt`): la pantalla principal es la lista de
// chats con el interruptor Chat · Funciones arriba (`enFunciones`), la lupa
// (`buscando`), Ajustes y Sincronizar. Lo demas:
//
// - las funciones de la rejilla (Tareas, Galeria, Timeline, Lecciones) son
//   **secciones** que se empujan encima (iPhone) o van a la columna de la
//   derecha (iPad); Ajustes y Aparatos, en una hoja (iPhone) o a la
//   derecha (iPad);
// - los documentos (lienzo, PDF, nota, hoja, plano, 3D...) se abren en un
//   **visor a pantalla completa** (`Visor`) con la barra flotante comun, el
//   equivalente del pin sin bordes de Windows;
// - lo que en Windows flota encima de todo (pines de captura, mini-apps)
//   flota dentro de la app, en la capa de pines (`Pines/`).

import Foundation
import PixPinCore
import SwiftUI

/// Las secciones: las mismas ventanas que la bandeja de Windows abre
/// (Proyectos, Galeria, Timeline, Tareas, Lecciones, Buscar, Asistente) mas
/// Aparatos (sincronizar) y Ajustes. Buscar y Asistente ya no tienen
/// pantalla propia (`reconducida`): la lupa y un chat de la lista.
public enum Seccion: String, CaseIterable, Identifiable, Sendable {
    case proyectos, galeria, timeline, tareas, lecciones, mesa, buscar, asistente, aparatos, ajustes

    public var id: String { rawValue }

    public var titulo: String {
        switch self {
        case .proyectos: "Proyectos"
        case .galeria: "Galería"
        case .timeline: "Timeline"
        case .tareas: "Tareas"
        case .lecciones: "Lecciones"
        case .mesa: "Mesa"
        case .buscar: "Buscar"
        case .asistente: "Asistente"
        case .aparatos: "Aparatos"
        case .ajustes: "Ajustes"
        }
    }

    public var icono: String {
        switch self {
        case .proyectos: "bubble.left.and.bubble.right"
        case .galeria: "photo.on.rectangle"
        case .timeline: "clock.arrow.circlepath"
        case .tareas: "checklist"
        case .lecciones: "graduationcap"
        case .mesa: "tablecells"
        case .buscar: "magnifyingglass"
        case .asistente: "sparkles"
        case .aparatos: "laptopcomputer.and.ipad"
        case .ajustes: "gearshape"
        }
    }

    /// **Lo que pide el arranque** con `-PixPinSeccion <nombre>` (lo usa
    /// `herramientas/app.sh capturas` para fotografiar cada pantalla), sin
    /// mirar mayusculas ni tildes:
    ///
    /// - «proyectos» (o «chats»): la lista de chats;
    /// - «chat»: el primer chat de la lista abierto;
    /// - «buscar-abierto» (o «buscar»): la lista con la lupa abierta;
    /// - «funciones»: la rejilla de Funciones;
    /// - «tareas», «galeria», «timeline», «lecciones», «mesa»: empujadas desde
    ///   Funciones (con Funciones debajo);
    /// - «asistente»: su chat (el Asistente es un chat de la lista);
    /// - «aparatos», «ajustes»;
    /// - «bandeja»: la lista con la bandeja temporal abierta encima.
    static func deArranque(_ nombre: String?) -> PedidoDeArranque? {
        guard let bruto = nombre?.trimmingCharacters(in: .whitespacesAndNewlines), !bruto.isEmpty else { return nil }
        let n = bruto.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: Locale(identifier: "es"))
        switch n {
        case "proyectos", "chats", "lista": return PedidoDeArranque()
        case "chat": return PedidoDeArranque(chat: .primero)
        case "buscar", "buscar-abierto", "buscarabierto", "lupa": return PedidoDeArranque(buscando: true)
        case "funciones": return PedidoDeArranque(funciones: true)
        case "asistente": return PedidoDeArranque(chat: .asistente)
        case "bandeja": return PedidoDeArranque()
        default:
            guard let s = Seccion(rawValue: n) else { return nil }
            return PedidoDeArranque(seccion: s, funciones: s.seEmpuja)
        }
    }

    /// Las que se abren **empujadas** encima de la pantalla principal (en el
    /// iPhone con su «‹» para volver; en el iPad, en la columna de la
    /// derecha): las de la rejilla de Funciones.
    var seEmpuja: Bool { self == .galeria || self == .timeline || self == .tareas || self == .lecciones || self == .mesa }

    /// Las que traen su propia `NavigationStack` (Ajustes y Aparatos): no se
    /// meten dentro de otra. En el iPhone salen en una hoja; en el iPad, en
    /// la columna de la derecha.
    var tienePilaPropia: Bool { self == .ajustes || self == .aparatos }

    /// **Lo que ya no tiene sitio propio** en la navegacion (como Android):
    /// «Buscar» es la lupa de la pantalla principal y el Asistente es un chat
    /// de la lista. `nil`: la seccion se ve tal cual.
    var reconducida: PedidoDeArranque? {
        switch self {
        case .buscar: PedidoDeArranque(buscando: true)
        case .asistente: PedidoDeArranque(chat: .asistente)
        default: nil
        }
    }
}

/// Que chat abrir en cuanto la lista este cargada (lo pide el arranque o la
/// seccion Asistente).
public enum ChatPedido: Equatable, Sendable {
    /// El primero de la lista.
    case primero
    /// El del Asistente.
    case asistente
}

/// **Lo que se pide al arrancar** (o al ir a una seccion reconducida): que
/// seccion, si con Funciones puesta, si con la lupa abierta y que chat.
public struct PedidoDeArranque: Equatable, Sendable {
    public var seccion: Seccion = .proyectos
    public var funciones = false
    public var buscando = false
    public var chat: ChatPedido?

    public init(seccion: Seccion = .proyectos, funciones: Bool = false, buscando: Bool = false, chat: ChatPedido? = nil) {
        self.seccion = seccion
        self.funciones = funciones
        self.buscando = buscando
        self.chat = chat
    }
}

/// **Un paso de la pila de la pantalla principal** (iPhone): un chat o una
/// seccion empujada. La pila sale del estado de `Navegacion` (`camino`) y,
/// al volver atras, lo vuelve a poner (`aplicar`).
enum PasoPrincipal: Hashable {
    case chat(String)
    case seccion(Seccion)

    /// La pila que toca: el chat abierto y, encima, la seccion empujada (de
    /// Tareas a su chat y vuelta, o del chat a Tareas).
    static func camino(seccion: Seccion?, chat: String?) -> [PasoPrincipal] {
        var p: [PasoPrincipal] = []
        if let chat { p.append(.chat(chat)) }
        if let seccion, seccion.seEmpuja { p.append(.seccion(seccion)) }
        return p
    }

    /// Lo que queda tras volver atras (o lo que pida la pila): la seccion
    /// empujada que siga en ella (o la lista) y el chat que siga en ella.
    static func estado(de camino: [PasoPrincipal]) -> (seccion: Seccion, chat: String?) {
        var seccion = Seccion.proyectos
        var chat: String?
        for paso in camino {
            switch paso {
            case let .chat(c): chat = c
            case let .seccion(s): seccion = s
            }
        }
        return (seccion, chat)
    }
}

/// Lo que se abre a pantalla completa encima de todo (el «pin» del iPad).
public enum Visor: Identifiable {
    /// Un lienzo del chat (`DIBUJO` con su `referencia`), o uno nuevo si no
    /// hay mensaje. Con `foto`, el lienzo nace con esa foto para anotarla
    /// (una foto se abre en su lienzo, como en Windows y el movil).
    case lienzo(chat: String, mensaje: MensajeChat?, foto: URL?)
    /// Un documento: PDF, Word, PowerPoint, EPUB, HTML, Markdown, Excel, CSV,
    /// texto... `chat` y `mensaje` si viene de un chat (para su tinta).
    case documento(url: URL, titulo: String, chat: String?, mensaje: MensajeChat?)
    /// Una nota del chat (`NOTA`) en su editor de Markdown.
    case nota(chat: String, mensaje: MensajeChat)
    /// Una hoja de calculo del chat (`TABLA`, o `MINIAPP` tabla).
    case hoja(chat: String, mensaje: MensajeChat)
    /// Un plano CAD (DWG, DXF...).
    case plano(url: URL, titulo: String)
    /// Un modelo BIM o 3D (IFC, Revit, LandXML, nubes de puntos...).
    case modelo3d(url: URL, titulo: String)
    /// Los puntos de un levantamiento, con sus coordenadas.
    case puntos(url: URL, titulo: String)
    /// Un video o un audio.
    case medio(url: URL, titulo: String)
    /// Lo que no tiene visor propio: Vista Rapida (`QLPreviewController`).
    case vistaRapida(url: URL)

    public var id: String {
        switch self {
        case let .lienzo(chat, m, foto): "lienzo:\(chat):\(m?.id ?? "nuevo"):\(foto?.path ?? "")"
        case let .documento(url, _, _, _): "doc:\(url.path)"
        case let .nota(chat, m): "nota:\(chat):\(m.id)"
        case let .hoja(chat, m): "hoja:\(chat):\(m.id)"
        case let .plano(url, _): "plano:\(url.path)"
        case let .modelo3d(url, _): "3d:\(url.path)"
        case let .puntos(url, _): "puntos:\(url.path)"
        case let .medio(url, _): "medio:\(url.path)"
        case let .vistaRapida(url): "ql:\(url.path)"
        }
    }
}

/// La navegacion de toda la app (una por proceso; cada ventana de Stage
/// Manager lleva la suya en `EstadoVentana` si hiciera falta).
@MainActor
public final class Navegacion: ObservableObject {
    public static let compartida: Navegacion = {
        let n = Navegacion()
        // `-PixPinSeccion <nombre>`: abre al arrancar esa pantalla.
        if let pedido = Seccion.deArranque(UserDefaults.standard.string(forKey: "PixPinSeccion")) {
            n.atender(pedido)
            // La bandeja temporal, encima de la lista (para su captura).
            if UserDefaults.standard.string(forKey: "PixPinSeccion")?.lowercased() == "bandeja" {
                Task { @MainActor in
                    try? await Task.sleep(nanoseconds: 1_500_000_000)
                    BandejaTemporal.compartida.abierta = true
                }
            }
        }
        // `-PixPinAbrir <fichero>`: lo abre con su visor (`AbrirAlArrancar.swift`).
        AbrirAlArrancar.preparar()
        ParaLaGuia.preparar()
        return n
    }()

    /// La seccion a la vista: `.proyectos` es la pantalla principal (la
    /// lista de chats o Funciones); las de Funciones se empujan encima (iPhone)
    /// o van a la columna de la derecha (iPad); Ajustes y Aparatos, en una
    /// hoja (iPhone) o a la derecha (iPad). `nil` vale lo mismo que
    /// `.proyectos`. Buscar y Asistente se reconducen (`Seccion.reconducida`).
    @Published public var seccion: Seccion? = .proyectos
    /// El chat abierto en Proyectos (su `id`).
    @Published public var chatAbierto: String?
    /// Saltar a un mensaje (desde Buscar, Timeline, Tareas...): el chat lo
    /// abre centrado en el y lo marca.
    @Published public var saltoAMensaje: (chat: String, mensaje: String)?
    /// El visor a pantalla completa (o nada).
    @Published public var visor: Visor? {
        didSet { ponerAlDiaLosAbiertos(antes: oldValue) }
    }
    /// **Los documentos abiertos**, el que se ve y los que se dejaron
    /// (`VisoresAbiertos.swift`); el ultimo, el mas reciente.
    @Published public private(set) var abiertos: [VisorAbierto] = []
    /// Se esta escondiendo el de antes, no cerrando.
    private var dejando = false
    /// Mas a la vez no caben en la memoria de un iPhone con planos grandes.
    static let topeDeAbiertos = 5
    /// El interruptor Chat · Funciones de la pantalla principal: Funciones
    /// puesta.
    @Published public var enFunciones = false
    /// La lupa de la pantalla principal abierta (el buscador con sus
    /// pestanas debajo de la cabecera).
    @Published public var buscando = false
    /// Sube cada vez que «Chats» de la barra de abajo pide la lista arriba
    /// del todo.
    @Published var subirArriba = 0
    /// Un chat que abrir en cuanto la lista este cargada (el arranque, el
    /// Asistente); lo atiende y lo baja la pantalla principal.
    @Published public var chatPedido: ChatPedido?

    public init() {}

    public func abrir(_ visor: Visor) { self.visor = visor }

    /// Abre `visor` en una ventana suya (Stage Manager), o aqui si iPadOS no
    /// deja varias ventanas (`Sistema/VentanasDeVisor.swift`).
    public func abrirEnOtraVentana(_ visor: Visor) { VentanasDeVisor.abrir(visor) }

    public func cerrarVisor() { visor = nil }

    /// Vuelve a la app **dejandolo abierto** (el que no puede quedarse, se
    /// cierra).
    public func esconderVisor() { pasar(a: nil) }

    /// Pasa a otro de los abiertos; el de ahora se queda abierto.
    public func cambiar(a id: String) {
        guard id != visor?.id, let otro = abiertos.first(where: { $0.id == id }) else { return }
        pasar(a: otro.visor)
    }

    /// Cierra los que no se ven.
    public func cerrarEscondidos() { abiertos.removeAll { $0.id != visor?.id } }

    /// Cierra uno de los que se dejaron abiertos.
    func cerrar(escondido id: String) { abiertos.removeAll { $0.id == id && $0.id != visor?.id } }

    private func pasar(a otro: Visor?) {
        guard let v = visor, v.puedeQuedar, let i = abiertos.firstIndex(where: { $0.id == v.id }) else { return visor = otro }
        abiertos[i].queda = true
        NotificationCenter.default.post(name: .pindeskVisorSeEsconde, object: v.id)
        dejando = true
        visor = otro
        dejando = false
    }

    private func ponerAlDiaLosAbiertos(antes: Visor?) {
        guard antes?.id != visor?.id else { return }
        // Cerrarlo lo quita; abrir otro encima, solo si no se habia dejado.
        if let antes, !dejando, visor == nil || abiertos.first(where: { $0.id == antes.id })?.queda != true {
            abiertos.removeAll { $0.id == antes.id }
        }
        guard let visor else { return }
        if let i = abiertos.firstIndex(where: { $0.id == visor.id }) {
            abiertos.append(abiertos.remove(at: i))
        } else {
            abiertos.append(VisorAbierto(visor: visor))
            if abiertos.count > Self.topeDeAbiertos { abiertos.removeFirst() }
        }
    }

    /// Pone lo pedido (el arranque o una seccion reconducida).
    public func atender(_ pedido: PedidoDeArranque) {
        seccion = pedido.seccion
        enFunciones = pedido.funciones
        buscando = pedido.buscando
        if pedido.chat != nil { chatPedido = pedido.chat }
    }

    /// Una funcion de la rejilla (Tareas, Galeria, Timeline, Lecciones):
    /// empujada encima de Funciones.
    public func abrirFuncion(_ s: Seccion) {
        enFunciones = true
        seccion = s
    }

    /// Abrir un chat (y, si se da, ir a un mensaje): pasa a Proyectos.
    public func irAlChat(_ chat: String, mensaje: String? = nil) {
        seccion = .proyectos
        chatAbierto = chat
        if let mensaje { saltoAMensaje = (chat, mensaje) }
    }

    /// Abre un fichero con su visor, segun su extension (como el doble clic
    /// de Windows): planos y 3D a Metal, documentos al lector, video y audio
    /// al reproductor, lo demas a Vista Rapida.
    public func abrirFichero(_ url: URL, titulo: String? = nil, chat: String? = nil, mensaje: MensajeChat? = nil,
                             sinReplanteo: Bool = false) {
        let nombre = titulo ?? url.lastPathComponent
        // Un escaneo escrito como texto (XYZ, PTS, TXT) tiene las columnas de
        // un levantamiento: antes, que el replanteo se atasca con tantos.
        if url.isFileURL, esNubeDePuntos(ruta: url.path) { return abrir(.modelo3d(url: url, titulo: nombre)) }
        // Unos puntos de replanteo (un `.csv` o `.txt` de Civil 3D, mirando
        // dentro), a su pantalla (Windows 0.24.4, Android 0.238). Una tabla
        // normal no pasa.
        if !sinReplanteo, url.isFileURL, esFicheroDePuntos(ruta: url.path, nombre: titulo),
           HacerPedidos.compartidos.almacenDeLaApp != nil {
            return abrir(.puntos(url: url, titulo: nombre))
        }
        // Un ZIP, como mini carpeta (Windows ac6e6d85, Android 0.236, Mac f5c2f63).
        if url.isFileURL, esZip(nombre: url.lastPathComponent), let nucleo = HacerPedidos.compartidos.almacenDeLaApp?.nucleo {
            return CarpetaZip.abrir(url, nucleo: nucleo)
        }
        // Un Office antiguo o alternativo (.doc, .rtf, .odt, .ppt, .odp, .ods,
        // .xlsb...), sin Office (Windows 0.25.25, el Mac e8ab7295): su copia
        // .docx/.pptx/.xlsx en los visores de siempre, con el nombre del
        // original y lo anotado en su nombre. Si el lector propio no puede,
        // se dice por que; si solo esta danado, Vista Rapida lo intenta.
        if url.isFileURL, let nucleo = HacerPedidos.compartidos.almacenDeLaApp?.nucleo,
           !nucleo.officeAntiguoDestino(ruta: url.path).isEmpty {
            let ruta = url.path
            Task {
                let r = await Task.detached(priority: .userInitiated) { nucleo.convertirOfficeAntiguo(ruta: ruta) }.value
                if !r.copia.isEmpty {
                    self.abrirFichero(URL(fileURLWithPath: r.copia), titulo: nombre, chat: chat, mensaje: mensaje)
                } else if r.aviso != "antiguo-danado" {
                    CuadrosIPad.avisar(Lengua.t(r.aviso))
                } else {
                    self.abrir(.vistaRapida(url: url))
                }
            }
            return
        }
        switch TipoDeFichero(url) {
        case .plano: abrir(.plano(url: url, titulo: nombre))
        case .modelo3d: abrir(.modelo3d(url: url, titulo: nombre))
        case .documento: abrir(.documento(url: url, titulo: nombre, chat: chat, mensaje: mensaje))
        case .medio: abrir(.medio(url: url, titulo: nombre))
        case .imagen:
            if let chat { abrir(.lienzo(chat: chat, mensaje: mensaje, foto: url)) } else { abrir(.vistaRapida(url: url)) }
        case .otro: abrir(.vistaRapida(url: url))
        }
    }
}

/// Que visor le toca a un fichero por su extension.
public enum TipoDeFichero: Equatable, Sendable {
    case plano, modelo3d, documento, medio, imagen, otro

    public init(_ url: URL) {
        // Un LandXML o unos puntos (.csv/.txt) son terreno: lo dice el nucleo
        // mirando lo que traen dentro.
        let e = url.pathExtension.lowercased()
        // Un `.tcl` de OpenSees o un `.str` de Robot, tambien mirando dentro
        // (Windows 0.24.5, Android 0.240).
        if ["xml", "csv", "txt", "tcl", "str"].contains(e), url.isFileURL, claseDeModelo(ruta: url.path) == .modelo3d {
            self = .modelo3d
            return
        }
        // El `.xml` de MS Project.
        if e == "xml", url.isFileURL, esDeObra(ruta: url.path) {
            self = .documento
            return
        }
        self.init(extension: url.pathExtension)
    }

    public init(extension e: String) {
        switch e.lowercased() {
        case "dwg", "dxf", "dwf", "dgn": self = .plano
        case "ifc", "ifczip", "rvt", "rfa", "landxml", "las", "laz", "e57", "ply", "obj", "stl", "usdz", "gltf", "glb",
             "pcd", "xyz", "xyzrgb", "xyzn", "asc", "pts", "ptx", "splat", "spz", "3mf", "off": self = .modelo3d
        // Los modelos de calculo de estructuras (SAP2000, ETABS, SAFE,
        // CSiBridge, STAAD.Pro y Robot; Windows 0.24.5, Android 0.240).
        case "s2k", "$2k", "e2k", "$et", "f2k", "b2k", "$br", "std", "sdb", "edb", "fdb", "bdb", "rtd": self = .modelo3d
        case "pdf", "docx", "doc", "pptx", "ppt", "epub", "html", "htm", "md", "markdown", "txt",
             "xlsx", "xls", "csv", "tsv", "odt", "ods", "odp", "rtf": self = .documento
        // Los cronogramas (Project y Primavera) y los presupuestos: iban a
        // Vista Rapida, que no los conoce.
        case "mpp", "mpt", "mpx", "xer", "bc3": self = .documento
        case "mp4", "mov", "m4v", "mp3", "m4a", "wav", "aac", "ogg", "opus", "webm", "3gp": self = .medio
        case "png", "jpg", "jpeg", "heic", "heif", "gif", "webp", "bmp", "tif", "tiff": self = .imagen
        default: self = .otro
        }
    }
}
