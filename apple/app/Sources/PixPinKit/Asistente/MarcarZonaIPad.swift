// **«Marcar zona»** del agente (Windows a6992fea, Mac a30d955a) en el iPad y
// el iPhone: la foto de la app a pantalla completa, oscurecida; se arrastra
// el recuadro de lo que se quiere preguntar y al soltarlo queda elegido.

import SwiftUI
import UIKit

@MainActor
enum MarcarZonaIPad {
    private static var ventana: UIWindow?

    /// Pide la zona sobre `foto`: su recorte y donde esta; `nil` si se cancela.
    static func pedir(sobre foto: UIImage, elegida: @escaping @MainActor ((imagen: CGImage, sitio: CGRect)?) -> Void) {
        guard ventana == nil, let escena = ArribaUIKit.escena(), let entera = foto.cgImage else { return elegida(nil) }
        let v = UIWindow(windowScene: escena)
        v.windowLevel = UIWindow.Level(rawValue: UIWindow.Level.alert.rawValue + 1)
        v.rootViewController = UIHostingController(rootView: VistaMarcarZona(foto: foto) { r in
            ventana?.isHidden = true
            ventana = nil
            elegida(r.flatMap { z in recortar(entera, z, escala: foto.scale).map { (imagen: $0, sitio: z) } })
        })
        ventana = v
        v.makeKeyAndVisible()
    }

    /// El trozo `r` (en puntos de la foto). `nil` si es un toque suelto.
    nonisolated static func recortar(_ img: CGImage, _ r: CGRect, escala: CGFloat) -> CGImage? {
        guard r.width >= 12, r.height >= 12 else { return nil }
        let px = CGRect(x: r.minX * escala, y: r.minY * escala, width: r.width * escala, height: r.height * escala)
            .integral.intersection(CGRect(x: 0, y: 0, width: img.width, height: img.height))
        return px.isEmpty ? nil : img.cropping(to: px)
    }

    /// El recorte en JPEG, a 1568 px de lado como mucho (lo que mira el
    /// modelo).
    nonisolated static func jpeg(_ img: CGImage) -> (datos: Data, ancho: UInt32, alto: UInt32)? {
        let escala = min(1, 1568 / CGFloat(max(img.width, img.height, 1)))
        let tam = CGSize(width: max((CGFloat(img.width) * escala).rounded(), 1),
                         height: max((CGFloat(img.height) * escala).rounded(), 1))
        let formato = UIGraphicsImageRendererFormat()
        formato.scale = 1
        formato.opaque = true
        let datos = UIGraphicsImageRenderer(size: tam, format: formato).jpegData(withCompressionQuality: 0.85) { _ in
            UIImage(cgImage: img).draw(in: CGRect(origin: .zero, size: tam))
        }
        return datos.isEmpty ? nil : (datos, UInt32(tam.width), UInt32(tam.height))
    }
}

private struct VistaMarcarZona: View {
    let foto: UIImage
    let hecho: (CGRect?) -> Void
    @State private var zona: CGRect?

    var body: some View {
        ZStack(alignment: .top) {
            Image(uiImage: foto)
                .resizable()
                .overlay {
                    // Lo de fuera, oscuro; lo marcado, tal cual.
                    Path { p in
                        p.addRect(CGRect(origin: .zero, size: foto.size))
                        if let zona { p.addRect(zona) }
                    }
                    .fill(Color.black.opacity(0.45), style: FillStyle(eoFill: true))
                }
                .overlay {
                    if let zona {
                        Path(zona).stroke(Color.accentColor, lineWidth: 2)
                    }
                }
                .frame(width: foto.size.width, height: foto.size.height)
                .contentShape(Rectangle())
                .gesture(DragGesture(minimumDistance: 4)
                    .onChanged { zona = RecorteCaptura.rectEntre($0.startLocation, $0.location) }
                    .onEnded { v in
                        let r = RecorteCaptura.rectEntre(v.startLocation, v.location)
                        if r.width >= 12, r.height >= 12 { hecho(r) } else { zona = nil }
                    })
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .ignoresSafeArea()
            if zona == nil {
                Button { hecho(nil) } label: {
                    Label("Arrastra sobre lo que quieras preguntar", systemImage: "xmark")
                        .font(.callout.weight(.medium))
                        .padding(.horizontal, 16).padding(.vertical, 11)
                }
                .buttonStyle(.plain)
                .cristal(Capsule(), interactivo: true)
                .keyboardShortcut(.escape, modifiers: [])
                .accessibilityHint("Cancelar")
                .padding(.top, 12)
            }
        }
    }
}
