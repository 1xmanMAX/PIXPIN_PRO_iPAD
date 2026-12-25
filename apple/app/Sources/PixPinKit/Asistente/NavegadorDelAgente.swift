// **«Navegar»: el navegador del agente en el iPad y el iPhone** (Windows
// 3fc1764e, Android 0.221-0.222, Mac fcabe70). Una hoja a pantalla entera
// con WebKit, como un visor: la pastilla WEB, atras, adelante, recargar y
// abrir en Safari, y encima la burbuja de lo que hace el agente. El asistente la maneja desde su hilo
// por el nucleo (`NavegadorMac`, con las reglas de `pindesk_navegar`: nunca
// escribe una contrasena ni una tarjeta y pregunta antes de comprar o de
// mandar datos). Cada llamada se pasa al hilo principal y se espera.

import PixPinCore
import SwiftUI
import UIKit
import WebKit

final class NavegadorDelAgente: NSObject, NavegadorMac, @unchecked Sendable {
    static let compartido = NavegadorDelAgente()

    @MainActor private var hoja: UIViewController?
    @MainActor private var web: WKWebView?
    @MainActor private let estado = EstadoNavegador()
    /// Las ventanas propias de inicio de sesion abiertas (Windows befd6f7d):
    /// en el iPad y el iPhone, hojas encima del navegador.
    @MainActor private var emergentes: [(web: WKWebView, hoja: UIViewController)] = []
    /// Avisa cuando acaba de cargar.
    private let cargada = DispatchSemaphore(value: 0)

    // MARK: Del hilo del turno al principal

    private func enElPrincipal<T>(_ f: @MainActor () -> T) -> T {
        if Thread.isMainThread { return MainActor.assumeIsolated { f() } }
        return DispatchQueue.main.sync { MainActor.assumeIsolated { f() } }
    }

    @MainActor private func vista() -> WKWebView {
        if let web { return web }
        // El video a pantalla completa (Windows 0b005076).
        let conf = WKWebViewConfiguration()
        // Los videos, con el reproductor de Apple y su ventanita flotante.
        conf.allowsPictureInPictureMediaPlayback = true
        conf.preferences.isElementFullscreenEnabled = true
        let w = WKWebView(frame: CGRect(x: 0, y: 0, width: 1024, height: 768), configuration: conf)
        w.navigationDelegate = self
        w.uiDelegate = self
        w.allowsBackForwardNavigationGestures = true
        web = w
        // Sin anuncios (Windows 0b005076): la lista propia como reglas.
        LoDelNavegador.ponerReglas(en: w)
        return w
    }

    /// Quita la hoja del navegador y luego `ver` (el visor no sale encima
    /// de una hoja de UIKit). La web queda, y vuelve como estaba.
    @MainActor func cerrarParaVer(_ ver: @escaping @MainActor () -> Void) {
        guard let h = hoja, h.presentingViewController != nil else { return ver() }
        h.dismiss(animated: true) { MainActor.assumeIsolated { ver() } }
    }

    /// La hoja del navegador encima de todo (si no estaba ya).
    @MainActor private func traerDelante() {
        let w = vista()
        if let hoja, hoja.presentingViewController != nil { return }
        let estado = self.estado
        hoja = ArribaUIKit.presentar(estilo: .fullScreen) { cerrar in
            VistaNavegador(web: w, estado: estado, cerrar: cerrar)
        }
    }

    // MARK: NavegadorMac

    func url() -> String? {
        enElPrincipal { web?.url?.absoluteString }
    }

    func abrir(url: String) -> String? {
        guard let u = URL(string: url) else { return "la dirección no vale" }
        while cargada.wait(timeout: .now()) == .success {}
        enElPrincipal {
            traerDelante()
            vista().load(URLRequest(url: u))
        }
        // Si tarda, se sigue con lo que haya cargado (la foto lo dira).
        _ = cargada.wait(timeout: .now() + 15)
        return nil
    }

    func guion(js: String) -> String? {
        let hecho = DispatchSemaphore(value: 0)
        let salida = Caja<String>()
        enElPrincipal {
            vista().evaluateJavaScript(js) { r, _ in
                if let s = r as? String {
                    salida.valor = s
                } else if let r, JSONSerialization.isValidJSONObject(r),
                          let d = try? JSONSerialization.data(withJSONObject: r) {
                    salida.valor = String(data: d, encoding: .utf8)
                } else if let r {
                    salida.valor = "\(r)"
                }
                hecho.signal()
            }
        }
        _ = hecho.wait(timeout: .now() + 10)
        return salida.valor
    }

    func esperar() {
        // Si empezo a navegar, a que cargue (como mucho unos segundos).
        let navegando = enElPrincipal { web?.isLoading ?? false }
        if navegando { _ = cargada.wait(timeout: .now() + 10) } else { Thread.sleep(forTimeInterval: 0.3) }
    }

    func atras() -> Bool {
        enElPrincipal {
            guard let w = web, w.canGoBack else { return false }
            w.goBack()
            return true
        }
    }

    func captura() -> Data? {
        let hecho = DispatchSemaphore(value: 0)
        let salida = Caja<Data>()
        enElPrincipal {
            vista().takeSnapshot(with: nil) { imagen, _ in
                salida.valor = imagen?.jpegData(compressionQuality: 0.75)
                hecho.signal()
            }
        }
        _ = hecho.wait(timeout: .now() + 10)
        return salida.valor
    }

    func burbuja(texto: String) {
        enElPrincipal { estado.burbuja = texto }
    }
}

extension NavegadorDelAgente: WKNavigationDelegate {
    nonisolated func webView(_ w: WKWebView, didFinish n: WKNavigation!) {
        cargada.signal()
        MainActor.assumeIsolated {
            estado.direccion = w.url?.absoluteString ?? ""
            LoDelNavegador.alCargar(w, estado: estado)
        }
    }

    nonisolated func webView(_ w: WKWebView, didFail n: WKNavigation!, withError e: Error) { cargada.signal() }

    /// **Los PDF de la web** (Windows 8e846557): uno que se ve enciende
    /// «Abrir en el lector»; uno que llega como descarga va derecho al lector.
    nonisolated func webView(_ w: WKWebView, decidePolicyFor r: WKNavigationResponse,
                             decisionHandler: @escaping (WKNavigationResponsePolicy) -> Void) {
        let cancelar: Bool = MainActor.assumeIsolated {
            guard r.isForMainFrame else { return false }
            return LoDelNavegador.mirarRespuesta(r.response, estado: estado, web: w)
        }
        decisionHandler(cancelar ? .cancel : .allow)
    }

    nonisolated func webView(_ w: WKWebView, didFailProvisionalNavigation n: WKNavigation!, withError e: Error) {
        cargada.signal()
    }
}

/// **El microfono por sitio y las ventanas de inicio de sesion** (Windows
/// befd6f7d, Android ee125307): el micro se pregunta una vez por sitio (el
/// si se recuerda); la emergente de un toque con medidas, a su ventana; las
/// demas, en la misma. Nada de eso mientras navega el agente.
extension NavegadorDelAgente: WKUIDelegate {
    @MainActor private var agenteNavega: Bool { !estado.burbuja.isEmpty }

    nonisolated func webView(_ w: WKWebView, requestMediaCapturePermissionFor origen: WKSecurityOrigin,
                             initiatedByFrame marco: WKFrameInfo, type tipo: WKMediaCaptureType,
                             decisionHandler: @escaping (WKPermissionDecision) -> Void) {
        MainActor.assumeIsolated {
            guard tipo == .microphone, let nucleo = LoDelNavegador.nucleo else {
                decisionHandler(.deny)
                return
            }
            let puerto = origen.port == 0 ? "" : ":\(origen.port)"
            let url = "\(origen.protocol)://\(origen.host)\(puerto)"
            switch nucleo.microfonoDecidir(url: url, agente: agenteNavega) {
            case "conceder": decisionHandler(.grant)
            case "preguntar":
                // La pregunta del sitio, encima del navegador; se recuerda.
                guard let arriba = ArribaUIKit.controladorDeArriba() else {
                    decisionHandler(.deny)
                    return
                }
                let a = UIAlertController(title: Lengua.t("navegar-micro-titulo"),
                                          message: Lengua.t("navegar-micro-texto", ["sitio": sitioParaPreguntar(url: url)]),
                                          preferredStyle: .alert)
                let responder: (Bool) -> Void = { si in
                    nucleo.microfonoResponder(url: url, si: si)
                    decisionHandler(si ? .grant : .deny)
                }
                a.addAction(UIAlertAction(title: "No permitir", style: .cancel) { _ in responder(false) })
                a.addAction(UIAlertAction(title: "Permitir", style: .default) { _ in responder(true) })
                arriba.present(a, animated: true)
            default: decisionHandler(.deny)
            }
        }
    }

    nonisolated func webView(_ w: WKWebView, createWebViewWith conf: WKWebViewConfiguration,
                             for accion: WKNavigationAction, windowFeatures rasgos: WKWindowFeatures) -> WKWebView? {
        MainActor.assumeIsolated {
            let url = accion.request.url?.absoluteString ?? "about:blank"
            let conMedidas = rasgos.width != nil && rasgos.height != nil
            // WebKit solo deja abrir emergentes tras un toque.
            guard emergenteEnVentanaPropia(url: url, toque: true, conMedidas: conMedidas, agente: agenteNavega) else {
                if accion.request.url != nil { w.load(accion.request) }
                return nil
            }
            let m = medidasDeVentanaPropia(ancho: rasgos.width.map { UInt32(max(0, $0.doubleValue)) },
                                           alto: rasgos.height.map { UInt32(max(0, $0.doubleValue)) })
            let nueva = WKWebView(frame: CGRect(x: 0, y: 0, width: Int(m.ancho), height: Int(m.alto)), configuration: conf)
            nueva.uiDelegate = self
            // Una hoja con su web y «Cerrar» (en el iPad, del tamano que pide).
            guard let arriba = ArribaUIKit.controladorDeArriba() else {
                if accion.request.url != nil { w.load(accion.request) }
                return nil
            }
            let raiz = UIViewController()
            raiz.view = nueva
            raiz.title = accion.request.url?.host ?? "PinDesk · WEB"
            raiz.preferredContentSize = CGSize(width: Int(m.ancho), height: Int(m.alto))
            let nav = UINavigationController(rootViewController: raiz)
            nav.modalPresentationStyle = .formSheet
            raiz.navigationItem.leftBarButtonItem = UIBarButtonItem(
                systemItem: .close, primaryAction: UIAction { [weak self, weak nueva] _ in
                    guard let self, let nueva else { return }
                    self.cerrarEmergente(nueva)
                })
            arriba.present(nav, animated: true)
            emergentes.append((nueva, nav))
            return nueva
        }
    }

    /// La pagina de la emergente se cierra sola (`window.close()` al entrar).
    nonisolated func webViewDidClose(_ w: WKWebView) {
        MainActor.assumeIsolated { cerrarEmergente(w) }
    }

    @MainActor fileprivate func cerrarEmergente(_ w: WKWebView) {
        guard let i = emergentes.firstIndex(where: { $0.web === w }) else { return }
        emergentes[i].hoja.dismiss(animated: true)
        emergentes.remove(at: i)
    }
}

@MainActor
final class EstadoNavegador: ObservableObject {
    @Published var burbuja = ""
    @Published var direccion = ""
    /// En esta web se quitan los anuncios (el ojo de la barra).
    @Published var sinAnuncios = true
    /// La pagina de ahora es un PDF («Abrir en el lector»).
    @Published var esPdf = false
    /// Guardando la pagina en HTML (con sus imagenes).
    @Published var guardando = false
    /// Un aviso que se va solo (lo guardado, el inicio de sesion de Google).
    @Published var aviso: String?
    var turnoAviso = UUID()

    func avisar(_ t: String, segundos: Double = 4) {
        aviso = t
        let turno = UUID()
        turnoAviso = turno
        DispatchQueue.main.asyncAfter(deadline: .now() + segundos) { [weak self] in
            MainActor.assumeIsolated { if self?.turnoAviso == turno { self?.aviso = nil } }
        }
    }
}

/// **Lo del navegador de Windows 0b005076**: sin anuncios (reglas de WebKit
/// y los guiones de los huecos y de YouTube), el ojo para permitirlos en una
/// web, guardar la pagina en PDF en «Mensajes guardados» y el aviso del
/// inicio de sesion de Google.
@MainActor
enum LoDelNavegador {
    static let idReglas = "PinDeskAnuncios"

    static var nucleo: Nucleo? { CapturadorIPad.compartido.almacen?.nucleo }

    static func dominio(_ w: WKWebView) -> String { w.url?.host ?? "" }

    /// Compila la lista (o la de lo permitido de ahora) y la pone en `w`.
    static func ponerReglas(en w: WKWebView, recargar: Bool = false) {
        guard let nucleo else { return }
        let json = nucleo.anunciosReglas()
        let control = w.configuration.userContentController
        WKContentRuleListStore.default()?.compileContentRuleList(forIdentifier: idReglas, encodedContentRuleList: json) { lista, _ in
            MainActor.assumeIsolated {
                control.removeAllContentRuleLists()
                if let lista { control.add(lista) }
                if recargar { w.reload() }
            }
        }
    }

    static func alCargar(_ w: WKWebView, estado: EstadoNavegador) {
        guard let nucleo else { return }
        let d = dominio(w)
        estado.sinAnuncios = nucleo.anunciosActivosEn(dominio: d)
        if !estado.esPdf, let u = w.url?.absoluteString, pdfDeLaWeb(direccion: u, tipo: "", disposicion: "").esPdf {
            estado.esPdf = true
        }
        if VersionDeLaApp.guionesDeAnuncios(d) {
            for g in nucleo.anunciosGuiones(dominio: d) { w.evaluateJavaScript(g, completionHandler: nil) }
        }
        if let u = w.url?.absoluteString, esLoginDeGoogle(url: u) {
            estado.avisar(Lengua.t("navegar-login-google"), segundos: 8)
        }
    }

    /// **El ojo**: permite o vuelve a quitar los anuncios en esta web.
    static func alternarAnuncios(_ w: WKWebView, estado: EstadoNavegador) {
        guard let nucleo, !dominio(w).isEmpty else { return }
        estado.sinAnuncios = nucleo.anunciosCambiar(dominio: dominio(w))
        ponerReglas(en: w, recargar: true)
    }

    /// **La pagina en PDF al chat** («Mensajes guardados»).
    static func guardarEnPdf(_ w: WKWebView, estado: EstadoNavegador) {
        guard let nucleo else { return }
        let titulo = (w.title ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        let base = (titulo.isEmpty ? (w.url?.host ?? "pagina") : titulo)
            .replacingOccurrences(of: "/", with: "-").replacingOccurrences(of: ":", with: "-")
        let nombre = String(base.prefix(80)) + ".pdf"
        w.createPDF { r in
            MainActor.assumeIsolated {
                guard case .success(let datos) = r else {
                    estado.avisar(Lengua.t("navegar-guardar-pdf-mal"))
                    return
                }
                let tmp = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".pdf")
                do {
                    try datos.write(to: tmp)
                    let chat = try nucleo.chatGuardados().id
                    _ = try nucleo.adjuntar(chat: chat, rutaOrigen: tmp.path, nombre: nombre)
                    try? FileManager.default.removeItem(at: tmp)
                    NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
                    estado.avisar(Lengua.t("navegar-guardado-pdf", ["nombre": nombre]))
                } catch {
                    estado.avisar(Lengua.t("navegar-guardar-pdf-mal"))
                }
            }
        }
    }
}

// MARK: Guardar en HTML y los PDF al lector (Windows 8e846557)

extension LoDelNavegador {
    /// Mira la respuesta de la pagina: si es un PDF. Devuelve `true` si se
    /// cancela porque llega como descarga y se abre en el lector.
    static func mirarRespuesta(_ r: URLResponse, estado: EstadoNavegador, web: WKWebView) -> Bool {
        let http = r as? HTTPURLResponse
        let disposicion = http?.value(forHTTPHeaderField: "Content-Disposition") ?? ""
        let u = r.url?.absoluteString ?? ""
        let pdf = pdfDeLaWeb(direccion: u, tipo: r.mimeType ?? "", disposicion: disposicion)
        estado.esPdf = pdf.esPdf
        guard pdf.esPdf, disposicion.lowercased().contains("attachment"), let url = r.url else { return false }
        abrirPdf(url, nombre: pdf.nombre, web: web, estado: estado)
        return true
    }

    /// «Abrir en el lector»: baja la pagina de ahora con su sesion.
    static func pdfAlLector(_ w: WKWebView, estado: EstadoNavegador) {
        guard let url = w.url else { return }
        let pdf = pdfDeLaWeb(direccion: url.absoluteString, tipo: "application/pdf", disposicion: "")
        abrirPdf(url, nombre: pdf.nombre, web: w, estado: estado)
    }

    private static func abrirPdf(_ url: URL, nombre: String, web: WKWebView, estado: EstadoNavegador) {
        guard let nucleo else { return }
        sesion(de: web) { s in
            Task { @MainActor in
                do {
                    let (datos, _) = try await s.data(from: url)
                    guard pareceUnPdf(cabeza: datos.prefix(1024)) else { throw CocoaError(.fileReadCorruptFile) }
                    let dir = URL(fileURLWithPath: nucleo.raiz()).appendingPathComponent("cache/web-pdf", isDirectory: true)
                        .appendingPathComponent(UUID().uuidString, isDirectory: true)
                    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
                    let destino = dir.appendingPathComponent(nombre)
                    try datos.write(to: destino)
                    // Al lector del iPad (el navegador se cierra para verlo).
                    NavegadorDelAgente.compartido.cerrarParaVer {
                        Navegacion.compartida.abrirFichero(destino, titulo: nombre)
                    }
                } catch {
                    estado.avisar(Lengua.t("navegar-pdf-mal"), segundos: 5)
                }
            }
        }
    }

    /// Una sesion de red con las cookies del navegador.
    private static func sesion(de w: WKWebView, _ hecho: @escaping @MainActor (URLSession) -> Void) {
        w.configuration.websiteDataStore.httpCookieStore.getAllCookies { cookies in
            MainActor.assumeIsolated {
                let conf = URLSessionConfiguration.ephemeral
                let tarro = HTTPCookieStorage()
                for c in cookies { tarro.setCookie(c) }
                conf.httpCookieStorage = tarro
                conf.timeoutIntervalForRequest = 20
                hecho(URLSession(configuration: conf))
            }
        }
    }

    /// **La pagina en HTML al chat**: un solo `.html` con los estilos y las
    /// imagenes dentro (sin guiones), en «Mensajes guardados».
    static func guardarEnHtml(_ w: WKWebView, estado: EstadoNavegador) {
        guard let nucleo, !estado.guardando else { return }
        estado.guardando = true
        estado.avisar(Lengua.t("navegar-guardando-html"), segundos: 30)
        let nombre = paginaNombre(titulo: w.title ?? "", direccion: w.url?.absoluteString ?? "", extension: "html")
        w.evaluateJavaScript(paginaGuion()) { valor, _ in
            MainActor.assumeIsolated {
                guard let valor, !(valor is NSNull),
                      let json = try? JSONSerialization.data(withJSONObject: valor),
                      let crudo = String(data: json, encoding: .utf8),
                      let pide = paginaPide(crudo: crudo) else {
                    estado.guardando = false
                    estado.avisar(Lengua.t("navegar-guardar-html-mal"))
                    return
                }
                sesion(de: w) { s in
                    Task { @MainActor in
                        let tope = Int(paginaTopePorArchivo())
                        var bajados: [BajadoDeLaPagina] = []
                        var vistos = Set<String>()
                        for d in pide.estilos + pide.imagenes.prefix(80) where vistos.insert(d).inserted {
                            guard let u = URL(string: d), u.scheme == "https" || u.scheme == "http" else { continue }
                            guard let bajado = try? await s.data(from: u), bajado.0.count <= tope else { continue }
                            bajados.append(BajadoDeLaPagina(direccion: d, bytes: bajado.0, tipo: bajado.1.mimeType ?? ""))
                        }
                        defer { estado.guardando = false }
                        guard let html = paginaIncrustar(crudo: crudo, bajados: bajados) else {
                            estado.avisar(Lengua.t("navegar-guardar-html-mal"))
                            return
                        }
                        let tmp = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".html")
                        do {
                            try html.write(to: tmp, atomically: true, encoding: .utf8)
                            let chat = try nucleo.chatGuardados().id
                            _ = try nucleo.adjuntar(chat: chat, rutaOrigen: tmp.path, nombre: nombre)
                            try? FileManager.default.removeItem(at: tmp)
                            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
                            estado.avisar(Lengua.t("navegar-guardado-pdf", ["nombre": nombre]))
                        } catch {
                            estado.avisar(Lengua.t("navegar-guardar-html-mal"))
                        }
                    }
                }
            }
        }
    }
}

/// La barra de la ventana del navegador y la burbuja del agente.
struct VistaNavegador: View {
    let web: WKWebView
    @ObservedObject var estado: EstadoNavegador
    let cerrar: () -> Void
    @Environment(\.horizontalSizeClass) private var clase

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                Button(action: cerrar) { Image(systemName: "xmark") }.buttonStyle(.borderless)
                    .accessibilityLabel("Cerrar")
                Text("WEB").font(.system(size: 11, weight: .bold)).foregroundStyle(.white)
                    .padding(.horizontal, 8).padding(.vertical, 3)
                    .background(Color(hex: 0x0A84FF), in: Capsule())
                Button { web.goBack() } label: { Image(systemName: "chevron.left") }.buttonStyle(.borderless)
                Button { web.goForward() } label: { Image(systemName: "chevron.right") }.buttonStyle(.borderless)
                Button { web.reload() } label: { Image(systemName: "arrow.clockwise") }.buttonStyle(.borderless)
                Text(estado.direccion).font(.callout).foregroundStyle(.secondary).lineLimit(1)
                Spacer(minLength: 4)
                if clase == .compact {
                    // En el iPhone no caben sueltos: van al «⋯».
                    Menu { opciones } label: { Image(systemName: "ellipsis.circle") }
                        .accessibilityLabel(Lengua.t("v2menus-mas"))
                } else {
                    Button { LoDelNavegador.alternarAnuncios(web, estado: estado) } label: {
                        Image(systemName: estado.sinAnuncios ? "eye.slash" : "eye")
                    }
                    .buttonStyle(.borderless)
                    .accessibilityLabel(Lengua.t("navegar-anuncios"))
                    if estado.esPdf {
                        Button { LoDelNavegador.pdfAlLector(web, estado: estado) } label: { Image(systemName: "book") }
                            .buttonStyle(.borderless)
                            .accessibilityLabel(Lengua.t("navegar-pdf-lector"))
                    }
                    Menu { guardar } label: { Image(systemName: "doc.badge.arrow.up") }
                        .menuIndicator(.hidden)
                        .accessibilityLabel(Lengua.t("navegar-guardar-en-chat"))
                    Button {
                        if let u = web.url { UIApplication.shared.open(u) }
                    } label: { Image(systemName: "safari") }
                        .buttonStyle(.borderless)
                        .accessibilityLabel("Abrir en Safari")
                }
            }
            .padding(.horizontal, 12).frame(height: 44)
            ZStack(alignment: .bottom) {
                VistaWeb(web: web)
                if let aviso = estado.aviso {
                    Text(aviso).font(.callout).foregroundStyle(.white)
                        .padding(.horizontal, 14).padding(.vertical, 8)
                        .background(Color(hex: 0x0A84FF).opacity(0.9), in: Capsule())
                        .padding(.bottom, estado.burbuja.isEmpty ? 18 : 64)
                        .allowsHitTesting(false)
                }
                if !estado.burbuja.isEmpty {
                    Text(estado.burbuja).font(.callout).foregroundStyle(.white)
                        .padding(.horizontal, 14).padding(.vertical, 8)
                        .background(Color.black.opacity(0.7), in: Capsule())
                        .padding(.bottom, 18)
                        .allowsHitTesting(false)
                }
            }
        }
    }
}

extension VistaNavegador {
    /// Guardar la pagina en «Mensajes guardados»: en PDF o en HTML.
    @ViewBuilder var guardar: some View {
        Button { LoDelNavegador.guardarEnPdf(web, estado: estado) } label: {
            Label(Lengua.t("navegar-formato-pdf"), systemImage: "doc.richtext")
        }
        Button { LoDelNavegador.guardarEnHtml(web, estado: estado) } label: {
            Label(Lengua.t("navegar-formato-html"), systemImage: "chevron.left.forwardslash.chevron.right")
        }
        .disabled(estado.guardando)
    }

    /// Todo lo de la derecha, junto, para el «⋯» del iPhone.
    @ViewBuilder var opciones: some View {
        Button { LoDelNavegador.alternarAnuncios(web, estado: estado) } label: {
            Label(Lengua.t("navegar-anuncios"), systemImage: estado.sinAnuncios ? "eye.slash" : "eye")
        }
        if estado.esPdf {
            Button { LoDelNavegador.pdfAlLector(web, estado: estado) } label: {
                Label(Lengua.t("navegar-pdf-lector"), systemImage: "book")
            }
        }
        Menu { guardar } label: { Label(Lengua.t("navegar-guardar-en-chat"), systemImage: "doc.badge.arrow.up") }
        Button {
            if let u = web.url { UIApplication.shared.open(u) }
        } label: { Label("Abrir en Safari", systemImage: "safari") }
    }
}

private struct VistaWeb: UIViewRepresentable {
    let web: WKWebView
    func makeUIView(context: Context) -> WKWebView { web }
    func updateUIView(_ v: WKWebView, context: Context) {}
}

/// Lo que devuelve una llamada de WebKit, de su hilo al del turno.
private final class Caja<T>: @unchecked Sendable {
    var valor: T?
}
