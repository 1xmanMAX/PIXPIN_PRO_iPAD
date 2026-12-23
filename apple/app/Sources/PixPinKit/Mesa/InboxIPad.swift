// **El Inbox de la Mesa** (Windows eb5e36ec, Mac 2c47eb22): las fotos, los
// documentos, los audios y los enlaces de todos los chats, por dias, y «Añadir
// a una base». Nada se copia ni se borra: es una vista de los chats.
//
// La portada del Mac aqui no es otra pantalla: la lista de la Mesa ya lo
// ensena todo, y arriba lleva la tarjeta del Inbox (`TarjetaDelInbox`). Lo de
// vez en cuando (el chat, el orden, la rejilla, elegir varios) va en un
// unico menu, para que en el iPhone quepan el titulo y el buscador.

import PixPinCore
import QuickLookThumbnailing
import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// La primera fila de la Mesa: cuanto hay en los chats y lo ultimo.
struct TarjetaDelInbox: View {
    @ObservedObject var m: ModeloMesa
    @State private var p: PortadaMac?

    var body: some View {
        Button { m.abrirInbox() } label: {
            VStack(alignment: .leading, spacing: 10) {
                HStack(spacing: 10) {
                    Image(systemName: "tray.full").font(.system(size: 17)).foregroundStyle(Paleta.v2.acento)
                        .frame(width: 28)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(Lengua.t("mesa-inbox")).foregroundStyle(Paleta.v2.texto)
                        if let p {
                            Text(p.cuentas.isEmpty ? p.detalle : p.cuentas)
                                .font(.system(size: 13)).foregroundStyle(Paleta.v2.gris)
                                .lineLimit(2)
                        }
                    }
                    Spacer(minLength: 0)
                }
                if let p, !p.recientes.isEmpty {
                    HStack(spacing: 8) {
                        ForEach(p.recientes, id: \.uid) { e in
                            MiniaturaDelInbox(e: e, mesa: m.mesa, lado: 52)
                                .frame(width: 52, height: 52)
                                .clipShape(RoundedRectangle(cornerRadius: 8))
                        }
                    }
                }
            }
            .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        // Fuera del hilo principal: leer los chats puede tardar.
        .task(id: m.version) {
            let mesa = m.mesa, locale = Lengua.catalogo.etiqueta()
            p = await Task.detached(priority: .userInitiated) { mesa.portada(locale: locale, recientes: 4) }.value
        }
    }
}

struct VistaInboxIPad: View {
    @ObservedObject var m: ModeloMesa
    @State private var vista = "todo"
    @State private var chat: String?
    @State private var busqueda = ""
    @State private var recientesPrimero = true
    /// Nada: lo que toque a la vista (Fotos, en rejilla).
    @State private var enRejilla: Bool?
    @State private var datos: InboxMac?
    @State private var eligiendo = false
    /// Lo elegido, en el orden en que se eligio (el de las filas nuevas).
    @State private var elegidos: [String] = []
    @State private var paraUnaBase: ElegidosDelInbox?

    private var rejilla: Bool { enRejilla ?? datos?.galeria ?? false }
    private var todos: [ElementoInboxMac] { datos?.dias.flatMap(\.elementos) ?? [] }

    var body: some View {
        VStack(spacing: 0) {
            Cabecera(Lengua.t("mesa-inbox"), subtitulo: datos.map { "\($0.total)" } ?? "",
                     buscador: BuscadorCabecera($busqueda, pista: Lengua.t("mesa-inbox-buscar"))) {
                menuVer
            }
            pestanas
            if vista == "sin-clasificar" {
                Text(Lengua.t("mesa-inbox-sin-clasificar-ayuda"))
                    .font(.system(size: 13)).foregroundStyle(Paleta.v2.gris)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 16).padding(.bottom, 8)
            }
            contenido
            if eligiendo { pie }
        }
        .background(Paleta.v2.fondo)
        .overlay(alignment: .bottom) { AvisoDeMesa(m: m).padding(.bottom, eligiendo ? 72 : 16) }
        .task(id: Consulta(vista: vista, chat: chat, busqueda: busqueda, recientes: recientesPrimero, version: m.version)) {
            await consultar()
        }
        .sheet(item: $paraUnaBase) { e in
            HojaAUnaBase(m: m, uids: e.uids) { dejarDeElegir() }
        }
    }

    // MARK: Lo que se ve

    private struct Consulta: Equatable {
        let vista: String
        let chat: String?
        let busqueda: String
        let recientes: Bool
        let version: Int
    }

    private func consultar() async {
        let mesa = m.mesa
        let (v, c, b, r) = (vista, chat, busqueda, recientesPrimero)
        let desfase = Int32(TimeZone.current.secondsFromGMT() / 60)
        let locale = Lengua.catalogo.etiqueta()
        let leido = await Task.detached(priority: .userInitiated) {
            mesa.inbox(vista: v, chat: c, busqueda: b, recientesPrimero: r, desfaseMin: desfase, locale: locale)
        }.value
        guard !Task.isCancelled else { return }
        datos = leido
        let quedan = Set(leido.dias.flatMap { $0.elementos.map(\.uid) })
        elegidos.removeAll { !quedan.contains($0) }
    }

    /// Las vistas con su cuenta, como las pestanas de una base.
    private var pestanas: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 6) {
                ForEach(datos?.vistas ?? [], id: \.id) { v in
                    let puesta = v.id == vista
                    Button {
                        vista = v.id
                        enRejilla = nil
                    } label: {
                        Text(verbatim: "\(v.nombre) \(v.cuantos)")
                            .font(.system(size: 14, weight: puesta ? .semibold : .regular))
                            .foregroundStyle(puesta ? Color.white : Paleta.v2.texto)
                            .padding(.horizontal, 12)
                            .frame(height: 34)
                            .background(puesta ? Paleta.v2.azulLleno : Paleta.v2.caja, in: Capsule())
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 8)
        }
        .scrollIndicators(.hidden)
    }

    @ViewBuilder private var contenido: some View {
        if let d = datos {
            if d.total == 0 {
                Text(Lengua.t(busqueda.isEmpty && chat == nil && vista == "todo" ? "mesa-inbox-vacio" : "mesa-inbox-nada"))
                    .foregroundStyle(Paleta.v2.gris)
                    .multilineTextAlignment(.center)
                    .padding(32)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                lista(d)
            }
        } else {
            ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    private func lista(_ d: InboxMac) -> some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0, pinnedViews: [.sectionHeaders]) {
                ForEach(Array(d.dias.enumerated()), id: \.offset) { _, dia in
                    Section {
                        if rejilla {
                            LazyVGrid(columns: [GridItem(.adaptive(minimum: 100, maximum: 170), spacing: 8)], spacing: 8) {
                                ForEach(dia.elementos, id: \.uid) { e in celda(e) }
                            }
                            .padding(.horizontal, 16)
                            .padding(.bottom, 8)
                        } else {
                            ForEach(dia.elementos, id: \.uid) { e in fila(e) }
                        }
                    } header: {
                        Text(dia.titulo)
                            .font(.system(size: 13, weight: .semibold)).foregroundStyle(Paleta.v2.gris)
                            .padding(.horizontal, 16).padding(.vertical, 6)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(Paleta.v2.fondo)
                    }
                }
            }
            .padding(.bottom, 16)
        }
        .scrollDismissesKeyboard(.interactively)
    }

    private func fila(_ e: ElementoInboxMac) -> some View {
        Button { tocar(e) } label: {
            HStack(spacing: 12) {
                if eligiendo { marca(e) }
                MiniaturaDelInbox(e: e, mesa: m.mesa, lado: 44)
                    .frame(width: 44, height: 44)
                    .clipShape(RoundedRectangle(cornerRadius: 8))
                VStack(alignment: .leading, spacing: 2) {
                    Text(verbatim: e.nombre).font(.system(size: 16)).foregroundStyle(Paleta.v2.texto)
                        .lineLimit(1).truncationMode(.middle)
                    Text(verbatim: detalle(e)).font(.system(size: 13)).foregroundStyle(Paleta.v2.gris).lineLimit(1)
                }
                Spacer(minLength: 0)
                if e.enlazado {
                    Image(systemName: "tablecells").font(.system(size: 13)).foregroundStyle(Paleta.v2.gris)
                        .accessibilityLabel(Lengua.t("mesa-tus-bases"))
                }
            }
            .padding(.horizontal, 16).padding(.vertical, 7)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .contextMenu { menu(e) }
    }

    private func celda(_ e: ElementoInboxMac) -> some View {
        Button { tocar(e) } label: {
            VStack(alignment: .leading, spacing: 4) {
                Color.clear
                    .aspectRatio(1, contentMode: .fit)
                    .overlay { MiniaturaDelInbox(e: e, mesa: m.mesa, lado: 160) }
                    .clipShape(RoundedRectangle(cornerRadius: 10))
                    .overlay(alignment: .topTrailing) { if eligiendo { marca(e).padding(6) } }
                Text(verbatim: e.nombre).font(.system(size: 12)).foregroundStyle(Paleta.v2.gris)
                    .lineLimit(1).truncationMode(.middle)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .contextMenu { menu(e) }
    }

    private func marca(_ e: ElementoInboxMac) -> some View {
        let puesta = elegidos.contains(e.uid)
        return Image(systemName: puesta ? "checkmark.circle.fill" : "circle")
            .font(.system(size: 20))
            .foregroundStyle(puesta ? Paleta.v2.acento : Paleta.v2.gris)
    }

    private func detalle(_ e: ElementoInboxMac) -> String {
        var partes = [e.origen]
        if e.bytes > 0 { partes.append(ByteCountFormatter.string(fromByteCount: e.bytes, countStyle: .file)) }
        partes.append(Date(timeIntervalSince1970: Double(e.cuando) / 1000).formatted(date: .omitted, time: .shortened))
        if let u = e.enlace, e.tipo == "enlace" { partes.append(u) }
        return partes.joined(separator: " · ")
    }

    // MARK: Lo que se hace

    /// El chat, el orden, la rejilla y elegir varios.
    private var menuVer: some View {
        Menu {
            Button { eligiendo = true } label: {
                Label(Lengua.t("mesa-inbox-elegir-varios"), systemImage: "checkmark.circle")
            }
            Picker(selection: Binding(get: { rejilla }, set: { enRejilla = $0 })) {
                Label(Lengua.t("col-vista-lista"), systemImage: "list.bullet").tag(false)
                Label(Lengua.t("col-vista-galeria"), systemImage: "square.grid.2x2").tag(true)
            } label: { Text(Lengua.t("col-ver")) }
            Picker(selection: $recientesPrimero) {
                Text(Lengua.t("mesa-inbox-recientes")).tag(true)
                Text(Lengua.t("mesa-inbox-antiguos")).tag(false)
            } label: { Text(Lengua.t("col-ver-ordenar")) }
            if let chats = datos?.chats, chats.count > 1 {
                Picker(selection: $chat) {
                    Text(Lengua.t("mesa-inbox-chat-todos")).tag(String?.none)
                    ForEach(chats, id: \.id) { c in Text(verbatim: c.nombre).tag(Optional(c.id)) }
                } label: {
                    let puesto = chats.first { $0.id == chat }?.nombre
                    Label(puesto.map { Lengua.t("mesa-inbox-chat-x", ["d1": $0]) } ?? Lengua.t("mesa-inbox-chat-todos"),
                          systemImage: "bubble.left.and.bubble.right")
                }
                .pickerStyle(.menu)
            }
        } label: {
            Image(systemName: "slider.horizontal.3")
                .font(.system(size: 15))
                .foregroundStyle(chat == nil ? Paleta.v2.texto : Paleta.v2.acento)
                .frame(width: 40, height: 40)
                .contentShape(Circle())
        }
        .cristal(Circle(), interactivo: true)
        .accessibilityLabel(Lengua.t("col-ver"))
    }

    @ViewBuilder private func menu(_ e: ElementoInboxMac) -> some View {
        if !eligiendo {
            if !e.deBase {
                Button { Navegacion.compartida.irAlChat(e.chat, mensaje: e.mensaje) } label: {
                    Label(Lengua.t("mesa-inbox-ver-en-chat"), systemImage: "bubble.left")
                }
            }
            Button { paraUnaBase = ElegidosDelInbox(uids: [e.uid]) } label: {
                Label(Lengua.t("mesa-inbox-anadir-a-base"), systemImage: "tablecells")
            }
            Button {
                eligiendo = true
                elegidos = [e.uid]
            } label: { Label(Lengua.t("mesa-inbox-elegir-varios"), systemImage: "checkmark.circle") }
        }
    }

    private func tocar(_ e: ElementoInboxMac) {
        guard eligiendo else { return abrir(e) }
        if let i = elegidos.firstIndex(of: e.uid) { elegidos.remove(at: i) } else { elegidos.append(e.uid) }
    }

    /// Como desde su burbuja: el visor que toca, con lo anotado.
    private func abrir(_ e: ElementoInboxMac) {
        if e.tipo == "enlace", let u = e.enlace.flatMap({ URL(string: $0) }) {
            UIApplication.shared.open(u)
            return
        }
        guard let ruta = m.mesa.rutaDelInbox(chat: e.chat, mensaje: e.mensaje),
              FileManager.default.fileExists(atPath: ruta) else {
            m.avisar(Lengua.t("mesa-b-archivo-no-esta"))
            return
        }
        Task {
            let mensaje = await HacerPedidos.compartidos.mensaje(e.mensaje, en: e.chat)
            // Sin su mensaje, una foto haria un lienzo nuevo en el chat.
            Navegacion.compartida.abrirFichero(URL(fileURLWithPath: ruta), titulo: e.nombre,
                                               chat: mensaje == nil ? nil : e.chat, mensaje: mensaje)
        }
    }

    private func dejarDeElegir() {
        eligiendo = false
        elegidos = []
    }

    /// Mientras se elige: salir, cuantos, todo y anadirlos.
    private var pie: some View {
        HStack(spacing: 12) {
            Button(action: dejarDeElegir) { Image(systemName: "xmark").frame(width: 36, height: 40).contentShape(Rectangle()) }
                .accessibilityLabel(Lengua.t("mesa-inbox-salir-eleccion"))
            Text(verbatim: "\(elegidos.count)").monospacedDigit().foregroundStyle(Paleta.v2.gris)
                .accessibilityLabel(Lengua.t("mesa-inbox-n-elegidos", ["d1": elegidos.count]))
            Button { elegidos = elegidos.count == todos.count ? [] : todos.map(\.uid) } label: {
                Image(systemName: "checklist.checked").frame(width: 36, height: 40).contentShape(Rectangle())
            }
            .accessibilityLabel(Lengua.t("mesa-inbox-elegir-todo"))
            Spacer(minLength: 0)
            Button { paraUnaBase = ElegidosDelInbox(uids: elegidos) } label: {
                Text(Lengua.t("mesa-inbox-anadir-a-base"))
                    .font(.system(size: 15, weight: .semibold)).foregroundStyle(Color.white)
                    .lineLimit(1).minimumScaleFactor(0.8)
                    .padding(.horizontal, 16).frame(height: 40)
                    .background(Paleta.v2.azulLleno, in: Capsule())
            }
            .disabled(elegidos.isEmpty)
            .opacity(elegidos.isEmpty ? 0.4 : 1)
        }
        .buttonStyle(.plain)
        .foregroundStyle(Paleta.v2.texto)
        .padding(.horizontal, 16).padding(.vertical, 8)
        .background(Paleta.v2.tarjeta)
        .overlay(alignment: .top) { Paleta.v2.linea.frame(height: 1) }
    }
}

struct ElegidosDelInbox: Identifiable {
    let id = UUID()
    let uids: [String]
}

/// **«Añadir a una base»**: tocando una se elige si van en filas nuevas, una
/// por archivo, o todos a una fila que ya esta (Windows eb5e36ec, Mac
/// 9e13b1a2); o se escribe el nombre de una nueva. Los archivos siguen en su
/// chat.
private struct HojaAUnaBase: View {
    @ObservedObject var m: ModeloMesa
    let uids: [String]
    let hecho: () -> Void
    @State private var bases: [ColeccionMac] = []
    @State private var nombre = ""
    @Environment(\.dismiss) private var cerrar

    private var limpio: String { nombre.trimmingCharacters(in: .whitespacesAndNewlines) }

    var body: some View {
        NavigationStack {
            List {
                Section {
                    HStack(spacing: 10) {
                        TextField(Lengua.t("mesa-nueva-base"), text: $nombre)
                            .submitLabel(.done)
                            .onSubmit(crear)
                        if !limpio.isEmpty {
                            Button(Lengua.t("mesa-b-crear-base"), action: crear).fontWeight(.semibold)
                        }
                    }
                } footer: { Text(Lengua.t("mesa-explica-filas-nuevas")) }
                if !bases.isEmpty {
                    Section(Lengua.t("mesa-tus-bases")) {
                        ForEach(bases, id: \.id) { b in
                            NavigationLink {
                                FilasDeLaBase(titulo: Self.nombre(b), cuantos: uids.count,
                                              leer: { m.mesa.filasParaAnadir(base: b.id) }) { anadir(b.id, fila: $0) }
                            } label: {
                                HStack(spacing: 10) {
                                    IconoDeColeccion(icono: b.icono)
                                    Text(verbatim: Self.nombre(b)).foregroundStyle(Paleta.v2.texto).lineLimit(1)
                                }
                            }
                        }
                    }
                }
            }
            .navigationTitle(Lengua.t("mesa-anadir-n-a", ["d1": uids.count]))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(Lengua.t("col-win-cancelar")) { cerrar() } }
            }
        }
        .presentationDetents([.medium, .large])
        .onAppear { bases = m.mesa.basesParaAnadir() }
    }

    private func crear() {
        guard !limpio.isEmpty else { return }
        anadir(m.mesa.baseEnBlanco(nombre: limpio, locale: Lengua.catalogo.etiqueta()), fila: nil)
    }

    private static func nombre(_ b: ColeccionMac) -> String { b.nombre.isEmpty ? Lengua.t("col-sin-nombre") : b.nombre }

    /// `fila`: una que ya esta; nada, una nueva por archivo.
    private func anadir(_ base: String, fila: String?) {
        let locale = Lengua.catalogo.etiqueta()
        let aviso: String?
        if let fila {
            aviso = m.mesa.anadirAFila(base: base, fila: fila, uids: uids, locale: locale)
        } else {
            aviso = m.mesa.anadirABase(base: base, uids: uids, locale: locale)
        }
        UINotificationFeedbackGenerator().notificationOccurred(aviso == nil ? .error : .success)
        m.releer()
        cerrar()
        m.avisar(aviso ?? Lengua.t("mesa-no-se-pudo-anadir"))
        if aviso != nil { hecho() }
    }
}

// MARK: - Del Inbox a una celda

/// La celda de archivos a la que se adjunta.
struct CeldaDeArchivos: Identifiable {
    let base: String
    let fila: String
    let prop: String
    var id: String { fila + "#" + prop }
}

/// Lo que se puede poner en una celda de archivos.
struct AdjuntarEnLaCelda: View {
    let elegir: () -> Void
    /// De la app Archivos (Mac d5ca7698, «Desde el equipo»).
    let deArchivos: () -> Void
    let pegar: () -> Void

    var body: some View {
        Button(action: elegir) { Label(Lengua.t("mesa-b-elegir-inbox") + "…", systemImage: "tray.full") }
        Button(action: deArchivos) { Label(Lengua.t("mesa-b-prop-archivos") + "…", systemImage: "folder") }
        // Una foto o unos archivos copiados tambien se pegan (Mac 878ddef9).
        if ArchivosCopiados.hay {
            Button(action: pegar) { Label(Lengua.t("tabla-pegar"), systemImage: "doc.on.clipboard") }
        } else {
            Button(action: pegar) { Label(Lengua.t("mesa-b-pegar-enlace"), systemImage: "link.badge.plus") }
        }
    }
}

/// **De Archivos a una celda**: se copian al chat de la base y se enlazan.
struct AdjuntarDeArchivos: ViewModifier {
    @Binding var celda: CeldaDeArchivos?
    let m: ModeloMesa
    let hecho: () -> Void
    /// La de antes de que el selector se cierre (que vacia `celda`).
    @State private var pedida: CeldaDeArchivos?

    func body(content: Content) -> some View {
        content
            .onChange(of: celda?.id) { _, id in if id != nil { pedida = celda } }
            .fileImporter(isPresented: Binding(get: { celda != nil }, set: { if !$0 { celda = nil } }),
                          allowedContentTypes: [.item], allowsMultipleSelection: true) { r in
                if case let .success(urls) = r, !urls.isEmpty, let c = celda ?? pedida { adjuntar(urls, c) }
                celda = nil
            }
    }

    private func adjuntar(_ urls: [URL], _ c: CeldaDeArchivos) { m.adjuntar(urls, a: c, hecho: hecho) }
}

/// Lo copiado que se puede adjuntar: archivos o una imagen.
@MainActor
enum ArchivosCopiados {
    private static var hayFicheros: Bool {
        let pb = UIPasteboard.general
        return pb.hasURLs && (pb.urls ?? []).contains(where: \.isFileURL)
    }

    static var hay: Bool { UIPasteboard.general.hasImages || hayFicheros }

    /// Los ficheros; una imagen, a un PNG en su carpeta temporal (que se
    /// tira al acabar).
    static func ficheros() -> (urls: [URL], tirar: URL?) {
        let pb = UIPasteboard.general
        if hayFicheros { return ((pb.urls ?? []).filter(\.isFileURL), nil) }
        guard let png = pb.data(forPasteboardType: UTType.png.identifier) ?? pb.image?.pngData() else { return ([], nil) }
        let carpeta = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        let f = carpeta.appendingPathComponent(Lengua.t("foto-chat-pegar") + ".png")
        do {
            try FileManager.default.createDirectory(at: carpeta, withIntermediateDirectories: true)
            try png.write(to: f)
        } catch { return ([], nil) }
        return ([f], carpeta)
    }
}

extension ModeloMesa {
    /// Copia unos ficheros al chat de la base y los enlaza en la celda.
    func adjuntar(_ urls: [URL], a c: CeldaDeArchivos, tirar: URL? = nil, hecho: @escaping () -> Void) {
        let mesa = self.mesa, locale = Lengua.catalogo.etiqueta()
        let abiertas = urls.filter { $0.startAccessingSecurityScopedResource() }
        Task {
            // Copiar tarda: fuera del hilo principal.
            let aviso = await Task.detached(priority: .userInitiated) {
                mesa.adjuntarDelEquipo(base: c.base, fila: c.fila, prop: c.prop, rutas: urls.map(\.path), locale: locale)
            }.value
            for u in abiertas { u.stopAccessingSecurityScopedResource() }
            if let tirar { try? FileManager.default.removeItem(at: tirar) }
            CuadrosIPad.avisar(aviso ?? Lengua.t("mesa-no-se-pudo-anadir"))
            if aviso != nil { NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil) }
            hecho()
        }
    }
}

/// **«Elegir del Inbox»** desde una celda de archivos (Windows eb5e36ec, Mac
/// c578d9cb): el Inbox con su buscador, y lo marcado entra en esa celda.
struct HojaElegirDelInbox: View {
    @ObservedObject var m: ModeloMesa
    let celda: CeldaDeArchivos
    let hecho: () -> Void
    @State private var busqueda = ""
    @State private var elementos: [ElementoInboxMac]?
    /// En el orden en que se marcaron.
    @State private var elegidos: [String] = []
    @Environment(\.dismiss) private var cerrar

    var body: some View {
        NavigationStack {
            Group {
                if let elementos {
                    if elementos.isEmpty {
                        Text(Lengua.t(busqueda.isEmpty ? "mesa-inbox-vacio" : "mesa-inbox-nada"))
                            .foregroundStyle(Paleta.v2.gris).multilineTextAlignment(.center).padding(32)
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                    } else {
                        List(elementos, id: \.uid) { e in fila(e) }.listStyle(.plain)
                    }
                } else {
                    ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            .navigationTitle(Lengua.t("mesa-b-elegir-inbox"))
            .navigationBarTitleDisplayMode(.inline)
            .searchable(text: $busqueda, placement: .navigationBarDrawer(displayMode: .always), prompt: Lengua.t("mesa-inbox-buscar"))
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(Lengua.t("col-win-cancelar")) { cerrar() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(Lengua.t("mesa-anadir-n", ["d1": elegidos.count]), action: anadir).disabled(elegidos.isEmpty)
                }
            }
        }
        .task(id: busqueda) { await consultar() }
    }

    private func fila(_ e: ElementoInboxMac) -> some View {
        let puesta = elegidos.contains(e.uid)
        return Button {
            if let i = elegidos.firstIndex(of: e.uid) { elegidos.remove(at: i) } else { elegidos.append(e.uid) }
        } label: {
            HStack(spacing: 12) {
                Image(systemName: puesta ? "checkmark.circle.fill" : "circle")
                    .font(.system(size: 20)).foregroundStyle(puesta ? Paleta.v2.acento : Paleta.v2.gris)
                MiniaturaDelInbox(e: e, mesa: m.mesa, lado: 40)
                    .frame(width: 40, height: 40)
                    .clipShape(RoundedRectangle(cornerRadius: 8))
                VStack(alignment: .leading, spacing: 2) {
                    Text(verbatim: e.nombre).foregroundStyle(Paleta.v2.texto).lineLimit(1).truncationMode(.middle)
                    Text(verbatim: e.origen).font(.footnote).foregroundStyle(Paleta.v2.gris).lineLimit(1)
                }
                Spacer(minLength: 0)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(puesta ? .isSelected : [])
    }

    private func consultar() async {
        let mesa = m.mesa, b = busqueda
        let desfase = Int32(TimeZone.current.secondsFromGMT() / 60)
        let locale = Lengua.catalogo.etiqueta()
        let leido = await Task.detached(priority: .userInitiated) {
            mesa.inbox(vista: "todo", chat: nil, busqueda: b, recientesPrimero: true, desfaseMin: desfase, locale: locale)
        }.value
        guard !Task.isCancelled else { return }
        // Lo marcado se queda aunque se busque otra cosa.
        elementos = leido.dias.flatMap(\.elementos)
    }

    private func anadir() {
        let aviso = m.mesa.anadirACelda(base: celda.base, fila: celda.fila, prop: celda.prop, uids: elegidos,
                                        locale: Lengua.catalogo.etiqueta())
        UINotificationFeedbackGenerator().notificationOccurred(aviso == nil ? .error : .success)
        hecho()
        cerrar()
        CuadrosIPad.avisar(aviso ?? Lengua.t("mesa-no-se-pudo-anadir"))
    }
}

/// Elegida la base: filas nuevas o una de las suyas.
private struct FilasDeLaBase: View {
    let titulo: String
    let cuantos: Int
    let leer: () -> [FilaEnlazadaMac]
    /// La fila elegida; nada, filas nuevas.
    let elegir: (String?) -> Void
    @State private var filas: [FilaEnlazadaMac] = []
    @State private var buscado = ""

    private var vistas: [FilaEnlazadaMac] {
        let q = buscado.trimmingCharacters(in: .whitespaces)
        guard !q.isEmpty else { return filas }
        return filas.filter { $0.titulo.range(of: q, options: [.caseInsensitive, .diacriticInsensitive]) != nil }
    }

    var body: some View {
        List {
            if buscado.isEmpty {
                Section {
                    Button { elegir(nil) } label: {
                        Label(Lengua.t("mesa-n-filas-nuevas", ["d1": cuantos]), systemImage: "plus")
                    }
                } footer: { Text(Lengua.t("mesa-explica-filas-nuevas")) }
            }
            if !vistas.isEmpty {
                Section {
                    ForEach(vistas, id: \.id) { f in
                        Button { elegir(f.id) } label: {
                            Text(verbatim: f.titulo.isEmpty ? Lengua.t("col-sin-nombre") : f.titulo)
                                .foregroundStyle(Paleta.v2.texto).lineLimit(2)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                    }
                } header: { Text(Lengua.t("mesa-a-fila-existente")) } footer: { Text(Lengua.t("mesa-explica-fila-existente")) }
            }
        }
        .navigationTitle(titulo)
        .navigationBarTitleDisplayMode(.inline)
        .searchable(text: $buscado, prompt: Lengua.t("col-buscar"))
        .onAppear { filas = leer() }
    }
}

/// El aviso de abajo de la Mesa, unos segundos.
struct AvisoDeMesa: View {
    @ObservedObject var m: ModeloMesa

    var body: some View {
        if let a = m.aviso {
            Text(verbatim: a)
                .font(.system(size: 14))
                .foregroundStyle(Paleta.v2.texto)
                .multilineTextAlignment(.center)
                .padding(.horizontal, 16).padding(.vertical, 10)
                .cristal(Capsule())
                .padding(.horizontal, 16)
                .allowsHitTesting(false)
        }
    }
}

// MARK: - Miniaturas

/// La foto o la primera pagina; si no hay, el icono de su formato (el mismo
/// de toda la app).
private struct MiniaturaDelInbox: View {
    let e: ElementoInboxMac
    let mesa: MesaMac
    let lado: CGFloat
    @State private var imagen: UIImage?

    var body: some View {
        ZStack {
            Paleta.v2.caja
            if let imagen {
                Color.clear.overlay { Image(uiImage: imagen).resizable().scaledToFill() }.clipped()
            } else if e.tipo == "enlace" {
                Image(systemName: "link").font(.system(size: lado * 0.35)).foregroundStyle(Paleta.v2.gris)
            } else {
                IconoDeFormato(archivo: archivo, lado: lado * 0.6)
            }
        }
        .task(id: e.uid) { imagen = await MiniaturasDelInbox.cargar(e, mesa: mesa, lado: lado) }
        .accessibilityHidden(true)
    }

    /// El nombre, con su extension aunque el titulo no la lleve.
    private var archivo: String {
        let punto = "." + e.extension.lowercased()
        return e.extension.isEmpty || e.nombre.lowercased().hasSuffix(punto) ? e.nombre : e.nombre + punto
    }
}

@MainActor
enum MiniaturasDelInbox {
    private static let guardadas: NSCache<NSString, UIImage> = {
        let c = NSCache<NSString, UIImage>()
        c.countLimit = 400
        return c
    }()

    static func cargar(_ e: ElementoInboxMac, mesa: MesaMac, lado: CGFloat) async -> UIImage? {
        guard e.tipo != "enlace", e.tipo != "audio" else { return nil }
        let clave = "\(e.uid)@\(Int(lado))"
        if let i = guardadas.object(forKey: clave as NSString) { return i }
        let (chat, mensaje) = (e.chat, e.mensaje)
        let ruta = await Task.detached(priority: .utility) { mesa.rutaDelInbox(chat: chat, mensaje: mensaje) }.value
        guard let ruta else { return nil }
        return await deRuta(ruta, clave: clave, lado: lado)
    }

    /// La de un archivo, guardada con las demas.
    static func deRuta(_ ruta: String, clave: String, lado: CGFloat) async -> UIImage? {
        if let i = guardadas.object(forKey: clave as NSString) { return i }
        guard FileManager.default.fileExists(atPath: ruta) else { return nil }
        let pedido = QLThumbnailGenerator.Request(fileAt: URL(fileURLWithPath: ruta), size: CGSize(width: lado, height: lado),
                                                  scale: UIScreen.main.scale, representationTypes: .thumbnail)
        guard let r = try? await QLThumbnailGenerator.shared.generateBestRepresentation(for: pedido) else { return nil }
        let i = r.uiImage
        guardadas.setObject(i, forKey: clave as NSString)
        return i
    }
}
