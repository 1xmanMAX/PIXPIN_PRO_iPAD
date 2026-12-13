// **Los GIF animados** en el chat y la galeria (Windows 2c79041f,
// `pindesk_ui::gif_animado`; Mac 88c3631f). Encima de la miniatura quieta,
// si el fichero es un GIF de varios fotogramas, va el GIF moviendose
// (`UIImageView` con sus fotogramas y su ritmo). Con «Reducir movimiento»
// del sistema se queda quieto. Se lee en segundo plano y, de cada fichero,
// se mira una sola vez si se mueve.

import ImageIO
import SwiftUI
import UIKit

enum GifAnimado {
    private static var conVarios: [URL: Bool] = [:]
    private static let cerrojo = NSLock()

    /// Si es un `.gif` con mas de un fotograma (en cache tras la primera vez).
    static func seMueve(_ url: URL) -> Bool {
        guard url.pathExtension.lowercased() == "gif" else { return false }
        cerrojo.lock()
        if let s = conVarios[url] { cerrojo.unlock(); return s }
        cerrojo.unlock()
        var n = 0
        if let f = CGImageSourceCreateWithURL(url as CFURL, nil) { n = CGImageSourceGetCount(f) }
        cerrojo.lock()
        conVarios[url] = n > 1
        cerrojo.unlock()
        return n > 1
    }

    @MainActor static var quieto: Bool { UIAccessibility.isReduceMotionEnabled }

    /// Los fotogramas con su duracion (como mucho 300, a 1024 px de lado).
    static func animada(_ url: URL) -> UIImage? {
        guard let f = CGImageSourceCreateWithURL(url as CFURL, nil) else { return nil }
        let n = min(CGImageSourceGetCount(f), 300)
        guard n > 1 else { return nil }
        let opciones: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceThumbnailMaxPixelSize: 1024,
            kCGImageSourceCreateThumbnailWithTransform: true,
        ]
        var fotos: [UIImage] = []
        var total = 0.0
        for i in 0 ..< n {
            guard let img = CGImageSourceCreateThumbnailAtIndex(f, i, opciones as CFDictionary) else { continue }
            fotos.append(UIImage(cgImage: img))
            total += retraso(f, i)
        }
        return fotos.isEmpty ? nil : UIImage.animatedImage(with: fotos, duration: max(total, 0.1))
    }

    /// Lo que dura un fotograma (los de menos de 20 ms van a 100 ms, como
    /// hacen los navegadores).
    private static func retraso(_ f: CGImageSource, _ i: Int) -> Double {
        let p = CGImageSourceCopyPropertiesAtIndex(f, i, nil) as? [CFString: Any]
        let gif = p?[kCGImagePropertyGIFDictionary] as? [CFString: Any]
        let d = (gif?[kCGImagePropertyGIFUnclampedDelayTime] as? Double)
            ?? (gif?[kCGImagePropertyGIFDelayTime] as? Double) ?? 0.1
        return d < 0.02 ? 0.1 : d
    }
}

/// El GIF animado, escalado para caber (o llenar) su sitio.
struct VistaGifAnimado: UIViewRepresentable {
    let imagen: UIImage
    var llenar = false

    func makeUIView(context: Context) -> UIImageView {
        let v = UIImageView(image: imagen)
        v.contentMode = llenar ? .scaleAspectFill : .scaleAspectFit
        v.clipsToBounds = true
        v.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        v.setContentCompressionResistancePriority(.defaultLow, for: .vertical)
        v.startAnimating()
        return v
    }

    func updateUIView(_ v: UIImageView, context: Context) {}
}

/// Pone el GIF animado encima de su miniatura quieta, si se mueve.
struct ConGifAnimado: ViewModifier {
    let url: URL
    var llenar = false
    @State private var animada: UIImage?

    func body(content: Content) -> some View {
        content
            .overlay {
                if let animada { VistaGifAnimado(imagen: animada, llenar: llenar).allowsHitTesting(false) }
            }
            .task(id: url) {
                guard url.pathExtension.lowercased() == "gif", !GifAnimado.quieto else { animada = nil; return }
                let u = url
                animada = await Task.detached(priority: .utility) {
                    GifAnimado.seMueve(u) ? GifAnimado.animada(u) : nil
                }.value
            }
    }
}
