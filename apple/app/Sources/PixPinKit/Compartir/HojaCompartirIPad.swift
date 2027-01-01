// **La hoja de compartir comun** del iPad (D1, `compartir/ventana.rs` de
// Windows, `HojaDeCompartir.kt` del movil y `Compartir/HojaCompartir.swift`
// del Mac): una sola para toda la app. El chat (un mensaje, lo elegido), la
// lista de proyectos y quien quiera la abren con lo que comparten
// (`CosaCompartida`), y de aqui en adelante todo va igual.
//
// Tres partes, de arriba abajo, como en Windows:
// - **los formatos**, en redondeles (HTML, PDF, PNG, JPG, SVG y lo que va
//   entero: Original, Editable, .pixpin, Texto);
// - **que paginas**, cuando hay para elegir (ver `EstadoHoja`);
// - **el peso y las salidas**: el fichero de lo elegido se hace en cuanto
//   se elige, para decir cuanto pesa de verdad, y es ese el que se manda.
//
// Las salidas, lo que en el iPad hace las veces de las de Windows:
// **Compartir** (el principal) es la hoja del sistema (AirDrop, Mensajes,
// Mail, WhatsApp, «Guardar en Archivos»...), lo que en Windows es el panel
// Compartir; **Guardar en Archivos…** es el «Guardar como…»; **Copiar** lo
// deja en el portapapeles; **Imprimir…** imprime las paginas marcadas.
//
// Teclado del iPad: ← → cambian de formato, ↩ comparte, ⌘S guarda, ⌘C
// copia, ⌘P imprime, ⎋ cierra.

import PixPinCore
import SwiftUI
import UIKit
import UniformTypeIdentifiers

@MainActor
enum HojaCompartir {
    /// **Abre la hoja** para `cosa`, encima de lo que se este viendo.
    /// `almacen` hace falta para leer los mensajes y los proyectos.
    static func abrir(_ cosa: CosaCompartida, almacen: Almacen?) {
        let modelo = ModeloHojaCompartir()
        modelo.origen = OrigenDeLoCompartido.de(cosa)
        let host = ArribaUIKit.presentar(estilo: .formSheet, tamano: CGSize(width: 580, height: 680)) { cerrar in
            VistaHojaCompartir(modelo: modelo, cerrar: cerrar)
        }
        guard host != nil else { return }
        Task { await modelo.preparar(cosa, almacen: almacen) }
    }

    /// Lo ya preparado (un visor con sus formatos propios), en la hoja.
    static func abrir(_ preparado: PreparadoCompartir) {
        abrir(.preparado(preparado), almacen: nil)
    }

    /// **Imprimir** lo que se comparte: todas sus paginas marcadas, cada una
    /// en su hoja (el «Imprimir…» de Windows, `Accion::Imprimir`).
    static func imprimir(_ cosa: CosaCompartida, almacen: Almacen?) {
        Task {
            let p = await PrepararCompartir.preparar(cosa, almacen: almacen)
            let marcadas = p.compartible().marcadas
            let piezas = p.piezas.filter { marcadas?.contains($0.pagina.clave) ?? true }
            guard let pdf = PreparadoCompartir.pdf(piezas) else { return }
            SalidasDeLaHoja.imprimir(pdf, titulo: p.titulo, alAcabar: { _ in })
        }
    }
}

// MARK: - El modelo

/// Las salidas del pie.
enum SalidaHoja {
    /// La hoja del sistema (AirDrop, Mensajes, Mail...).
    case compartir
    /// «Guardar en Archivos…».
    case guardar
    case copiar
    case imprimir
    /// «Enviar a un aparato cercano», con un QR.
    case cercano
    /// A su mismo chat, como respuesta a lo que se comparte.
    case pindesk
}

/// **De donde sale lo que se comparte**: su chat y, si es una sola cosa, su
/// mensaje (a el se contesta).
struct OrigenDeLoCompartido {
    var chat: String?
    var mensaje: String?
    /// Un fichero abierto en un visor que no lleva su chat: se busca.
    var fichero: URL?

    @MainActor
    static func de(_ cosa: CosaCompartida) -> OrigenDeLoCompartido {
        switch cosa {
        case let .mensajes(chat, _, ms): return .init(chat: chat, mensaje: ms.count == 1 ? ms[0].id : nil)
        case let .proyectos(ps): return .init(chat: ps.count == 1 ? ps[0].id : nil)
        case let .documento(url): return .init(fichero: url)
        case .ficheros, .imagen, .preparado: break
        }
        switch Navegacion.compartida.visor {
        case let .lienzo(chat, m, _): return .init(chat: chat, mensaje: m?.id)
        case let .documento(url, _, chat, m): return .init(chat: chat, mensaje: m?.id, fichero: url)
        case let .nota(chat, m), let .hoja(chat, m): return .init(chat: chat, mensaje: m.id)
        case let .plano(url, _), let .modelo3d(url, _), let .puntos(url, _): return .init(fichero: url)
        case let .medio(url, _), let .vistaRapida(url): return .init(fichero: url)
        case nil: return .init()
        }
    }

    /// El chat y el mensaje; sin chat, «Mensajes guardados». Lee disco.
    static func buscar(_ o: OrigenDeLoCompartido, _ nucleo: Nucleo, guardados: String?) -> (chat: String, mensaje: String?)? {
        if o.mensaje == nil || o.chat == nil, let f = o.fichero, let m = nucleo.mensajeDelArchivo(ruta: f.path) {
            return (m.chat, m.mensaje)
        }
        return (o.chat ?? guardados).map { ($0, o.mensaje) }
    }
}

@MainActor
final class ModeloHojaCompartir: ObservableObject {
    @Published private(set) var preparado: PreparadoCompartir?
    @Published private(set) var compartible: Compartible?
    @Published var estado: EstadoHoja?
    /// El fichero de lo elegido, hecho; `nil` mientras se hace.
    @Published private(set) var hecho: [URL]?
    @Published private(set) var fallo: String?
    @Published private(set) var aviso: String?
    /// Una salida pulsada antes de que estuviera hecho: se hace en cuanto
    /// este.
    private var pendiente: SalidaHoja?
    private var turno = 0
    private var turnoAviso = 0
    /// La carpeta de lo hecho; lo de mas de un dia se borra al abrir otra.
    private let carpetaBase = FileManager.default.temporaryDirectory
        .appendingPathComponent("pixpin-compartir", isDirectory: true)
    var cerrar: () -> Void = {}
    var origen = OrigenDeLoCompartido()
    /// Lo que se acaba de guardar en el chat, para abrirlo, y de que ficheros.
    @Published private(set) var enElChat: (chat: String, mensaje: MensajeChat, de: [URL])?
    private var guardando = false
    /// La vista desde la que sale la hoja del sistema (la pone la vista).
    weak var anclaje: UIView?

    func preparar(_ cosa: CosaCompartida, almacen: Almacen?) async {
        let base = carpetaBase
        await Task.detached(priority: .utility) { ModeloHojaCompartir.limpiarViejos(base) }.value
        usar(await PrepararCompartir.preparar(cosa, almacen: almacen))
    }

    /// **Con lo anotado o sin ello**: la otra version, con el formato y las
    /// paginas que se habian elegido.
    func ponerAnotaciones(_ si: Bool) {
        guard let p = preparado, p.conAnotaciones != si, let otra = p.otraVersion?(si) else { return }
        let antes = estado, id = compartible.flatMap { c in antes?.formato(c)?.id }
        otra.formatoInicial = id ?? otra.formatoInicial
        usar(otra)
        if let antes { cambiar { e, _ in e.marcadas = antes.marcadas } }
    }

    /// Lo ya preparado, en la hoja.
    func usar(_ p: PreparadoCompartir) {
        let c = p.compartible()
        preparado = p
        compartible = c
        guard !c.formatos.isEmpty else {
            fallo = ErrorCompartir.nada.localizedDescription
            return
        }
        var e = EstadoHoja(c)
        if let id = p.formatoInicial, let i = c.formatos.firstIndex(where: { $0.id == id }) {
            e.elegirFormato(c, i)
        }
        estado = e
        rehacer()
    }

    func cambiar(_ hacer: (inout EstadoHoja, Compartible) -> Void) {
        guard var e = estado, let c = compartible else { return }
        hacer(&e, c)
        guard e != estado else { return }
        estado = e
        rehacer()
    }

    func moverFormato(_ paso: Int) { cambiar { e, c in e.moverFormato(c, paso) } }

    /// Si hay paginas que imprimir (lo que va entero no se imprime).
    var sePuedeImprimir: Bool { !(preparado?.piezas.isEmpty ?? true) }

    /// **Hace el fichero de lo elegido**, para decir cuanto pesa: el que se
    /// manda despues es este mismo.
    private func rehacer() {
        guard let p = preparado, let c = compartible, let e = estado, let f = e.formato(c) else { return }
        turno += 1
        let t = turno
        hecho = nil
        fallo = nil
        guard e.hayQuePreparar(c) else {
            fallo = ErrorCompartir.sinPaginas.localizedDescription
            return
        }
        let carpeta = carpetaBase.appendingPathComponent(UUID().uuidString, isDirectory: true)
        Task {
            // Un respiro: que tocar varias paginas seguidas no haga cinco PDF.
            try? await Task.sleep(nanoseconds: 150_000_000)
            guard t == turno else { return }
            do {
                let urls = try await p.generar(f.id, claves: e.elegidas(c), en: carpeta)
                guard t == turno else { return }
                hecho = urls
                if let s = pendiente {
                    pendiente = nil
                    salir(s)
                }
            } catch {
                guard t == turno else { return }
                fallo = error.localizedDescription
            }
        }
    }

    /// «1,2 MB · 3 archivos», «Preparando…», «Marca alguna página».
    var pie: String {
        if let fallo { return fallo }
        guard let hecho else { return "Preparando…" }
        let bytes = hecho.reduce(Int64(0)) { s, u in
            s + Int64((try? u.resourceValues(forKeys: [.fileSizeKey]))?.fileSize ?? 0)
        }
        return TextosCompartir.peso(bytes, ficheros: hecho.count)
    }

    func avisar(_ texto: String) {
        aviso = texto
        turnoAviso += 1
        let t = turnoAviso
        Task {
            try? await Task.sleep(nanoseconds: 3_500_000_000)
            if t == turnoAviso { aviso = nil }
        }
    }

    /// **Una salida pulsada.**
    func salir(_ s: SalidaHoja) {
        if s == .imprimir { return imprimir() }
        if let fallo { return avisar(fallo) }
        guard let hecho else {
            pendiente = s
            return avisar("En cuanto esté preparado")
        }
        switch s {
        case .compartir:
            SalidasDeLaHoja.compartir(hecho, desde: anclaje) { [weak self] bien in
                if bien { self?.cerrar() }
            }
        case .guardar:
            SalidasDeLaHoja.guardar(hecho) { [weak self] guardados in
                guard let self, !guardados.isEmpty else { return }
                avisar(guardados.count == 1 ? "Guardado: \(guardados[0].lastPathComponent)" : "Guardado")
            }
        case .copiar:
            SalidasDeLaHoja.copiar(hecho)
            avisar("Copiado al portapapeles")
        case .cercano:
            EnviarConQR.enviar(hecho)
        case .pindesk:
            guardarEnElChat(hecho)
        case .imprimir:
            break
        }
    }

    /// Si lo elegido ahora ya esta en el chat (entonces el boton lo abre).
    var yaEnElChat: Bool { hecho != nil && enElChat?.de == hecho }

    /// **A su chat, como respuesta** a aquello de lo que sale (el usuario,
    /// 27-dic-2026): el PDF de un lienzo, debajo de su lienzo.
    private func guardarEnElChat(_ urls: [URL]) {
        if yaEnElChat, let e = enElChat { return abrirDelChat(e.chat, e.mensaje) }
        guard !guardando, let almacen = HacerPedidos.compartidos.almacenDeLaApp else { return }
        guardando = true
        let nucleo = almacen.nucleo, origen = self.origen
        Task {
            defer { guardando = false }
            if almacen.chats.isEmpty { await almacen.cargarChats() }
            let guardados = almacen.chats.first(where: \.esGuardados)?.id
            let r = await Task.detached(priority: .userInitiated) { () -> Result<(String, [MensajeChat]), Error> in
                Result {
                    guard let d = OrigenDeLoCompartido.buscar(origen, nucleo, guardados: guardados) else { throw ErrorCompartir.nada }
                    return (d.chat, try urls.map {
                        try nucleo.adjuntarEnRespuesta(chat: d.chat, rutaOrigen: $0.path, nombre: $0.lastPathComponent, respondeA: d.mensaje)
                    })
                }
            }.value
            switch r {
            case let .success((chat, ms)):
                guard let primero = ms.first else { return }
                if almacen.mensajes[chat] != nil { almacen.anadir(ms, en: chat) }
                NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
                enElChat = (chat, primero, urls)
                UINotificationFeedbackGenerator().notificationOccurred(.success)
                avisar("Guardado en «\(almacen.chats.first { $0.id == chat }?.nombre ?? "PinDesk")»")
            case let .failure(e):
                avisar(e.localizedDescription)
            }
        }
    }

    private func abrirDelChat(_ chat: String, _ m: MensajeChat) {
        guard let almacen = HacerPedidos.compartidos.almacenDeLaApp, let ruta = m.ruta else { return }
        Task {
            guard let url = await almacen.url(deRuta: ruta, en: chat) else { return }
            cerrar()
            Navegacion.compartida.abrirFichero(url, titulo: m.nombre, chat: chat, mensaje: m)
        }
    }

    /// Imprime las paginas marcadas (o todas, con un formato que va entero).
    private func imprimir() {
        guard let p = preparado, let c = compartible, let e = estado else { return }
        var claves = e.elegidas(c)
        if claves.isEmpty { claves = c.paginas.map(\.clave).filter { e.marcadas.contains($0) } }
        let piezas = claves.compactMap { p.pieza($0) }
        guard let pdf = PreparadoCompartir.pdf(piezas.isEmpty ? p.piezas : piezas) else {
            return avisar(ErrorCompartir.sinPaginas.localizedDescription)
        }
        SalidasDeLaHoja.imprimir(pdf, titulo: p.titulo) { [weak self] bien in
            if bien { self?.avisar("Enviado a la impresora") }
        }
    }

    func limpiar() { turno += 1 }

    /// Borra lo compartido de hace mas de un dia (`limpiar_viejos`).
    nonisolated static func limpiarViejos(_ base: URL, edad: TimeInterval = 24 * 3600) {
        let fm = FileManager.default
        guard let hijas = try? fm.contentsOfDirectory(at: base, includingPropertiesForKeys: [.contentModificationDateKey])
        else { return }
        for h in hijas {
            let fecha = (try? h.resourceValues(forKeys: [.contentModificationDateKey]))?.contentModificationDate ?? .distantPast
            if Date().timeIntervalSince(fecha) > edad { try? fm.removeItem(at: h) }
        }
    }
}

// MARK: - Las salidas de iOS

/// Lo que hace cada salida con los ficheros hechos, con las hojas de iOS.
@MainActor
enum SalidasDeLaHoja {
    /// Quien atiende el selector de «Guardar en Archivos» mientras se ve.
    private static var delegado: DelegadoGuardar?

    /// La hoja del sistema. `alAcabar(true)` si se mando a algun sitio.
    static func compartir(_ urls: [URL], desde anclaje: UIView?, conQR: Bool = false, alAcabar: @escaping (Bool) -> Void) {
        guard let arriba = ArribaUIKit.controladorDeArriba() else { return }
        let hoja = UIActivityViewController(activityItems: urls, applicationActivities: conQR ? [ActividadEnviarQR()] : nil)
        hoja.completionWithItemsHandler = { _, hecho, _, _ in alAcabar(hecho) }
        if let pop = hoja.popoverPresentationController {
            if let anclaje {
                pop.sourceView = anclaje
                pop.sourceRect = anclaje.bounds
            } else {
                pop.sourceView = arriba.view
                pop.sourceRect = CGRect(x: arriba.view.bounds.midX, y: arriba.view.bounds.maxY - 40, width: 1, height: 1)
            }
        }
        arriba.present(hoja, animated: true)
    }

    /// «Guardar en Archivos…»: el selector de carpetas de iOS, con copia.
    static func guardar(_ urls: [URL], alAcabar: @escaping ([URL]) -> Void) {
        guard let arriba = ArribaUIKit.controladorDeArriba() else { return }
        let selector = UIDocumentPickerViewController(forExporting: urls, asCopy: true)
        let d = DelegadoGuardar { guardados in
            alAcabar(guardados)
            SalidasDeLaHoja.delegado = nil
        }
        delegado = d
        selector.delegate = d
        arriba.present(selector, animated: true)
    }

    /// **Al portapapeles**: cada fichero con su tipo (una foto se pega como
    /// foto; un texto, como texto).
    static func copiar(_ urls: [URL]) {
        var cosas: [[String: Any]] = []
        for u in urls {
            guard let datos = try? Data(contentsOf: u) else { continue }
            let tipo = UTType(filenameExtension: u.pathExtension) ?? .data
            var cosa: [String: Any] = [tipo.identifier: datos]
            if tipo.conforms(to: .plainText), let texto = String(data: datos, encoding: .utf8) {
                cosa[UTType.utf8PlainText.identifier] = texto
            }
            cosas.append(cosa)
        }
        guard !cosas.isEmpty else { return }
        UIPasteboard.general.setItems(cosas)
    }

    /// El dialogo de imprimir de iOS con un PDF. `alAcabar(true)` si se
    /// mando a imprimir.
    static func imprimir(_ pdf: Data, titulo: String, alAcabar: @escaping (Bool) -> Void) {
        let impresora = UIPrintInteractionController.shared
        let info = UIPrintInfo.printInfo()
        info.jobName = titulo
        info.outputType = .general
        impresora.printInfo = info
        impresora.printingItem = pdf
        impresora.present(animated: true) { _, hecho, _ in alAcabar(hecho) }
    }

    private final class DelegadoGuardar: NSObject, UIDocumentPickerDelegate {
        let alAcabar: ([URL]) -> Void
        init(_ alAcabar: @escaping ([URL]) -> Void) { self.alAcabar = alAcabar }

        func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
            alAcabar(urls)
        }

        func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
            alAcabar([])
        }
    }
}

// MARK: - La vista

private enum ColoresHoja {
    // De noche los de Windows; de dia, sus pares claros.
    static let fondo = Color(claro: 0xF2F2F7, oscuro: 0x1C1D22)
    static let redondel = Color(claro: 0xE5E5EA, oscuro: 0x2A2B31)
    static let encima = Color(claro: 0xD9D9DF, oscuro: 0x34353C)
    static let texto = Color(claro: 0x1C1C1E, oscuro: 0xE8E8EC)
    static let apagado = Color(claro: 0x6B6B73, oscuro: 0x9A9AA2)
    static let encendido = Color(hex: 0x1E88E5)
}

struct VistaHojaCompartir: View {
    @ObservedObject var modelo: ModeloHojaCompartir
    let cerrar: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack {
                Text(modelo.compartible?.titulo ?? "Compartir")
                    .font(.system(size: 17, weight: .semibold))
                    .foregroundStyle(ColoresHoja.texto)
                    .lineLimit(1)
                Spacer()
                Button(action: cerrar) {
                    Image(systemName: "xmark")
                        .font(.system(size: 14, weight: .semibold))
                        .frame(width: 34, height: 34)
                        .background(ColoresHoja.redondel, in: Circle())
                }
                .buttonStyle(.plain)
                .foregroundStyle(ColoresHoja.texto)
                .accessibilityLabel("Cerrar")
            }
            if let c = modelo.compartible, let e = modelo.estado {
                ScrollView {
                    VStack(alignment: .leading, spacing: 16) {
                        formatos(c, e)
                        if let que = e.formato(c).flatMap({ Self.explica($0.id) }) {
                            Text(que).font(.system(size: 13)).foregroundStyle(ColoresHoja.apagado)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                        if let con = modelo.preparado?.conAnotaciones, e.formato(c)?.id != IdFormato.original {
                            Toggle("Con anotaciones", isOn: Binding(get: { con }, set: { modelo.ponerAnotaciones($0) }))
                                .font(.system(size: 15)).foregroundStyle(ColoresHoja.texto)
                                .padding(.horizontal, 14).padding(.vertical, 9)
                                .background(ColoresHoja.redondel, in: RoundedRectangle(cornerRadius: 12))
                        }
                        paginas(c, e)
                    }
                }
                .scrollBounceBehavior(.basedOnSize)
            } else if let fallo = modelo.fallo {
                Text(fallo).foregroundStyle(ColoresHoja.apagado)
            } else {
                HStack(spacing: 8) { ProgressView(); Text("Preparando…") }
                    .foregroundStyle(ColoresHoja.apagado)
            }
            Spacer(minLength: 0)
            pieDeHoja
        }
        .padding(20)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(ColoresHoja.fondo.ignoresSafeArea())
        .background { atajos }
        .onAppear { modelo.cerrar = cerrar }
        .onDisappear { modelo.limpiar() }
    }

    /// Todos los formatos a la vista, sin deslizar.
    private func formatos(_ c: Compartible, _ e: EstadoHoja) -> some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 74, maximum: 110), spacing: 6, alignment: .top)], spacing: 12) {
            ForEach(e.visibles(c), id: \.self) { i in
                let f = c.formatos[i]
                Button { modelo.cambiar { e, c in e.elegirFormato(c, i) } } label: {
                    VStack(spacing: 6) {
                        Image(systemName: f.simbolo)
                            .font(.system(size: 21))
                            .foregroundStyle(i == e.formato ? Color.white : ColoresHoja.texto)
                            .frame(width: 56, height: 56)
                            .background(i == e.formato ? ColoresHoja.encendido : ColoresHoja.redondel, in: Circle())
                        Text(f.nombre).font(.system(size: 12, weight: i == e.formato ? .semibold : .regular))
                            .lineLimit(2).multilineTextAlignment(.center)
                    }
                    .foregroundStyle(ColoresHoja.texto)
                    .frame(maxWidth: .infinity)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .hoverEffect(.highlight)
                .accessibilityAddTraits(i == e.formato ? .isSelected : [])
            }
        }
    }

    /// Que da el formato elegido, para quien no lo conoce.
    private static func explica(_ id: String) -> String? {
        switch id {
        case IdFormato.web: "Se abre en cualquier móvil u ordenador, sin instalar nada, y se ve igual que aquí."
        case IdFormato.pdf: "Para leer o imprimir, igual en todas partes."
        case IdFormato.png, IdFormato.jpg: "Una imagen por cada página marcada."
        case IdFormato.pixpin, IdFormato.editable: "El proyecto entero, para seguir en otro PinDesk."
        case IdFormato.original, IdFormato.originales: "El archivo tal cual, sin lo anotado."
        default: nil
        }
    }

    @ViewBuilder
    private func paginas(_ c: Compartible, _ e: EstadoHoja) -> some View {
        if let f = e.formato(c), !c.paginas.isEmpty {
            if f.cuantas != .ninguna, c.paginas.count > 1 {
                VStack(alignment: .leading, spacing: 6) {
                    HStack {
                        Text(f.cuantas == .una ? "Qué página"
                            : TextosCompartir.queIncluir(e.elegidas(c).count, de: c.paginas.count))
                            .font(.system(size: 13, weight: .medium)).foregroundStyle(ColoresHoja.apagado)
                        Spacer()
                        if f.cuantas == .varias, c.paginas.count > 1 {
                            Button("Todas") { modelo.cambiar { e, c in e.todas(c) } }
                            Button("Ninguna") { modelo.cambiar { e, _ in e.ninguna() } }
                        }
                    }
                    .buttonStyle(.borderless)
                    .tint(ColoresHoja.encendido)
                    LazyVStack(spacing: 2) {
                        ForEach(c.paginas) { p in
                            fila(p, marcada: e.marcadas.contains(p.clave), una: f.cuantas == .una)
                        }
                    }
                }
            }
        }
    }

    private func fila(_ p: PaginaCompartir, marcada: Bool, una: Bool) -> some View {
        Button { modelo.cambiar { e, c in e.tocarPagina(c, p.clave) } } label: {
            HStack(spacing: 10) {
                Image(systemName: una ? (marcada ? "largecircle.fill.circle" : "circle")
                    : (marcada ? "checkmark.square.fill" : "square"))
                    .font(.system(size: 18))
                    .foregroundStyle(marcada ? ColoresHoja.encendido : ColoresHoja.apagado)
                VStack(alignment: .leading, spacing: 1) {
                    Text(p.nombre).font(.system(size: 14)).foregroundStyle(ColoresHoja.texto).lineLimit(1)
                    if !p.detalle.isEmpty {
                        Text(p.detalle).font(.system(size: 11)).foregroundStyle(ColoresHoja.apagado).lineLimit(1)
                    }
                }
                Spacer()
            }
            .padding(.leading, CGFloat(p.nivel) * 22)
            .padding(.horizontal, 8)
            .frame(height: 44)
            .background(marcada ? ColoresHoja.encima : Color.clear, in: RoundedRectangle(cornerRadius: 8))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    private var pieDeHoja: some View {
        VStack(spacing: 14) {
            HStack(alignment: .top, spacing: 6) {
                salida(modelo.yaEnElChat ? "Abrir" : "Chat de PinDesk", modelo.yaEnElChat ? "checkmark.message.fill" : "bubble.left.and.text.bubble.right",
                       .pindesk)
                    .accessibilityLabel(modelo.yaEnElChat ? "Abrir lo guardado en el chat" : "Guardar en el chat de PinDesk")
                salida("Aparato cercano", "qrcode", .cercano)
                salida(Lengua.t("chat-copiar"), "doc.on.doc", .copiar)
                salida("Guardar", "folder", .guardar)
                if modelo.sePuedeImprimir { salida("Imprimir", "printer", .imprimir) }
            }
            Button { modelo.salir(.compartir) } label: {
                VStack(spacing: 1) {
                    Label(Lengua.t("compartir-titulo"), systemImage: "square.and.arrow.up")
                        .font(.system(size: 17, weight: .semibold))
                    Text(modelo.aviso ?? modelo.pie).font(.system(size: 12)).opacity(0.85).lineLimit(1)
                }
                .frame(maxWidth: .infinity)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
            .tint(ColoresHoja.encendido)
            .background(AnclajeHoja { modelo.anclaje = $0 })
            .accessibilityHint("AirDrop, Mensajes, Mail…")
        }
    }

    private func salida(_ nombre: String, _ icono: String, _ que: SalidaHoja) -> some View {
        Button { modelo.salir(que) } label: {
            VStack(spacing: 5) {
                Image(systemName: icono).font(.system(size: 19)).frame(height: 24)
                Text(nombre).font(.system(size: 12)).lineLimit(2).multilineTextAlignment(.center)
            }
            .foregroundStyle(ColoresHoja.texto)
            .frame(maxWidth: .infinity, minHeight: 62)
            .padding(.vertical, 6)
            .background(ColoresHoja.redondel, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
            .contentShape(RoundedRectangle(cornerRadius: 14))
        }
        .buttonStyle(.plain)
    }

    /// Las teclas del teclado del iPad (botones escondidos).
    private var atajos: some View {
        Group {
            Button("Formato anterior") { modelo.moverFormato(-1) }
                .keyboardShortcut(.leftArrow, modifiers: [])
            Button("Formato siguiente") { modelo.moverFormato(1) }
                .keyboardShortcut(.rightArrow, modifiers: [])
            Button(Lengua.t("compartir-titulo")) { modelo.salir(.compartir) }
                .keyboardShortcut(.defaultAction)
            Button(Lengua.t("chat-letra-guardar")) { modelo.salir(.guardar) }
                .keyboardShortcut("s", modifiers: .command)
            Button(Lengua.t("chat-copiar")) { modelo.salir(.copiar) }
                .keyboardShortcut("c", modifiers: .command)
            Button("Imprimir") { modelo.salir(.imprimir) }
                .keyboardShortcut("p", modifiers: .command)
            Button(Lengua.t("pin-cerrar"), action: cerrar)
                .keyboardShortcut(.cancelAction)
        }
        .opacity(0)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// La `UIView` de un sitio de SwiftUI (para colgar de ella la hoja del
/// sistema en el iPad, que sale en globo).
struct AnclajeHoja: UIViewRepresentable {
    let poner: (UIView) -> Void

    func makeUIView(context: Context) -> UIView {
        let v = UIView()
        v.isUserInteractionEnabled = false
        v.backgroundColor = .clear
        DispatchQueue.main.async { poner(v) }
        return v
    }

    func updateUIView(_ v: UIView, context: Context) {}
}
