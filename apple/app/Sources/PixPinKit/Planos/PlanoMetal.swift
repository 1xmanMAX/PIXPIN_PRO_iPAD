// El plano en la tarjeta y como se pinta (`gpu.rs` de Windows con Metal):
// se sube una vez y cada fotograma solo cambia la vista (48 bytes por
// grupo). Se dibujan los tramos que caen en la ventana y que de tamano se
// verian; lo demas ni se toca.
//
// Cinco pasadas, todas con antialias (MSAA 4x): rellenos, sombreados con
// patron (sus rayas pixel a pixel), rayas, arcos y letras. Cada pasada
// recorre todos los grupos que se ven: asi las rayas de una capa quedan
// encima de los rellenos de otra, como en el plano entero de Windows.

import Foundation
import Metal
import PixPinCore

/// Un grupo del plano (una capa con un grosor) en la tarjeta.
public final class GrupoMetal: @unchecked Sendable {
    public let ficha: GrupoPlano
    let vertices: MTLBuffer?
    let lineas: MTLBuffer?
    let triangulos: MTLBuffer?
    let verticesTrama: MTLBuffer?
    let triangulosTrama: MTLBuffer?
    let tramas: MTLBuffer?
    let familias: MTLBuffer?
    let malla: MTLBuffer?
    let glifos: MTLBuffer?
    let letras: MTLBuffer?
    let arcos: MTLBuffer?
    let tramosLineas: [TramoCAD]
    let tramosTriangulos: [TramoCAD]
    let tramosTrama: [TramoCAD]
    let tramosLetras: [TramoCAD]
    let tramosArcos: [TramoCAD]

    init(ficha: GrupoPlano, b: BuferesGrupo, motor: MotorMetal) {
        self.ficha = ficha
        let n = "\(ficha.capa)/\(ficha.grosor)"
        vertices = motor.bufer(b.vertices, nombre: n + " vertices")
        lineas = motor.bufer(b.lineas, nombre: n + " lineas")
        triangulos = motor.bufer(b.triangulos, nombre: n + " triangulos")
        verticesTrama = motor.bufer(b.verticesTrama, nombre: n + " vertices trama")
        triangulosTrama = motor.bufer(b.triangulosTrama, nombre: n + " triangulos trama")
        tramas = motor.bufer(b.tramas, nombre: n + " tramas")
        familias = motor.bufer(b.familias, nombre: n + " familias")
        malla = motor.bufer(b.mallaLetras, nombre: n + " malla")
        glifos = motor.bufer(b.glifos, nombre: n + " glifos")
        letras = motor.bufer(b.letras, nombre: n + " letras")
        arcos = motor.bufer(b.arcos, nombre: n + " arcos")
        tramosLineas = leerEstructuras(b.tramosLineas, como: TramoCAD.self)
        tramosTriangulos = leerEstructuras(b.tramosTriangulos, como: TramoCAD.self)
        tramosTrama = leerEstructuras(b.tramosTrama, como: TramoCAD.self)
        tramosLetras = leerEstructuras(b.tramosLetras, como: TramoCAD.self)
        tramosArcos = leerEstructuras(b.tramosArcos, como: TramoCAD.self)
    }

    /// Lo que se ve de este grupo, en sus coordenadas.
    func caja(_ c: CamaraPlano, ancho: Double, alto: Double) -> CajaF {
        let cx = c.centroX - ficha.origenX, cy = c.centroY - ficha.origenY
        let mx = ancho / 2 * c.px, my = alto / 2 * c.px
        return CajaF(x0: Float(cx - mx), y0: Float(cy - my), x1: Float(cx + mx), y1: Float(cy + my))
    }
}

/// **Un plano abierto**: lo de Rust (la regla, las capas, lo anotado) y lo
/// de la tarjeta.
public final class PlanoEnTarjeta: @unchecked Sendable {
    public let plano: Plano
    public let grupos: [GrupoMetal]
    public let resumen: ResumenPlano
    public let ruta: String

    init(plano: Plano, grupos: [GrupoMetal], resumen: ResumenPlano, ruta: String) {
        self.plano = plano
        self.grupos = grupos
        self.resumen = resumen
        self.ruta = ruta
    }

    /// **Lee el plano y lo sube** (bloquea: desde una `Task` aparte). Cada
    /// grupo cruza el puente una vez; ya en la tarjeta, Rust suelta lo que
    /// solo servia para dibujar.
    public static func cargar(ruta: String, nucleo: Nucleo, motor: MotorMetal,
                              presentacion: UInt32? = nil) throws -> PlanoEnTarjeta {
        // El modelo, o una presentacion (la lamina con su cajetin, Windows y
        // Android 0.237).
        let plano = try presentacion.map { try nucleo.abrirPresentacion(ruta: ruta, n: $0) }
            ?? nucleo.abrirPlano(ruta: ruta)
        var grupos: [GrupoMetal] = []
        for g in plano.grupos() {
            let b = try plano.buferes(indice: g.indice)
            grupos.append(GrupoMetal(ficha: g, b: b, motor: motor))
        }
        plano.soltarDibujo()
        return PlanoEnTarjeta(plano: plano, grupos: grupos, resumen: plano.resumen(), ruta: ruta)
    }
}

/// **Pinta un plano** en una pasada de Metal ya abierta.
struct PintorPlano {
    let motor: MotorMetal
    let color: MTLPixelFormat
    let muestras: Int

    private func tuberia(_ v: String, _ f: String) throws -> MTLRenderPipelineState {
        try motor.tuberia(fuente: SombreadoresCAD.plano, claveFuente: "plano", vertice: v, fragmento: f,
                          color: color, profundidad: .invalid, muestras: muestras, mezcla: true)
    }

    /// Prepara las tuberias (la primera vez compila los sombreadores).
    func preparar() throws {
        for (v, f) in [("vs_simple", "ps_relleno"), ("vs_trama", "ps_trama"), ("vs_simple", "ps_color"),
                       ("vs_arco", "ps_arco"), ("vs_letra", "ps_color"),
                       ("vs_raya", "ps_raya"), ("vs_letra_raya", "ps_raya")] {
            _ = try tuberia(v, f)
        }
    }

    /// Lo que el sombreador sabe de la vista, para un grupo.
    static func vista(_ c: CamaraPlano, grupo: GrupoPlano, ancho: Double, alto: Double, oscuro: Bool,
                      grosor: Double = 1) -> PalabrasUniforme {
        var u = PalabrasUniforme()
        u.f(2 / (ancho * c.px))
        u.f(2 / (alto * c.px))
        u.f(c.centroX - grupo.origenX)
        u.f(c.centroY - grupo.origenY)
        if oscuro { u.f4(1, 1, 1, 1) } else { u.f4(0, 0, 0, 1) }
        u.f(c.px)
        u.f(Float(oscuro ? 1 : 2))
        u.f(Float(grosor))
        u.f(Float(0))
        return u
    }

    func pintar(_ p: PlanoEnTarjeta, visibles: Set<UInt32>, camara c: CamaraPlano, ancho: Double, alto: Double,
                oscuro: Bool, grosor: Double = 1, en enc: MTLRenderCommandEncoder) throws {
        let grupos = p.grupos.filter { visibles.contains($0.ficha.indice) }
        guard !grupos.isEmpty, ancho > 0, alto > 0 else { return }
        enc.setCullMode(.none)
        let px = Float(c.px)
        func conVista(_ g: GrupoMetal, _ hacer: (CajaF) -> Void) {
            let u = PintorPlano.vista(c, grupo: g.ficha, ancho: ancho, alto: alto, oscuro: oscuro, grosor: grosor)
            let largo = u.bytes
            u.palabras.withUnsafeBytes { b in
                if let base = b.baseAddress {
                    enc.setVertexBytes(base, length: largo, index: 1)
                    enc.setFragmentBytes(base, length: largo, index: 0)
                }
            }
            hacer(g.caja(c, ancho: ancho, alto: alto))
        }
        // 1. Rellenos.
        enc.setRenderPipelineState(try tuberia("vs_simple", "ps_relleno"))
        for g in grupos {
            guard let vb = g.vertices, let ib = g.triangulos else { continue }
            conVista(g) { caja in
                enc.setVertexBuffer(vb, offset: 0, index: 0)
                for (d, n) in tramosVisibles(g.tramosTriangulos, en: caja, minimo: px) {
                    enc.drawIndexedPrimitives(type: .triangle, indexCount: Int(n), indexType: .uint32,
                                              indexBuffer: ib, indexBufferOffset: Int(d) * 4)
                }
            }
        }
        // 2. Sombreados con patron.
        enc.setRenderPipelineState(try tuberia("vs_trama", "ps_trama"))
        for g in grupos {
            guard let vb = g.verticesTrama, let ib = g.triangulosTrama, let tr = g.tramas, let fa = g.familias else { continue }
            conVista(g) { caja in
                enc.setVertexBuffer(vb, offset: 0, index: 0)
                enc.setFragmentBuffer(tr, offset: 0, index: 1)
                enc.setFragmentBuffer(fa, offset: 0, index: 2)
                for (d, n) in tramosVisibles(g.tramosTrama, en: caja, minimo: px * 2) {
                    enc.drawIndexedPrimitives(type: .triangle, indexCount: Int(n), indexType: .uint32,
                                              indexBuffer: ib, indexBufferOffset: Int(d) * 4)
                }
            }
        }
        // 3. Rayas: tiras cortadas por 0xFFFFFFFF. Con grosor, un cuadrado
        // por tramo (`vs_raya`); si son muchisimas, o con grosor 1, las de
        // un pixel de Metal (que reinicia la tira solo).
        let cuantas = grosor <= 1 ? 0 : grupos.reduce(0) { suma, g in
            tramosVisibles(g.tramosLineas, en: g.caja(c, ancho: ancho, alto: alto), minimo: px * 0.75)
                .reduce(suma) { $0 + Int($1.1) }
        }
        let gruesas = grosor > 1 && cuantas < PintorPlano.topeDeGruesas
        enc.setRenderPipelineState(try gruesas ? tuberia("vs_raya", "ps_raya") : tuberia("vs_simple", "ps_color"))
        for g in grupos {
            guard let vb = g.vertices, let ib = g.lineas else { continue }
            conVista(g) { caja in
                enc.setVertexBuffer(vb, offset: 0, index: 0)
                if gruesas { enc.setVertexBuffer(ib, offset: 0, index: 2) }
                for (d, n) in tramosVisibles(g.tramosLineas, en: caja, minimo: px * 0.75) where n > 1 {
                    if gruesas {
                        enc.drawPrimitives(type: .triangle, vertexStart: Int(d) * 6, vertexCount: (Int(n) - 1) * 6)
                    } else {
                        enc.drawIndexedPrimitives(type: .lineStrip, indexCount: Int(n), indexType: .uint32,
                                                  indexBuffer: ib, indexBufferOffset: Int(d) * 4)
                    }
                }
            }
        }
        // 3b. Circulos y arcos: un cuadrado (6 vertices) por arco.
        enc.setRenderPipelineState(try tuberia("vs_arco", "ps_arco"))
        for g in grupos {
            guard let ab = g.arcos else { continue }
            conVista(g) { caja in
                enc.setVertexBuffer(ab, offset: 0, index: 0)
                for (d, n) in tramosVisibles(g.tramosArcos, en: caja, minimo: px * 0.75) {
                    enc.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 6,
                                       instanceCount: Int(n), baseInstance: Int(d))
                }
            }
        }
        // 4. Letras: un texto de menos de 3 pixeles no se lee. Las TrueType
        // son triangulos; las de una fuente SHX, rayas (con su grosor, que en
        // un texto pequeno no puede pasar de una parte de su alto).
        for deRayas in [false, true] {
            let conGrosor = deRayas && grosor > 1
            enc.setRenderPipelineState(try conGrosor ? tuberia("vs_letra_raya", "ps_raya") : tuberia("vs_letra", "ps_color"))
            for g in grupos {
                guard let lb = g.letras, let ma = g.malla, let gl = g.glifos else { continue }
                conVista(g) { caja in
                    enc.setVertexBuffer(lb, offset: 0, index: 0)
                    enc.setVertexBuffer(ma, offset: 0, index: 2)
                    enc.setVertexBuffer(gl, offset: 0, index: 3)
                    for t in g.tramosLetras where t.tamano >= px * 3 && caja.corta(t) {
                        guard (t.clase & PasosCAD.glifoDeRayas != 0) == deRayas else { continue }
                        let n = Int(t.clase & ~PasosCAD.glifoDeRayas)
                        guard n > 0 else { continue }
                        if conGrosor {
                            var fino = PintorPlano.grosorDeLetra(alto: Double(t.tamano / px), grosor: grosor)
                            enc.setVertexBytes(&fino, length: MemoryLayout<Float>.size, index: 4)
                        }
                        enc.drawPrimitives(type: deRayas && !conGrosor ? .line : .triangle, vertexStart: 0,
                                           vertexCount: conGrosor ? n / 2 * 6 : n,
                                           instanceCount: Int(t.cuantos), baseInstance: Int(t.desde))
                    }
                }
            }
        }
    }

    /// Mas rayas que estas a la vez se pintan de un pixel: seis vertices por
    /// tramo serian demasiados para mover el plano con soltura.
    static let topeDeGruesas = 1_500_000

    /// El grosor de las rayas en una pantalla de `escala` pixeles por punto:
    /// 0,75 puntos (2,25 pixeles en un iPhone, 1,5 en un iPad).
    static func grosor(escala: Double) -> Double { min(max(escala * 0.75, 1), 3) }

    /// El de las letras SHX de `alto` pixeles.
    static func grosorDeLetra(alto: Double, grosor: Double) -> Float { Float(min(max(alto / 9, 1), max(grosor, 1))) }
}

/// **La ortofoto debajo del plano** (Windows `gpu_orto.rs`, Android 0.236):
/// la imagen con sus cuatro esquinas en el dibujo, en un cuadrilatero con su
/// textura y la opacidad elegida, antes que las rayas.
enum OrtofotoMetal {
    static let fuente = """
    #include <metal_stdlib>
    using namespace metal;
    struct V { float2 p; float2 uv; };
    struct S { float4 pos [[position]]; float2 uv; };
    vertex S vs_orto(uint vid [[vertex_id]], constant V* v [[buffer(0)]]) {
        S o;
        o.pos = float4(v[vid].p, 0.5, 1.0);
        o.uv = v[vid].uv;
        return o;
    }
    fragment float4 ps_orto(S i [[stage_in]], constant float& opacidad [[buffer(0)]],
                            texture2d<float> t [[texture(0)]]) {
        constexpr sampler m(filter::linear, address::clamp_to_edge);
        float4 c = t.sample(m, i.uv);
        return float4(c.rgb, c.a * opacidad);
    }
    """

    /// `esquinas`: arriba-izquierda, arriba-derecha, abajo-derecha,
    /// abajo-izquierda (x, y absolutas del dibujo).
    /// `uv`: el trozo de la textura (`u0 v0 u1 v1`; toda, de partida), para
    /// las teselas del satelite y sus recortes.
    static func pintar(_ t: MTLTexture, esquinas: [Double], camara c: CamaraPlano, ancho: Double, alto: Double,
                       opacidad: Float, motor: MotorMetal, color: MTLPixelFormat, muestras: Int,
                       uv: [Float] = [0, 0, 1, 1], en enc: MTLRenderCommandEncoder) throws {
        guard esquinas.count == 8, uv.count == 4, ancho > 0, alto > 0, c.px > 0 else { return }
        let tuberia = try motor.tuberia(fuente: fuente, claveFuente: "orto", vertice: "vs_orto", fragmento: "ps_orto",
                                        color: color, profundidad: .invalid, muestras: muestras, mezcla: true)
        func ndc(_ i: Int) -> (Float, Float) {
            (Float((esquinas[2 * i] - c.centroX) * 2 / (ancho * c.px)),
             Float((esquinas[2 * i + 1] - c.centroY) * 2 / (alto * c.px)))
        }
        // Tira de triangulos: arriba-izquierda, arriba-derecha, abajo-izquierda,
        // abajo-derecha.
        let orden: [(Int, Float, Float)] = [(0, uv[0], uv[1]), (1, uv[2], uv[1]), (3, uv[0], uv[3]), (2, uv[2], uv[3])]
        var datos: [Float] = []
        for (i, u, v) in orden {
            let (x, y) = ndc(i)
            datos += [x, y, u, v]
        }
        enc.setRenderPipelineState(tuberia)
        datos.withUnsafeBytes { b in
            if let base = b.baseAddress { enc.setVertexBytes(base, length: b.count, index: 0) }
        }
        var o = opacidad
        enc.setFragmentBytes(&o, length: MemoryLayout<Float>.size, index: 0)
        enc.setFragmentTexture(t, index: 0)
        enc.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4)
    }
}
