// **El panel lateral del chat** (Windows 6de38053, 2779f00c y b89bd8ba;
// Android 0.256–0.262; Mac f37dd29 y ceabe1d): a la derecha del chat, con un
// buscador, las acciones de este chat y, por este orden, sus Cuadernos,
// Clases grabadas y Reuniones (en «Mensajes guardados», los de todos). Sin
// los chats (ya estan a la izquierda) y sin soltar nada encima: Windows
// quito la barra de soltar. En el iPad, solo con el ancho del iPad. Tocar
// uno lo abre. Lo decide el núcleo (`panel_del_chat.rs`).

import PixPinCore
import SwiftUI

@MainActor
final class PanelLateralDelChat: ObservableObject {
    static let compartido = PanelLateralDelChat()
    private static let clave = "panelLateralAbierto"
    @Published var abierto = UserDefaults.standard.bool(forKey: clave)

    func alternar() {
        abierto.toggle()
        UserDefaults.standard.set(abierto, forKey: Self.clave)
    }
}

struct VistaPanelLateral: View {
    @ObservedObject var almacen: Almacen
    let chatAbierto: String
    @State private var buscar = ""
    @State private var secciones: [SeccionDelPanel] = []

    /// Las acciones de este chat (lo que era su menu ⋮ en Windows), con su
    /// rotulo para buscarlas.
    private var acciones: [(rotulo: String, icono: String, hacer: () -> Void)] {
        let chat = chatAbierto
        return [(TextosFoto.actuales.menu, "photo.circle", { PeticionDeFoto.compartida.chat = chat })]
    }

    private var accionesQueCasan: [(rotulo: String, icono: String, hacer: () -> Void)] {
        let todas = acciones
        return accionesDelPanelQueCasan(rotulos: todas.map(\.rotulo), consulta: buscar)
            .compactMap { i in Int(i) < todas.count ? todas[Int(i)] : nil }
    }

    private func leer() {
        let nucleo = almacen.nucleo, q = buscar, chat = chatAbierto
        Task {
            secciones = await Task.detached(priority: .userInitiated) {
                nucleo.panelDelChat(chat: chat, consulta: q, textos: Lengua.catalogo)
            }.value
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text(Lengua.t("panel-lateral-titulo")).font(.headline)
                Spacer()
                Button { PanelLateralDelChat.compartido.alternar() } label: { Image(systemName: "xmark") }
                    .buttonStyle(.borderless).help(Lengua.t("panel-lateral-cerrar"))
            }
            TextField(Lengua.t("panel-lateral-buscar"), text: $buscar)
                .textFieldStyle(.roundedBorder)
                .onChange(of: buscar) { _, _ in leer() }
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 2) {
                    let acc = accionesQueCasan
                    if !acc.isEmpty {
                        Text(Lengua.t("panel-lateral-acciones")).font(.caption.bold()).foregroundStyle(.secondary)
                            .padding(.top, 8)
                        ForEach(Array(acc.enumerated()), id: \.offset) { _, a in
                            Button(action: a.hacer) {
                                Label(a.rotulo, systemImage: a.icono).font(.callout)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .padding(.vertical, 4).padding(.horizontal, 6)
                                    .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    if secciones.isEmpty, buscar.trimmingCharacters(in: .whitespaces).isEmpty {
                        Text(Lengua.t("panel-lateral-chat-vacio")).font(.caption).foregroundStyle(.tertiary)
                            .padding(.top, 8)
                    } else if secciones.isEmpty, acc.isEmpty {
                        Text(Lengua.t("panel-lateral-nada-que-ver")).font(.caption).foregroundStyle(.tertiary)
                            .padding(.top, 8)
                    }
                    ForEach(secciones, id: \.tipo) { s in
                        Text(s.titulo).font(.caption.bold()).foregroundStyle(.secondary).padding(.top, 8)
                        if s.elementos.isEmpty {
                            Text(s.vacio).font(.caption).foregroundStyle(.tertiary)
                        }
                        ForEach(s.elementos, id: \.clave) { e in fila(e, tipo: s.tipo) }
                    }
                }
            }
        }
        .padding(10)
        .background(Paleta.proyectos.lista)
        .onAppear { leer() }
        .onChange(of: almacen.chats.count) { _, _ in leer() }
        .onChange(of: chatAbierto) { _, _ in leer() }
    }

    private func icono(_ tipo: String) -> String {
        switch tipo {
        case "cuaderno": "book.closed"
        case "clase": "mic"
        case "reunion": "person.2"
        default: "bubble.left"
        }
    }

    private func fila(_ e: ElementoDelPanel, tipo: String) -> some View {
        HStack(spacing: 8) {
            Image(systemName: icono(tipo)).frame(width: 20).foregroundStyle(.secondary)
            VStack(alignment: .leading, spacing: 1) {
                Text(e.nombre).font(.callout).lineLimit(1)
                if !e.detalle.isEmpty {
                    Text(e.detalle).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
                }
            }
            Spacer(minLength: 0)
        }
        .padding(.vertical, 4).padding(.horizontal, 6)
        .background(e.proyecto == chatAbierto && e.carpeta == nil ? Paleta.proyectos.filaEncima : .clear,
                    in: RoundedRectangle(cornerRadius: 8))
        .contentShape(Rectangle())
        .onTapGesture { abrir(e) }
    }

    private func abrir(_ e: ElementoDelPanel) {
        if let c = e.carpeta {
            VistaCarpeta.abrir(chat: e.proyecto, carpeta: c, almacen: almacen)
        } else {
            Navegacion.compartida.irAlChat(e.proyecto)
        }
    }
}
