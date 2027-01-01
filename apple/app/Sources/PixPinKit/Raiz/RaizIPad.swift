// La ventana del iPad, **con la misma idea que el movil** (Android,
// `ListaDeChats.kt`): dos columnas. A la izquierda la pantalla principal
// (`VistaProyectos`: el interruptor Chat · Funciones, la lupa, Ajustes y
// Sincronizar arriba, la lista o Funciones, el «+» abajo en el centro) y a
// la derecha lo abierto: el chat, la funcion elegida (Tareas, Galeria,
// Timeline, Lecciones), Ajustes o Aparatos. Sin barra lateral de
// secciones. Encima de todo, el visor a pantalla completa y la capa de
// pines flotantes.
//
// En ancho compacto (Slide Over, Split View estrecha, el iPhone), una sola
// columna con la pila (`RaizIPhone`).

import PixPinCore
import SwiftUI

public struct RaizIPad: View {
    @ObservedObject var entorno: EntornoApp
    @ObservedObject private var nav = Navegacion.compartida
    @ObservedObject private var bandeja = BandejaTemporal.compartida
    /// Las dos columnas siempre a la vista (como Telegram en el iPad).
    @State private var columnas: NavigationSplitViewVisibility = .all
    @Environment(\.horizontalSizeClass) private var clase

    public init(entorno: EntornoApp) {
        self.entorno = entorno
    }

    public var body: some View {
        ConAlmacen(entorno.almacen, error: entorno.error) { almacen in
            Group {
                if clase == .compact {
                    RaizIPhone(almacen: almacen, sincro: entorno.sincro)
                } else {
                    dosColumnas(almacen)
                }
            }
            // Con un visor delante, lo de debajo no atiende (sus atajos de
            // teclado son los mismos).
            .disabled(nav.visor != nil)
            .accessibilityHidden(nav.visor != nil)
            .overlay { BotonDeAbiertos() }
            .overlay {
                CapaDeVisores(abiertos: nav.abiertos, aLaVista: nav.visor?.id, almacen: almacen, entorno: entorno, nav: nav)
                    .ignoresSafeArea()
                    .allowsHitTesting(nav.visor != nil)
            }
            .overlay { CapaPines(almacen: almacen) }
            .statusBarHidden(nav.visor != nil)
            .persistentSystemOverlays(nav.visor != nil ? .hidden : .automatic)
            .background {
                // ⌃⌥B: la bandeja temporal (Windows 0.25.21, Mac 7a8fe903).
                Button("") { BandejaTemporal.alternar() }
                    .keyboardShortcut("b", modifiers: [.control, .option])
                    .opacity(0)
                    .accessibilityHidden(true)
            }
            .sheet(isPresented: $bandeja.abierta) {
                VistaBandejaTemporal(bandeja: bandeja)
            }
        }
        .environmentObject(entorno)
        .environmentObject(nav)
        .onOpenURL { url in AbrirDesdeFuera.abrir(url, entorno: entorno) }
        // Lo de delante, para el modo Estudio del asistente (Mac 29ff05f0).
        .onChange(of: nav.visor?.id, initial: true) { _, _ in VigiaDeVentanas.contar(nav.visor) }
    }

    /// El iPad: la pantalla principal a la izquierda y lo abierto a la derecha.
    private func dosColumnas(_ almacen: Almacen) -> some View {
        NavigationSplitView(columnVisibility: $columnas) {
            VistaProyectos(almacen: almacen, sincro: entorno.sincro, alLado: true)
                .toolbar(.hidden, for: .navigationBar)
                .toolbar(removing: .sidebarToggle)
                .navigationSplitViewColumnWidth(min: 330, ideal: 370, max: 440)
                .background {
                    // ⌘⇧1: capturar, como en la barra lateral de antes.
                    Button("") { CapturadorIPad.compartido.capturar(.app) }
                        .keyboardShortcut("1", modifiers: [.command, .shift])
                        .opacity(0)
                        .accessibilityHidden(true)
                    // ⌃⌥G: buscar en las capturas (Windows 0.25.9, Mac 130eea2).
                    Button("") { VistaGaleria.buscarCapturas() }
                        .keyboardShortcut("g", modifiers: [.control, .option])
                        .opacity(0)
                        .accessibilityHidden(true)
                }
        } detail: {
            ColumnaDerecha(almacen: almacen, sincro: entorno.sincro)
        }
        .navigationSplitViewStyle(.balanced)
        // Las dos columnas, siempre (sin el boton de esconder la lista).
        .onChange(of: columnas) { _, c in if c != .all { columnas = .all } }
    }
}

/// **La columna de la derecha del iPad**: la seccion abierta (las de
/// Funciones, Ajustes, Aparatos) o, en la pantalla principal, el chat sobre
/// su papel.
struct ColumnaDerecha: View {
    @ObservedObject var almacen: Almacen
    let sincro: Sincronizador?
    @ObservedObject private var nav = Navegacion.compartida

    var body: some View {
        let s = nav.seccion ?? .proyectos
        if s.seEmpuja {
            // Con su propia cabecera: sin la barra del sistema (ni el titulo
            // repetido) y con su «‹» en la cabecera, de vuelta al chat.
            ContenidoSeccion(seccion: s, almacen: almacen, sincro: sincro)
                .environment(\.volverDeLaPila, { nav.seccion = .proyectos })
                .toolbar(.hidden, for: .navigationBar)
                .id(s)
        } else if s.tienePilaPropia {
            ContenidoSeccion(seccion: s, almacen: almacen, sincro: sincro)
                .id(s)
        } else {
            ZStack {
                PapelChat().ignoresSafeArea()
                if let chat = nav.chatAbierto, almacen.chats.isEmpty || almacen.chats.contains(where: { $0.id == chat }) {
                    EntornoDelChat(almacen: almacen, chat: chat)
                        .id(chat)
                } else {
                    PildoraDelPapel(texto: "Elige un chat")
                }
            }
            .toolbar(.hidden, for: .navigationBar)
        }
    }
}

/// Lo que se ve de cada seccion (el mismo en la columna de la derecha del
/// iPad y empujado o en su hoja en el iPhone). Buscar y Asistente ya no
/// tienen sitio en la navegacion (la lupa y un chat de la lista), pero sus
/// vistas siguen aqui por si se piden.
struct ContenidoSeccion: View {
    let seccion: Seccion
    let almacen: Almacen
    let sincro: Sincronizador?

    var body: some View {
        switch seccion {
        case .proyectos: VistaProyectos(almacen: almacen, sincro: sincro)
        case .galeria: VistaGaleria(almacen: almacen)
        case .timeline: VistaTimeline(almacen: almacen)
        case .tareas: VistaTareas(almacen: almacen)
        case .lecciones: VistaLeccionesIPad(almacen: almacen)
        case .mesa: VistaMesaIPad(almacen: almacen)
        case .buscar: VistaBuscar(almacen: almacen)
        case .asistente: VistaAsistenteIPad(almacen: almacen)
        case .aparatos: VistaSincroIPad(almacen: almacen, sincro: sincro)
        case .ajustes: VistaAjustesIPad(almacen: almacen, sincro: sincro)
        }
    }
}

/// El visor a pantalla completa que toca a cada `Visor`.
public struct VistaDelVisor: View {
    let visor: Visor
    let almacen: Almacen
    /// «En línea / Sin conexión» si es de un chat que va por la nube
    /// (`Sincro/NubeIPad.swift`, Mac a677632).
    @StateObject private var enLinea: EnLineaDelVisor
    @ObservedObject private var noche = ModoNoche.compartido

    /// **El tono del visor entero** (el reloj, el riel, los menus): de noche,
    /// oscuro en todos; el lienzo lleva el de su papel y un video, siempre
    /// oscuro.
    static func tono(_ visor: Visor, noche: Bool) -> ColorScheme? {
        switch visor {
        case .lienzo: nil
        case .medio: .dark
        default: noche ? .dark : nil
        }
    }

    /// En la capa de la app lo pone ella (`ContenedorDeVisores`).
    private let conTono: Bool

    public init(visor: Visor, almacen: Almacen, conTono: Bool = true) {
        self.visor = visor
        self.conTono = conTono
        self.almacen = almacen
        _enLinea = StateObject(wrappedValue: EnLineaDelVisor.de(visor, nucleo: almacen.nucleo))
    }

    public var body: some View {
        contenido.conLaNube(enLinea)
            .conCierreAbajo()
            .preferredColorScheme(conTono ? Self.tono(visor, noche: noche.activo) : nil)
            .statusBarHidden()
    }

    @ViewBuilder private var contenido: some View {
        switch visor {
        case let .lienzo(chat, mensaje, foto):
            EditorLienzoIPad(almacen: almacen, chat: chat, mensaje: mensaje, foto: foto)
        case let .documento(url, titulo, chat, mensaje):
            VisorDocumentoIPad(url: url, titulo: titulo, almacen: almacen, chat: chat, mensaje: mensaje)
        case let .nota(chat, mensaje):
            // El editor de Windows (con las marcas de texto y los
            // comentarios); el nativo, si no se puede o se pide el anterior.
            NotaDelChatIPad(almacen: almacen, chat: chat, mensaje: mensaje)
        case let .hoja(chat, mensaje):
            HojaCalculoIPad(almacen: almacen, chat: chat, mensaje: mensaje)
        case let .plano(url, titulo):
            VisorPlanoIPad(url: url, titulo: titulo, nucleo: almacen.nucleo)
        case let .modelo3d(url, titulo):
            if esNubeDePuntos(ruta: url.path) {
                VisorNubeIPad(url: url, titulo: titulo, nucleo: almacen.nucleo)
            } else {
                Visor3DIPad(url: url, titulo: titulo, nucleo: almacen.nucleo)
            }
        case let .puntos(url, titulo):
            VisorDePuntos(url: url, titulo: titulo, nucleo: almacen.nucleo)
        case let .medio(url, titulo):
            VisorMedio(url: url, titulo: titulo)
        case let .vistaRapida(url):
            VistaRapida(url: url)
        }
    }
}
