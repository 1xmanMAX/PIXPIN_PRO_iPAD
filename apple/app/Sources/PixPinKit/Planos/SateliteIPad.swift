import UIKit
import ImageIO
import Metal
import MetalKit
import PixPinCore
import SwiftUI

/// **De donde sale la foto de satelite.** El servidor abierto de Esri es para
/// uso personal: una app que se vende tiene que pedirla con su clave (ArcGIS
/// Location Platform, gratis hasta dos millones de trozos al mes) y decir de
/// quien es, a la vista. Sin clave, la version de la App Store no lo ofrece.
enum MapaDeSatelite {
    static let clave: String = {
        let c = (Bundle.main.object(forInfoDictionaryKey: "PinDeskClaveEsri") as? String) ?? ""
        return c.hasPrefix("$(") ? "" : c.trimmingCharacters(in: .whitespacesAndNewlines)
    }()

    static func sePuede(tienda: Bool = VersionDeLaApp.tienda, clave: String = clave) -> Bool { !tienda || !clave.isEmpty }

    /// Lo que va siempre a la vista con el fondo puesto.
    static var atribucion: String { "Powered by Esri · " + atribucionDeSatelite() }

    /// La direccion de un trozo, por la puerta con clave si la hay.
    static func url(_ de: String, clave: String = clave) -> URL? {
        guard !clave.isEmpty, var c = URLComponents(string: de), c.host == "server.arcgisonline.com" else { return URL(string: de) }
        c.host = "ibasemaps-api.arcgis.com"
        c.path = c.path.replacingOccurrences(of: "/ArcGIS/", with: "/arcgis/")
        c.queryItems = (c.queryItems ?? []) + [URLQueryItem(name: "token", value: clave)]
        return c.url
    }
}

/// **El fondo de satelite** de un visor (Windows 143cd308, a738b3f4 y
/// 4123e1a2; Android 0.256+). Que teselas, a que nivel, su malla en la UTM
/// del plano, la cola y la cache del disco (200 MB) son del nucleo
/// (`CapaSatelite`, con `pindesk_geom::civil::teselas`); aqui, las
/// descargas (cuatro a la vez, sin nada del usuario) y el pintado: cada
/// pieza en sus afines, ya en pixeles de la pantalla, que se solapan un pelo
/// para no dejar rendijas. Sin red no pasa nada: se dice y se vuelve a
/// probar al rato. Fuente: Esri World Imagery, con su atribucion siempre a
/// la vista.
@MainActor
final class FondoSatelite: ObservableObject {
    static let carpeta: String = {
        let base = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first
            ?? URL(fileURLWithPath: NSTemporaryDirectory())
        return base.appendingPathComponent("PinDesk/teselas-satelite", isDirectory: true).path
    }()

    let capa = CapaSatelite.nueva(carpeta: FondoSatelite.carpeta)
    /// Sube con cada tesela que llega (o falla): repinta.
    @Published var llegadas = 0
    private var enMarcha = 0
    private var imagenes: [String: CGImage] = [:]
    private var orden: [String] = []
    private var reintento: Timer?
    private let sesion: URLSession = {
        let c = URLSessionConfiguration.ephemeral
        c.urlCache = nil
        c.timeoutIntervalForRequest = 20
        c.httpAdditionalHeaders = ["Accept": "image/jpeg,image/png,image/*"]
        return URLSession(configuration: c)
    }()

    /// Lo de la cola, a bajar (como mucho cuatro a la vez).
    func bajar() {
        while enMarcha < 4, let p = capa.tomarPedido() {
            let clave = p.clave
            guard let url = MapaDeSatelite.url(p.url) else {
                capa.fallo(clave: clave, sinRed: false)
                continue
            }
            enMarcha += 1
            sesion.dataTask(with: url) { [weak self] datos, respuesta, error in
                let codigo = (respuesta as? HTTPURLResponse)?.statusCode ?? 0
                let sinRed = (error as? URLError).map { FondoSatelite.esDeRed($0.code) } ?? (error != nil)
                Task { @MainActor in
                    self?.acabo(clave: clave, datos: datos, codigo: codigo, error: error != nil, sinRed: sinRed)
                }
            }.resume()
        }
    }

    private func acabo(clave: String, datos: Data?, codigo: Int, error: Bool, sinRed: Bool) {
        enMarcha -= 1
        if error {
            capa.fallo(clave: clave, sinRed: sinRed)
        } else if codigo == 400 || codigo == 404 || (codigo == 200 && (datos?.isEmpty ?? true)) {
            capa.noEsta(clave: clave)
        } else if codigo == 200, let datos, FondoSatelite.esImagen(datos) {
            _ = capa.llego(clave: clave, bytes: datos)
        } else {
            capa.fallo(clave: clave, sinRed: false)
        }
        llegadas += 1
        bajar()
    }

    nonisolated private static func esDeRed(_ c: URLError.Code) -> Bool {
        [.notConnectedToInternet, .networkConnectionLost, .cannotFindHost, .cannotConnectToHost,
         .timedOut, .dnsLookupFailed, .internationalRoamingOff, .dataNotAllowed].contains(c)
    }

    private static func esImagen(_ d: Data) -> Bool {
        guard let s = CGImageSourceCreateWithData(d as CFData, nil) else { return false }
        return CGImageSourceGetCount(s) > 0
    }

    private func imagen(_ ruta: String) -> CGImage? {
        if let i = imagenes[ruta] { return i }
        guard let s = CGImageSourceCreateWithURL(URL(fileURLWithPath: ruta) as CFURL, nil),
              let i = CGImageSourceCreateImageAtIndex(s, 0, nil) else { return nil }
        imagenes[ruta] = i
        orden.append(ruta)
        if orden.count > 320 { imagenes[orden.removeFirst()] = nil }
        return i
    }

    private var texturas: [String: MTLTexture] = [:]
    private var ordenDeTexturas: [String] = []

    /// La textura de la imagen de `ruta` (para el visor de planos).
    func textura(_ ruta: String, dispositivo: MTLDevice) -> MTLTexture? {
        if let t = texturas[ruta] { return t }
        let cargador = MTKTextureLoader(device: dispositivo)
        guard let t = try? cargador.newTexture(URL: URL(fileURLWithPath: ruta),
                                               options: [.SRGB: false, .textureUsage: MTLTextureUsage.shaderRead.rawValue])
        else { return nil }
        texturas[ruta] = t
        ordenDeTexturas.append(ruta)
        if ordenDeTexturas.count > 320 { texturas[ordenDeTexturas.removeFirst()] = nil }
        return t
    }

    /// Tras pintar: pedir lo que falta y, sin red, volver a probar al rato
    /// (fuera de la pintura).
    func trasPintar(pendientes: Bool, sinRed: Bool) {
        guard pendientes || sinRed else { return }
        Task { @MainActor [weak self] in
            guard let self else { return }
            self.bajar()
            if sinRed, self.reintento == nil {
                self.reintento = Timer.scheduledTimer(withTimeInterval: 15, repeats: false) { [weak self] _ in
                    MainActor.assumeIsolated {
                        self?.reintento = nil
                        self?.llegadas += 1
                    }
                }
            }
        }
    }

    /// Fuera lo pedido (al apagar el fondo).
    func apagar() {
        capa.cancelar()
        reintento?.invalidate()
        reintento = nil
    }

    /// **Pinta el fondo** de la vista `v` en `ctx` (de `tam`), con el velo
    /// de `velo` encima para que se lea el dibujo. Devuelve si falta red.
    @discardableResult
    func pintar(_ ctx: GraphicsContext, vista v: VistaDeSatelite, tam: CGSize, velo: Color) -> FondoDeSatelite {
        let f = capa.fondo(v: v)
        for pz in f.piezas {
            guard let img = imagen(pz.ruta) else { continue }
            let s = CGFloat(img.width) / 256
            let dibujo = ctx.resolve(Image(decorative: img, scale: 1))
            let caja = CGRect(x: 0, y: 0, width: img.width, height: img.height)
            for a in pz.afines where a.fuente.count == 4 && a.esquinas.count == 6 {
                let fx = CGFloat(a.fuente[0]) * s, fy = CGFloat(a.fuente[1]) * s
                let fw = CGFloat(a.fuente[2]) * s, fh = CGFloat(a.fuente[3]) * s
                guard fw > 0, fh > 0 else { continue }
                let e0 = CGPoint(x: CGFloat(a.esquinas[0]), y: CGFloat(a.esquinas[1]))
                let e1 = CGPoint(x: CGFloat(a.esquinas[2]), y: CGFloat(a.esquinas[3]))
                let e2 = CGPoint(x: CGFloat(a.esquinas[4]), y: CGFloat(a.esquinas[5]))
                var trozo = Path()
                trozo.move(to: e0)
                trozo.addLine(to: e1)
                trozo.addLine(to: CGPoint(x: e1.x + e2.x - e0.x, y: e1.y + e2.y - e0.y))
                trozo.addLine(to: e2)
                trozo.closeSubpath()
                var c = ctx
                c.clip(to: trozo)
                let ta = (e1.x - e0.x) / fw, tb = (e1.y - e0.y) / fw
                let tc = (e2.x - e0.x) / fh, td = (e2.y - e0.y) / fh
                c.concatenate(CGAffineTransform(a: ta, b: tb, c: tc, d: td,
                                                tx: e0.x - ta * fx - tc * fy, ty: e0.y - tb * fx - td * fy))
                c.draw(dibujo, in: caja)
            }
        }
        ctx.fill(Path(CGRect(origin: .zero, size: tam)), with: .color(velo.opacity(Double(veloDeSatelite()))))
        trasPintar(pendientes: f.pendientes, sinRed: f.sinRed)
        return f
    }
}

/// **El sistema de coordenadas** de los puntos (para situarlos en el mapa):
/// el datum, la zona UTM y el hemisferio, o ninguno.
struct HojaDeSistema: View {
    let propuesto: SistemaPorPartes
    let alElegir: (SistemaPorPartes?) -> Void
    @State private var datum = ""
    @State private var zona = 19
    @State private var sur = true
    private let datums = datumsDeSistema()

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(Lengua.t("civil-sistema")).font(.headline)
            Picker("Datum", selection: $datum) {
                ForEach(datums, id: \.id) { d in Text(d.nombre).tag(d.id) }
            }
            Stepper("UTM \(Lengua.t("civil-zona")) \(zona)", value: $zona, in: 1...60)
            Picker("", selection: $sur) {
                Text("N").tag(false)
                Text("S").tag(true)
            }
            .pickerStyle(.segmented).labelsHidden().frame(width: 120)
            HStack {
                Button(Lengua.t("civil-sin-sistema")) { alElegir(nil) }
                Spacer()
                Button("OK") { alElegir(SistemaPorPartes(datum: datum, zona: UInt8(zona), sur: sur)) }
                    .keyboardShortcut(.defaultAction)
            }
        }
        .padding(16)
        .frame(maxWidth: 380)
        .onAppear {
            datum = propuesto.datum
            zona = Int(propuesto.zona)
            sur = propuesto.sur
        }
    }
}
