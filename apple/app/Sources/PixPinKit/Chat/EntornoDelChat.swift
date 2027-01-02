// **Un chat y todo lo suyo** (el usuario, 1-ene-2027: «la idea es que estas
// cuatro funciones que aparecen abajo estén completamente relacionadas con ese
// chat»). En las apariencias nuevas, debajo del chat hay cuatro iconos:
//
// - **Chat**: la conversacion, como siempre.
// - **IA**: la misma IA de la app trabajando en este chat. Escribirle aqui es
//   lo mismo que escribir `@asistente` en el: se guarda en el chat y conoce lo
//   que hay (notas, titulos, descripciones, tareas: `ficha_del_chat.rs`). Lo
//   hablado con ella se ve aqui y no en la conversacion.
// - **Tareas**: las de este chat, y lo que se apunta se queda en el.
// - **Funciones**: lo que reune varias cosas dentro: sus cuadernos y sus
//   grabaciones, para abrirlos o empezar otro. (Adjuntar es el «+» de la caja.)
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
    /// El lado de la IA nace la primera vez que se va a el y se queda: lo
    /// escrito y donde se leia no se pierden, ni aqui ni en el chat.
    @State private var conLaIa = false
    @State private var irEnLaIa: String?

    private var ficha: FichaChat? { almacen.chats.first { $0.id == chat } }
    private var delAsistente: Bool { ficha?.esAsistente == true }
    private var hayIa: Bool { !delAsistente && Disponible.ve(Disponible.asistente) }

    private func irALaIa(_ mensaje: String?) {
        irEnLaIa = mensaje
        lado = .ia
    }

    var body: some View {
        if apariencia.nueva {
            ZStack {
                VistaChat(almacen: almacen, chat: chat, alVolver: alVolver, conIa: false,
                          aLaIa: hayIa ? irALaIa : nil, aTareas: { lado = .tareas })
                    .modifier(LadoALaVista(si: lado == .chat))
                if conLaIa || lado == .ia {
                    VistaChat(almacen: almacen, chat: chat, alVolver: alVolver, conIa: true, activo: lado == .ia, irEnLaIa: $irEnLaIa,
                              aTareas: { lado = .tareas })
                        .modifier(LadoALaVista(si: lado == .ia))
                }
                if lado == .tareas {
                    VistaTareas(almacen: almacen, soloChat: chat)
                        .environment(\.volverDeLaPila, { lado = .chat })
                        .transition(.opacity)
                } else if lado == .funciones {
                    FuncionesDelChat(almacen: almacen, chat: chat, nombre: ficha?.nombre ?? "")
                        .environment(\.volverDeLaPila, { lado = .chat })
                        .transition(.opacity)
                }
            }
            .onChange(of: lado) { _, l in if l == .ia { conLaIa = true } }
            .animation(.easeOut(duration: 0.18), value: lado)
            .modifier(ConIconosAbajo(iconos: delAsistente ? IconosDeLaApp.todos(.asistente, almacen: almacen) : iconos,
                                     conFondo: lado == .funciones))
            .onAppear(perform: paraLasCapturas)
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

    /// Las capturas (`-PixPinLado ia`, `-PixPinCharla barra` o `plegada`).
    private func paraLasCapturas() {
        if let c = UserDefaults.standard.string(forKey: "PixPinCharla") {
            AgenteGlobal.compartido.conversar(deMuestra: true, plegada: c == "plegada")
            if c == "escribir" { ConversacionEnVivo.compartida.escribirEnVezDeHablar() }
        }
        guard let l = UserDefaults.standard.string(forKey: "PixPinLado").flatMap(LadoDelChat.init) else { return }
        lado = l
        // Un cuaderno, para ver la lista.
        if l == .funciones, almacen.nucleo.cuadernosDelChat(chat: chat).isEmpty {
            Task {
                guard let c = await AccionesCarpeta.crear(en: chat, con: nil, almacen: almacen) else { return }
                _ = await almacen.cambiar(mensaje: c.id, en: chat, .nombre(nombre: "Estructuras"))
            }
        }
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
    @ObservedObject private var charla = CharlaALaVista.compartida

    func body(content: Content) -> some View {
        content
            .safeAreaInset(edge: .bottom, spacing: 0) {
                if !escribiendo, !charla.si {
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

/// **Lo que reune varias cosas dentro**, de este chat: sus cuadernos (con sus
/// PDF, notas, fotos...) y sus grabaciones, con su boton de empezar otro.
struct FuncionesDelChat: View {
    @ObservedObject var almacen: Almacen
    let chat: String
    let nombre: String
    @ObservedObject private var apariencia = AparienciaDeLaApp.compartida
    @State private var todos: [CuadernoDeLaApp] = []
    @State private var leido = false

    private func leer() async {
        let (nucleo, chat) = (almacen.nucleo, self.chat)
        todos = await Task.detached(priority: .userInitiated) { nucleo.cuadernosDelChat(chat: chat) }.value
        leido = true
    }

    private func nuevoCuaderno() {
        guard Compra.deja(.cosa) else { return }
        let (almacen, chat) = (self.almacen, self.chat)
        CuadrosIPad.pedirTexto("Nuevo cuaderno", pista: "Nombre", boton: "Crear") { nombre in
            guard let nombre else { return }
            _ = Task<Void, Never> {
                guard let c = await AccionesCarpeta.crear(en: chat, con: nil, almacen: almacen) else { return }
                _ = await almacen.cambiar(mensaje: c.id, en: chat, .nombre(nombre: nombre))
                await leer()
                VistaCarpeta.abrir(chat: chat, carpeta: c.id, almacen: almacen)
            }
        }
    }

    private func grabar() {
        Disponible.siSePuede(Disponible.grabar) { GrabarClase.abrir(chat: chat, almacen: almacen) }
    }

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 26) {
                grupo("Cuadernos", nuevo: "Nuevo cuaderno", todos.filter { !$0.grabacion },
                      vacio: "Un cuaderno junta varios PDF, notas, fotos y lo que quieras en un solo sitio.", nuevoCuaderno)
                if Disponible.ve(Disponible.grabar) {
                    grupo("Grabaciones", nuevo: "Grabar", todos.filter(\.grabacion),
                          vacio: "Las clases y reuniones que grabes en este chat, con su texto y sus capturas.", grabar)
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
            .frame(maxWidth: 620)
            .frame(maxWidth: .infinity)
        }
        .refreshable { await leer() }
        .safeAreaInset(edge: .top, spacing: 0) {
            Cabecera("Funciones", subtitulo: nombre) {}
                .background { FundidoDelBorde(borde: .top, papel: Paleta.v2.fondo, asoma: 24) }
                .environment(\.cabeceraFlotante, true)
        }
        .ventanaConCabecera()
        .background(Paleta.v2.fondo.ignoresSafeArea())
        // Lo creado, renombrado o borrado (tambien desde un cuaderno abierto).
        .task(id: almacen.mensajes[chat]) { await leer() }
    }

    private func grupo(_ titulo: String, nuevo: String, _ suyos: [CuadernoDeLaApp], vacio: String,
                       _ crear: @escaping () -> Void) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .center, spacing: 8) {
                Text(titulo).font(.system(size: 19, weight: .semibold)).foregroundStyle(Paleta.v2.texto)
                if !suyos.isEmpty { Text("\(suyos.count)").font(.subheadline.monospacedDigit()).foregroundStyle(Paleta.v2.gris) }
                Spacer(minLength: 8)
                Button(action: crear) {
                    Label(nuevo, systemImage: nuevo == "Grabar" ? "mic" : "plus")
                        .font(.system(size: 14.5, weight: .medium))
                        .foregroundStyle(Paleta.v2.texto)
                        .padding(.horizontal, 13).frame(height: 36)
                        .background(Paleta.v2.caja, in: Capsule())
                        .contentShape(Capsule())
                }
                .buttonStyle(.plain)
                .hoverEffect(.highlight)
            }
            .padding(.horizontal, 4)
            if suyos.isEmpty {
                if leido {
                    Text(vacio).font(.subheadline).foregroundStyle(Paleta.v2.gris)
                        .padding(.horizontal, 4).padding(.vertical, 6)
                }
            } else {
                GrupoDeFilas(titulo: "", enTarjeta: !apariencia.sencilla) {
                    ForEach(suyos, id: \.id) { c in
                        FilaDeCuaderno(c: c, conRaya: c.id != suyos.last?.id) {
                            VistaCarpeta.abrir(chat: chat, carpeta: c.id, almacen: almacen)
                        }
                    }
                }
            }
        }
    }
}

/// Un cuaderno o una grabacion: su sello, cuanto lleva y de que.
private struct FilaDeCuaderno: View {
    let c: CuadernoDeLaApp
    let conRaya: Bool
    let abrir: () -> Void

    var body: some View {
        Button(action: abrir) {
            HStack(spacing: 13) {
                Image(systemName: c.grabacion ? "mic.fill" : "book.closed.fill")
                    .font(.system(size: 15))
                    .foregroundStyle(.white)
                    .frame(width: 36, height: 36)
                    .background(Color(hex: c.grabacion ? 0xE5484D : 0x7A5900), in: RoundedRectangle(cornerRadius: 9, style: .continuous))
                VStack(alignment: .leading, spacing: 2) {
                    Text(c.nombre).font(.system(size: 16.5)).foregroundStyle(Paleta.v2.texto).lineLimit(1)
                    Text(c.piezas == 0 ? "Vacío" : c.piezas == 1 ? "1 elemento" : "\(c.piezas) elementos")
                        .font(.footnote).foregroundStyle(Paleta.v2.gris)
                }
                Spacer(minLength: 6)
                HStack(spacing: 3) {
                    ForEach(Array(c.logos.filter { !$0.isEmpty }.prefix(3).enumerated()), id: \.offset) { _, n in
                        CuadroExtensionChat(ext: (n as NSString).pathExtension, lado: 20)
                    }
                }
                Image(systemName: "chevron.right").font(.system(size: 12, weight: .semibold)).foregroundStyle(Paleta.v2.gris.opacity(0.7))
            }
            .frame(minHeight: 60)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .hoverEffect(.highlight)
        .overlay(alignment: .bottom) { if conRaya { Paleta.v2.linea.frame(height: 0.7).padding(.leading, 49) } }
    }
}

/// Los lados del chat que siguen vivos sin verse.
private struct LadoALaVista: ViewModifier {
    let si: Bool

    func body(content: Content) -> some View {
        content
            .opacity(si ? 1 : 0)
            .allowsHitTesting(si)
            .disabled(!si)
            .accessibilityHidden(!si)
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
