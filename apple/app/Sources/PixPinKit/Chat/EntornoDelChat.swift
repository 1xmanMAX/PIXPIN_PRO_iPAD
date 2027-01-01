// **Un chat y todo lo suyo** (el usuario, 1-ene-2027: «la idea es que estas
// cuatro funciones que aparecen abajo estén completamente relacionadas con ese
// chat»). En las apariencias nuevas, debajo del chat hay cuatro iconos:
//
// - **Chat**: la conversacion, como siempre.
// - **IA**: la misma IA de la app trabajando en este chat. Escribirle aqui es
//   lo mismo que escribir `@asistente` en el: se guarda en el chat y conoce lo
//   que hay (notas, titulos, descripciones, tareas: `ficha_del_chat.rs`). Solo
//   se ve lo hablado con ella.
// - **Tareas**: las de este chat, y lo que se apunta se queda en el.
// - **Funciones**: lo que se hace o se anade aqui.
//
// El chat «Asistente» ya es la IA: alli los iconos son los de la app.

import PixPinCore
import SwiftUI

enum LadoDelChat: String { case chat, ia, tareas, funciones }

struct EntornoDelChat: View {
    @ObservedObject var almacen: Almacen
    let chat: String
    var alVolver: (() -> Void)?
    @ObservedObject private var apariencia = AparienciaDeLaApp.compartida
    @ObservedObject private var disponible = Disponible.compartido
    @State private var lado = LadoDelChat.chat
    /// Lo pedido en Funciones, que lo hace el chat.
    @State private var pedida: AccionAdjuntar?
    @State private var info = false

    private var ficha: FichaChat? { almacen.chats.first { $0.id == chat } }
    private var delAsistente: Bool { ficha?.esAsistente == true }

    var body: some View {
        if apariencia.nueva {
            ZStack {
                let enElChat = lado == .chat || lado == .ia
                // Sigue vivo debajo: lo escrito y donde se leia no se pierden.
                VistaChat(almacen: almacen, chat: chat, alVolver: alVolver, conIa: lado == .ia, pedida: $pedida)
                    .opacity(enElChat ? 1 : 0)
                    .allowsHitTesting(enElChat)
                    .accessibilityHidden(!enElChat)
                if lado == .tareas {
                    VistaTareas(almacen: almacen, soloChat: chat)
                        .environment(\.volverDeLaPila, { lado = .chat })
                        .transition(.opacity)
                } else if lado == .funciones {
                    FuncionesDelChat(almacen: almacen, chat: chat, nombre: ficha?.nombre ?? "", adjuntar: { a in
                        lado = .chat
                        // Una vuelta despues: los selectores los abre el chat, ya delante.
                        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) { pedida = a }
                    }, informacion: { info = true })
                    .environment(\.volverDeLaPila, { lado = .chat })
                    .transition(.opacity)
                }
            }
            .animation(.easeOut(duration: 0.18), value: lado)
            .modifier(ConIconosAbajo(iconos: delAsistente ? IconosDeLaApp.todos(.asistente, almacen: almacen) : iconos,
                                     conFondo: lado == .funciones))
            .onAppear(perform: paraLasCapturas)
            .sheet(isPresented: $info) { VistaInfoChat(almacen: almacen, chat: chat, titulo: ficha?.nombre ?? "") }
        } else {
            VistaChat(almacen: almacen, chat: chat, alVolver: alVolver)
        }
    }

    private var iconos: [IconoDeAbajo] {
        let _ = disponible.version
        var v = [icono(.chat, "bubble.left", "Chat")]
        if Disponible.ve(Disponible.asistente) { v.append(icono(.ia, "sparkles", "IA de este chat")) }
        if Disponible.ve(Disponible.tareas) { v.append(icono(.tareas, "checklist", "Tareas de este chat")) }
        v.append(icono(.funciones, "square.grid.2x2", "Funciones en este chat"))
        return v
    }

    private func icono(_ l: LadoDelChat, _ simbolo: String, _ nombre: String) -> IconoDeAbajo {
        IconoDeAbajo(id: l.rawValue, icono: simbolo, nombre: nombre, puesto: lado == l) { lado = l }
    }

    /// Las capturas (`-PixPinLado ia`, `-PixPinCharla YES`).
    private func paraLasCapturas() {
        if UserDefaults.standard.bool(forKey: "PixPinCharla") { AgenteGlobal.compartido.conversar(deMuestra: true) }
        guard let l = UserDefaults.standard.string(forKey: "PixPinLado").flatMap(LadoDelChat.init) else { return }
        lado = l
        // Una llamada y un aviso, para ver sus colores.
        guard l == .tareas, let suyas = try? almacen.nucleo.tareas(desfaseMs: desfaseLocalMs()), !suyas.contains(where: { $0.chat == chat }) else { return }
        Task {
            let m = ModeloTareas(nucleo: almacen.nucleo, soloChat: chat)
            for (t, h, f) in [("Llamar a Ramos por el acero", 3.0, ComoAvisa.llamada), ("Revisar el encofrado", 5.0, .notificacion)] {
                await m.apuntar(t, imagenes: [], asignatura: "", en: nil, aviso: AvisoElegido(cuando: Date().addingTimeInterval(h * 3600), forma: f))
            }
            await m.apuntar("Medir el eje B")
            NotificationCenter.default.post(name: .pixpinTareasCambiadas, object: chat)
        }
    }
}

// MARK: - Los iconos de abajo

/// Los de la app: los chats, el asistente, las tareas de todos y Funciones.
@MainActor
enum IconosDeLaApp {
    enum Cual: String { case chats, asistente, tareas, funciones }

    static func todos(_ puesto: Cual, almacen: Almacen) -> [IconoDeAbajo] {
        let nav = Navegacion.compartida
        var v: [IconoDeAbajo] = []
        func pon(_ c: Cual, _ simbolo: String, _ nombre: String, _ hacer: @escaping () -> Void) {
            v.append(IconoDeAbajo(id: c.rawValue, icono: simbolo, nombre: nombre, puesto: c == puesto, hacer: hacer))
        }
        if Disponible.ve(Disponible.chats) {
            pon(.chats, "bubble.left.and.bubble.right", Lengua.t("barra-chats")) {
                if puesto == .chats { nav.subirArriba += 1 }
                nav.enFunciones = false
                nav.seccion = .proyectos
                // En el iPhone el chat tapa la lista; en el iPad se ve al lado.
                if puesto == .asistente, UIDevice.current.userInterfaceIdiom == .phone { nav.chatAbierto = nil }
            }
        }
        if Disponible.ve(Disponible.asistente) {
            pon(.asistente, "sparkles", "Asistente") {
                guard Disponible.puede(Disponible.asistente) else { return Disponible.ofrecerPro(Disponible.asistente) }
                nav.seccion = .proyectos
                nav.chatPedido = .asistente
            }
        }
        if Disponible.ve(Disponible.tareas) {
            pon(.tareas, "checklist", "Tareas") {
                guard Disponible.puede(Disponible.tareas) else { return Disponible.ofrecerPro(Disponible.tareas) }
                let antes = nav.enFunciones
                nav.abrirFuncion(.tareas)
                nav.enFunciones = antes
            }
        }
        pon(.funciones, "square.grid.2x2", "Funciones") {
            nav.seccion = .proyectos
            if UIDevice.current.userInterfaceIdiom == .phone { nav.chatAbierto = nil }
            nav.enFunciones = true
        }
        return v
    }
}

/// Los iconos debajo de lo que sea; con el teclado fuera, su sitio es del
/// teclado.
struct ConIconosAbajo: ViewModifier {
    let iconos: [IconoDeAbajo]
    /// Lo de debajo no trae su propio degradado.
    var conFondo = false
    @State private var escribiendo = false

    func body(content: Content) -> some View {
        content
            .safeAreaInset(edge: .bottom, spacing: 0) {
                if !escribiendo {
                    CuatroIconos(iconos: iconos)
                        .padding(.top, 2)
                        .padding(.bottom, 4)
                        .frame(maxWidth: .infinity)
                        .background { if conFondo { FundidoDelBorde(borde: .bottom, papel: Paleta.v2.fondo, asoma: 28) } }
                        .transition(.opacity)
                }
            }
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in
                withAnimation(.easeOut(duration: 0.2)) { escribiendo = true }
            }
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in
                withAnimation(.easeOut(duration: 0.2)) { escribiendo = false }
            }
    }
}

// MARK: - La IA de este chat

/// Sin nada hablado aun, que se le puede pedir.
struct EmpezarConLaIa: View {
    let delAsistente: Bool
    let pedir: (String) -> Void

    private var preguntas: [(String, String)] {
        delAsistente
            ? [("checklist", "¿Qué tengo para hoy?"), ("bell", "¿Qué recordatorios hay puestos?"),
               ("text.magnifyingglass", "Busca en todos mis chats lo último que apunté"), ("lightbulb", "¿Qué puedes hacer?")]
            : [("text.alignleft", "Resume este chat"), ("checklist", "¿Qué queda pendiente aquí?"),
               ("doc.text", "¿De qué tratan los archivos de este chat?"), ("lightbulb", "¿Qué me falta por hacer?")]
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Image(systemName: "sparkles").font(.system(size: 30)).foregroundStyle(Paleta.proyectos.contador).padding(.bottom, 12)
            Text("¿En qué te ayudo?").font(.system(size: 27, weight: .semibold)).foregroundStyle(Paleta.proyectos.texto)
            Text(delAsistente ? "Conozco tus chats, tus tareas y tus archivos." : "Trabajo en este chat: conozco sus notas, sus archivos y sus tareas.")
                .font(.subheadline).foregroundStyle(Paleta.proyectos.apagado)
                .padding(.top, 4).padding(.bottom, 18)
            ForEach(preguntas, id: \.1) { icono, texto in
                Button { pedir(texto) } label: {
                    HStack(spacing: 14) {
                        Image(systemName: icono).foregroundStyle(Paleta.proyectos.apagado).frame(width: 24)
                        Text(texto).foregroundStyle(Paleta.proyectos.texto).multilineTextAlignment(.leading)
                        Spacer(minLength: 0)
                    }
                    .frame(minHeight: 50)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .overlay(alignment: .bottom) { Paleta.proyectos.separador.frame(height: 0.7) }
            }
        }
        .padding(.horizontal, 24)
        .frame(maxWidth: 480)
    }
}

// MARK: - Las funciones de este chat

struct FuncionesDelChat: View {
    let almacen: Almacen
    let chat: String
    let nombre: String
    let adjuntar: (AccionAdjuntar) -> Void
    let informacion: () -> Void
    @ObservedObject private var apariencia = AparienciaDeLaApp.compartida

    private struct Fila: Identifiable {
        let id: String
        let icono: String
        /// La del catalogo: oculta, no sale.
        let catalogo: String
        let hacer: () -> Void
    }

    private func funcion(_ f: FuncionDeLaLista, _ titulo: String, _ icono: String) -> Fila {
        Fila(id: titulo, icono: icono, catalogo: EntradaDeFunciones.delCatalogo(f)) {
            HacerFuncion.hacer(f, almacen: almacen, abierto: chat)
        }
    }

    private func accion(_ a: AccionAdjuntar, _ titulo: String, _ icono: String) -> Fila {
        Fila(id: titulo, icono: icono, catalogo: HojaAdjuntarChat.delCatalogo(a)) { adjuntar(a) }
    }

    private var grupos: [(titulo: String, filas: [Fila])] {
        [
            ("Crear en este chat", [
                funcion(.grabar, "Grabar reunión", "record.circle"),
                funcion(.lienzo, "Nuevo lienzo", "scribble.variable"),
                funcion(.cuadernoDelLienzo, "Cuaderno de hojas", "book"),
                accion(.nota, "Nota", "note.text"),
                accion(.tareas, "Lista de tareas", "checklist"),
                accion(.tabla, "Tabla", "tablecells"),
                accion(.carpeta, "Carpeta de páginas", "folder"),
                accion(.levantamiento, Lengua.t("adjuntar-levantamiento"), "scope"),
            ]),
            ("Añadir a este chat", [
                accion(.foto, "Foto o vídeo", "photo"),
                accion(.camara, "Cámara", "camera"),
                accion(.escanear, "Escanear", "doc.viewfinder"),
                accion(.archivo, "Archivo", "doc"),
                accion(.figura, "Figura", "square.on.circle"),
            ]),
            ("Ver", [
                Fila(id: "Fotos, archivos y enlaces del chat", icono: "info.circle", catalogo: Disponible.chats, hacer: informacion),
            ]),
        ]
        .map { g in (g.0, g.1.filter { Disponible.ve($0.catalogo) }) }
        .filter { !$0.1.isEmpty }
    }

    var body: some View {
        VStack(spacing: 0) {
            Cabecera("Funciones", subtitulo: nombre) {}
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 20) {
                    ForEach(grupos, id: \.titulo) { g in
                        GrupoDeFilas(titulo: g.titulo, enTarjeta: !apariencia.sencilla) {
                            ForEach(g.filas) { f in
                                FilaDeFuncion(titulo: f.id, icono: f.icono, conRaya: f.id != g.filas.last?.id && !apariencia.sencilla) {
                                    Disponible.siSePuede(f.catalogo) { f.hacer() }
                                }
                            }
                        }
                    }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
                .frame(maxWidth: 620)
                .frame(maxWidth: .infinity)
            }
        }
        .ventanaConCabecera()
        .background(Paleta.v2.fondo.ignoresSafeArea())
    }
}

/// Un grupo de filas: en su tarjeta, o suelto.
struct GrupoDeFilas<Filas: View>: View {
    let titulo: String
    let enTarjeta: Bool
    @ViewBuilder let filas: () -> Filas

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if !titulo.isEmpty {
                Text(titulo).font(.subheadline.weight(.semibold)).foregroundStyle(Paleta.v2.gris).padding(.horizontal, 4)
            }
            VStack(spacing: 0) { filas() }
                .padding(.horizontal, enTarjeta ? 14 : 4)
                .background(enTarjeta ? Paleta.v2.tarjeta : .clear, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
        }
    }
}

struct FilaDeFuncion: View {
    let titulo: String
    let icono: String
    var conRaya = false
    let hacer: () -> Void

    var body: some View {
        Button(action: hacer) {
            HStack(spacing: 15) {
                Image(systemName: icono).font(.system(size: 18)).foregroundStyle(Paleta.v2.gris).frame(width: 26)
                Text(titulo).font(.system(size: 16.5)).foregroundStyle(Paleta.v2.texto)
                Spacer(minLength: 0)
            }
            .frame(minHeight: 50)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .hoverEffect(.highlight)
        .overlay(alignment: .bottom) { if conRaya { Paleta.v2.linea.frame(height: 0.7).padding(.leading, 41) } }
    }
}
