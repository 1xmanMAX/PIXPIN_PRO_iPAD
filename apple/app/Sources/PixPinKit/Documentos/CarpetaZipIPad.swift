// **Un ZIP como mini carpeta** (Windows `carpeta_zip.rs`, Android 0.236,
// Mac f5c2f63): el arbol del ZIP, su plano principal (un eTransmit) arriba,
// y cada archivo se abre en su visor de PinDesk (lo saca en la cache con
// todo lo demas, para que encuentre sus referencias); «Guardar» uno o
// «Sacar todo…» a Archivos. Las defensas (zip-slip, bombas, contrasena)
// son del nucleo (`zip_del_chat.rs`).
//
// Va a pantalla completa con la barra comun de los visores; abrir un archivo
// la cierra y lo abre en su visor, y guardar va por el selector de Archivos.

import PixPinCore
import SwiftUI
import UIKit

@MainActor
final class CarpetaZip: ObservableObject {
    @Published private(set) var indice: IndiceZip?
    @Published private(set) var aviso: String?
    @Published private(set) var trabajando = false
    @Published var carpeta = ""
    let url: URL
    private let nucleo: Nucleo
    /// Cierra la hoja (al abrir un archivo en su visor).
    private var cerrar: (() -> Void)?

    private init(url: URL, nucleo: Nucleo) {
        self.url = url
        self.nucleo = nucleo
    }

    /// Abre la mini carpeta de `url` en una hoja.
    static func abrir(_ url: URL, nucleo: Nucleo) {
        let m = CarpetaZip(url: url, nucleo: nucleo)
        _ = ArribaUIKit.presentar(estilo: .fullScreen) { cerrar in
            VistaCarpetaZip(m: m, cerrar: cerrar)
            .background(Color(uiColor: TonoDelVisor.papel).ignoresSafeArea())
            .environmentObject(Navegacion.compartida)
            .onAppear { m.cerrar = cerrar }
        }
        m.leer()
    }

    private func leer() {
        let (n, ruta) = (nucleo, url.path)
        trabajando = true
        Task {
            let r = await Task.detached(priority: .userInitiated) { Result { try n.indiceZip(ruta: ruta) } }.value
            trabajando = false
            switch r {
            case let .success(i): indice = i
            case let .failure(e): aviso = Lengua.t("zip-no-se-lee", ["motivo": "\(e)"])
            }
        }
    }

    var enLaCarpeta: [EntradaZip] {
        (indice?.entradas ?? []).filter { $0.padre == carpeta && !$0.nombre.isEmpty }
            .sorted { ($0.carpeta ? 0 : 1, $0.nombre.lowercased()) < ($1.carpeta ? 0 : 1, $1.nombre.lowercased()) }
    }

    var archivos: Int { (indice?.entradas ?? []).filter { !$0.carpeta }.count }

    func entrar(_ e: EntradaZip) {
        if e.carpeta { carpeta = e.ruta.hasSuffix("/") ? String(e.ruta.dropLast()) : e.ruta } else { abrir(e) }
    }

    func subir() {
        carpeta = carpeta.split(separator: "/").dropLast().joined(separator: "/")
    }

    /// **Abre un archivo** en su visor (plano, 3D, PDF, Word...).
    func abrir(_ e: EntradaZip) {
        let (n, ruta, entrada) = (nucleo, url.path, e.ruta)
        trabajando = true
        aviso = Lengua.t("zip-abriendo")
        Task {
            let r = await Task.detached(priority: .userInitiated) { Result { try n.sacarDeZip(ruta: ruta, entrada: entrada) } }.value
            trabajando = false
            aviso = nil
            switch r {
            case let .success(p):
                cerrar?()
                let u = URL(fileURLWithPath: p)
                // Una vuelta despues: que la hoja ya se haya ido.
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) {
                    MainActor.assumeIsolated { Navegacion.compartida.abrirFichero(u, titulo: e.nombre) }
                }
            case let .failure(f):
                aviso = Lengua.t("zip-no-se-lee", ["motivo": "\(f)"])
            }
        }
    }

    /// Guarda uno, o todo (`nil`), en Archivos: se saca a una carpeta de
    /// paso y se ofrece con el selector.
    func guardar(_ e: EntradaZip?) {
        let lista = e.map { [$0] } ?? (indice?.entradas ?? []).filter { !$0.carpeta }
        guard !lista.isEmpty else { return }
        let (n, ruta) = (nucleo, url.path)
        let nombre = (url.lastPathComponent as NSString).deletingPathExtension
        let paso = FileManager.default.temporaryDirectory
            .appendingPathComponent("PinDeskZip-\(UUID().uuidString)", isDirectory: true)
            .appendingPathComponent(nombre, isDirectory: true)
        trabajando = true
        Task {
            try? FileManager.default.createDirectory(at: paso, withIntermediateDirectories: true)
            var sacados: [String] = []
            for x in lista {
                let r = await Task.detached(priority: .userInitiated) {
                    try? n.guardarDeZip(ruta: ruta, entrada: x.ruta, destino: paso.path)
                }.value
                if let r { sacados.append(r) }
            }
            trabajando = false
            guard !sacados.isEmpty else { return }
            // Uno, tal cual; todo, la carpeta con su arbol.
            let urls = e == nil ? [paso] : sacados.map { URL(fileURLWithPath: $0) }
            let selector = UIDocumentPickerViewController(forExporting: urls, asCopy: true)
            ArribaUIKit.presentar(selector)
            aviso = Lengua.t("zip-sacado", ["ruta": e == nil ? nombre : (sacados.last.map { ($0 as NSString).lastPathComponent } ?? "")])
        }
    }
}

/// «Sacar todo…» a Archivos, en la barra.
private struct BotonSacarDelZip: View {
    @ObservedObject var m: CarpetaZip

    var body: some View {
        Button { m.guardar(nil) } label: { IconoDeBarra("square.and.arrow.down") }
            .disabled(m.indice == nil || m.trabajando)
            .help(Lengua.t("zip-sacar-todo"))
            .accessibilityLabel(Lengua.t("zip-sacar-todo"))
    }
}

struct VistaCarpetaZip: View {
    @ObservedObject var m: CarpetaZip
    let cerrar: () -> Void
    @StateObject private var quietud = QuietudDelVisor()

    var body: some View {
        List(m.enLaCarpeta, id: \.ruta) { e in
            Button { m.entrar(e) } label: {
                HStack {
                    if e.carpeta {
                        Image(systemName: "folder.fill").font(.title2).foregroundStyle(.yellow).frame(width: 30)
                    } else {
                        IconoDeFormato(archivo: e.nombre, lado: 30)
                    }
                    Text(e.nombre).lineLimit(1).foregroundStyle(.primary)
                    if e.cifrada { Text(Lengua.t("zip-con-contrasena")).font(.caption).foregroundStyle(.orange) }
                    Spacer()
                    if !e.carpeta {
                        Text(ByteCountFormatter.string(fromByteCount: Int64(e.tamano), countStyle: .file))
                            .font(.caption).foregroundStyle(.secondary)
                    }
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .contextMenu {
                if !e.carpeta {
                    Button { m.abrir(e) } label: { Label("Abrir", systemImage: "eye") }
                    Button { m.guardar(e) } label: { Label("Guardar en Archivos…", systemImage: "square.and.arrow.down") }
                }
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .onScrollPhaseChange { _, fase in
            if fase != .idle { quietud.movido() }
        }
        .onScrollGeometryChange(for: CGFloat.self, of: { $0.contentOffset.y }) { _, _ in
            if quietud.moviendo { quietud.movido() }
        }
        .overlay {
            if m.enLaCarpeta.isEmpty, m.indice != nil {
                Text(Lengua.t("zip-vacia")).foregroundStyle(.secondary)
            }
        }
        .safeAreaInset(edge: .bottom) { pie.seVaAlMoverse(quietud.moviendo) }
        .modifier(BarrasDeFilas(quietud: quietud) {
            BarraVisorIPad(tipo: "ZIP", icono: "doc.zipper", titulo: m.url.lastPathComponent,
                           archivo: m.url.lastPathComponent, alCerrar: cerrar, nocheEnMas: false) {
                BotonSacarDelZip(m: m)
                ShareLink(item: m.url) { IconoDeBarra("square.and.arrow.up") }
                    .accessibilityLabel("Compartir")
            }
            cabecera
        })
    }

    /// Donde se esta, cuantos hay y el plano principal.
    private var cabecera: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                if !m.carpeta.isEmpty {
                    Button { m.subir() } label: { Image(systemName: "chevron.left") }.buttonStyle(.borderless)
                }
                if !m.carpeta.isEmpty { Text(m.carpeta).font(.headline).lineLimit(1) }
                Spacer()
                Text(Lengua.t("zip-carpeta", ["n": m.archivos])).font(.caption).foregroundStyle(.secondary)
            }
            if m.carpeta.isEmpty, let p = m.indice?.principal,
               let e = m.indice?.entradas.first(where: { $0.ruta == p }) {
                Button { m.abrir(e) } label: {
                    Label("\(Lengua.t("zip-plano-principal")): \(e.nombre)", systemImage: "star.fill")
                }
                .buttonStyle(.borderless)
            }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
    }

    @ViewBuilder private var pie: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let o = m.indice?.omitidas, !o.isEmpty {
                Text(Lengua.t("zip-omitidas", ["n": o.count])).font(.caption).foregroundStyle(.orange)
            }
            if m.trabajando || m.aviso != nil {
                HStack {
                    if m.trabajando { ProgressView().controlSize(.small) }
                    if let a = m.aviso { Text(a).font(.caption).foregroundStyle(.secondary).lineLimit(2) }
                }
            }
        }
        .padding(.horizontal, 14)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
