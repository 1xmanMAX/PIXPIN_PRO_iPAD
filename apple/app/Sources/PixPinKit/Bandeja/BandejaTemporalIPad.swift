// La bandeja temporal (Windows 0.25.21, `apps/pindesk/src/bandeja_temporal`;
// Mac 7a8fe903, `Bandeja/BandejaTemporal.swift`): un estante de todo PinDesk
// donde se guarda lo que se quiere tener a mano para llevarlo a otro sitio.
//
// En el iPad y el iPhone es una hoja (⌃⌥B con teclado, o «⋯ › Bandeja»):
// - Entra solo: cada captura al copiarla, guardarla o fijarla
//   (`BandejaTemporal.guardarCaptura`, desde `EditorCapturaIPad`), salvo
//   sacar el texto.
// - Entra soltandolo encima (ficheros, imagenes y textos de otra app en
//   Split View), pegando o eligiendolo en Archivos.
// - Sale arrastrandolo a otra app; tocar abre Vista Rapida; mantener:
//   abrir, copiar, compartir, fijar, quitar y vaciar el historial.
//
// Lo puro (historial, limites con limpieza, `bandeja.json`) lo lleva el
// nucleo (`pindesk_bandeja`), en `<datos>/bandeja`, como Windows y el Mac.

import PixPinCore
import QuickLook
import QuickLookThumbnailing
import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// Lo que ve la hoja y lo que la hace cambiar.
@MainActor
final class BandejaTemporal: ObservableObject {
    static let compartida = BandejaTemporal()
    @Published private(set) var elementos: [ElementoBandeja] = []
    @Published var aviso: String?
    /// La hoja a la vista (la pone ⌃⌥B o el menu «⋯»).
    @Published var abierta = false
    /// Seleccionando (Windows 0.25.22): tocar marca en vez de abrir.
    @Published var seleccionando = false
    @Published var elegidos: Set<UInt64> = []

    private var nucleo: Nucleo? { CapturadorIPad.compartido.almacen?.nucleo }

    /// ⌃⌥B: la abre o la cierra.
    static func alternar() {
        compartida.abierta.toggle()
    }

    func releer() {
        guard let nucleo else { return }
        Task {
            let v = await Task.detached(priority: .utility) { nucleo.bandeja() }.value
            elementos = v
        }
    }

    /// **Una captura entra sola**, fuera del hilo principal.
    static func guardarCaptura(_ imagen: CGImage) {
        guard let nucleo = compartida.nucleo else { return }
        let nombre = BandejaTemporal.nombre("btemp-nombre-captura", ext: "png")
        Task {
            _ = await Task.detached(priority: .utility) {
                guard let png = UIImage(cgImage: imagen).pngData() else { return }
                _ = try? nucleo.bandejaGuardarBytes(nombre: nombre, datos: png, origen: "captura")
            }.value
            compartida.releer()
        }
    }

    /// `alAcabar`, cuando ya estan copiados (para soltar el permiso de los
    /// que vienen de Archivos).
    func guardar(ficheros: [URL], origen: String = "soltado", alAcabar: (() -> Void)? = nil) {
        guard let nucleo, !ficheros.isEmpty else { alAcabar?(); return }
        let rutas = ficheros.map(\.path)
        Task {
            _ = await Task.detached(priority: .utility) {
                for r in rutas { _ = try? nucleo.bandejaGuardarFichero(ruta: r, origen: origen) }
            }.value
            alAcabar?()
            decir(Lengua.t("btemp-guardado"))
            releer()
        }
    }

    func guardar(datos: Data, nombre: String) {
        guard let nucleo else { return }
        Task {
            _ = await Task.detached(priority: .utility) {
                _ = try? nucleo.bandejaGuardarBytes(nombre: nombre, datos: datos, origen: "soltado")
            }.value
            decir(Lengua.t("btemp-guardado"))
            releer()
        }
    }

    /// Lo que haya en el portapapeles: una imagen, un texto o un enlace.
    func pegar() {
        let pb = UIPasteboard.general
        if let img = pb.image, let png = img.pngData() {
            guardar(datos: png, nombre: BandejaTemporal.nombre("btemp-nombre-imagen", ext: "png"))
        } else if let url = pb.url, url.isFileURL {
            guardar(ficheros: [url])
        } else if let s = pb.string ?? pb.url?.absoluteString,
                  !s.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty, let nucleo {
            // Un texto entra como en Windows: con sus primeras palabras.
            Task {
                _ = await Task.detached(priority: .utility) {
                    try? nucleo.bandejaGuardarTexto(texto: s, origen: "copiado")
                }.value
                decir(Lengua.t("btemp-guardado"))
                releer()
            }
        }
    }

    /// «Limpiar» (Windows 0.25.22): lo pasado de los limites y las copias
    /// que ya no estan.
    func limpiar() {
        let n = (try? nucleo?.bandejaLimpiar()) ?? 0
        decir(Lengua.t("btemp-quitadas-n", ["n": Int(n)]))
        releer()
    }

    func elegir(_ e: ElementoBandeja) {
        if elegidos.contains(e.id) { elegidos.remove(e.id) } else { elegidos.insert(e.id) }
    }

    func terminarSeleccion() {
        seleccionando = false
        elegidos = []
    }

    private var losElegidos: [ElementoBandeja] { elementos.filter { elegidos.contains($0.id) } }

    /// Copia los elegidos: una imagen sola, como imagen; varios, sus ficheros.
    func copiarElegidos() {
        let v = losElegidos
        guard !v.isEmpty else { return }
        if v.count == 1, v[0].rutas.count <= 1 {
            copiar(v[0])
        } else {
            UIPasteboard.general.urls = v.flatMap(\.rutas).map { URL(fileURLWithPath: $0) }
            UINotificationFeedbackGenerator().notificationOccurred(.success)
            decir(Lengua.t("btemp-copiadas-n", ["n": v.count]))
        }
        terminarSeleccion()
    }

    func quitarElegidos() {
        let v = losElegidos
        for e in v { _ = try? nucleo?.bandejaQuitar(id: e.id) }
        decir(Lengua.t("btemp-quitadas-n", ["n": v.count]))
        terminarSeleccion()
        releer()
    }

    func quitar(_ e: ElementoBandeja) {
        _ = try? nucleo?.bandejaQuitar(id: e.id)
        decir(Lengua.t("btemp-quitada"))
        releer()
    }

    func fijar(_ e: ElementoBandeja) {
        _ = try? nucleo?.bandejaFijar(id: e.id, si: !e.fijado)
        decir(Lengua.t(e.fijado ? "btemp-desfijada" : "btemp-fijada"))
        releer()
    }

    func vaciar() {
        let n = (try? nucleo?.bandejaVaciar()) ?? 0
        decir(Lengua.t("btemp-vaciada", ["n": Int(n)]))
        releer()
    }

    /// Una imagen va como imagen; lo demas, con su tipo (o su texto).
    func copiar(_ e: ElementoBandeja) {
        let url = URL(fileURLWithPath: e.ruta)
        let pb = UIPasteboard.general
        if e.tipo == "grupo" {
            // Una tanda de capturas: todas sus imagenes.
            pb.images = e.rutas.compactMap { UIImage(contentsOfFile: $0) }
        } else if e.tipo == "imagen", let img = UIImage(contentsOfFile: e.ruta) {
            pb.image = img
        } else if e.tipo == "texto", let s = try? String(contentsOf: url, encoding: .utf8) {
            pb.string = s
        } else if let d = try? Data(contentsOf: url),
                  let tipo = UTType(filenameExtension: url.pathExtension) {
            pb.setData(d, forPasteboardType: tipo.identifier)
        } else {
            pb.url = url
        }
        UINotificationFeedbackGenerator().notificationOccurred(.success)
        decir(Lengua.t("btemp-copiado"))
    }

    private func decir(_ texto: String) {
        aviso = texto
        Task {
            try? await Task.sleep(for: .seconds(3))
            if aviso == texto { aviso = nil }
        }
    }

    /// «Captura 13-12 10.42.05.png»: el nombre de algo que entra sin fichero.
    nonisolated static func nombre(_ clave: String, ext: String) -> String {
        let f = DateFormatter()
        f.dateFormat = "dd-MM HH.mm.ss"
        return Lengua.t(clave, ["cuando": f.string(from: Date())]) + ".\(ext)"
    }
}

/// La hoja de la bandeja: en el iPhone ocupa la pantalla (o la mitad); en
/// el iPad, la hoja de siempre.
struct VistaBandejaTemporal: View {
    @ObservedObject var bandeja: BandejaTemporal
    @Environment(\.dismiss) private var cerrar
    @State private var soltando = false
    @State private var preguntandoVaciar = false
    @State private var eligiendo = false
    @State private var viendo: URL?
    /// Lo que se hojea en Vista Rapida (un grupo, todas sus capturas).
    @State private var hojeando: [URL] = []

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                if bandeja.elementos.isEmpty {
                    Spacer()
                    Image(systemName: "tray.and.arrow.down").font(.largeTitle).foregroundStyle(.tertiary)
                    Text(Lengua.t("btemp-vacia"))
                        .multilineTextAlignment(.center).foregroundStyle(.secondary)
                        .padding()
                    Spacer()
                } else {
                    List {
                        Section {
                            ForEach(bandeja.elementos, id: \.id) { e in
                                FilaBandeja(e: e, bandeja: bandeja) {
                                    hojeando = (e.rutas.isEmpty ? [e.ruta] : e.rutas).map { URL(fileURLWithPath: $0) }
                                    viendo = hojeando.first
                                }
                            }
                        } header: {
                            Text(Lengua.t("btemp-historial", ["n": bandeja.elementos.count]))
                        }
                    }
                    .listStyle(.plain)
                }
                Divider()
                if bandeja.seleccionando {
                    // Lo de los elegidos, abajo (Windows 0.25.22).
                    HStack {
                        Button(Lengua.t("btemp-copiar-n", ["n": bandeja.elegidos.count])) { bandeja.copiarElegidos() }
                            .disabled(bandeja.elegidos.isEmpty)
                        Spacer()
                        Button(Lengua.t("btemp-quitar-n", ["n": bandeja.elegidos.count]), role: .destructive) {
                            bandeja.quitarElegidos()
                        }
                        .disabled(bandeja.elegidos.isEmpty)
                    }
                    .padding(.horizontal, 16).padding(.vertical, 10)
                }
                Text(bandeja.aviso ?? Lengua.t("btemp-pista"))
                    .font(.caption).foregroundStyle(.secondary)
                    .lineLimit(2)
                    .multilineTextAlignment(.center)
                    .padding(8)
            }
            .navigationTitle(Lengua.t("btemp-titulo"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(Lengua.t("pin-cerrar")) { cerrar() }
                }
                ToolbarItem(placement: .primaryAction) {
                    if bandeja.seleccionando {
                        Button(Lengua.t("btemp-listo")) { bandeja.terminarSeleccion() }.bold()
                    } else {
                        menu
                    }
                }
            }
        }
        .overlay {
            if soltando {
                RoundedRectangle(cornerRadius: 12)
                    .strokeBorder(Color.accentColor, style: StrokeStyle(lineWidth: 2, dash: [6]))
                    .padding(6)
                    .allowsHitTesting(false)
            }
        }
        .onDrop(of: [.image, .plainText, .item], isTargeted: $soltando, perform: soltar)
        .confirmationDialog(Lengua.t("btemp-vaciar-pregunta"), isPresented: $preguntandoVaciar,
                            titleVisibility: .visible) {
            Button(Lengua.t("btemp-vaciar"), role: .destructive) { bandeja.vaciar() }
        }
        .fileImporter(isPresented: $eligiendo, allowedContentTypes: [.item],
                      allowsMultipleSelection: true) { r in
            guard case .success(let urls) = r else { return }
            // Los de Archivos van con permiso: se suelta al acabar de copiarlos.
            let dentro = urls.filter { $0.startAccessingSecurityScopedResource() }
            bandeja.guardar(ficheros: urls, origen: "archivo") {
                dentro.forEach { $0.stopAccessingSecurityScopedResource() }
            }
        }
        .quickLookPreview($viendo, in: hojeando)
        .presentationDetents([.medium, .large])
        .onAppear { bandeja.releer() }
    }

    /// «⋯»: pegar, de Archivos, seleccionar, limpiar y vaciar.
    private var menu: some View {
        Menu {
            Button { bandeja.pegar() } label: {
                Label(Lengua.t("nota-md-pegar"), systemImage: "doc.on.clipboard")
            }
            Button { eligiendo = true } label: {
                Label(Lengua.t("btemp-guardar-aqui"), systemImage: "folder")
            }
            Divider()
            Button { bandeja.seleccionando = true } label: {
                Label(Lengua.t("btemp-seleccionar"), systemImage: "checkmark.circle")
            }
            .disabled(bandeja.elementos.isEmpty)
            Button { bandeja.limpiar() } label: {
                Label(Lengua.t("btemp-limpiar"), systemImage: "sparkles")
            }
            .disabled(bandeja.elementos.isEmpty)
            Button(role: .destructive) { preguntandoVaciar = true } label: {
                Label(Lengua.t("btemp-vaciar"), systemImage: "trash")
            }
            .disabled(bandeja.elementos.allSatisfy(\.fijado))
        } label: {
            Image(systemName: "ellipsis.circle")
        }
        .accessibilityLabel(Lengua.t("v2menus-mas"))
    }

    /// Imagenes (a PNG), textos (a .txt) y cualquier fichero (copiado antes
    /// de que el sistema borre su copia temporal).
    private func soltar(_ proveedores: [NSItemProvider]) -> Bool {
        var algo = false
        for p in proveedores {
            if p.canLoadObject(ofClass: UIImage.self), !p.hasItemConformingToTypeIdentifier(UTType.pdf.identifier) {
                algo = true
                _ = p.loadObject(ofClass: UIImage.self) { obj, _ in
                    guard let img = obj as? UIImage, let png = img.pngData() else { return }
                    let nombre = BandejaTemporal.nombre("btemp-nombre-imagen", ext: "png")
                    Task { @MainActor in bandeja.guardar(datos: png, nombre: nombre) }
                }
            } else if p.hasItemConformingToTypeIdentifier(UTType.plainText.identifier),
                      !p.hasItemConformingToTypeIdentifier(UTType.fileURL.identifier) {
                algo = true
                _ = p.loadObject(ofClass: NSString.self) { obj, _ in
                    guard let s = obj as? String, let d = s.data(using: .utf8) else { return }
                    let nombre = BandejaTemporal.nombre("btemp-nombre-texto", ext: "txt")
                    Task { @MainActor in bandeja.guardar(datos: d, nombre: nombre) }
                }
            } else if let tipo = p.registeredTypeIdentifiers.first {
                algo = true
                let sugerido = p.suggestedName
                _ = p.loadFileRepresentation(forTypeIdentifier: tipo) { url, _ in
                    guard let url else { return }
                    // La copia del sistema se borra al volver: se lee ya.
                    guard let d = try? Data(contentsOf: url) else { return }
                    var nombre = sugerido ?? url.deletingPathExtension().lastPathComponent
                    if !url.pathExtension.isEmpty, (nombre as NSString).pathExtension.isEmpty {
                        nombre += "." + url.pathExtension
                    }
                    Task { @MainActor in bandeja.guardar(datos: d, nombre: nombre) }
                }
            }
        }
        return algo
    }
}

/// Una fila: miniatura, nombre, de donde vino y cuando. Se arrastra fuera.
private struct FilaBandeja: View {
    let e: ElementoBandeja
    @ObservedObject var bandeja: BandejaTemporal
    let abrir: () -> Void
    @State private var miniatura: UIImage?

    /// La primera (de un grupo, su primera captura).
    private var url: URL { URL(fileURLWithPath: e.rutas.first ?? e.ruta) }

    var body: some View {
        HStack(spacing: 10) {
            if bandeja.seleccionando {
                Image(systemName: elegido ? "checkmark.circle.fill" : "circle")
                    .font(.title3)
                    .foregroundStyle(elegido ? Color.accentColor : .secondary)
            }
            Group {
                if let miniatura {
                    Image(uiImage: miniatura).resizable().scaledToFill()
                } else if ["pdf", "archivo", "otro"].contains(e.tipo) || icono == "doc",
                          FormatoDeArchivo.extensionDe(url.lastPathComponent) != nil {
                    IconoDeFormato(archivo: url.lastPathComponent, lado: 36)
                } else {
                    Image(systemName: icono).font(.title3).foregroundStyle(.secondary)
                }
            }
            .frame(width: 44, height: 44)
            .background(Color.primary.opacity(0.05))
            .clipShape(RoundedRectangle(cornerRadius: 7))
            .overlay(alignment: .bottomTrailing) {
                // Una tanda de capturas: cuantas (Windows 0.25.22).
                if e.tipo == "grupo" {
                    Text("\(e.rutas.count)")
                        .font(.caption2.bold()).foregroundStyle(.white)
                        .padding(.horizontal, 4)
                        .background(Color.accentColor, in: Capsule())
                }
            }
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 4) {
                    if e.fijado { Image(systemName: "pin.fill").font(.caption2).foregroundStyle(.orange) }
                    Text(titulo).lineLimit(1).truncationMode(.middle)
                }
                Text(subtitulo).font(.caption).foregroundStyle(.secondary).lineLimit(1)
            }
            Spacer(minLength: 0)
        }
        .contentShape(Rectangle())
        .listRowBackground(elegido ? Color.accentColor.opacity(0.15) : nil)
        .onTapGesture { if bandeja.seleccionando { bandeja.elegir(e) } else { abrir() } }
        .onDrag { NSItemProvider(contentsOf: url) ?? NSItemProvider() }
        .swipeActions(edge: .trailing) {
            Button(role: .destructive) { bandeja.quitar(e) } label: {
                Label(Lengua.t("btemp-quitar"), systemImage: "trash")
            }
        }
        .swipeActions(edge: .leading) {
            Button { bandeja.fijar(e) } label: {
                Label(Lengua.t(e.fijado ? "btemp-desfijar" : "btemp-fijar"),
                      systemImage: e.fijado ? "pin.slash" : "pin")
            }
            .tint(.orange)
        }
        .contextMenu {
            Button(action: abrir) { Label(Lengua.t("btemp-abrir"), systemImage: "eye") }
            Button { bandeja.copiar(e) } label: { Label(Lengua.t("btemp-copiar"), systemImage: "doc.on.doc") }
            ShareLink(item: url) { Label(Lengua.t("chat-compartir"), systemImage: "square.and.arrow.up") }
            Divider()
            Button { bandeja.fijar(e) } label: {
                Label(Lengua.t(e.fijado ? "btemp-desfijar" : "btemp-fijar"),
                      systemImage: e.fijado ? "pin.slash" : "pin")
            }
            Button(role: .destructive) { bandeja.quitar(e) } label: {
                Label(Lengua.t("btemp-quitar"), systemImage: "trash")
            }
        }
        .task(id: e.id) { await cargarMiniatura() }
    }

    private var elegido: Bool { bandeja.elegidos.contains(e.id) }

    /// Un texto copiado ensena sus primeras palabras; un grupo, cuantas.
    private var titulo: String {
        if e.tipo == "grupo" { return Lengua.t("btemp-tanda-n", ["n": e.rutas.count]) }
        if let x = e.extracto, !x.isEmpty { return x }
        return e.nombre
    }

    private var icono: String {
        switch e.tipo {
        case "imagen": "photo"
        case "grupo": "photo.stack"
        case "texto": "doc.text"
        case "carpeta": "folder"
        case "video": "film"
        case "pdf": "doc.richtext"
        default: "doc"
        }
    }

    private var subtitulo: String {
        let origen = Lengua.t("btemp-origen-\(e.origen)")
        let cuando = Date(timeIntervalSince1970: Double(e.usadoMs) / 1000)
            .formatted(date: .abbreviated, time: .shortened)
        if e.bytes > 0 {
            return "\(origen) · \(cuando) · " + ByteCountFormatter.string(fromByteCount: Int64(e.bytes), countStyle: .file)
        }
        return "\(origen) · \(cuando)"
    }

    private func cargarMiniatura() async {
        let pedido = QLThumbnailGenerator.Request(fileAt: url, size: CGSize(width: 88, height: 88),
                                                  scale: UIScreen.main.scale, representationTypes: .thumbnail)
        if let r = try? await QLThumbnailGenerator.shared.generateBestRepresentation(for: pedido) {
            miniatura = r.uiImage
        }
    }
}
