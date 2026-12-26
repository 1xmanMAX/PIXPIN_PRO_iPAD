// **La lupa de la pantalla principal** (Android `ListaDeChats.kt`, 25 y
// 27-oct-2026; el PC `d106969` y `02b3124`): busca en toda la app, «como si
// todo estuviera dentro de un chat».
//
// - `BuscadorPrincipal`: la caja de buscar en cristal y debajo las
//   pestanas de la busqueda (`PestanasDeLaBusqueda` de Android): Todo,
//   Fotos, Videos, Archivos, Enlaces, Voz y Dibujos, las mismas pildoras que
//   la ficha de un chat (`Chat/InfoChat.swift`).
// - En **Todo**, la lista de chats filtrada por su nombre y su ultima linea
//   y, debajo, «Mensajes · N» con los mensajes de todos los chats
//   (`Chat/BuscarEnTodosLosChats.swift`).
// - En otra pestana, `ResultadosDePestana`: las cosas de esa clase de todos
//   los chats (sin escribir nada, todas), de la mas nueva a la mas vieja,
//   con su miniatura y el chat donde estan. Tocarla la abre en su visor
//   (como en Android: «al tocar un PDF, que lo abra directamente»); «Ir al
//   mensaje» lleva a su burbuja. Lo de dentro es del nucleo
//   (`cosasDeLaFicha`, la ficha de cada chat).

import PixPinCore
import SwiftUI
import UIKit

/// La caja de buscar y sus pestanas.
struct BuscadorPrincipal: View {
    @Binding var texto: String
    @Binding var pestana: SeccionFicha
    let cerrar: () -> Void
    @FocusState private var foco: Bool

    /// Las pestanas, en el orden de Android (`BuscarEnChats.SECCIONES`).
    static let pestanas: [SeccionFicha] = [.todo, .fotos, .videos, .archivos, .musica, .enlaces, .voz, .dibujos]

    var body: some View {
        VStack(spacing: 8) {
            HStack(spacing: 8) {
                Image(systemName: "magnifyingglass")
                    .foregroundStyle(.secondary)
                TextField("Buscar en los chats", text: $texto)
                    .textFieldStyle(.plain)
                    .font(.system(size: 16))
                    .foregroundStyle(.primary)
                    .autocorrectionDisabled()
                    .textInputAutocapitalization(.never)
                    .submitLabel(.search)
                    .focused($foco)
                if !texto.isEmpty {
                    Button { texto = "" } label: {
                        Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(Lengua.t("clase-temas-vaciar"))
                }
            }
            .padding(.horizontal, 14)
            .frame(height: 44)
            .cristal()
            .onKeyPress(.escape) {
                cerrar()
                return .handled
            }
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    ForEach(Self.pestanas, id: \.self) { s in
                        PildoraDePestana(titulo: TextosFicha.rotulo(s), puesta: s == pestana) { pestana = s }
                    }
                }
                .padding(.horizontal, 2)
            }
        }
        // El foco solo al abrir la lupa vacia (como Android): con lo buscado
        // ya escrito, el teclado taparia los resultados.
        .onAppear { if texto.isEmpty { foco = true } }
    }
}

/// Una pestana de la busqueda: la puesta, del color de lo puesto con el
/// texto blanco; las demas, una pildora tenue que sigue al modo.
private struct PildoraDePestana: View {
    let titulo: String
    let puesta: Bool
    let accion: () -> Void

    var body: some View {
        Button(action: accion) {
            Text(titulo)
                .font(.system(size: 14, weight: puesta ? .semibold : .regular))
                .foregroundStyle(puesta ? Color.white : Color.primary)
                .padding(.horizontal, 14)
                .frame(height: 32)
                .background(puesta ? AnyShapeStyle(Color.accentColor) : AnyShapeStyle(.regularMaterial), in: Capsule())
                .overlay(Capsule().strokeBorder(Color.primary.opacity(puesta ? 0 : 0.08), lineWidth: 0.5))
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(puesta ? .isSelected : [])
    }
}

// MARK: - Las cosas de una pestana en todos los chats

/// Una cosa encontrada: de que chat es y la cosa de su ficha.
struct CosaEncontrada: Identifiable {
    let chat: String
    let cosa: CosaDeLaFicha

    var id: String { "\(chat)\u{0}\(cosa.mensaje.id)\u{0}\(cosa.foto.map(String.init) ?? "-")" }

    /// Lo que se lee de ella: su nombre, la primera linea de su texto o su
    /// resumen; de una foto de nota, su alt.
    var titulo: String {
        let m = cosa.mensaje
        if cosa.foto != nil, !cosa.alt.isEmpty { return cosa.alt }
        if let e = cosa.enlace, m.ruta == nil, !e.donde.isEmpty { return e.donde }
        if !m.nombre.isEmpty { return m.nombre }
        let linea = m.texto.split(whereSeparator: \.isNewline).first.map(String.init) ?? ""
        let limpia = linea.trimmingCharacters(in: .whitespaces)
        return limpia.isEmpty ? m.resumen : limpia
    }

    /// Lo mas nuevo primero, como la ficha (y Telegram).
    static func ordenadas(_ cosas: [CosaEncontrada], tope: Int) -> [CosaEncontrada] {
        Array(cosas.sorted { $0.cosa.mensaje.cuando > $1.cosa.mensaje.cuando }.prefix(tope))
    }
}

/// **Las cosas de una pestana en todos los chats**: la ficha de cada chat
/// con esa pestana y lo escrito, juntas. Tras 180 ms desde la ultima tecla
/// (como la seccion «Mensajes»); lo que conteste a una busqueda vieja se tira.
@MainActor
final class CosasDeTodosLosChats: ObservableObject {
    @Published private(set) var cosas: [CosaEncontrada] = []
    @Published private(set) var cargando = false
    private var turno = 0
    private var espera: Task<Void, Never>?
    /// Lo mas que se ensena (lo mas nuevo).
    static let tope = 300

    func buscar(seccion: SeccionFicha, buscado: String, chats: [String], nucleo: Nucleo, esperar: Bool) {
        turno += 1
        let mio = turno
        espera?.cancel()
        cargando = true
        let aguja = buscado.trimmingCharacters(in: .whitespacesAndNewlines)
        let tope = Self.tope
        espera = Task { [weak self] in
            if esperar { try? await Task.sleep(for: .milliseconds(180)) }
            guard !Task.isCancelled else { return }
            let r = await Task.detached(priority: .userInitiated) { () -> [CosaEncontrada] in
                var todas: [CosaEncontrada] = []
                for chat in chats {
                    let suyas = (try? nucleo.cosasDeLaFicha(chat: chat, seccion: seccion, buscado: aguja)) ?? []
                    todas.append(contentsOf: suyas.map { CosaEncontrada(chat: chat, cosa: $0) })
                }
                return CosaEncontrada.ordenadas(todas, tope: tope)
            }.value
            guard let self, mio == self.turno else { return }
            self.cosas = r
            self.cargando = false
        }
    }
}

/// La lista de lo encontrado en una pestana.
struct ResultadosDePestana: View {
    @ObservedObject var almacen: Almacen
    let seccion: SeccionFicha
    let buscado: String
    @StateObject private var modelo = CosasDeTodosLosChats()
    @Environment(\.openURL) private var abrirEnlace

    private var clave: String { "\(seccion)\u{0}\(buscado)" }

    var body: some View {
        ScrollView {
            LazyVStack(spacing: 0) {
                if !modelo.cosas.isEmpty {
                    Text(modelo.cosas.count == 1 ? "1 resultado" : "\(modelo.cosas.count) resultados")
                        .font(.system(size: 12))
                        .foregroundStyle(Paleta.proyectos.apagado)
                        .padding(.horizontal, 20)
                        .frame(maxWidth: .infinity, minHeight: 30, alignment: .leading)
                }
                ForEach(modelo.cosas) { e in
                    FilaCosaEncontrada(encontrada: e, chat: almacen.chats.first { $0.id == e.chat })
                        .onTapGesture { abrir(e) }
                        .contextMenu {
                            Button { abrir(e) } label: { Label(Lengua.t("info-abrir"), systemImage: "arrow.up.forward.square") }
                            Button { irAlMensaje(e) } label: { Label("Ir al mensaje", systemImage: "text.bubble") }
                        }
                }
                if modelo.cosas.isEmpty {
                    if modelo.cargando {
                        ProgressView().padding(.top, 30)
                    } else {
                        VStack(spacing: 10) {
                            Image(systemName: TextosFicha.icono(seccion))
                                .font(.system(size: 30))
                                .foregroundStyle(Paleta.proyectos.apagado)
                            Text(buscado.trimmingCharacters(in: .whitespaces).isEmpty
                                 ? "Nada en «\(TextosFicha.rotulo(seccion))» todavía" : "Nada con eso")
                                .font(.system(size: 14))
                                .foregroundStyle(Paleta.proyectos.apagado)
                        }
                        .padding(.top, 40)
                    }
                }
                Color.clear.frame(height: 96)
            }
        }
        .scrollDismissesKeyboard(.immediately)
        .background(Paleta.proyectos.lista.ignoresSafeArea())
        .onChange(of: clave, initial: true) { antes, _ in pedir(esperar: antes != clave) }
        .onReceive(almacen.$chats) { _ in pedir(esperar: false) }
    }

    private func pedir(esperar: Bool) {
        modelo.buscar(seccion: seccion, buscado: buscado, chats: almacen.chats.map(\.id),
                      nucleo: almacen.nucleo, esperar: esperar)
    }

    /// **Abre lo encontrado** en su visor (la misma regla que tocarlo en su
    /// burbuja); lo que no tiene visor (o no esta en este aparato), a su
    /// sitio en el chat.
    private func abrir(_ e: CosaEncontrada) {
        let nav = Navegacion.compartida
        let m = e.cosa.mensaje
        // Una foto de dentro de una nota: a su nota.
        if e.cosa.foto != nil { return irAlMensaje(e) }
        if let enlace = e.cosa.enlace, m.ruta == nil, let url = URL(string: enlace.url) {
            abrirEnlace(url)
            return
        }
        switch m.clase {
        case "DIBUJO":
            nav.abrir(.lienzo(chat: e.chat, mensaje: m, foto: nil))
        case "IMAGEN", "ARCHIVO":
            guard let ruta = m.ruta else { return irAlMensaje(e) }
            let almacen = self.almacen
            _ = Task<Void, Never> {
                guard let url = await almacen.url(deRuta: ruta, en: e.chat),
                      FileManager.default.fileExists(atPath: url.path) else { return irAlMensaje(e) }
                if m.clase == "IMAGEN" {
                    nav.abrir(.lienzo(chat: e.chat, mensaje: m, foto: url))
                } else {
                    nav.abrirFichero(url, titulo: m.nombre.isEmpty ? nil : m.nombre, chat: e.chat, mensaje: m)
                }
            }
        default:
            irAlMensaje(e)
        }
    }

    /// «Ir al mensaje»: su chat, llevado a el y resaltado.
    private func irAlMensaje(_ e: CosaEncontrada) {
        Navegacion.compartida.irAlChat(e.chat, mensaje: e.cosa.mensaje.id)
    }
}

/// Una fila de lo encontrado: la miniatura (o el icono de su clase), lo que
/// es y debajo de que chat y cuando.
private struct FilaCosaEncontrada: View {
    let encontrada: CosaEncontrada
    let chat: FichaChat?

    var body: some View {
        HStack(spacing: 12) {
            MiniaturaDeCosa(cosa: encontrada.cosa)
                .frame(width: 50, height: 50)
                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
            VStack(alignment: .leading, spacing: 4) {
                Text(encontrada.titulo)
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(Paleta.proyectos.texto)
                HStack(spacing: 6) {
                    AvatarDelChat(id: encontrada.chat, nombre: chat?.nombre ?? "", lado: 16, foto: chat?.foto)
                    Text(chat?.nombre ?? "")
                    Text("·")
                    Text(TextosFicha.hora(encontrada.cosa.mensaje.cuando))
                }
                .font(.system(size: 13))
                .foregroundStyle(Paleta.proyectos.apagado)
            }
            .lineLimit(1)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 14)
        .frame(height: 66)
        .contentShape(Rectangle())
        .hoverEffect(.highlight)
    }
}

/// La miniatura de una cosa: su foto si esta en este aparato; si no, el
/// icono de su clase sobre un fondo tenue.
private struct MiniaturaDeCosa: View {
    let cosa: CosaDeLaFicha
    @State private var imagen: UIImage?

    private var icono: String {
        let m = cosa.mensaje
        if cosa.esVideo { return "play.rectangle" }
        if cosa.enlace != nil, m.ruta == nil { return "link" }
        switch m.clase {
        case "VOZ": return "mic"
        case "DIBUJO": return "scribble.variable"
        case "IMAGEN": return "photo"
        case "NOTA": return "note.text"
        default: return "doc"
        }
    }

    var body: some View {
        ZStack {
            Paleta.proyectos.buscador
            if let imagen {
                Image(uiImage: imagen).resizable().scaledToFill()
            } else if icono == "doc", let n = cosa.mensaje.ruta ?? (cosa.mensaje.nombre.isEmpty ? nil : cosa.mensaje.nombre),
                      FormatoDeArchivo.extensionDe(n) != nil {
                IconoDeFormato(archivo: n, lado: 34)
            } else {
                Image(systemName: icono)
                    .font(.system(size: 20))
                    .foregroundStyle(Paleta.proyectos.texto.opacity(0.7))
            }
            if cosa.esVideo, imagen != nil {
                Image(systemName: "play.fill")
                    .font(.system(size: 14))
                    .foregroundStyle(.white)
                    .shadow(radius: 2)
            }
        }
        .task(id: cosa.rutaFoto) {
            guard let ruta = cosa.rutaFoto else { return }
            imagen = await Task.detached(priority: .utility) {
                UIImage(contentsOfFile: ruta)?.preparingThumbnail(of: CGSize(width: 120, height: 120))
            }.value
        }
    }
}
