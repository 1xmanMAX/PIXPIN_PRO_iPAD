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
    /// Avisa cuando acaba de cargar.
    private let cargada = DispatchSemaphore(value: 0)

    // MARK: Del hilo del turno al principal

    private func enElPrincipal<T>(_ f: @MainActor () -> T) -> T {
        if Thread.isMainThread { return MainActor.assumeIsolated { f() } }
        return DispatchQueue.main.sync { MainActor.assumeIsolated { f() } }
    }

    @MainActor private func vista() -> WKWebView {
        if let web { return web }
        let w = WKWebView(frame: CGRect(x: 0, y: 0, width: 1024, height: 768))
        w.navigationDelegate = self
        w.allowsBackForwardNavigationGestures = true
        web = w
        return w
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
        MainActor.assumeIsolated { estado.direccion = w.url?.absoluteString ?? "" }
    }

    nonisolated func webView(_ w: WKWebView, didFail n: WKNavigation!, withError e: Error) { cargada.signal() }

    nonisolated func webView(_ w: WKWebView, didFailProvisionalNavigation n: WKNavigation!, withError e: Error) {
        cargada.signal()
    }
}

@MainActor
final class EstadoNavegador: ObservableObject {
    @Published var burbuja = ""
    @Published var direccion = ""
}

/// La barra de la ventana del navegador y la burbuja del agente.
struct VistaNavegador: View {
    let web: WKWebView
    @ObservedObject var estado: EstadoNavegador
    let cerrar: () -> Void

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
                Spacer()
                Button {
                    if let u = web.url { UIApplication.shared.open(u) }
                } label: { Image(systemName: "safari") }
                    .buttonStyle(.borderless)
                    .accessibilityLabel("Abrir en Safari")
            }
            .padding(.horizontal, 12).frame(height: 44)
            ZStack(alignment: .bottom) {
                VistaWeb(web: web)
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

private struct VistaWeb: UIViewRepresentable {
    let web: WKWebView
    func makeUIView(context: Context) -> WKWebView { web }
    func updateUIView(_ v: WKWebView, context: Context) {}
}

/// Lo que devuelve una llamada de WebKit, de su hilo al del turno.
private final class Caja<T>: @unchecked Sendable {
    var valor: T?
}
