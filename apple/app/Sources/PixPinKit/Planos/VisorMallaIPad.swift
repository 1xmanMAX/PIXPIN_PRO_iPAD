// **Un modelo de mallas** (OBJ, STL, PLY): lo que sale de una impresora 3D,
// de SketchUp o de un escaner. El nucleo solo lee BIM y civil (IFC, Revit,
// LandXML, puntos): con un `.obj` o un `.stl` el visor 3D de Metal decia «no
// hay puntos en el fichero» (lo encontro `FormatosYFuncionesTests`). Aqui
// los lee Model I/O y los pinta SceneKit, que vienen con iOS: girar con un
// dedo, acercar con dos, doble toque para encuadrar.
//
// Lo llama `Visor3DIPad` cuando el fichero es de mallas (`MallasIPad.esMalla`),
// asi que la navegacion (`Visor.modelo3d`) no cambia.

import ModelIO
import SceneKit
import SceneKit.ModelIO
import SwiftUI
import UIKit

/// Los ficheros de mallas que lee Model I/O.
public enum MallasIPad {
    /// Las extensiones de mallas (no BIM) que se abren aqui.
    public static let extensiones: Set<String> = ["obj", "stl", "ply"]

    public static func esMalla(_ url: URL) -> Bool {
        extensiones.contains(url.pathExtension.lowercased())
    }

    /// **La escena del fichero** (bloquea: fuera del hilo principal), con
    /// una luz y una camara que lo ven entero. Falla si Model I/O no lo lee
    /// o no trae ninguna malla.
    public static func escena(_ url: URL) throws -> SCNScene {
        guard MDLAsset.canImportFileExtension(url.pathExtension.lowercased()) else {
            throw ErrorMalla.formato(url.pathExtension)
        }
        let asset = MDLAsset(url: url)
        guard asset.count > 0 else { throw ErrorMalla.vacio }
        // Las normales que falten (un STL o un OBJ sin `vn`): sin ellas sale
        // plano y negro.
        for i in 0 ..< asset.count {
            if let malla = asset.object(at: i) as? MDLMesh,
               malla.vertexAttributeData(forAttributeNamed: MDLVertexAttributeNormal) == nil {
                malla.addNormals(withAttributeNamed: MDLVertexAttributeNormal, creaseThreshold: 0.5)
            }
        }
        let escena = SCNScene(mdlAsset: asset)
        // La caja del fichero entero (la de Model I/O, en sus unidades).
        let caja = asset.boundingBox
        let minimo = caja.minBounds, maximo = caja.maxBounds
        let lado = max(maximo.x - minimo.x, maximo.y - minimo.y, maximo.z - minimo.z)
        guard lado.isFinite, lado > 0 else { throw ErrorMalla.vacio }
        let centro = SCNVector3((minimo.x + maximo.x) / 2, (minimo.y + maximo.y) / 2, (minimo.z + maximo.z) / 2)
        // Un gris claro donde el fichero no trae material.
        escena.rootNode.enumerateChildNodes { nodo, _ in
            for m in nodo.geometry?.materials ?? [] where m.diffuse.contents == nil {
                m.diffuse.contents = UIColor(white: 0.78, alpha: 1)
            }
        }
        let camara = SCNNode()
        camara.name = "camara"
        camara.camera = SCNCamera()
        camara.camera?.zNear = Double(lado) / 1000
        camara.camera?.zFar = Double(lado) * 100
        camara.position = SCNVector3(centro.x + lado * 1.2, centro.y + lado * 0.9, centro.z + lado * 1.6)
        camara.look(at: centro)
        escena.rootNode.addChildNode(camara)
        return escena
    }

    /// Cuantos triangulos hay (para las pruebas y el pie del visor).
    public static func triangulos(_ escena: SCNScene) -> Int {
        var n = 0
        escena.rootNode.enumerateHierarchy { nodo, _ in
            for e in nodo.geometry?.elements ?? [] where e.primitiveType == .triangles {
                n += e.primitiveCount
            }
        }
        return n
    }

    public enum ErrorMalla: LocalizedError {
        case formato(String)
        case vacio

        public var errorDescription: String? {
            switch self {
            case let .formato(e): "No se pueden leer modelos .\(e)."
            case .vacio: "El modelo no tiene nada que dibujar."
            }
        }
    }
}

/// **El visor de un modelo de mallas** a pantalla completa, con la barra
/// comun de los visores.
public struct VisorMallaIPad: View {
    let url: URL
    let titulo: String
    @State private var escena: SCNScene?
    @State private var error: String?
    @ObservedObject private var noche = ModoNoche.compartido

    public init(url: URL, titulo: String) {
        self.url = url
        self.titulo = titulo
    }

    public var body: some View {
        ZStack(alignment: .top) {
            Color(white: noche.activo ? 0.15 : 0.96).ignoresSafeArea()
            if let escena {
                VistaEscenaMalla(escena: escena, oscuro: noche.activo).ignoresSafeArea()
                if MallasIPad.triangulos(escena) > 0 {
                    VStack {
                        Spacer()
                        Text("\(MallasIPad.triangulos(escena)) triángulos")
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                            .padding(.horizontal, 12)
                            .padding(.vertical, 6)
                            .cristal(Capsule())
                            .padding(.bottom, 16)
                    }
                }
            } else if let error {
                VStack(spacing: 10) {
                    Image(systemName: "cube.transparent").font(.largeTitle).foregroundStyle(.secondary)
                    Text(error).multilineTextAlignment(.center).foregroundStyle(.secondary)
                }
                .padding(24)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            BarraVisorIPad(tipo: "Modelo 3D", icono: "cube", titulo: titulo)
        }
        .task {
            guard escena == nil, error == nil else { return }
            let url = self.url
            let hecho = await Task.detached(priority: .userInitiated) { () -> Result<SCNScene, Error> in
                Result { try MallasIPad.escena(url) }
            }.value
            switch hecho {
            case let .success(e): escena = e
            case let .failure(e): error = e.localizedDescription
            }
        }
    }
}

/// La `SCNView` con los gestos de SceneKit (girar, acercar, mover).
private struct VistaEscenaMalla: UIViewRepresentable {
    let escena: SCNScene
    let oscuro: Bool

    func makeUIView(context: Context) -> SCNView {
        let v = SCNView(frame: .zero)
        v.scene = escena
        v.pointOfView = escena.rootNode.childNode(withName: "camara", recursively: false)
        v.allowsCameraControl = true
        v.autoenablesDefaultLighting = true
        v.antialiasingMode = .multisampling4X
        v.backgroundColor = .clear
        return v
    }

    func updateUIView(_ v: SCNView, context: Context) {
        if v.scene !== escena { v.scene = escena }
        v.backgroundColor = .clear
    }
}
