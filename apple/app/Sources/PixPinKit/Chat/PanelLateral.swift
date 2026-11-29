// **El panel lateral del chat** (Windows 6de38053 y 2c086da9, Android
// 0.256): a la derecha del chat, con un buscador y, por este orden, Chats,
// Cuadernos, Clases grabadas y Reuniones de todos los chats. Pulsar uno lo
// abre; soltar encima una burbuja del chat o ficheros del Finder lo mete en
// ese chat o ese cuaderno. En el iPad (Mac f37dd29), solo con el ancho del
// iPad; tocar abre y se suelta arrastrando. Lo decide el núcleo (`panel_del_chat.rs`).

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

    /// Lo que lleva una burbuja arrastrada: su chat y su id.
    nonisolated static func arrastre(chat: String, mensaje: String) -> String { "pindesk-mensaje:\(chat)/\(mensaje)" }

    nonisolated static func deArrastre(_ s: String) -> (chat: String, mensaje: String)? {
        guard s.hasPrefix("pindesk-mensaje:") else { return nil }
        let resto = s.dropFirst("pindesk-mensaje:".count)
        guard let i = resto.firstIndex(of: "/") else { return nil }
        return (String(resto[..<i]), String(resto[resto.index(after: i)...]))
    }
}

struct VistaPanelLateral: View {
    @ObservedObject var almacen: Almacen
    let chatAbierto: String
    @State private var buscar = ""
    @State private var secciones: [SeccionDelPanel] = []
    @State private var aviso: String?
    @State private var debajo: String?

    private func leer() {
        let nucleo = almacen.nucleo, q = buscar
        Task {
            secciones = await Task.detached(priority: .userInitiated) {
                nucleo.panelDelChat(consulta: q, textos: Lengua.catalogo)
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
            if let aviso {
                Text(aviso).font(.caption).foregroundStyle(.secondary).lineLimit(2)
            }
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 2) {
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
        .background(debajo == e.clave ? Color.accentColor.opacity(0.2) : (e.proyecto == chatAbierto && e.carpeta == nil ? Paleta.proyectos.filaEncima : .clear),
                    in: RoundedRectangle(cornerRadius: 8))
        .contentShape(Rectangle())
        .onTapGesture { abrir(e) }
        .dropDestination(for: String.self) { cosas, _ in
            guard let (chat, mensaje) = cosas.compactMap(PanelLateralDelChat.deArrastre).first else { return false }
            soltarMensaje(chat: chat, mensaje: mensaje, en: e, tipo: tipo)
            return true
        } isTargeted: { if $0 { debajo = e.clave } else if debajo == e.clave { debajo = nil } }
        .dropDestination(for: URL.self) { urls, _ in
            let rutas = urls.filter(\.isFileURL).map(\.path)
            guard !rutas.isEmpty else { return false }
            soltarFicheros(rutas, en: e)
            return true
        }
    }

    private func abrir(_ e: ElementoDelPanel) {
        if let c = e.carpeta {
            VistaCarpeta.abrir(chat: e.proyecto, carpeta: c, almacen: almacen)
        } else {
            Navegacion.compartida.irAlChat(e.proyecto)
        }
    }

    private func soltarMensaje(chat: String, mensaje: String, en e: ElementoDelPanel, tipo: String) {
        let nucleo = almacen.nucleo
        Task {
            let r = await Task.detached(priority: .userInitiated) {
                try? nucleo.soltarMensajeEnElPanel(origen: chat, mensaje: mensaje, tipo: tipo, proyecto: e.proyecto,
                                                   carpeta: e.carpeta, nombre: e.nombre, textos: Lengua.catalogo)
            }.value
            aviso = r ?? Lengua.t("panel-lateral-no-se-pudo")
            await almacen.abrir(chat: e.proyecto)
            leer()
        }
    }

    private func soltarFicheros(_ rutas: [String], en e: ElementoDelPanel) {
        let nucleo = almacen.nucleo
        Task {
            let r = await Task.detached(priority: .userInitiated) {
                try? nucleo.soltarFicherosEnElPanel(rutas: rutas, proyecto: e.proyecto, carpeta: e.carpeta,
                                                    nombre: e.nombre, textos: Lengua.catalogo)
            }.value
            aviso = r ?? Lengua.t("panel-lateral-no-se-pudo")
            await almacen.abrir(chat: e.proyecto)
            leer()
        }
    }
}
