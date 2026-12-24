// **Mover y acercar el lienzo sin volver a pintarlo.** Antes cada
// fotograma del gesto pintaba otra vez la pantalla entera con el procesador
// (las fotos reescaladas en maxima calidad, las letras, la pagina de fondo),
// y con unas pocas letras y una imagen ya se notaba a tirones. Lo dibujado
// no cambia al moverlo: ahora lo ya pintado se lleva de un lado a otro con
// la tarjeta grafica, y se pinta de verdad (nitido) al parar un momento.
// Lo que asoma por los bordes sale de una copia mas ancha, que se prepara
// fuera del hilo principal.

import PixPinCore
import UIKit

/// La hoja donde se pinta el lienzo (la vista solo la coloca).
final class HojaPintada: UIView {
    var pintar: ((CGContext, CGRect) -> Void)?

    override init(frame: CGRect) {
        super.init(frame: frame)
        isOpaque = true
        isUserInteractionEnabled = false
        contentMode = .redraw
        // 8 bits por color: con los de la pantalla ancha ocupaba el doble.
        layer.contentsFormat = .RGBA8Uint
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) no se usa") }

    override func draw(_ rect: CGRect) {
        guard let ctx = UIGraphicsGetCurrentContext() else { return }
        pintar?(ctx, rect)
    }
}

/// Las cuentas de moverlo (puras: se prueban solas).
enum CuentasDelMovimiento {
    /// Como se coloca lo pintado con (`o0`, `z0`) cuando la camara esta en
    /// (`o`, `z`), en una vista de tamano `t` (las vistas giran y crecen por
    /// su centro).
    static func colocar(o0: CGPoint, z0: CGFloat, o: CGPoint, z: CGFloat, t: CGSize) -> CGAffineTransform {
        let k = z / z0
        let c = CGPoint(x: t.width / 2, y: t.height / 2)
        return CGAffineTransform(a: k, b: 0, c: 0, d: k, tx: k * c.x - c.x + (o0.x - o.x) * z,
                                 ty: k * c.y - c.y + (o0.y - o.y) * z)
    }

    /// Donde cae en la vista un trozo del mundo.
    static func enVista(_ r: CGRect, o: CGPoint, z: CGFloat) -> CGRect {
        CGRect(x: (r.minX - o.x) * z, y: (r.minY - o.y) * z, width: r.width * z, height: r.height * z)
    }

    /// Si hay que pintar de verdad ya: lo de antes se quedo pequeno, grande o
    /// fuera (y la copia ancha no lo tapa).
    static func tocaPintar(k: CGFloat, hoja: CGRect, lejana: CGRect?, vista: CGRect) -> Bool {
        if k > 2.2 || k < 0.4 { return true }
        if let lejana, lejana.insetBy(dx: -1, dy: -1).contains(vista) { return false }
        let i = hoja.intersection(vista)
        guard !i.isNull else { return true }
        return i.width * i.height < vista.width * vista.height * 0.6
    }
}

/// La copia ancha de lo dibujado, para lo que asoma al mover.
struct CopiaAncha {
    let mundo: CGRect
    let zoom: CGFloat
    let version: UInt64
    let imagen: CGImage

    /// Cuanto se pinta de mas a cada lado (veces la pantalla).
    static let margen: CGFloat = 0.6

    /// La pinta fuera del hilo principal. `fotos`: las que ya estan leidas.
    static func pintar(_ lienzo: LienzoLeido, mundo: CGRect, zoom: CGFloat, escala: CGFloat, version: UInt64,
                       papel: CGColor, fotos: [UInt64: CGImage]) -> CopiaAncha? {
        let k = zoom * escala
        let w = Int((mundo.width * k).rounded(.up)), h = Int((mundo.height * k).rounded(.up))
        guard w > 0, h > 0, w <= 8192, h <= 8192, let ctx = MapaLienzo.mapa(w, h) else { return nil }
        ctx.setFillColor(papel)
        ctx.fill(CGRect(x: 0, y: 0, width: w, height: h))
        // Y hacia abajo, como el mundo.
        ctx.translateBy(x: 0, y: CGFloat(h))
        ctx.scaleBy(x: k, y: -k)
        ctx.translateBy(x: -mundo.minX, y: -mundo.minY)
        var p = PintorLienzo(lienzo: lienzo, imagen: { fotos[$0] })
        p.aMedida = true
        p.pintar(en: ctx, limites: mundo)
        return ctx.makeImage().map { CopiaAncha(mundo: mundo, zoom: zoom, version: version, imagen: $0) }
    }
}

/// **Las fotos, a la medida de la pantalla**: una de 2048 pixeles que se ve
/// a 300 se reescalaba entera en cada pintada. Se guarda ya reducida (y
/// descomprimida) al escalon de encima, y pintarla no cuesta nada.
enum FotosAMedida {
    private final class Hecha {
        let original: CGImage
        let imagen: CGImage
        init(_ o: CGImage, _ i: CGImage) { (original, imagen) = (o, i) }
    }

    nonisolated(unsafe) private static let cache: NSCache<NSString, Hecha> = {
        let c = NSCache<NSString, Hecha>()
        c.totalCostLimit = 160 << 20
        return c
    }()

    /// El ancho al que se guarda una de `natural` pixeles para verla a
    /// `pedido`: escalones de raiz de 2, nunca menos de lo pedido.
    static func escalon(natural: Int, pedido: CGFloat) -> Int {
        guard natural > 1, pedido > 0, pedido < CGFloat(natural) else { return max(1, natural) }
        let pasos = (2 * log2(Double(natural) / Double(pedido)) + 1e-9).rounded(.down)
        return max(1, Int((Double(natural) / pow(2, pasos / 2)).rounded(.up)))
    }

    /// `foto` (o su `recorte`, en sus pixeles) lista para verla a `ancho`
    /// pixeles. `nil` si no se pudo.
    static func imagen(_ foto: CGImage, recorte: CGRect?, ancho: CGFloat) -> CGImage? {
        let caja = CGRect(x: 0, y: 0, width: foto.width, height: foto.height)
        let r = recorte?.integral.intersection(caja) ?? caja
        guard r.width >= 1, r.height >= 1 else { return nil }
        let w = escalon(natural: Int(r.width), pedido: ancho)
        let h = max(1, Int((r.height * CGFloat(w) / r.width).rounded()))
        let clave = "\(UInt(bitPattern: ObjectIdentifier(foto).hashValue))|\(r.minX),\(r.minY),\(r.width),\(r.height)|\(w)" as NSString
        if let y = cache.object(forKey: clave), y.original === foto { return y.imagen }
        guard let trozo = r == caja ? foto : foto.cropping(to: r), let ctx = MapaLienzo.mapa(w, h) else { return nil }
        ctx.interpolationQuality = .high
        ctx.draw(trozo, in: CGRect(x: 0, y: 0, width: w, height: h))
        guard let img = ctx.makeImage() else { return nil }
        cache.setObject(Hecha(foto, img), forKey: clave, cost: w * h * 4)
        return img
    }
}
