// **Una pagina HTML a PDF** con WebKit (lo que en Windows hace WebView2; Mac
// 6526b84): los apuntes de la memoria de la clase (`memoria_de_la_clase`).
// Se carga sin ventana, con permiso de leer su carpeta (las capturas van
// como `file://`), y se pasa a PDF cuando acaba de cargar. El PDF queda
// junto al HTML.

import UIKit
import WebKit

@MainActor
enum HtmlAPdf {
    /// El PDF de `html` (al lado, `.pdf`), o `nil` si no se pudo.
    static func pasar(_ html: URL) async -> URL? {
        // Un A4 a 96 ppp, como el Mac.
        let web = WKWebView(frame: CGRect(x: 0, y: 0, width: 794, height: 1123))
        let espera = EsperaDeCarga()
        web.navigationDelegate = espera
        web.loadFileURL(html, allowingReadAccessTo: html.deletingLastPathComponent().deletingLastPathComponent())
        guard await espera.cargada() else { return nil }
        let datos: Data? = await withCheckedContinuation { c in
            web.createPDF { r in c.resume(returning: try? r.get()) }
        }
        guard let datos else { return nil }
        let destino = html.deletingPathExtension().appendingPathExtension("pdf")
        return (try? datos.write(to: destino)) != nil ? destino : nil
    }
}

/// Espera a que la pagina acabe de cargar (o falle).
@MainActor
private final class EsperaDeCarga: NSObject, WKNavigationDelegate {
    private var continuacion: CheckedContinuation<Bool, Never>?
    private var resultado: Bool?

    func cargada() async -> Bool {
        if let resultado { return resultado }
        return await withCheckedContinuation { continuacion = $0 }
    }

    private func acabar(_ bien: Bool) {
        guard resultado == nil else { return }
        resultado = bien
        continuacion?.resume(returning: bien)
        continuacion = nil
    }

    func webView(_ w: WKWebView, didFinish n: WKNavigation!) { acabar(true) }
    func webView(_ w: WKWebView, didFail n: WKNavigation!, withError e: Error) { acabar(false) }
    func webView(_ w: WKWebView, didFailProvisionalNavigation n: WKNavigation!, withError e: Error) { acabar(false) }
}
