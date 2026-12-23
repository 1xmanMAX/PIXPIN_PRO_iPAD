// **La IA de las bases** (Windows d0228840 y 2463b87b, Mac 88ef0508): de un
// texto, una foto, un PDF o un documento escaneado, las filas; o los valores
// que faltan en las que hay. Se propone, se revisa (descartar, recuperar,
// escribir un valor a mano) y solo al confirmar se escribe, en un solo paso
// de deshacer. El nucleo es `MesaMac.ia_*`.

import PDFKit
import PhotosUI
import PixPinCore
import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// Lo pedido: crear filas (sin `filas`) o rellenar lo vacio de esas.
struct PeticionDeFilas: Identifiable {
    let id = UUID()
    let base: String
    let filas: [String]
    var rellenar: Bool { !filas.isEmpty }
}

struct HojaIaIPad: View {
    let peticion: PeticionDeFilas
    @ObservedObject var m: ModeloMesa

    @State private var texto = ""
    @State private var archivo: URL?
    /// Lo copiado aqui (una foto, un escaneo), para tirarlo al cerrar.
    @State private var carpetas: [URL] = []
    @State private var pensando = false
    @State private var propuesta: PropuestaIaMac?
    @State private var fallo: String?
    /// El valor que se escribe a mano.
    @State private var editando: Valor?
    @State private var escrito = ""
    @State private var foto: PhotosPickerItem?
    @State private var eligiendo = false
    @State private var escaneando = false
    @Environment(\.dismiss) private var cerrar

    private struct Valor: Identifiable {
        let clave: UInt32
        let prop: String
        let nombre: String
        var id: String { "\(clave)#\(prop)" }
    }

    init(peticion: PeticionDeFilas, m: ModeloMesa) {
        self.peticion = peticion
        self.m = m
        // La clave y la red, antes de preguntar si se puede usar.
        LlaveroDelSistema.instalar()
        TransporteHttps.instalar()
    }

    private var locale: String { Lengua.catalogo.etiqueta() }
    /// El motor elegido en Ajustes › Asistente.
    private var motor: String { (try? m.nucleo?.ajustes())?.asistenteMotor ?? "" }

    var body: some View {
        NavigationStack {
            contenido
                .navigationTitle(Lengua.t(peticion.rellenar ? "col-ia-titulo-rellenar" : "col-ia-crear"))
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button(Lengua.t("col-win-cancelar")) { cerrar() }
                    }
                    ToolbarItem(placement: .confirmationAction) { accion }
                }
        }
        .interactiveDismissDisabled(pensando || propuesta != nil)
        .onDisappear {
            m.mesa.iaCancelar()
            m.mesa.iaCerrar()
            for c in carpetas { try? FileManager.default.removeItem(at: c) }
        }
        .alert(editando?.nombre ?? "", isPresented: Binding(get: { editando != nil }, set: { if !$0 { editando = nil } }),
               presenting: editando) { v in
            TextField("", text: $escrito)
            Button(Lengua.t("col-aplicar")) {
                if let n = m.mesa.iaEditar(clave: v.clave, prop: v.prop, texto: escrito, locale: locale) { propuesta = n }
            }
            Button(Lengua.t("col-win-cancelar"), role: .cancel) {}
        }
    }

    @ViewBuilder private var accion: some View {
        if let p = propuesta {
            Button(p.boton, action: confirmar).disabled(p.porEscribir == 0)
        } else if !pensando, m.mesa.iaDisponible(motor: motor).estado == "lista" {
            let vacio = texto.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            Button(Lengua.t(peticion.rellenar ? "col-ia-proponer-valores" : "col-ia-proponer"), action: proponer)
                .disabled(!peticion.rellenar && archivo == nil && vacio)
        }
    }

    @ViewBuilder private var contenido: some View {
        if let p = propuesta {
            revision(p)
        } else if pensando {
            espera
        } else {
            origen
        }
    }

    // MARK: El origen

    @ViewBuilder private var origen: some View {
        let d = m.mesa.iaDisponible(motor: motor)
        switch d.estado {
        case "sin-conexion":
            ContentUnavailableView(Lengua.t("col-ia-sin-conexion"), systemImage: "wifi.slash",
                                   description: Text(Lengua.t("col-ia-sin-conexion-expl")))
        case "sin-clave":
            ContentUnavailableView(Lengua.t("col-ia-sin-clave"), systemImage: "key",
                                   description: Text(Lengua.t("col-ia-sin-clave-expl", ["d1": d.servicio])))
        default:
            Form {
                Section {
                    if let a = archivo {
                        HStack {
                            Label(a.lastPathComponent, systemImage: esPdf(a) ? "doc.richtext" : "photo").lineLimit(1)
                            Spacer()
                            Button { archivo = nil } label: { Image(systemName: "xmark.circle.fill") }
                                .buttonStyle(.plain).foregroundStyle(.secondary)
                                .accessibilityLabel(Lengua.t("col-ia-quitar-origen"))
                        }
                    } else {
                        TextField(Lengua.t("col-ia-pegar"), text: $texto, axis: .vertical).lineLimit(5 ... 12)
                        PhotosPicker(selection: $foto, matching: .images) {
                            Label(Lengua.t("col-ia-elegir-imagen"), systemImage: "photo")
                        }
                        Button { eligiendo = true } label: { Label(Lengua.t("col-ia-pdf"), systemImage: "doc.richtext") }
                        if EscanerDelChat.sePuede {
                            Button { escaneando = true } label: { Label("Escanear", systemImage: "doc.viewfinder") }
                        }
                    }
                } header: {
                    Text(Lengua.t(peticion.rellenar ? "col-ia-rellenar-info" : "col-ia-origen-pregunta")).textCase(nil)
                } footer: {
                    if let fallo { Text(fallo).foregroundStyle(.red) } else { Text(Lengua.t("col-ia-nada-sin-confirmar")) }
                }
            }
            .onChange(of: foto) { _, nueva in
                guard let nueva else { return }
                foto = nil
                traer(nueva)
            }
            .fileImporter(isPresented: $eligiendo, allowedContentTypes: [.pdf, .image]) { r in
                if case let .success(url) = r { copiar(url) }
            }
            .fullScreenCover(isPresented: $escaneando) {
                EscanerDelChat { url in
                    escaneando = false
                    guard let url else { return }
                    carpetas.append(url.deletingLastPathComponent())
                    archivo = url
                }
                .ignoresSafeArea()
            }
        }
    }

    private func esPdf(_ u: URL) -> Bool { u.pathExtension.lowercased() == "pdf" }

    private func carpetaNueva() -> URL? {
        let c = FileManager.default.temporaryDirectory.appendingPathComponent("ia-\(UUID().uuidString)", isDirectory: true)
        guard (try? FileManager.default.createDirectory(at: c, withIntermediateDirectories: true)) != nil else { return nil }
        carpetas.append(c)
        return c
    }

    /// La foto elegida, en JPEG (un HEIC no lo leen todos los motores).
    private func traer(_ p: PhotosPickerItem) {
        Task {
            guard let datos = try? await p.loadTransferable(type: Data.self),
                  let jpg = UIImage(data: datos)?.jpegData(compressionQuality: 0.85), let c = carpetaNueva() else {
                fallo = Lengua.t("mesa-no-se-pudo-anadir")
                return
            }
            let f = c.appendingPathComponent("foto.jpg")
            if (try? jpg.write(to: f)) != nil { archivo = f }
        }
    }

    /// Uno de Archivos: se copia, que su permiso dura lo que esta llamada.
    private func copiar(_ url: URL) {
        let abierto = url.startAccessingSecurityScopedResource()
        defer { if abierto { url.stopAccessingSecurityScopedResource() } }
        guard let c = carpetaNueva() else { return }
        let f = c.appendingPathComponent(url.lastPathComponent)
        if (try? FileManager.default.copyItem(at: url, to: f)) != nil {
            archivo = f
        } else {
            fallo = Lengua.t("mesa-no-se-pudo-anadir")
        }
    }

    // MARK: La espera

    private var espera: some View {
        let nombre = archivo?.lastPathComponent ?? Lengua.t("col-ia-texto")
        let servicio = m.mesa.iaDisponible(motor: motor).servicio
        let quien = servicio.isEmpty ? Lengua.t("col-ia-servidor") : servicio
        return VStack(spacing: 16) {
            ProgressView()
            Text(Lengua.t("col-ia-leyendo", ["d1": nombre, "d2": quien]))
                .foregroundStyle(.secondary).multilineTextAlignment(.center)
        }
        .padding(24)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func proponer() {
        fallo = nil
        pensando = true
        let mesa = m.mesa
        let (base, filas, motor, idioma) = (peticion.base, peticion.filas, self.motor, locale)
        let libre = archivo == nil ? texto : nil
        let url = archivo
        Task {
            let r = await Task.detached(priority: .userInitiated) { () -> ResultadoIaMac in
                // El texto del PDF, para el motor que no los lee.
                let doc = url.flatMap { $0.pathExtension.lowercased() == "pdf" ? PDFDocument(url: $0) : nil }
                return mesa.iaProponer(id: base, filas: filas, texto: libre, ruta: url?.path, textoDePdf: doc?.string,
                                       paginas: doc.map { UInt32($0.pageCount) }, motor: motor, locale: idioma)
            }.value
            pensando = false
            propuesta = r.propuesta
            fallo = r.fallo
        }
    }

    // MARK: La revision

    private func revision(_ p: PropuestaIaMac) -> some View {
        List {
            Section {
                if let o = p.origen {
                    Label(o + " · " + Lengua.t("col-ia-se-enlazara"), systemImage: "paperclip")
                }
                ForEach(p.avisos, id: \.self) { a in
                    Label(a, systemImage: "exclamationmark.triangle").foregroundStyle(.orange)
                }
            } header: {
                Text(Lengua.t("col-ia-con", ["d1": Lengua.t("col-ia-n-propuestas", ["n": p.porEscribir]), "d2": p.proveedor]))
                    .textCase(nil)
            }
            .font(.footnote)
            ForEach(Array(p.filas.enumerated()), id: \.element.clave) { i, f in
                Section {
                    if f.incluida {
                        ForEach(f.valores, id: \.prop) { v in valor(f, v) }
                    } else {
                        Text(Lengua.t("col-ia-descartada")).foregroundStyle(.secondary)
                    }
                } header: {
                    HStack {
                        Text(f.titulo ?? Lengua.t("col-ia-fila-n", ["d1": i + 1, "d2": p.filas.count])).lineLimit(1)
                        Spacer()
                        Button(Lengua.t(f.incluida ? "col-ia-descartar" : "col-ia-recuperar")) {
                            if let n = m.mesa.iaDescartar(clave: f.clave, descartada: f.incluida, locale: locale) { propuesta = n }
                        }
                        .font(.footnote)
                    }
                    .textCase(nil)
                }
            }
        }
    }

    private func valor(_ f: FilaIaMac, _ v: ValorIaMac) -> some View {
        Button {
            escrito = v.texto.isEmpty ? v.crudo : v.texto
            editando = Valor(clave: f.clave, prop: v.prop, nombre: v.nombre)
        } label: {
            VStack(alignment: .leading, spacing: 2) {
                Text(v.nombre).font(.caption).foregroundStyle(.secondary)
                Text(v.texto.isEmpty ? Lengua.t("col-ia-vacio-tocar") : v.texto)
                    .foregroundStyle(v.texto.isEmpty ? Color.secondary : Color.primary)
                    .multilineTextAlignment(.leading)
                if v.estado == "rechazado" {
                    Text(Lengua.t("col-ia-no-vale", ["d1": v.crudo, "d2": v.motivo ?? ""])).font(.caption).foregroundStyle(.red)
                } else if v.estado == "convertido", !v.editado {
                    Text(Lengua.t("col-ia-arreglado", ["d1": v.crudo])).font(.caption).foregroundStyle(.orange)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityHint(Lengua.t("col-ia-editar"))
    }

    private func confirmar() {
        guard let aviso = m.mesa.iaConfirmar(locale: locale) else {
            CuadrosIPad.avisar(Lengua.t("mesa-no-se-pudo-anadir"))
            return
        }
        m.releer()
        NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
        m.avisar(aviso)
        cerrar()
    }
}
