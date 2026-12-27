// **Los planos DWG y DXF, vistos desde cualquier app** (el usuario,
// 27-dic-2026: tocar un plano en WhatsApp y verlo). iOS no deja elegir con que
// app se abre lo que se toca dentro de otra, pero las que ensenan los ficheros
// con la Vista Rapida del sistema le preguntan a esta extension por los tipos
// que el no conoce. El nucleo lee el plano y hace su pagina web, la misma que se
// comparte: se mueve, se acerca y lleva sus capas.
//
// El sistema le deja poca memoria (unos 120 MB): un plano enorme puede no caber,
// y entonces sale el icono de siempre con «Compartir».

import PixPinCore
import QuickLook
import UIKit
import WebKit

@objc(ControladorVistaPrevia)
final class ControladorVistaPrevia: UIViewController, QLPreviewingController {
    private let web = WKWebView(frame: .zero)

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .white
        web.frame = view.bounds
        web.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        web.scrollView.contentInsetAdjustmentBehavior = .never
        view.addSubview(web)
    }

    func preparePreviewOfFile(at url: URL, completionHandler handler: @escaping (Error?) -> Void) {
        let hecho = UncheckedSendableBox(handler)
        DispatchQueue.global(qos: .userInitiated).async {
            let r = Result { try Self.pagina(de: url) }
            DispatchQueue.main.async {
                switch r {
                case let .success(p):
                    self.web.loadFileURL(p, allowingReadAccessTo: p.deletingLastPathComponent())
                    hecho.valor(nil)
                case let .failure(e): hecho.valor(e)
                }
            }
        }
    }

    /// El plano como pagina web, en la carpeta temporal de la extension.
    private nonisolated static func pagina(de url: URL) throws -> URL {
        let gestor = FileManager.default
        let casa = gestor.temporaryDirectory.appendingPathComponent("vista-previa", isDirectory: true)
        // Lo del plano de antes.
        try? gestor.removeItem(at: casa)
        let raiz = casa.appendingPathComponent("raiz", isDirectory: true)
        try gestor.createDirectory(at: raiz, withIntermediateDirectories: true)
        let permiso = url.startAccessingSecurityScopedResource()
        defer { if permiso { url.stopAccessingSecurityScopedResource() } }
        let copia = casa.appendingPathComponent(url.lastPathComponent)
        try gestor.copyItem(at: url, to: copia)
        let plano = try Nucleo.abrir(raiz: raiz.path, nombreDelAparato: "Vista previa").abrirPlano(ruta: copia.path)
        let html = try plano.paginaWeb(anotado: AnotadoPlano(cotas: [], marcos: []), claro: true)
        let destino = casa.appendingPathComponent("plano.html")
        try Data(html.utf8).write(to: destino)
        return destino
    }
}

private struct UncheckedSendableBox<T>: @unchecked Sendable {
    let valor: T
    init(_ valor: T) { self.valor = valor }
}
