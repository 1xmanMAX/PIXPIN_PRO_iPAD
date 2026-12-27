// Pinta un `LienzoLeido` en un `CGContext` con el eje Y hacia abajo (el del
// mundo de Excalidraw y el de una `UIView`).
//
// Port del `PintorLienzo.swift` del Mac: lo mismo, con UIKit en vez de
// AppKit para el texto (`UIGraphicsPushContext` en vez de
// `NSGraphicsContext`). No guarda estado ni crea trazados: los `CGPath` ya
// vienen hechos del lector. Las imagenes se piden a `imagen(id)`, que la
// vista cachea.
//
// Se puede usar fuera del hilo principal (las miniaturas del chat): no toca
// nada de la interfaz, solo `UIFont`, Core Text y el dibujo de cadenas, que
// en UIKit son seguros en cualquier hilo.
//
// Las letras: las ocho del lienzo van dentro de la app y se pintan con su
// interlineado fijo (`LetrasLienzo.swift`).

import CoreGraphics
import PixPinCore
import UIKit

/// **Los mapas de grafito ya hechos imagen** (`grafito_plano.rs`): su id
/// lleva el bit alto y cambia cuando cambia el mapa, asi que se piden una
/// vez al nucleo.
enum GrafitosPintados {
    static let bit: UInt64 = 1 << 61
    nonisolated(unsafe) private static let cache: NSCache<NSString, CGImage> = {
        let c = NSCache<NSString, CGImage>()
        // Cada movimiento de un trazo es un mapa nuevo: poco, que en el iPhone
        // se llenaba la memoria.
        c.totalCostLimit = 64 << 20
        return c
    }()

    /// Si `id` es de un mapa de grafito.
    static func esGrafito(_ id: UInt64) -> Bool { id & bit != 0 && id >> 62 == 0 }

    /// El mapa como imagen; con `papel`, su color adaptado para que se lea
    /// encima (el negro sobre papel de noche pasa a claro, como la tinta).
    static func imagen(_ id: UInt64, sobre papel: ColorLienzo? = nil) -> CGImage? {
        guard esGrafito(id) else { return nil }
        let k = (papel.map { "\(id)/\($0.r)/\($0.g)/\($0.b)" } ?? "\(id)") as NSString
        if let img = cache.object(forKey: k) { return img }
        guard let m = mapaDeGrafito(id: id), m.ancho > 0, m.alto > 0,
              m.rgba.count >= Int(m.ancho) * Int(m.alto) * 4,
              let prov = CGDataProvider(data: (papel.map { adaptado(m.rgba, a: $0) } ?? m.rgba) as CFData),
              let espacio = CGColorSpace(name: CGColorSpace.sRGB),
              let img = CGImage(width: Int(m.ancho), height: Int(m.alto), bitsPerComponent: 8, bitsPerPixel: 32,
                                bytesPerRow: Int(m.ancho) * 4, space: espacio,
                                bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue),
                                provider: prov, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
        else { return nil }
        cache.setObject(img, forKey: k, cost: m.rgba.count)
        return img
    }

    /// Los pixeles con el color del trazo adaptado a `papel`. El mapa es de un
    /// solo color que varia un pelo en cada casilla: se corren todas lo mismo.
    static func adaptado(_ rgba: Data, a papel: ColorLienzo) -> Data {
        var suma = (0, 0, 0), n = 0
        var sale = rgba
        sale.withUnsafeMutableBytes { (p: UnsafeMutableRawBufferPointer) in
            let total = p.count / 4
            // Su color: la media de lo cargado (con unas miles basta).
            for i in stride(from: 0, to: total, by: 1) where p[i * 4 + 3] > 32 {
                suma.0 += Int(p[i * 4]); suma.1 += Int(p[i * 4 + 1]); suma.2 += Int(p[i * 4 + 2])
                n += 1
                if n >= 4096 { break }
            }
            guard n > 0 else { return }
            let c = [suma.0, suma.1, suma.2].map { Float($0) / Float(n) / 255 }
            let v = tintaSobrePapel(color: c + [1], papel: [Float(papel.r), Float(papel.g), Float(papel.b)])
            guard v.count == 4 else { return }
            let d = (0 ..< 3).map { Int(((v[$0] - c[$0]) * 255).rounded()) }
            guard d != [0, 0, 0] else { return }
            for i in 0 ..< total where p[i * 4 + 3] != 0 {
                for j in 0 ..< 3 { p[i * 4 + j] = UInt8(clamping: Int(p[i * 4 + j]) + d[j]) }
            }
        }
        return sale
    }
}

public struct PintorLienzo {
    public var lienzo: LienzoLeido
    /// El bitmap de una imagen del lienzo, ya decodificado (o `nil`).
    public var imagen: (UInt64) -> CGImage?
    /// En pantalla, las fotos reducidas a lo que se ven (`FotosAMedida`); al
    /// exportar, enteras.
    var aMedida = false

    public init(lienzo: LienzoLeido, imagen: @escaping (UInt64) -> CGImage? = { _ in nil }) {
        self.lienzo = lienzo
        self.imagen = imagen
    }

    /// Si `id` es de un mosaico o una lupa (bits 63 y 62, ver
    /// `editor_tapado.rs`) y no de una foto.
    static func esTapado(_ id: UInt64) -> Bool { id >> 62 != 0 }

    /// Pinta todo. `limites`: lo visible, en unidades del mundo (para el
    /// velo, que oscurece «todo lo demas»).
    public func pintar(en ctx: CGContext, limites: CGRect) {
        for figura in lienzo.figuras {
            switch figura {
            case let .relleno(path, color):
                ctx.addPath(path)
                ctx.setFillColor(color.cg)
                ctx.fillPath(using: .evenOdd)
            case let .tinta(path, color):
                ctx.addPath(path)
                ctx.setFillColor(color.cg)
                ctx.fillPath(using: .winding)
            case let .linea(path, color, grosor, estilo):
                ctx.saveGState()
                ctx.addPath(path)
                ctx.setStrokeColor(color.cg)
                ctx.setLineWidth(grosor)
                ctx.setLineCap(.round)
                ctx.setLineJoin(.round)
                switch estilo {
                case 1: ctx.setLineDash(phase: 0, lengths: [grosor * 4, grosor * 3])
                case 2: ctx.setLineDash(phase: 0, lengths: [0.01, grosor * 2.5])
                case 3:
                    let hueco = grosor * 2 + 2
                    ctx.setLineDash(phase: 0, lengths: [grosor * 5 + 4, hueco, 0.01, hueco])
                default: break
                }
                ctx.strokePath()
                ctx.restoreGState()
            case let .velo(hueco, color):
                ctx.addRect(limites.insetBy(dx: -1, dy: -1))
                ctx.addPath(hueco)
                ctx.setFillColor(color.cg)
                ctx.fillPath(using: .evenOdd)
            case let .texto(texto, origen, tam, anchoMax, familia, negrita, cursiva, color, angulo, centro):
                // Las ocho letras del lienzo, renglon a renglon con su
                // interlineado, como Windows (`LetrasLienzo`).
                if angulo != 0 {
                    // El motor ya giro la esquina: aqui, las letras con ella.
                    let eje = centro ?? origen
                    ctx.saveGState()
                    ctx.translateBy(x: eje.x, y: eje.y)
                    ctx.rotate(by: angulo)
                    ctx.translateBy(x: -eje.x, y: -eje.y)
                }
                LetrasLienzo.pintar(texto, origen: origen, tam: tam, anchoMax: anchoMax, familia: familia,
                                    negrita: negrita, cursiva: cursiva, color: color.cg, centro: centro, en: ctx)
                if angulo != 0 { ctx.restoreGState() }
            case let .rotulo(texto, origen, tam, familia, color, halo, grosorHalo, centro, angulo):
                ctx.saveGState()
                ctx.translateBy(x: centro.x, y: centro.y)
                ctx.rotate(by: angulo)
                ctx.translateBy(x: -centro.x, y: -centro.y)
                UIGraphicsPushContext(ctx)
                var conHalo = PintorLienzo.atributos(tam: tam, familia: familia, negrita: false,
                                                    cursiva: false, color: halo)
                conHalo[.strokeColor] = UIColor(cgColor: halo.cg)
                conHalo[.strokeWidth] = grosorHalo / max(tam, 1) * 100
                (texto as NSString).draw(at: origen, withAttributes: conHalo)
                (texto as NSString).draw(at: origen, withAttributes: PintorLienzo.atributos(
                    tam: tam, familia: familia, negrita: false, cursiva: false, color: color))
                UIGraphicsPopContext()
                ctx.restoreGState()
            case let .imagen(id, caja, opacidad, angulo, recorte, natural):
                ctx.saveGState()
                ctx.setAlpha(opacidad)
                ctx.translateBy(x: caja.midX, y: caja.midY)
                ctx.rotate(by: angulo)
                var local = CGRect(x: -caja.width / 2, y: -caja.height / 2,
                                   width: caja.width, height: caja.height)
                // Lo de dentro de un mosaico o una lupa un pelo mas grande:
                // el borde suavizado dejaba asomar la banda maciza de debajo
                // como un filo gris.
                if PintorLienzo.esTapado(id) { local = local.insetBy(dx: -0.75, dy: -0.75) }
                if var bitmap = imagen(id) ?? GrafitosPintados.imagen(id, sobre: lienzo.papelAdaptado) {
                    var px: CGRect?
                    if let r = recorte, let nat = natural, nat.width > 0, nat.height > 0 {
                        // El recorte viene en las medidas naturales de la foto.
                        let sx = CGFloat(bitmap.width) / nat.width
                        let sy = CGFloat(bitmap.height) / nat.height
                        px = CGRect(x: r.minX * sx, y: r.minY * sy, width: r.width * sx, height: r.height * sy)
                    }
                    let foto = aMedida && !PintorLienzo.esTapado(id) && !GrafitosPintados.esGrafito(id)
                    let m = ctx.userSpaceToDeviceSpaceTransform
                    if foto, let hecha = FotosAMedida.imagen(bitmap, recorte: px, ancho: local.width * hypot(m.a, m.b)) {
                        bitmap = hecha
                    } else if let px {
                        bitmap = bitmap.cropping(to: px.integral) ?? bitmap
                    }
                    // En un contexto con Y hacia abajo, la foto se voltea.
                    ctx.translateBy(x: 0, y: local.maxY + local.minY)
                    ctx.scaleBy(x: 1, y: -1)
                    // Los cuadritos del grafito, de cerca, sin emborronar.
                    let k = ctx.userSpaceToDeviceSpaceTransform
                    let deCerca = local.width * hypot(k.a, k.b) > CGFloat(bitmap.width) * 1.5
                    ctx.interpolationQuality = GrafitosPintados.esGrafito(id) && deCerca ? .none : foto ? .low : .high
                    ctx.draw(bitmap, in: local)
                } else if !GrafitosPintados.esGrafito(id) {
                    ctx.setFillColor(gray: 0.5, alpha: 0.15)
                    ctx.fill(local)
                }
                ctx.restoreGState()
            }
        }
    }

    static func atributos(tam: CGFloat, familia: String, negrita: Bool, cursiva: Bool,
                          color: ColorLienzo) -> [NSAttributedString.Key: Any] {
        // La letra de verdad (las del lienzo van dentro de la app) o la del
        // sistema, con su cara.
        LetrasLienzo.atributos(familia: familia, tam: tam, negrita: negrita, cursiva: cursiva, color: color.cg)
    }
}

/// **Un lienzo leido pintado en un mapa de bits** (la miniatura del chat, la
/// foto de una hoja): `caja` del mundo encajada en `ancho` x `alto` pixeles
/// con `margen`, el papel debajo. Sin estado: vale en cualquier hilo.
enum MapaLienzo {
    /// Un mapa RGBA vacio de `w` x `h`.
    static func mapa(_ w: Int, _ h: Int) -> CGContext? {
        CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0,
                  space: CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB(),
                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
    }

    /// Pinta `lienzo` llenando `ancho` x `alto` (como mucho 4 veces su
    /// tamano, como la burbuja del Mac). `nil` si no se pudo.
    static func imagen(_ lienzo: LienzoLeido, ancho: Int, alto: Int, margen: CGFloat,
                       fotos: @escaping (UInt64) -> CGImage?) -> CGImage? {
        guard ancho > 0, alto > 0, let ctx = mapa(ancho, alto) else { return nil }
        let bounds = CGRect(x: 0, y: 0, width: ancho, height: alto)
        // Y hacia abajo, como el mundo.
        ctx.translateBy(x: 0, y: CGFloat(alto))
        ctx.scaleBy(x: 1, y: -1)
        ctx.setFillColor(lienzo.fondo.cg)
        ctx.fill(bounds)
        let caja = lienzo.caja ?? bounds
        let escala = min((bounds.width - margen * 2) / max(caja.width, 1),
                         (bounds.height - margen * 2) / max(caja.height, 1), 4 * bounds.width / 220)
        // Centrado en el hueco.
        let dx = (bounds.width - caja.width * escala) / 2 - caja.minX * escala
        let dy = (bounds.height - caja.height * escala) / 2 - caja.minY * escala
        ctx.translateBy(x: dx, y: dy)
        ctx.scaleBy(x: escala, y: escala)
        let visible = CGRect(x: -dx / escala, y: -dy / escala,
                             width: bounds.width / escala, height: bounds.height / escala)
        PintorLienzo(lienzo: lienzo, imagen: fotos).pintar(en: ctx, limites: visible)
        return ctx.makeImage()
    }
}

/// **Lo que la zona del lienzo presta al resto de la app** al arrancar: el
/// pintor para los ojos del asistente (`OjosDelAsistente.pintor`). Lo llama
/// la app al arrancar; el editor y la miniatura lo llaman tambien por si
/// acaso (se hace una vez).
@MainActor
public enum LienzoDelIPad {
    private static var activado = false

    public static func activar() {
        guard !activado else { return }
        activado = true
        // El motor mide el texto con las letras de verdad (Core Text), no a
        // ojo: la caja de un texto es la de lo escrito.
        instalarMedidorDelLienzo(medidor: MedidorLetrasLienzo())
        OjosDelAsistente.pintor = { lienzo, ctx, limites, imagen in
            PintorLienzo(lienzo: lienzo, imagen: imagen).pintar(en: ctx, limites: limites)
        }
    }
}
