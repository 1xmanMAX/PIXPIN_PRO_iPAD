// **La barra inferior de la lista de chats** (Android `BarraInferior.kt`,
// Windows df6c7cf2 y bf7910b6; «parecerse mas a Telegram reciente»): una
// pastilla de cristal que flota sobre la lista con **Chats**, **dos huecos**
// que elige el usuario (de fabrica, Asistente y Tareas), **Sincronizar** y
// **Ajustes** (con la cuenta dentro).
//
// - Un hueco hace lo mismo que su mosaico de Funciones. Manteniendo pulsado,
//   o en «⋯» > «Personalizar la barra», se cambia; se guarda en este aparato.
// - Chats, estando ya en la lista, sube arriba del todo.
// - Bajando por la lista se esconde y al subir vuelve, como en Telegram.
// - Lo que esta aqui no se repite arriba (Sincronizar, Ajustes, la cuenta).

import PixPinCore
import SwiftUI

/// Los dos huecos, a mano de la barra y de sus menus.
@MainActor
final class HuecosDeLaBarra: ObservableObject {
    static let compartidos = HuecosDeLaBarra()
    /// Los ids («» vacio).
    @Published private(set) var ids = ["asistente", "tareas"]
    let accesos = accesosDeLaBarra()
    private var nucleo: Nucleo?

    func cargar(_ nucleo: Nucleo) {
        guard self.nucleo == nil else { return }
        self.nucleo = nucleo
        ids = nucleo.huecosDeLaBarra()
    }

    func poner(_ id: String, en cual: Int) {
        if let nuevos = try? nucleo?.ponerHuecoDeLaBarra(cual: UInt32(cual), acceso: id) { ids = nuevos }
    }

    func comoDeFabrica() {
        if let nuevos = try? nucleo?.barraComoDeFabrica() { ids = nuevos }
    }

    /// Si se ensena: que el catalogo lo deje y no este apagado en
    /// «Funciones que uso».
    static func seVe(_ a: AccesoDeLaBarra) -> Bool {
        Disponible.ve(a.catalogo) && (a.funcion.map(FuncionesQueUso.usa) ?? true)
    }

    /// Los que se ven, con su numero de hueco.
    var puestos: [(cual: Int, acceso: AccesoDeLaBarra)] {
        ids.enumerated().compactMap { i, id in
            accesos.first { $0.id == id && Self.seVe($0) }.map { (i, $0) }
        }
    }

    /// Con el Asistente en la barra, su chat no sale tambien en la lista.
    var conAsistente: Bool { puestos.contains { $0.acceso.id == "asistente" } }

    static func icono(_ id: String) -> String {
        switch id {
        case "asistente": "sparkles"
        case "tareas": "checklist"
        case "timeline": "clock.arrow.circlepath"
        case "horario": "calendar"
        case "grabar": "mic"
        case "lienzo": "scribble.variable"
        case "galeria": "photo.on.rectangle"
        case "figuras": "square.3.layers.3d"
        case "cuadernos": "book"
        default: "music.note"
        }
    }

    /// Lo mismo que su mosaico, y al volver se esta donde se estaba.
    static func abrir(_ a: AccesoDeLaBarra, almacen: Almacen) {
        guard Disponible.puede(a.catalogo) else { return Disponible.ofrecerPro(a.catalogo) }
        let nav = Navegacion.compartida
        let antes = nav.enFunciones
        defer { nav.enFunciones = antes }
        let f: FuncionDeLaLista
        switch a.id {
        case "asistente":
            nav.seccion = .proyectos
            nav.chatPedido = .asistente
            return
        case "canciones": return BibliotecaAudio.abrir(almacen: almacen)
        case "tareas": f = .tareas
        case "timeline": f = .timeline
        case "horario": f = .horario
        case "grabar": f = .grabar
        case "lienzo": f = .lienzo
        case "galeria": f = .galeria
        case "figuras": f = .figuras
        case "cuadernos": f = .cuadernos
        default: return
        }
        HacerFuncion.hacer(f, almacen: almacen, abierto: nav.chatAbierto)
    }
}

/// La barra.
struct BarraInferiorIPad: View {
    @ObservedObject var almacen: Almacen
    @ObservedObject private var nav = Navegacion.compartida
    @ObservedObject private var huecos = HuecosDeLaBarra.compartidos
    @ObservedObject private var disponible = Disponible.compartido
    @ObservedObject private var vuelta = EstadoDeLaVuelta.compartido
    /// Lo abierto se ve al lado (el iPad): se marca lo suyo.
    let alLado: Bool
    /// Sube al cambiar «Funciones que uso».
    @State private var eleccion = 0

    private static let ancho: CGFloat = 440

    var body: some View {
        let _ = (eleccion, disponible.version)
        HStack(spacing: 0) {
            chats
            ForEach(huecos.puestos, id: \.cual) { h in
                Button { HuecosDeLaBarra.abrir(h.acceso, almacen: almacen) } label: {
                    celda(HuecosDeLaBarra.icono(h.acceso.id), Lengua.t(h.acceso.corta), puesta: puesta(h.acceso.id))
                }
                .contextMenu { ElegirHueco(cual: h.cual) }
            }
            if Disponible.ve(Disponible.sincronizar) {
                Button {
                    vuelta.olvidarFallo()
                    nav.seccion = .aparatos
                } label: { sincronizar }
                    .accessibilityValue(vuelta.desde != nil ? "Sincronizando" : vuelta.fallo ? "Falló la última vez" : "")
            }
            Button { nav.seccion = .ajustes } label: {
                celda("gearshape", Lengua.t("barra-ajustes"), puesta: nav.seccion == .ajustes)
            }
        }
        .buttonStyle(.plain)
        .padding(4)
        .frame(maxWidth: Self.ancho)
        .cristal(interactivo: true)
        .padding(.horizontal, 12)
        .onAppear { huecos.cargar(almacen.nucleo) }
        .onReceive(NotificationCenter.default.publisher(for: .pixpinFuncionesQueUso)) { _ in eleccion += 1 }
    }

    /// Chats o, sin los chats en el catalogo, «Inicio» (Funciones).
    private var chats: some View {
        let hay = Disponible.ve(Disponible.chats)
        let enLaLista = (nav.seccion ?? .proyectos) == .proyectos
        let delAsistente = huecos.puestos.contains { puesta($0.acceso.id) }
        return Button {
            if enLaLista, !nav.enFunciones { nav.subirArriba += 1 }
            nav.seccion = .proyectos
            nav.enFunciones = !hay
        } label: {
            celda(hay ? "bubble.left.and.bubble.right" : "square.grid.2x2", Lengua.t(hay ? "barra-chats" : "barra-inicio"),
                  puesta: enLaLista && !delAsistente && (!hay || !nav.enFunciones))
        }
    }

    /// Lo que se ve al lado, en el iPad (en el iPhone tapa la barra).
    private func puesta(_ id: String) -> Bool {
        guard alLado else { return false }
        switch id {
        case "asistente":
            return (nav.seccion ?? .proyectos) == .proyectos && nav.chatAbierto != nil
                && almacen.chats.first(where: \.esAsistente)?.id == nav.chatAbierto
        case "tareas": return nav.seccion == .tareas
        case "timeline": return nav.seccion == .timeline
        case "galeria": return nav.seccion == .galeria
        default: return false
        }
    }

    private var sincronizar: some View {
        celda("arrow.triangle.2.circlepath", Lengua.t("barra-sincro"), puesta: nav.seccion == .aparatos,
              girando: vuelta.desde, fallo: vuelta.fallo)
    }

    private func celda(_ icono: String, _ texto: String, puesta: Bool, girando: Date? = nil, fallo: Bool = false) -> some View {
        VStack(spacing: 3) {
            // Solo se repinta mientras gira.
            TimelineView(.animation(minimumInterval: 1.0 / 30, paused: girando == nil)) { tl in
                Image(systemName: icono)
                    .font(.system(size: 19, weight: .medium))
                    .rotationEffect(.degrees(GiroDeSincronizar.angulo(desde: girando, tl.date)))
            }
            .frame(height: 24)
            .overlay(alignment: .topTrailing) {
                if fallo { Circle().fill(.red).frame(width: 8, height: 8).offset(x: 3) }
            }
            Text(texto).font(.system(size: 10.5, weight: puesta ? .semibold : .medium)).lineLimit(1).minimumScaleFactor(0.75)
        }
        .foregroundStyle(puesta ? Color.accentColor : Color.primary)
        .padding(.horizontal, 2)
        .frame(maxWidth: .infinity)
        .frame(height: 52)
        .background(puesta ? Color.accentColor.opacity(0.14) : .clear, in: Capsule())
        .contentShape(Capsule())
        .hoverEffect(.highlight)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(texto)
        .accessibilityAddTraits(puesta ? [.isButton, .isSelected] : .isButton)
    }
}

/// Que poner en un hueco: los accesos que se ven y «Vacío».
struct ElegirHueco: View {
    let cual: Int
    @ObservedObject private var huecos = HuecosDeLaBarra.compartidos

    var body: some View {
        ForEach(huecos.accesos.filter(HuecosDeLaBarra.seVe), id: \.id) { a in
            let puesto = huecos.ids.indices.contains(cual) && huecos.ids[cual] == a.id
            Button { huecos.poner(a.id, en: cual) } label: {
                Label(Lengua.t(a.nombre), systemImage: puesto ? "checkmark" : HuecosDeLaBarra.icono(a.id))
            }
        }
        Button { huecos.poner("", en: cual) } label: { Label(Lengua.t("barra-vacio"), systemImage: "circle.dashed") }
    }
}

/// «Personalizar la barra», en el «⋯» de la lista.
struct PersonalizarLaBarra: View {
    var body: some View {
        Menu {
            ForEach(0 ..< 2, id: \.self) { i in
                Menu(Lengua.t("barra-hueco", ["n": i + 1])) { ElegirHueco(cual: i) }
            }
            Divider()
            Button(Lengua.t("barra-de-fabrica")) { HuecosDeLaBarra.compartidos.comoDeFabrica() }
        } label: { Label(Lengua.t("barra-personalizar"), systemImage: "dock.rectangle") }
    }
}

/// **Si la barra se ve al desplazar la lista** (`visibleTras` de Android):
/// bajando se esconde, subiendo vuelve y arriba del todo siempre esta.
final class SeguidorDeLaBarra {
    struct Sitio: Equatable {
        var y: CGFloat
        /// Lo mas abajo que se llega sin rebotar.
        var tope: CGFloat
    }

    /// Lo que hay que mover de seguido: un roce no la cambia.
    static let umbral: CGFloat = 24
    /// Desde donde se cuenta: el sitio mas arriba (a la vista) o mas abajo
    /// (escondida) por el que se ha pasado.
    private var ancla: CGFloat = 0
    private var visible = true

    /// Nada: sin cambio.
    func seVe(_ s: Sitio) -> Bool? {
        // Si todo cabe, o arriba del todo, siempre; el rebote de abajo no
        // cuenta.
        if s.y <= 1 || s.tope <= 1 { return poner(true, s.y) }
        guard s.y < s.tope else { return nil }
        if visible {
            ancla = min(ancla, s.y)
            return s.y - ancla > Self.umbral ? poner(false, s.y) : nil
        }
        ancla = max(ancla, s.y)
        return ancla - s.y > Self.umbral ? poner(true, s.y) : nil
    }

    private func poner(_ v: Bool, _ y: CGFloat) -> Bool {
        visible = v
        ancla = y
        return v
    }
}
