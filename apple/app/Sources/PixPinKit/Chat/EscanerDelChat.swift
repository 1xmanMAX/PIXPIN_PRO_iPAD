// **«Escanear» de la hoja de adjuntar**: el escaner de documentos del iPhone
// (el de Notas, VisionKit): busca la hoja, la endereza y la recorta, una o
// varias. Al chat va un solo PDF con todas.

import PixPinCore
import SwiftUI
import UIKit
import VisionKit

struct EscanerDelChat: UIViewControllerRepresentable {
    /// El PDF hecho, o `nil` si se cancelo o fallo.
    let alAcabar: (URL?) -> Void

    static var sePuede: Bool { VNDocumentCameraViewController.isSupported }

    func makeCoordinator() -> Coordinador { Coordinador(alAcabar) }

    func makeUIViewController(context: Context) -> VNDocumentCameraViewController {
        let c = VNDocumentCameraViewController()
        c.delegate = context.coordinator
        return c
    }

    func updateUIViewController(_ c: VNDocumentCameraViewController, context: Context) {}

    final class Coordinador: NSObject, VNDocumentCameraViewControllerDelegate {
        private let alAcabar: (URL?) -> Void

        init(_ alAcabar: @escaping (URL?) -> Void) { self.alAcabar = alAcabar }

        func documentCameraViewController(_ controller: VNDocumentCameraViewController,
                                          didFinishWith scan: VNDocumentCameraScan) {
            let acabar = alAcabar
            Task { @MainActor in
                let url = await Task.detached(priority: .userInitiated) {
                    EscanerDelChat.pdf(paginas: scan.pageCount, nombre: EscanerDelChat.nombre()) { scan.imageOfPage(at: $0) }
                }.value
                acabar(url)
            }
        }

        func documentCameraViewControllerDidCancel(_ controller: VNDocumentCameraViewController) { alAcabar(nil) }

        func documentCameraViewController(_ controller: VNDocumentCameraViewController, didFailWithError error: Error) {
            alAcabar(nil)
        }
    }

    /// «Escaneo 2026-12-23 14.05».
    nonisolated static func nombre(_ fecha: Date = Date()) -> String {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyy-MM-dd HH.mm"
        return "Escaneo \(f.string(from: fecha))"
    }

    /// Las hojas en un PDF, cada una del ancho de un A4 y con su forma. De
    /// una en una, que varias fotos a la vez no caben en memoria.
    nonisolated static func pdf(paginas: Int, nombre: String, _ hoja: (Int) -> UIImage) -> URL? {
        guard paginas > 0 else { return nil }
        let carpeta = FileManager.default.temporaryDirectory.appendingPathComponent("escaneo-\(UUID().uuidString)")
        let url = carpeta.appendingPathComponent(nombre + ".pdf")
        let ancho: CGFloat = 595
        do {
            try FileManager.default.createDirectory(at: carpeta, withIntermediateDirectories: true)
            try UIGraphicsPDFRenderer(bounds: CGRect(x: 0, y: 0, width: ancho, height: 842)).writePDF(to: url) { ctx in
                for i in 0 ..< paginas {
                    autoreleasepool {
                        let foto = hoja(i)
                        guard foto.size.width > 0 else { return }
                        // En JPEG: el PDF la guarda tal cual, sin hincharse.
                        let ligera = foto.jpegData(compressionQuality: 0.75).flatMap(UIImage.init(data:)) ?? foto
                        let caja = CGRect(x: 0, y: 0, width: ancho, height: ancho * foto.size.height / foto.size.width)
                        ctx.beginPage(withBounds: caja, pageInfo: [:])
                        ligera.draw(in: caja)
                    }
                }
            }
            return url
        } catch {
            return nil
        }
    }
}
