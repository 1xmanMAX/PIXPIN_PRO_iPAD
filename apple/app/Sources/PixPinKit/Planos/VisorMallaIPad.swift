// **Los modelos de mallas** (OBJ, STL, PLY, USDZ): lo que sale de una
// impresora 3D, de SketchUp o de un escaner. El nucleo solo lee BIM y civil
// (IFC, Revit, LandXML, puntos): con un `.obj` o un `.stl` decia «no hay
// puntos en el fichero» (lo encontro `FormatosYFuncionesTests`). Aqui los
// leen Model I/O y SceneKit, que vienen con iOS, y sus triangulos pasan al
// nucleo (`Modelo3dApple.deMalla`): se ven en **el mismo visor 3D que un
// IFC**, con su riel (marcador, lapiz y marco), sus aristas, medir, la caja
// de seccion y exportar.

import Metal
import ModelIO
import PixPinCore
import SceneKit
import SceneKit.ModelIO
import UIKit

/// Los ficheros de mallas que leen Model I/O y SceneKit.
public enum MallasIPad {
    /// Las extensiones de mallas (no BIM) que se abren aqui.
    public static let extensiones: Set<String> = ["obj", "stl", "ply", "usdz"]

    public static func esMalla(_ url: URL) -> Bool {
        extensiones.contains(url.pathExtension.lowercased())
    }

    /// **El modelo del fichero, como los del nucleo** (bloquea: fuera del
    /// hilo principal). Falla si no se lee o no trae ninguna malla.
    public static func modelo(_ url: URL) throws -> Modelo3dApple {
        let ext = url.pathExtension.lowercased()
        let hechas = piezas(try escena(url))
        guard !hechas.isEmpty else { throw ErrorMalla.vacio }
        // En impresion 3D y en los escaneres lo de arriba es la Z.
        return Modelo3dApple.deMalla(piezas: hechas, yArriba: ext != "stl" && ext != "ply")
    }

    private static func escena(_ url: URL) throws -> SCNScene {
        let ext = url.pathExtension.lowercased()
        if ext == "usdz" { return try SCNScene(url: url, options: [.convertToYUp: true]) }
        guard MDLAsset.canImportFileExtension(ext) else { throw ErrorMalla.formato(ext) }
        let asset = MDLAsset(url: url)
        guard asset.count > 0 else { throw ErrorMalla.vacio }
        return SCNScene(mdlAsset: asset)
    }

    /// Una pieza por cada material de cada malla, en coordenadas del mundo.
    static func piezas(_ escena: SCNScene) -> [PiezaDeMalla] {
        var salida: [PiezaDeMalla] = []
        escena.rootNode.enumerateHierarchy { nodo, _ in
            guard let g = nodo.geometry, let fuente = g.sources(for: .vertex).first else { return }
            let mundo = nodo.simdWorldTransform
            let puntos = vectores(fuente).map { p -> SIMD3<Float> in
                let q = mundo * SIMD4<Float>(p.x, p.y, p.z, 1)
                return SIMD3(q.x, q.y, q.z)
            }
            guard !puntos.isEmpty else { return }
            // Las normales giran con la inversa traspuesta.
            let giro = mundo.inverse.transpose
            let normales = g.sources(for: .normal).first.map { f in
                vectores(f).map { n -> SIMD3<Float> in
                    let q = giro * SIMD4<Float>(n.x, n.y, n.z, 0)
                    return SIMD3(q.x, q.y, q.z)
                }
            } ?? []
            let texturas = g.sources(for: .texcoord).first.map(vectores) ?? []
            for (i, e) in g.elements.enumerated() {
                let indices = triangulos(e)
                guard !indices.isEmpty else { continue }
                let material = g.materials.isEmpty ? nil : g.materials[i % g.materials.count]
                let pintura = Pintura(material)
                salida.append(PiezaDeMalla(
                    nombre: nombre(nodo, material, de: g.elements.count),
                    posiciones: bytes(puntos), normales: bytes(normales),
                    indices: indices.withUnsafeBytes { Data($0) },
                    color: pintura.color,
                    colores: pintura.colores(texturas, cuantos: puntos.count)))
            }
        }
        return salida
    }

    private static func nombre(_ nodo: SCNNode, _ material: SCNMaterial?, de cuantos: Int) -> String {
        let n = nodo.name ?? nodo.geometry?.name ?? ""
        guard cuantos > 1, let m = material?.name, !m.isEmpty else { return n }
        return n.isEmpty ? m : "\(n) · \(m)"
    }

    /// Los vectores de una fuente (dos o tres numeros, `Float` o `Double`).
    private static func vectores(_ f: SCNGeometrySource) -> [SIMD3<Float>] {
        let n = f.vectorCount, paso = f.dataStride, ancho = f.bytesPerComponent
        let cuantos = min(f.componentsPerVector, 3)
        guard f.usesFloatComponents, ancho == 4 || ancho == 8, n > 0, paso > 0, cuantos > 0 else { return [] }
        return f.data.withUnsafeBytes { (b: UnsafeRawBufferPointer) -> [SIMD3<Float>] in
            guard f.dataOffset + (n - 1) * paso + cuantos * ancho <= b.count else { return [] }
            var todos: [SIMD3<Float>] = []
            todos.reserveCapacity(n)
            for i in 0 ..< n {
                var v = SIMD3<Float>(0, 0, 0)
                for k in 0 ..< cuantos {
                    let d: Int = f.dataOffset + i * paso + k * ancho
                    if ancho == 4 {
                        v[k] = b.loadUnaligned(fromByteOffset: d, as: Float.self)
                    } else {
                        v[k] = Float(b.loadUnaligned(fromByteOffset: d, as: Double.self))
                    }
                }
                todos.append(v)
            }
            return todos
        }
    }

    /// Los indices de un elemento, de tres en tres (las tiras y los
    /// poligonos se parten en triangulos).
    static func triangulos(_ e: SCNGeometryElement) -> [UInt32] {
        let ancho = e.bytesPerIndex
        guard ancho == 1 || ancho == 2 || ancho == 4 else { return [] }
        let todos = e.data.withUnsafeBytes { (b: UnsafeRawBufferPointer) -> [UInt32] in
            var v: [UInt32] = []
            v.reserveCapacity(b.count / ancho)
            for i in 0 ..< b.count / ancho {
                switch ancho {
                case 1: v.append(UInt32(b[i]))
                case 2: v.append(UInt32(b.loadUnaligned(fromByteOffset: i * 2, as: UInt16.self)))
                default: v.append(b.loadUnaligned(fromByteOffset: i * 4, as: UInt32.self))
                }
            }
            return v
        }
        switch e.primitiveType {
        case .triangles:
            let enteros = todos.count - todos.count % 3
            return Array(todos.prefix(min(e.primitiveCount * 3, enteros)))
        case .triangleStrip:
            guard todos.count >= 3 else { return [] }
            var tira: [UInt32] = []
            tira.reserveCapacity((todos.count - 2) * 3)
            for i in 0 ..< todos.count - 2 {
                // Una de cada dos va del reves.
                let par = i % 2 == 0
                tira.append(todos[par ? i : i + 1])
                tira.append(todos[par ? i + 1 : i])
                tira.append(todos[i + 2])
            }
            return tira
        case .polygon:
            // Primero, cuantos vertices tiene cada cara; luego, los de todas.
            let caras = min(e.primitiveCount, todos.count)
            var salida: [UInt32] = []
            var desde = caras
            for lados in todos.prefix(caras) {
                let n = Int(lados)
                guard n >= 3, desde + n <= todos.count else { desde += n; continue }
                for k in 1 ..< n - 1 {
                    salida.append(todos[desde])
                    salida.append(todos[desde + k])
                    salida.append(todos[desde + k + 1])
                }
                desde += n
            }
            return salida
        default:
            return []
        }
    }

    private static func bytes(_ v: [SIMD3<Float>]) -> Data {
        var planos: [Float] = []
        planos.reserveCapacity(v.count * 3)
        for p in v { planos += [p.x, p.y, p.z] }
        return planos.withUnsafeBytes { Data($0) }
    }

    public enum ErrorMalla: LocalizedError, CustomStringConvertible {
        case formato(String)
        case vacio

        public var errorDescription: String? { description }

        public var description: String {
            switch self {
            case let .formato(e): "no se pueden leer modelos .\(e)."
            case .vacio: "el modelo no tiene nada que dibujar."
            }
        }
    }
}

/// **De que color va una pieza**: el de su material o, si lleva una foto, el
/// de la foto en cada vertice.
private struct Pintura {
    /// Un gris claro donde el fichero no trae material.
    var color = Color3d(r: 0.78, g: 0.78, b: 0.8, a: 1)
    private var foto: (rgba: [UInt8], ancho: Int, alto: Int)?

    init(_ material: SCNMaterial?) {
        guard let material else { return }
        switch material.diffuse.contents {
        case let c as UIColor:
            var (r, g, b, a): (CGFloat, CGFloat, CGFloat, CGFloat) = (0, 0, 0, 0)
            guard c.getRed(&r, green: &g, blue: &b, alpha: &a) else { break }
            let opaco = a * material.transparency
            // Uno que no se veria (el fichero lo trae a cero) va opaco.
            color = Color3d(r: Float(r), g: Float(g), b: Float(b), a: opaco < 0.05 ? 1 : Float(opaco))
        case let i as UIImage:
            if let cg = i.cgImage { foto = Self.leer(cg) }
        case let t as MDLTexture:
            if let cg = t.imageFromTexture()?.takeUnretainedValue() { foto = Self.leer(cg) }
        case let u as URL:
            if let cg = UIImage(contentsOfFile: u.path)?.cgImage { foto = Self.leer(cg) }
        default:
            break
        }
    }

    /// La foto, en RGBA y a no mas de 1024: basta para un color por vertice.
    private static func leer(_ cg: CGImage) -> (rgba: [UInt8], ancho: Int, alto: Int)? {
        let k = min(1, 1024 / CGFloat(max(cg.width, cg.height, 1)))
        let w = max(Int(CGFloat(cg.width) * k), 1), h = max(Int(CGFloat(cg.height) * k), 1)
        var datos = [UInt8](repeating: 0, count: w * h * 4)
        let hecho = datos.withUnsafeMutableBytes { b -> Bool in
            guard let ctx = CGContext(data: b.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                                      space: CGColorSpaceCreateDeviceRGB(),
                                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
            ctx.draw(cg, in: CGRect(x: 0, y: 0, width: w, height: h))
            return true
        }
        return hecho ? (datos, w, h) : nil
    }

    /// Los colores por vertice (RGBA), o vacio si no lleva foto.
    func colores(_ uv: [SIMD3<Float>], cuantos: Int) -> Data {
        guard let foto, uv.count == cuantos else { return Data() }
        func dentro(_ v: Float) -> Float { v.isFinite ? v - v.rounded(.down) : 0 }
        var salida = Data(capacity: cuantos * 4)
        for t in uv {
            // SceneKit cuenta la V desde arriba, como la foto.
            let x = min(Int(dentro(t.x) * Float(foto.ancho)), foto.ancho - 1)
            let y = min(Int(dentro(t.y) * Float(foto.alto)), foto.alto - 1)
            let p = (y * foto.ancho + x) * 4
            salida.append(contentsOf: [foto.rgba[p], foto.rgba[p + 1], foto.rgba[p + 2], 255])
        }
        return salida
    }
}
