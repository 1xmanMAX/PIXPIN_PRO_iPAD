// **Los lectores en oscuro (luna/sol)**: la luz invertida y el **tono
// conservado** (el `invert(1) hue-rotate(180deg)` del movil): lo blanco pasa
// a un gris muy oscuro, lo negro a un gris muy claro, y una raya roja sigue
// roja.
//
// En un PDF lo hace la tarjeta grafica con **la vista entera**
// (`NocheDeLasHojas`), no cada hoja al pintarse: PDFKit pinta por bloques y
// ensena la hoja en blanco mientras tanto, y al alejar se veian unos bloques
// blancos y otros ya oscuros. Asi lo que aun no esta pintado tambien sale
// oscuro. La tinta va debajo del filtro, con sus colores de siempre.

import SwiftUI
import UIKit
import PixPinCore

/// Como se ven las hojas de un documento.
public struct TonoHojas: Equatable, Sendable {
    public var negativo = false
    public var oscuro = false

    public init(negativo: Bool = false, oscuro: Bool = false) {
        self.negativo = negativo
        self.oscuro = oscuro
    }

    /// Lo blanco del documento en oscuro (`oscuro::PAPEL` de Windows).
    static var papelOscuro: ColorLienzo {
        NegroPuro.activo ? ColorLienzo(r: 0, g: 0, b: 0, a: 1) : ColorLienzo(r: 0x1F / 255, g: 0x1F / 255, b: 0x22 / 255, a: 1)
    }
}

/// **De noche, la vista entera del documento**. Con el contraste negativo se
/// invierte y a la vez el blanco queda en `TonoHojas.papelOscuro` (0x1F); el
/// giro de 180 grados devuelve el tono a cada color. De dia no hace nada.
struct NocheDeLasHojas: ViewModifier {
    let activa: Bool
    private let contraste: Double
    static var contraste: Double { 2 * Double(TonoHojas.papelOscuro.r) - 1 }

    init(activa: Bool) {
        self.activa = activa
        contraste = Self.contraste
    }

    func body(content: Content) -> some View {
        content
            .hueRotation(.degrees(activa ? 180 : 0))
            .contrast(activa ? contraste : 1)
    }

    /// Lo que no tiene que cambiar (una pegatina), pintado al reves para que
    /// el filtro lo deje como era: la cuenta de arriba, despejada.
    static func alReves(_ imagen: UIImage) -> UIImage {
        guard let cg = imagen.cgImage, let filtro = CIFilter(name: "CIColorMatrix") else { return imagen }
        let k = 1 / contraste
        let luz = [0.213, 0.715, 0.072]
        // salida = (g(entrada) - 1/2) * c + 1/2, con g el giro (2 * luz - 1).
        func fila(_ n: Int) -> CIVector {
            func v(_ j: Int) -> CGFloat { CGFloat(k * (2 * luz[j] - (j == n ? 1 : 0))) }
            return CIVector(x: v(0), y: v(1), z: v(2), w: 0)
        }
        let suelo = CGFloat(0.5 - 0.5 * k)
        filtro.setValue(CIImage(cgImage: cg, options: [.colorSpace: NSNull()]), forKey: kCIInputImageKey)
        filtro.setValue(fila(0), forKey: "inputRVector")
        filtro.setValue(fila(1), forKey: "inputGVector")
        filtro.setValue(fila(2), forKey: "inputBVector")
        filtro.setValue(CIVector(x: suelo, y: suelo, z: suelo, w: 0), forKey: "inputBiasVector")
        guard let sale = filtro.outputImage,
              let hecha = pintor.createCGImage(sale, from: sale.extent, format: .RGBA8,
                                               colorSpace: CGColorSpace(name: CGColorSpace.sRGB)) else { return imagen }
        return UIImage(cgImage: hecha, scale: imagen.scale, orientation: .up)
    }

    private static let pintor = CIContext(options: [.workingColorSpace: NSNull(), .outputColorSpace: NSNull()])
}

extension LienzoLeido {
    /// **La tinta sobre otro papel**: cada color, adaptado como lo adapta el
    /// motor (`contraste::adaptar`). `cache` guarda lo ya calculado.
    func sobrePapel(_ papel: ColorLienzo, cache: inout [ColorLienzo: ColorLienzo]) -> LienzoLeido {
        func adaptar(_ x: ColorLienzo, a q: ColorLienzo) -> ColorLienzo {
            let v = tintaSobrePapel(color: [Float(x.r), Float(x.g), Float(x.b), Float(x.a)],
                                    papel: [Float(q.r), Float(q.g), Float(q.b)])
            return v.count == 4 ? ColorLienzo(r: CGFloat(v[0]), g: CGFloat(v[1]), b: CGFloat(v[2]), a: CGFloat(v[3])) : x
        }
        func c(_ x: ColorLienzo) -> ColorLienzo {
            if let y = cache[x] { return y }
            // El propio papel (las hojas de un cuaderno) no es tinta: se queda.
            if abs(x.r - papel.r) < 0.004, abs(x.g - papel.g) < 0.004, abs(x.b - papel.b) < 0.004 { return x }
            let y = adaptar(x, a: papel)
            cache[x] = y
            return y
        }
        // **Lo escrito dentro de una figura rellena se lee sobre su relleno**,
        // no sobre el papel: en una caja celeste, de noche, la letra negra
        // pasaba a blanca y no se leia.
        var rellenos: [(caja: CGRect, path: CGPath, color: ColorLienzo)] = []
        func letra(_ x: ColorLienzo, en q: CGPoint) -> ColorLienzo {
            guard let r = rellenos.last(where: { $0.caja.contains(q) && $0.path.contains(q, using: .evenOdd) })
            else { return c(x) }
            return adaptar(x, a: r.color)
        }
        var otro = self
        otro.papelAdaptado = papel
        otro.figuras = figuras.map { f -> FiguraLienzo in
            switch f {
            case let .relleno(path, col):
                let nuevo = c(col)
                if nuevo.a > 0.6 { rellenos.append((path.boundingBoxOfPath, path, nuevo)) }
                return .relleno(path, nuevo)
            case let .tinta(path, col): return .tinta(path, c(col))
            case let .linea(path, col, grosor, estilo): return .linea(path, c(col), grosor: grosor, estilo: estilo)
            case let .texto(t, origen, tam, anchoMax, familia, negrita, cursiva, col, angulo, centro):
                return .texto(t, origen: origen, tam: tam, anchoMax: anchoMax, familia: familia, negrita: negrita,
                       cursiva: cursiva, letra(col, en: CGPoint(x: origen.x + tam / 2, y: origen.y + tam * 0.6)), angulo: angulo, centro: centro)
            case let .rotulo(t, origen, tam, familia, col, halo, grosorHalo, centro, angulo):
                return .rotulo(t, origen: origen, tam: tam, familia: familia, c(col), halo: c(halo),
                        grosorHalo: grosorHalo, centro: centro, angulo: angulo)
            case .velo, .imagen: return f
            }
        }
        return otro
    }
}

extension ColorLienzo: Hashable {
    public func hash(into h: inout Hasher) {
        h.combine(r)
        h.combine(g)
        h.combine(b)
        h.combine(a)
    }
}
