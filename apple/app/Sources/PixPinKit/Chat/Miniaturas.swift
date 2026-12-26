// Las miniaturas de las fotos del chat y de los lienzos.
//
// Rendimiento (§4bis.2 del plan):
// - NUNCA se decodifica la foto entera para la lista: ImageIO saca una
//   miniatura del tamano pedido (`CGImageSourceCreateThumbnailAtIndex`),
//   que en JPEG y HEIC decodifica ya reducido;
// - se hace fuera del hilo principal (`Task.detached`, `.utility`) y la
//   miniatura sale ya decodificada (`kCGImageSourceShouldCacheImmediately`),
//   asi pintarla no cuesta nada en el hilo de la interfaz;
// - van a una `NSCache` con tope en BYTES (`totalCostLimit`), que el sistema
//   tambien vacia por su cuenta, y se vacia entera con el aviso de memoria;
// - dos burbujas que piden la misma foto a la vez esperan la misma lectura;
// - **la escalera de tamanos** (Windows c781e4f6, `cache_previas::PELDANOS`):
//   cada vista pide el peldano mas pequeno que le llega (164, 320, 520 o
//   1280 px), asi el chat, la galeria y las tareas comparten pocas previas
//   por foto en vez de una por cada tamano. Por encima de 1280, a la medida.

import CoreGraphics
import Foundation
import ImageIO
import PixPinCore
import SwiftUI

public final class Miniaturas: @unchecked Sendable {
    /// La de toda la app: las burbujas y los lienzos del chat comparten
    /// fotos (la misma foto en el chat y dentro de un dibujo es una lectura).
    public static let compartidas = Miniaturas()

    /// Tope por omision: 64 MB de pixeles, unas ochenta fotos de burbuja
    /// (520 px de lado) ya decodificadas.
    public static let topePorOmision = 64 << 20

    private final class Caja {
        let imagen: CGImage
        init(_ imagen: CGImage) { self.imagen = imagen }
    }

    private let cache = NSCache<NSString, Caja>()
    /// Lo que mide cada foto (su cabecera, ya girada): la caja exacta de la
    /// burbuja antes de tener la miniatura (Windows bd006fc).
    private var medidas: [String: CGSize] = [:]
    private let cerrojo = NSLock()
    private var enCurso: [String: Task<CGImage?, Never>] = [:]
    private var vigiaMemoria: DispatchSourceMemoryPressure?

    public init(topeBytes: Int = Miniaturas.topePorOmision) {
        cache.totalCostLimit = topeBytes
        cache.name = "PixPin.miniaturas"
        let fuente = DispatchSource.makeMemoryPressureSource(eventMask: [.warning, .critical],
                                                             queue: .global(qos: .utility))
        fuente.setEventHandler { [weak self] in self?.vaciar() }
        fuente.resume()
        vigiaMemoria = fuente
    }

    deinit { vigiaMemoria?.cancel() }

    /// Los peldanos de la escalera (los de `pindesk_store::cache_previas`).
    public static let peldanos = [164, 320, 520, 1280]

    /// El peldano para una vista de `lado` pixeles: el mas pequeno que
    /// llega, o el mismo lado si ninguno llega.
    public static func peldano(_ lado: Int) -> Int {
        peldanos.first { $0 >= max(lado, 1) } ?? lado
    }

    private static func clave(_ url: URL, _ lado: Int) -> String {
        "\(lado)|\(url.path)"
    }

    private func conCerrojo<R>(_ hacer: () -> R) -> R {
        cerrojo.lock()
        defer { cerrojo.unlock() }
        return hacer()
    }

    /// La miniatura si ya esta hecha (para pintar sin esperar). No lee nada.
    public func enCache(_ url: URL, lado: Int) -> CGImage? {
        let lado = Miniaturas.peldano(lado)
        return cache.object(forKey: Miniaturas.clave(url, lado) as NSString)?.imagen
    }

    /// La miniatura de `url` con su lado mayor de como mucho `lado` pixeles
    /// (una foto mas pequena sale con su tamano: no se agranda). La lee
    /// fuera del hilo principal si no esta en la cache. `nil` si el fichero
    /// no esta o no es una imagen.
    public func cargar(_ url: URL, lado: Int) async -> CGImage? {
        let lado = Miniaturas.peldano(lado)
        let clave = Miniaturas.clave(url, lado)
        if let hecha = cache.object(forKey: clave as NSString) { return hecha.imagen }
        let tarea: Task<CGImage?, Never> = conCerrojo {
            if let t = enCurso[clave] { return t }
            let t = Task.detached(priority: .userInitiated) { [weak self] () -> CGImage? in
                let imagen = Miniaturas.leer(url, lado: lado)
                self?.terminar(clave, imagen)
                return imagen
            }
            enCurso[clave] = t
            return t
        }
        return await tarea.value
    }

    private func terminar(_ clave: String, _ imagen: CGImage?) {
        if let imagen {
            cache.setObject(Caja(imagen), forKey: clave as NSString, cost: imagen.bytesPerRow * imagen.height)
        }
        conCerrojo { enCurso[clave] = nil }
    }

    /// **Lo que mide la foto** en pixeles, ya girada por su EXIF, leyendo
    /// solo su cabecera (no se decodifica nada). Se recuerda. `nil` si no
    /// es una imagen o no esta.
    public func medida(_ url: URL) -> CGSize? {
        if let hecha = conCerrojo({ medidas[url.path] }) { return hecha }
        guard let leida = Miniaturas.medidaDeCabecera(url) else { return nil }
        conCerrojo { medidas[url.path] = leida }
        return leida
    }

    /// La cabecera de la foto: ancho y alto, cambiados si el EXIF la gira
    /// un cuarto de vuelta (orientaciones 5 a 8).
    public static func medidaDeCabecera(_ url: URL) -> CGSize? {
        let deFuente = [kCGImageSourceShouldCache: false] as CFDictionary
        guard let fuente = CGImageSourceCreateWithURL(url as CFURL, deFuente),
              CGImageSourceGetCount(fuente) > 0,
              let p = CGImageSourceCopyPropertiesAtIndex(fuente, 0, deFuente) as? [CFString: Any],
              let ancho = (p[kCGImagePropertyPixelWidth] as? NSNumber)?.doubleValue,
              let alto = (p[kCGImagePropertyPixelHeight] as? NSNumber)?.doubleValue,
              ancho > 0, alto > 0
        else { return nil }
        let giro = (p[kCGImagePropertyOrientation] as? NSNumber)?.intValue ?? 1
        return giro >= 5 && giro <= 8 ? CGSize(width: alto, height: ancho) : CGSize(width: ancho, height: alto)
    }

    /// **La caja en pantalla** de una foto de `medida` pixeles pedida a
    /// `pixeles` de lado y pintada a 2x en como mucho `lado` puntos: la
    /// misma cuenta que hace `MiniaturaVista` con la miniatura ya leida.
    /// `alto`: el hueco no es cuadrado (`EncajeDeFoto`).
    public static func caja(medida: CGSize, pixeles: Int, lado: CGFloat, alto altoMayor: CGFloat? = nil, minimo: CGFloat = 0) -> CGSize {
        let mayor = max(medida.width, medida.height, 1)
        let reducir = min(1, CGFloat(pixeles) / mayor)
        let ancho = (medida.width * reducir).rounded() / 2, alto = (medida.height * reducir).rounded() / 2
        return EncajeDeFoto.tamano(CGSize(width: ancho, height: alto), en: CGSize(width: lado, height: altoMayor ?? lado), minimo: minimo)
    }

    /// Suelta todas las miniaturas (aviso de memoria).
    public func vaciar() {
        cache.removeAllObjects()
        conCerrojo { medidas.removeAll() }
    }

    /// Lee la miniatura AHORA, en el hilo que llama (las pruebas y quien ya
    /// esta fuera del principal). Sin cache de ImageIO para la foto entera.
    public static func leer(_ url: URL, lado: Int) -> CGImage? {
        let deFuente = [kCGImageSourceShouldCache: false] as CFDictionary
        guard lado > 0, let fuente = CGImageSourceCreateWithURL(url as CFURL, deFuente),
              CGImageSourceGetCount(fuente) > 0 else { return nil }
        let opciones = [
            // Siempre desde la foto (reducida al leer): la miniatura que
            // traiga dentro puede ser de otro tamano o estar mal girada.
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            // Con la orientacion EXIF aplicada: la foto del movil, derecha.
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: lado,
            // Decodificada ya aqui (fuera del principal), no al pintarla.
            kCGImageSourceShouldCacheImmediately: true,
        ] as [CFString: Any] as CFDictionary
        return CGImageSourceCreateThumbnailAtIndex(fuente, 0, opciones)
    }
}

/// Una foto del chat por su miniatura: un hueco mientras llega, la foto
/// cuando esta. Pide `2 x` el tamano en pantalla (pantallas Retina).
// La espera de una foto que llega por trozos: se pide delante y se mira cada
// 1,5 s (como `Esperas::CADA` de Windows) mientras la burbuja esta a la vista,
// con tope de diez minutos; al llegar, se lee la de verdad.
extension MiniaturaVista {
    func esperarLaLlegada() async {
        guard let nucleo = CapturadorIPad.compartido.almacen?.nucleo, !FileManager.default.fileExists(atPath: url.path) else { return }
        let ruta = url.path
        var pedir = true
        let hasta = Date().addingTimeInterval(600)
        while !Task.isCancelled, Date() < hasta {
            let pedirAhora = pedir
            let l = await Task.detached(priority: .utility) { nucleo.archivoLlegando(ruta: ruta, pedir: pedirAhora) }.value
            pedir = false
            if FileManager.default.fileExists(atPath: ruta) {
                if let leida = await miniaturas.cargar(url, lado: pixeles) {
                    imagen = leida
                    falta = false
                    previa = nil
                    llegada = nil
                }
                return
            }
            if let l {
                llegada = l.fraccion
                if previa == nil, !l.previa.isEmpty, let fuente = CGImageSourceCreateWithData(l.previa as CFData, nil) {
                    previa = CGImageSourceCreateImageAtIndex(fuente, 0, nil)
                }
            } else if previa == nil {
                // Nada de la sincro por trozos: falta de verdad.
                return
            }
            try? await Task.sleep(nanoseconds: 1_500_000_000)
        }
    }
}

struct MiniaturaVista: View {
    let url: URL
    /// El lado mayor en pantalla, en puntos.
    let lado: CGFloat
    /// Lo mas de alto (sin el, `lado`).
    var alto: CGFloat?
    /// Las esquinas (0 si las recorta la burbuja).
    var redondeo: CGFloat = 8
    /// Lo menos de ancho: una foto diminuta llena igual su burbuja.
    var minimo: CGFloat = 0
    var miniaturas: Miniaturas = .compartidas
    @State private var imagen: CGImage?
    @State private var falta = false
    /// La foto que aun llega por la sincro por trozos (Windows f10f2759):
    /// su previa y cuanto ha llegado (negativo: aun no empezo).
    @State private var previa: CGImage?
    @State private var llegada: Float?

    private var pixeles: Int { Int(max(lado, alto ?? lado) * 2) }

    private var rotuloLlegando: String {
        guard let f = llegada, f >= 0 else { return Lengua.t("chat-llegando") }
        return Lengua.t("chat-llegando-pct", ["pct": Int((f * 100).rounded())])
    }

    var body: some View {
        Group {
            if let imagen = imagen {
                // A su tamano (a 2x) y como mucho `lado`: una foto pequena
                // no se agranda hasta llenar la burbuja.
                let tam = EncajeDeFoto.tamano(CGSize(width: CGFloat(imagen.width) / 2, height: CGFloat(imagen.height) / 2),
                                              en: CGSize(width: lado, height: alto ?? lado), minimo: minimo)
                Image(decorative: imagen, scale: 2)
                    .resizable()
                    .interpolation(.high)
                    .frame(width: tam.width, height: tam.height)
                    .modifier(ConGifAnimado(url: url))
                    .clipShape(RoundedRectangle(cornerRadius: redondeo))
            } else if let previa {
                // Llegando: la previa del manifiesto, con cuanto falta.
                let ancho = CGFloat(previa.width), suAlto = CGFloat(previa.height)
                let caja = miniaturas.medida(url).map { Miniaturas.caja(medida: $0, pixeles: pixeles, lado: lado, alto: alto, minimo: minimo) }
                    ?? CGSize(width: lado, height: lado * suAlto / max(ancho, 1))
                Image(decorative: previa, scale: 1)
                    .resizable()
                    .aspectRatio(contentMode: .fill)
                    .frame(width: caja.width, height: caja.height)
                    .clipShape(RoundedRectangle(cornerRadius: redondeo))
                    .overlay(alignment: .bottomLeading) {
                        Text(rotuloLlegando)
                            .font(.caption2.weight(.semibold)).foregroundStyle(.white)
                            .padding(.horizontal, 6).padding(.vertical, 3)
                            .background(.black.opacity(0.55), in: Capsule())
                            .padding(6)
                    }
            } else {
                // Mientras se lee, su caja exacta en tono apagado (de la
                // cabecera): al llegar la foto nada se mueve (Windows
                // bd006fc, «el historial no salta al subir»).
                let caja = miniaturas.medida(url).map { Miniaturas.caja(medida: $0, pixeles: pixeles, lado: lado, alto: alto, minimo: minimo) }
                    ?? CGSize(width: lado * 0.75, height: lado * 0.5)
                RoundedRectangle(cornerRadius: redondeo)
                    .fill(.quaternary)
                    .frame(width: caja.width, height: caja.height)
                    .overlay {
                        if falta {
                            Image(systemName: "photo.badge.exclamationmark").foregroundStyle(.secondary)
                        } else {
                            ProgressView().controlSize(.small)
                        }
                    }
            }
        }
        .task(id: url) {
            if let hecha = miniaturas.enCache(url, lado: pixeles) {
                imagen = hecha
                return
            }
            let leida = await miniaturas.cargar(url, lado: pixeles)
            imagen = leida
            falta = leida == nil
            if leida == nil { await esperarLaLlegada() }
        }
    }
}
