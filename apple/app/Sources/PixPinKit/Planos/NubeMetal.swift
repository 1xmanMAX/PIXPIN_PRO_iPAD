// **Las nubes de puntos en Metal** (LAS, LAZ, E57, PLY, PCD, XYZ, splats). Los
// puntos vienen barajados del nucleo: pintar los primeros es ver la nube entera
// con menos detalle, y asi se mueve suelta y al parar se completa.
//
// Dos pasadas: los puntos (su color y lo lejos que estan) y encima el relieve,
// que oscurece los que quedan detras de sus vecinos. Sin luces ni caras, es lo
// que deja ver la forma (lo de Potree y CloudCompare, «eye dome lighting»).

import Metal
import MetalKit
import PixPinCore
import UIKit

/// Con que se colorea la nube.
enum ColorDeNube: Int, CaseIterable, Identifiable {
    case foto, altura, intensidad, clase

    var id: Int { rawValue }

    var nombre: String {
        switch self {
        case .foto: "Color"
        case .altura: "Altura"
        case .intensidad: "Intensidad"
        case .clase: "Clase"
        }
    }

    var icono: String {
        switch self {
        case .foto: "camera.macro"
        case .altura: "mountain.2"
        case .intensidad: "circle.lefthalf.filled"
        case .clase: "square.3.layers.3d"
        }
    }

    static func de(_ r: ResumenNube) -> [ColorDeNube] {
        allCases.filter { c in
            switch c {
            case .foto: r.conColor
            case .altura: true
            case .intensidad: r.conIntensidad
            case .clase: r.conClases
            }
        }
    }
}

enum SombreadorNube {
    static let fuente = """
    #include <metal_stdlib>
    using namespace metal;

    struct Punto { packed_float3 p; uchar4 color; };

    struct Vista {
        float4x4 m;
        float4 caja;      // z abajo, z arriba, corte abajo, corte arriba
        float focal;      // de unidades a pixeles, a distancia 1
        float espacio;    // lo que separa dos puntos vecinos
        float mayor;      // el punto mas grande, en pixeles
        uint modo;
        float2 paso;      // un pixel
        float relieve;
        float cerca;      // el plano cercano: la profundidad va al reves
    };

    struct Sal { float4 pos [[position]]; float tam [[point_size]]; float3 color; float lejos [[flat]]; };

    // De azul a rojo, con todos los tonos igual de legibles.
    float3 arco(float t) {
        t = saturate(t);
        float4 v = float4(1.0, t, t * t, t * t * t);
        float2 w = v.zw * v.z;
        return saturate(float3(
            dot(v, float4(0.13572138, 4.61539260, -42.66032258, 132.13108234)) + dot(w, float2(-152.94239396, 59.28637943)),
            dot(v, float4(0.09140261, 2.19418839, 4.84296658, -14.18503333)) + dot(w, float2(4.27729857, 2.82956604)),
            dot(v, float4(0.10667330, 12.64194608, -60.58204836, 110.36276771)) + dot(w, float2(-89.90310912, 27.34824973))));
    }

    // Las clases de la ASPRS: suelo, vegetacion, edificios, agua...
    constant float3 CLASES[19] = {
        float3(0.60), float3(0.70), float3(0.66, 0.47, 0.30), float3(0.62, 0.80, 0.40), float3(0.36, 0.68, 0.30),
        float3(0.13, 0.50, 0.22), float3(0.93, 0.52, 0.28), float3(0.90, 0.20, 0.25), float3(0.95, 0.85, 0.35),
        float3(0.25, 0.55, 0.92), float3(0.55, 0.40, 0.65), float3(0.45, 0.47, 0.52), float3(0.80, 0.80, 0.55),
        float3(0.95, 0.75, 0.20), float3(0.98, 0.60, 0.15), float3(0.60, 0.30, 0.75), float3(0.85, 0.45, 0.75),
        float3(0.40, 0.75, 0.80), float3(1.00, 0.10, 0.10)
    };

    vertex Sal vs_nube(uint i [[vertex_id]], const device Punto* ps [[buffer(0)]], constant Vista& v [[buffer(1)]],
                       const device uchar2* at [[buffer(2)]]) {
        Punto x = ps[i];
        float3 p = float3(x.p);
        Sal o;
        o.pos = v.m * float4(p, 1.0);
        o.lejos = o.pos.w;
        bool fuera = p.z < v.caja.z || p.z > v.caja.w || o.pos.w <= 0.0;
        o.pos.z = min(v.cerca, o.pos.w);
        if (fuera) o.pos = float4(2.0, 2.0, 2.0, 1.0);
        o.tam = clamp(v.focal * v.espacio / max(o.lejos, 1e-6), 1.5, v.mayor);
        float3 c = float3(x.color.rgb) / 255.0;
        if (v.modo == 1) c = arco((p.z - v.caja.x) / max(v.caja.y - v.caja.x, 1e-6));
        else if (v.modo == 2) c = float3(0.08 + 0.92 * float(at[i].x) / 255.0);
        else if (v.modo == 3) c = CLASES[min(uint(at[i].y), 18u)];
        o.color = c;
        return o;
    }

    struct Sale { float4 color [[color(0)]]; float lejos [[color(1)]]; };

    fragment Sale ps_nube(Sal i [[stage_in]], float2 q [[point_coord]]) {
        float2 d = q - 0.5;
        if (i.tam > 3.0 && dot(d, d) > 0.25) discard_fragment();
        Sale s;
        s.color = float4(i.color, 1.0);
        s.lejos = i.lejos;
        return s;
    }

    struct Lleno { float4 pos [[position]]; float2 uv; };

    vertex Lleno vs_relieve(uint i [[vertex_id]]) {
        float2 p = float2(float((i << 1) & 2), float(i & 2));
        Lleno o;
        o.pos = float4(p * 2.0 - 1.0, 0.0, 1.0);
        o.uv = float2(p.x, 1.0 - p.y);
        return o;
    }

    fragment float4 ps_relieve(Lleno i [[stage_in]], constant Vista& v [[buffer(0)]],
                               texture2d<float> color [[texture(0)]], texture2d<float> lejos [[texture(1)]]) {
        constexpr sampler s(filter::nearest, address::clamp_to_edge);
        float z = lejos.sample(s, i.uv).x;
        float4 c = color.sample(s, i.uv);
        if (z <= 0.0) return c;
        float suma = 0.0, l = log2(z);
        for (int k = 0; k < 8; k++) {
            float a = float(k) * 0.7853981634;
            float n = lejos.sample(s, i.uv + float2(cos(a), sin(a)) * v.paso * 1.6).x;
            if (n > 0.0) suma += max(0.0, l - log2(n));
        }
        return float4(c.rgb * exp(-suma / 8.0 * v.relieve), 1.0);
    }
    """
}

/// La nube subida a la tarjeta.
final class NubeEnTarjeta: @unchecked Sendable {
    let nube: NubeApple
    let resumen: ResumenNube
    let puntos: MTLBuffer
    let atributos: MTLBuffer
    let cuantos: Int
    /// Lo que separa dos puntos vecinos, mas o menos.
    let espacio: Float

    init?(_ nube: NubeApple, motor: MotorMetal) {
        self.nube = nube
        resumen = nube.resumen()
        cuantos = Int(resumen.cuantos)
        guard cuantos > 0, let p = motor.bufer(nube.vertices(), nombre: "nube"),
              let a = motor.bufer(nube.atributos(), nombre: "nube, atributos") else { return nil }
        puntos = p
        atributos = a
        espacio = Self.espacio(resumen.caja, cuantos)
    }

    /// Los puntos van por superficies: se reparten las caras de la caja.
    static func espacio(_ c: Caja3d, _ n: Int) -> Float {
        let (x, y, z) = (c.x1 - c.x0, c.y1 - c.y0, c.z1 - c.z0)
        let area = max(x * y + (x * z + y * z) * 0.5, 1e-9)
        return (area / Float(max(n, 1))).squareRoot()
    }

    /// Cuantos puntos caben en este aparato (18 bytes en la tarjeta y otros
    /// tantos en el nucleo por cada uno).
    static var tope: UInt32 {
        let gigas = Double(ProcessInfo.processInfo.physicalMemory) / 1_073_741_824
        return gigas > 7 ? 9_000_000 : gigas > 5 ? 6_000_000 : 3_000_000
    }
}

@MainActor
final class VistaNubeMetal: MTKView, UIGestureRecognizerDelegate, VistaConMarcas3D {
    let visor: VisorNube
    private let motor: MotorMetal
    private(set) var camara = Camara3d(objetivo: Punto3d(x: 0, y: 0, z: 0), rumbo: -0.8, altura: 0.6, dist: 10) {
        didSet { visor.alMoverLaCamara() }
    }
    /// La tinta del marcador que es la vista de ahora (y anotar encima).
    let tinta = CapaTintaMarcador3DIPad()
    private var radio = 10.0
    /// Con que tamano se encuadro, y si fue en planta: mientras no la muevan los
    /// dedos, al cambiar el tamano (la primera vez, o al girar) se encuadra otra vez.
    private var encuadrada: (tamano: CGSize, planta: Bool)?
    private var movida = false
    private var texturas: (color: MTLTexture, lejos: MTLTexture, fondo: MTLTexture)?
    /// Los puntos que se pintan mientras se mueve.
    static let alMover = 1_200_000
    private var moviendose = false
    private var completar: DispatchWorkItem?
    private var pedidoDeFoto: ((CGImage?) -> Void)?
    /// La raya de medir, encima.
    let encima = CapaMedirNube()

    private let arrastre = UIPanGestureRecognizer(), pellizco = UIPinchGestureRecognizer()
    private let toque = UITapGestureRecognizer(), doble = UITapGestureRecognizer()
    private var pivote: Punto3d?
    private var fijo: Punto3d?
    private var ultimo: CGPoint?
    private var dedos = 0

    init(visor: VisorNube, motor: MotorMetal) {
        self.visor = visor
        self.motor = motor
        super.init(frame: CGRect(x: 0, y: 0, width: 400, height: 600), device: motor.dispositivo)
        colorPixelFormat = .bgra8Unorm
        isPaused = true
        enableSetNeedsDisplay = true
        autoResizeDrawable = true
        isMultipleTouchEnabled = true
        framebufferOnly = false
        encima.vista = self
        encima.frame = bounds
        encima.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        addSubview(encima)
        tinta.frame = bounds
        tinta.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        addSubview(tinta)
        arrastre.addTarget(self, action: #selector(alArrastrar(_:)))
        arrastre.maximumNumberOfTouches = 2
        arrastre.allowedScrollTypesMask = .continuous
        pellizco.addTarget(self, action: #selector(alPellizcar(_:)))
        toque.addTarget(self, action: #selector(alTocar(_:)))
        doble.addTarget(self, action: #selector(alDobleToque))
        doble.numberOfTapsRequired = 2
        toque.require(toFail: doble)
        for g in [arrastre, pellizco, toque, doble] as [UIGestureRecognizer] {
            g.delegate = self
            addGestureRecognizer(g)
        }
        visor.vista = self
    }

    @available(*, unavailable)
    required init(coder: NSCoder) { fatalError("init(coder:) no se usa") }

    func repintar() {
        setNeedsDisplay()
        encima.setNeedsDisplay()
        tinta.setNeedsDisplay()
    }

    func alCambiarAnotar() {
        movida = true // girar el aparato no la saca de lo que se anota
        let quieto = visor.modeloAnotar != nil || visor.marcos3d.activo
        for g in [arrastre, pellizco, toque, doble] as [UIGestureRecognizer] { g.isEnabled = !quieto }
        repintar()
    }

    /// Volver a una camara guardada (un marcador, un marco).
    func ponerCamara(_ c: Camara3d) {
        movida = true
        camara = c
        repintar()
    }

    private var escala: Double {
        bounds.width > 0 && drawableSize.width > 0 ? Double(drawableSize.width) / Double(bounds.width) : Double(contentScaleFactor)
    }

    private var ancho: UInt32 { UInt32(max(drawableSize.width > 0 ? drawableSize.width : bounds.width * contentScaleFactor, 1)) }
    private var alto: UInt32 { UInt32(max(drawableSize.height > 0 ? drawableSize.height : bounds.height * contentScaleFactor, 1)) }

    // MARK: La camara

    func encuadrar(planta: Bool = false) {
        guard let d = visor.datos, bounds.width > 0 else { return }
        let c = d.resumen.caja
        radio = max(Double(hypot(hypot(c.x1 - c.x0, c.y1 - c.y0), c.z1 - c.z0)) / 2, 1e-3)
        // Con el tamano de la vista (el dibujable puede ir un paso atras) y, en el
        // iPhone, sin lo que tapa el riel.
        let e = Double(contentScaleFactor), tapa: Double = bounds.width > 200 && bounds.width < 500 ? 90 : 0
        let an = UInt32(max((Double(bounds.width) - tapa) * e, 1)), al = UInt32(max(Double(bounds.height) * e, 1))
        encuadrada = (bounds.size, planta)
        movida = false
        camara = planta ? camaraEncuadrarDesde(caja: c, ancho: an, alto: al, rumbo: -Double.pi / 2, altura: 1.5697)
            : camaraEncuadrar(caja: c, ancho: an, alto: al)
        repintar()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        if !movida, encuadrada?.tamano != bounds.size { encuadrar(planta: encuadrada?.planta ?? false) }
        repintar()
    }

    /// Mientras se mueve, menos puntos; quieta, todos.
    private func seMueve() {
        movida = true
        moviendose = true
        completar?.cancel()
        let t = DispatchWorkItem { [weak self] in
            self?.moviendose = false
            self?.repintar()
        }
        completar = t
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.18, execute: t)
        repintar()
    }

    private func elegir(_ p: CGPoint, cerca: Double) -> Punto3d? {
        visor.datos?.nube.elegir(camara: camara, x: Double(p.x) * escala, y: Double(p.y) * escala, ancho: ancho, alto: alto,
                                 cerca: cerca * escala, radio: radio)
    }

    private func puntoBajo(_ p: CGPoint) -> Punto3d {
        if let e = elegir(p, cerca: 22) { return e }
        let r = camaraRayo(camara: camara, x: Double(p.x) * escala, y: Double(p.y) * escala, ancho: ancho, alto: alto)
        let o = camaraOjo(camara: camara)
        return Punto3d(x: o.x + r.x * camara.dist, y: o.y + r.y * camara.dist, z: o.z + r.z * camara.dist)
    }

    /// Un punto de la nube en la vista; `nil`, detras del ojo.
    func aPantalla(_ p: Punto3d) -> CGPoint? {
        let m = camaraMatriz(camara: camara, ancho: ancho, alto: alto, radio: radio)
        guard m.count == 16 else { return nil }
        let v = [p.x, p.y, p.z, 1.0]
        var c = [0.0, 0.0, 0.0, 0.0]
        for i in 0 ..< 4 { for j in 0 ..< 4 { c[i] += Double(m[j * 4 + i]) * v[j] } }
        guard c[3] > 1e-9 else { return nil }
        return CGPoint(x: (c[0] / c[3] + 1) / 2 * bounds.width, y: (1 - c[1] / c[3]) / 2 * bounds.height)
    }

    // MARK: Los dedos (los mismos que en los modelos 3D)

    func gestureRecognizer(_ g: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith otro: UIGestureRecognizer) -> Bool {
        (g === pellizco && otro === arrastre) || (g === arrastre && otro === pellizco)
    }

    @objc private func alArrastrar(_ g: UIPanGestureRecognizer) {
        visor.quietud.mueve(g)
        let t = g.translation(in: self)
        switch g.state {
        case .began, .changed:
            if g.state == .began || g.numberOfTouches != dedos {
                dedos = g.numberOfTouches
                ultimo = t
                pivote = dedos == 1 ? puntoBajo(g.location(in: self)) : nil
                return
            }
            let a = ultimo ?? t
            let dx = Double(t.x - a.x) * escala, dy = Double(t.y - a.y) * escala
            ultimo = t
            if dedos == 1, let pivote {
                let k = Double.pi / Double(max(min(ancho, alto), 1))
                camara = camaraGirar(camara: camara, dRumbo: -dx * k, dAltura: dy * k, pivote: pivote)
            } else {
                camara = camaraMover(camara: camara, dx: dx, dy: dy, alto: alto)
            }
            seMueve()
        default:
            pivote = nil
            ultimo = nil
        }
    }

    @objc private func alPellizcar(_ g: UIPinchGestureRecognizer) {
        visor.quietud.mueve(g)
        if g.state == .began { fijo = puntoBajo(g.location(in: self)) }
        guard g.state == .began || g.state == .changed, g.scale > 0, let f = fijo else { return fijo = nil }
        let k = Double(g.scale)
        g.scale = 1
        guard g.numberOfTouches >= 2 else { return }
        camara = camaraZoom(camara: camara, factor: 1 / k, fijo: f)
        seMueve()
    }

    @objc private func alTocar(_ g: UITapGestureRecognizer) { visor.tocar(elegir(g.location(in: self), cerca: 18)) }

    @objc private func alDobleToque() { encuadrar() }

    // MARK: Pintar

    /// La foto de lo que se ve, con lo medido.
    func foto(_ listo: @escaping @MainActor (CGImage?) -> Void) {
        pedidoDeFoto = { img in MainActor.assumeIsolated { listo(img) } }
        moviendose = false
        draw()
    }

    private func texturasPara(_ w: Int, _ h: Int) -> (color: MTLTexture, lejos: MTLTexture, fondo: MTLTexture)? {
        if let t = texturas, t.color.width == w, t.color.height == h { return t }
        func nueva(_ f: MTLPixelFormat, _ uso: MTLTextureUsage) -> MTLTexture? {
            let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: f, width: w, height: h, mipmapped: false)
            d.usage = uso
            d.storageMode = .private
            return motor.dispositivo.makeTexture(descriptor: d)
        }
        guard let c = nueva(.bgra8Unorm, [.renderTarget, .shaderRead]), let l = nueva(.r32Float, [.renderTarget, .shaderRead]),
              let f = nueva(.depth32Float, .renderTarget) else { return nil }
        texturas = (c, l, f)
        return texturas
    }

    private static var tuberias: (MTLRenderPipelineState, MTLRenderPipelineState)?

    private func tuberias() -> (MTLRenderPipelineState, MTLRenderPipelineState)? {
        if let t = Self.tuberias { return t }
        guard let b = try? motor.biblioteca(SombreadorNube.fuente, clave: "nube") else { return nil }
        let d = MTLRenderPipelineDescriptor()
        d.vertexFunction = b.makeFunction(name: "vs_nube")
        d.fragmentFunction = b.makeFunction(name: "ps_nube")
        d.colorAttachments[0].pixelFormat = .bgra8Unorm
        d.colorAttachments[1].pixelFormat = .r32Float
        d.depthAttachmentPixelFormat = .depth32Float
        d.inputPrimitiveTopology = .point
        let r = MTLRenderPipelineDescriptor()
        r.vertexFunction = b.makeFunction(name: "vs_relieve")
        r.fragmentFunction = b.makeFunction(name: "ps_relieve")
        r.colorAttachments[0].pixelFormat = .bgra8Unorm
        guard let a = try? motor.dispositivo.makeRenderPipelineState(descriptor: d),
              let c = try? motor.dispositivo.makeRenderPipelineState(descriptor: r) else { return nil }
        Self.tuberias = (a, c)
        return Self.tuberias
    }

    /// Lo que el sombreador sabe de la vista (`Vista`, 112 bytes).
    private func palabras(_ d: NubeEnTarjeta, pintados: Int) -> [Float] {
        let m = camaraMatriz(camara: camara, ancho: ancho, alto: alto, radio: radio), c = d.resumen.caja
        let focal = hypot(hypot(m[1], m[5]), m[9]) * Float(alto) / 2
        // Con menos puntos, mas grandes: que no se abran huecos.
        let menos = Float(d.cuantos) / Float(max(pintados, 1))
        let (abajo, arriba) = visor.cotas
        // En los extremos entra todo, tambien lo que quedo fuera de la caja.
        let z0 = visor.corte.lowerBound <= 0.001 ? -Float.greatestFiniteMagnitude : abajo
        let z1 = visor.corte.upperBound >= 0.999 ? Float.greatestFiniteMagnitude : arriba
        return m + [c.z0, c.z1, z0, z1,
                    focal, d.espacio * menos.squareRoot() * 1.3 * Float(visor.tamano), Float(28 * escala / 3),
                    Float(bitPattern: UInt32(visor.color.rawValue)),
                    1 / Float(ancho), 1 / Float(alto), visor.relieve ? 5 : 0, VistaModeloMetal.cerca(m)]
    }

    override func draw(_ rect: CGRect) {
        guard let d = visor.datos, let t = tuberias(), let x = currentDrawable,
              let tex = texturasPara(x.texture.width, x.texture.height), let cb = motor.cola.makeCommandBuffer() else { return }
        let n = moviendose ? min(d.cuantos, Self.alMover) : d.cuantos
        var u = palabras(d, pintados: n)
        guard u.count == 28 else { return }
        let tono = ModoNoche.compartido.activo ? TonoDelVisor.oscuro : UIColor(white: 0.13, alpha: 1)
        var (r, g, b, a): (CGFloat, CGFloat, CGFloat, CGFloat) = (0, 0, 0, 1)
        tono.getRed(&r, green: &g, blue: &b, alpha: &a)
        let p = MTLRenderPassDescriptor()
        p.colorAttachments[0].texture = tex.color
        p.colorAttachments[0].loadAction = .clear
        p.colorAttachments[0].storeAction = .store
        p.colorAttachments[0].clearColor = MTLClearColor(red: Double(r), green: Double(g), blue: Double(b), alpha: 1)
        p.colorAttachments[1].texture = tex.lejos
        p.colorAttachments[1].loadAction = .clear
        p.colorAttachments[1].storeAction = .store
        p.colorAttachments[1].clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: 0)
        p.depthAttachment.texture = tex.fondo
        p.depthAttachment.loadAction = .clear
        p.depthAttachment.storeAction = .dontCare
        p.depthAttachment.clearDepth = 0 // la profundidad va al reves
        guard let e = cb.makeRenderCommandEncoder(descriptor: p) else { return }
        let largo = u.count * MemoryLayout<Float>.stride
        e.setRenderPipelineState(t.0)
        e.setDepthStencilState(motor.profundidad(escribe: true))
        e.setVertexBuffer(d.puntos, offset: 0, index: 0)
        e.setVertexBytes(&u, length: largo, index: 1)
        e.setVertexBuffer(d.atributos, offset: 0, index: 2)
        e.drawPrimitives(type: .point, vertexStart: 0, vertexCount: n)
        e.endEncoding()
        let q = MTLRenderPassDescriptor()
        q.colorAttachments[0].texture = x.texture
        q.colorAttachments[0].loadAction = .dontCare
        q.colorAttachments[0].storeAction = .store
        guard let f = cb.makeRenderCommandEncoder(descriptor: q) else { return }
        f.setRenderPipelineState(t.1)
        f.setFragmentBytes(&u, length: largo, index: 0)
        f.setFragmentTexture(tex.color, index: 0)
        f.setFragmentTexture(tex.lejos, index: 1)
        f.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
        f.endEncoding()
        // La foto se copia a la memoria antes de ensenarla.
        let w = x.texture.width, h = x.texture.height
        var copia: MTLBuffer?
        if pedidoDeFoto != nil, let b = motor.dispositivo.makeBuffer(length: w * h * 4, options: .storageModeShared),
           let c = cb.makeBlitCommandEncoder() {
            c.copy(from: x.texture, sourceSlice: 0, sourceLevel: 0, sourceOrigin: MTLOrigin(x: 0, y: 0, z: 0),
                   sourceSize: MTLSize(width: w, height: h, depth: 1), to: b, destinationOffset: 0,
                   destinationBytesPerRow: w * 4, destinationBytesPerImage: w * h * 4)
            c.endEncoding()
            copia = b
        }
        cb.present(x)
        cb.commit()
        if let listo = pedidoDeFoto {
            pedidoDeFoto = nil
            cb.waitUntilCompleted()
            listo(copia.flatMap { leer($0, w, h) })
        }
    }

    private func leer(_ b: MTLBuffer, _ w: Int, _ h: Int) -> CGImage? {
        guard let ctx = CGContext(data: b.contents(), width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                                  space: CGColorSpaceCreateDeviceRGB(),
                                  bitmapInfo: CGBitmapInfo.byteOrder32Little.rawValue | CGImageAlphaInfo.noneSkipFirst.rawValue),
            let img = ctx.makeImage() else { return nil }
        let f = UIGraphicsImageRendererFormat()
        f.scale = CGFloat(escala)
        return UIGraphicsImageRenderer(size: bounds.size, format: f).image { c in
            UIImage(cgImage: img).draw(in: bounds)
            encima.pintar(en: c.cgContext)
        }.cgImage
    }
}

/// Lo medido, encima de la nube.
final class CapaMedirNube: UIView {
    weak var vista: VistaNubeMetal?

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        isOpaque = false
        backgroundColor = .clear
        contentMode = .redraw
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) no se usa") }

    override func draw(_ rect: CGRect) {
        guard let ctx = UIGraphicsGetCurrentContext() else { return }
        pintar(en: ctx)
    }

    func pintar(en ctx: CGContext) {
        guard let v = vista else { return }
        let sitios = v.visor.medida.map { v.aPantalla($0) }
        ctx.setStrokeColor(UIColor.systemYellow.cgColor)
        ctx.setLineWidth(2.5)
        if sitios.count == 2, let a = sitios[0], let b = sitios[1] {
            ctx.strokeLineSegments(between: [a, b])
        }
        for p in sitios.compactMap({ $0 }) {
            let c = CGRect(x: p.x - 6, y: p.y - 6, width: 12, height: 12)
            ctx.setFillColor(UIColor.black.withAlphaComponent(0.6).cgColor)
            ctx.fillEllipse(in: c)
            ctx.strokeEllipse(in: c)
        }
    }
}

extension VistaNubeMetal: SujetaMarcas {
    func clavador() -> @MainActor ([CGPoint]) -> [Punto3d] {
        let (c, w, h, e, r, d) = (camara, ancho, alto, escala, radio, visor.datos)
        return { v in
            Self.clavar3D(v, camara: c, ancho: w, alto: h, escala: e) { p in
                d?.nube.elegir(camara: c, x: Double(p.x) * e, y: Double(p.y) * e, ancho: w, alto: h, cerca: 22 * e, radio: r)
            }
        }
    }

    func enVista(_ p: Punto3d) -> CGPoint? { aPantalla(p) }
}
