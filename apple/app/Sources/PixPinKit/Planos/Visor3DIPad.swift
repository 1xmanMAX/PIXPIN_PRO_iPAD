// El visor 3D del iPad (`ventana3d.rs` + `gpu3d.rs` de Windows,
// `VisorModelo3D.swift` del Mac) con Metal y el tacto: IFC, Revit, LandXML,
// puntos de Civil 3D, y un DWG/DXF visto en 3D.
//
// - Un dedo gira alrededor del punto tocado, dos dedos mueven, pellizcar
//   acerca hacia lo que hay entre los dedos, doble toque lo ve entero. La
//   camara es la de Windows (`camara*` de Rust: `Orbita`).
// - Un toque: que elemento es (un rayo de la camara contra los triangulos,
//   en Rust), resaltado, con sus propiedades; «Aislar» deja solo ese.
// - Niveles y categorias se encienden y apagan: solo se rehacen los indices.
// - Caja de seccion con sus tapas, como Revit: sus caras se mueven con las
//   asas (arrastrando) o con los deslizadores del panel.
//
// - Marcadores con todo el estado de la vista (camara, caja de seccion,
//   aislado y ocultos, por `GlobalId`), su tinta (anotar encima con todas
//   las herramientas del lienzo) y los marcos numerados para imprimir
//   (`MarcadoresPlanoIPad.swift`), en los ficheros de Windows.
// - Exportar la foto de lo que se ve (PNG, JPG) y el original.
// - Un croquis del movil abierto desde su chat se lee con sus fotos
//   (`Nucleo.abrirCroquis`, ver `CroquisDelChatIPad`).
//
// Como el visor de planos, la vista esta parada y pinta solo al cambiar.

import Metal
import MetalKit
import PDFKit
import PixPinCore
import SwiftUI
import UIKit

/// El modelo en la tarjeta: los vertices (una vez) y los indices de lo que
/// se ve (se rehacen al filtrar).
final class ModeloEnTarjeta: @unchecked Sendable {
    let modelo: Modelo3dApple
    let resumen: ResumenModelo3d
    /// Lo que pide un croquis del movil; `nil` en un modelo de un fichero.
    let croquis: ExtrasCroquis?
    let vertices: MTLBuffer?
    private(set) var indices: [MTLBuffer?] = [nil, nil, nil, nil, nil]
    private(set) var cuantos: [Int] = [0, 0, 0, 0, 0]
    let motor: MotorMetal

    enum Clase: Int { case opacos, transparentes, aristas, lineas, puntos }

    init(modelo: Modelo3dApple, motor: MotorMetal) {
        self.modelo = modelo
        self.motor = motor
        resumen = modelo.resumen()
        croquis = modelo.extrasCroquis()
        vertices = motor.bufer(modelo.vertices(), nombre: "vertices 3d")
        poner(modelo.indices())
    }

    /// Sube unos indices nuevos (al filtrar).
    func poner(_ i: Indices3d) {
        let todos = [i.opacos, i.transparentes, i.aristas, i.lineas, i.puntos]
        indices = todos.map { motor.bufer($0, nombre: "indices 3d") }
        cuantos = todos.map { $0.count / 4 }
    }

    func bufer(_ c: Clase) -> (MTLBuffer, Int)? {
        guard let b = indices[c.rawValue], cuantos[c.rawValue] > 0 else { return nil }
        return (b, cuantos[c.rawValue])
    }

    /// Lee y sube con quien lo lee (bloquea: desde una `Task` aparte).
    static func cargar(_ abrir: () throws -> Modelo3dApple, motor: MotorMetal) throws -> ModeloEnTarjeta {
        ModeloEnTarjeta(modelo: try abrir(), motor: motor)
    }
}

/// **El estado del visor 3D**: el modelo, el filtro, lo elegido y la caja de
/// seccion (en fracciones de la caja del modelo, de 0 a 1).
@MainActor
final class VisorModelo3D: ObservableObject {
    @Published private(set) var datos: ModeloEnTarjeta?
    /// El modo paseo (V): recorrerlo en primera persona (`Paseo3DIPad.swift`).
    let paseo = PaseoDelVisor()
    /// Paseando no hay mas botones que los del paseo.
    @Published var paseando = false
    @Published private(set) var error: String?
    @Published private(set) var niveles: [Nivel3d] = []
    @Published private(set) var categorias: [Categoria3d] = []
    @Published private(set) var filtro = Filtro3d(nivelesOcultos: [], tiposOcultos: [], aislado: nil)
    @Published private(set) var elegido: InfoElemento3d?
    @Published var aristas = true { didSet { vista?.repintar() } }
    @Published var conCorte = false { didSet { if !conCorte { cajaOculta = false }; vista?.repintar() } }
    /// **Las tijeras** (Windows d919e2cb, Android v0.203, Mac cdf9b78): el
    /// corte se queda pero sin la caja ni sus asas.
    @Published var cajaOculta = false { didSet { vista?.repintar() } }

    /// Las tijeras (C): sin corte → con caja → solo el corte → con caja.
    func tijeras() {
        if !conCorte {
            conCorte = true
            cajaOculta = false
        } else {
            cajaOculta.toggle()
        }
    }
    /// La caja de seccion: minimo y maximo de cada eje, de 0 a 1.
    @Published var corte: [Double] = [0, 0, 0, 1, 1, 1] { didSet { vista?.repintar() } }
    /// El panel (lo elegido, la caja, niveles y categorias).
    @Published var verPanel = false
    /// Las vistas guardadas del croquis (1 a 9).
    @Published private(set) var vistas: [String] = []
    /// Anotando sobre un marcador: el modelo del lienzo (sus barras).
    @Published private(set) var modeloAnotar: ModeloEditorLienzo?
    /// Preparando lo que se exporta o se imprime.
    @Published private(set) var preparando = false
    /// La lista de los marcadores con la tira para poner otro.
    @Published var eligiendoMarcador = false {
        didSet {
            guard eligiendoMarcador, !oldValue else { return }
            if modeloAnotar != nil { terminarAnotar() }
            if marcos3d.activo { alternarMarcos3D() }
            midiendo = false
        }
    }
    /// **En el iPhone, si se ven las barras** (Android: `aLaVista`): girar
    /// el modelo las esconde y un toque las trae.
    @Published var barrasALaVista = true
    /// Si el modelo se esta moviendo: entonces, a pantalla completa.
    @Published private(set) var moviendo = false
    private(set) lazy var quietud: QuietudDelVisor = {
        let q = QuietudDelVisor()
        q.alCambiar = { [weak self] m in
            self?.moviendo = m
            if !m { self?.barrasALaVista = true }
        }
        return q
    }()
    /// **Medir** (Android: el riel del 3D): dos toques en el modelo dan la
    /// distancia y lo que sube.
    @Published var midiendo = false {
        didSet {
            puntosMedida = []
            if midiendo { eligiendoMarcador = false }
            vista?.repintar()
        }
    }
    @Published private(set) var puntosMedida: [Punto3d] = []
    /// Si elegir algo abre el panel (en el iPad); en el iPhone lo elegido
    /// sale en la pastilla de abajo y el panel se pide aparte.
    var panelAlElegir = true
    let titulo: String
    let ruta: String
    /// Quien lee el modelo (fuera del hilo principal).
    private let abrir: @Sendable () throws -> Modelo3dApple
    weak var vista: VistaModeloMetal?
    /// El nucleo (marcadores, su tinta, el lienzo).
    let nucleo: Nucleo?
    /// Los marcadores con su estado (`.vistas.json`) y los marcos numerados
    /// (`.marcos.json`), como Windows.
    private(set) lazy var marcadores = MarcadoresDeVista(documento: URL(fileURLWithPath: ruta), nucleo: nucleo)
    private(set) lazy var marcos3d = Marcos3D(documento: URL(fileURLWithPath: ruta), nucleo: nucleo)

    /// Con `nucleo`, el modelo leido queda en su cache (`cache/bim`, como
    /// Windows): la segunda vez se abre casi al momento. Un croquis apuntado
    /// por su chat (`CroquisDelChatIPad`) se abre con sus fotos.
    init(ruta: String, titulo: String, nucleo: Nucleo?) {
        self.ruta = ruta
        self.titulo = titulo
        self.nucleo = nucleo
        if let nucleo, let c = CroquisDelChatIPad.de(ruta) {
            abrir = { try nucleo.abrirCroquis(chat: c.chat, referencia: c.referencia) }
        } else if MallasIPad.esMalla(URL(fileURLWithPath: ruta)) {
            // Un OBJ, STL, PLY o USDZ: lo lee iOS (`VisorMallaIPad.swift`).
            abrir = { try MallasIPad.modelo(URL(fileURLWithPath: ruta)) }
        } else if esMallaDeEscaner(ruta: ruta) {
            // glTF, GLB, 3MF y OFF, con nuestro lector (`lector-nubes`).
            abrir = { try abrirMallaDeEscaner(ruta: ruta) }
        } else if let nucleo {
            abrir = { try nucleo.abrirModelo(ruta: ruta) }
        } else {
            abrir = { try Modelo3dApple.abrir(ruta: ruta) }
        }
    }

    /// El fondo: claro salvo en el modo noche comun (o el del croquis).
    var claro: Bool { !ModoNoche.compartido.activo }

    func cargar() {
        guard datos == nil, error == nil else { return }
        guard let motor = MotorMetal.compartido else {
            error = "Este \(esteAparato) no tiene una tarjeta gráfica con Metal."
            return
        }
        // Un binario que no se dibuja (CSI antiguo, Robot, CYPECAD, Tekla):
        // que es y como exportarlo. Los de CSI de 2013 en adelante se abren
        // con su vista rapida (Windows 0.25.3).
        if let b = avisoDeBinarioEstructural(ruta: ruta, textos: Lengua.catalogo) {
            error = b.titulo + "\n\n" + b.texto
            return
        }
        let abrir = self.abrir
        Task {
            let hecho = await Task.detached(priority: .userInitiated) { () -> Result<ModeloEnTarjeta, Error> in
                Result { try ModeloEnTarjeta.cargar(abrir, motor: motor) }
            }.value
            switch hecho {
            case let .success(d):
                self.datos = d
                self.niveles = d.modelo.niveles()
                self.categorias = d.modelo.categorias()
                self.vistas = d.modelo.vistasGuardadas()
                if d.resumen.vacio { self.error = "El modelo no tiene nada que se pueda ver." }
                self.vista?.alLlegarElModelo()
            case let .failure(e):
                // Un binario de calculo que no se dibuja: su ficha y como
                // exportarlo (Windows 0.25.3, Android 00c1e6cf).
                let dicho = String(describing: e)
                if let i = dicho.range(of: "PXBIN1"),
                   let b = avisoDeMotivoEstructural(motivo: String(dicho[i.lowerBound...]).trimmingCharacters(in: CharacterSet(charactersIn: "\")")), ruta: ruta,
                                                    textos: Lengua.catalogo) {
                    self.error = b.titulo + "\n\n" + b.texto
                } else {
                    self.error = "No se pudo abrir el modelo: \(e)"
                }
            }
        }
    }

    /// La caja de seccion en coordenadas del modelo (o `nil` sin corte).
    var cajaDeCorte: Caja3d? {
        guard conCorte, let c = datos?.resumen.caja, corte.count == 6 else { return nil }
        func eje(_ a: Float, _ b: Float, _ t: Double) -> Float { a + (b - a) * Float(t) }
        return Caja3d(x0: eje(c.x0, c.x1, min(corte[0], corte[3])), y0: eje(c.y0, c.y1, min(corte[1], corte[4])),
                      z0: eje(c.z0, c.z1, min(corte[2], corte[5])), x1: eje(c.x0, c.x1, max(corte[0], corte[3])),
                      y1: eje(c.y0, c.y1, max(corte[1], corte[4])), z1: eje(c.z0, c.z1, max(corte[2], corte[5])))
    }

    // MARK: Filtros

    func verNivel(_ i: UInt32, _ ver: Bool) {
        var f = filtro
        f.nivelesOcultos.removeAll { $0 == i }
        if !ver { f.nivelesOcultos.append(i) }
        filtrar(f)
    }

    func verCategoria(_ tipo: String, _ ver: Bool) {
        var f = filtro
        f.tiposOcultos.removeAll { $0 == tipo }
        if !ver { f.tiposOcultos.append(tipo) }
        filtrar(f)
    }

    func aislar() {
        var f = filtro
        f.aislado = f.aislado == nil ? elegido?.id : nil
        filtrar(f)
    }

    func verTodo() { filtrar(Filtro3d(nivelesOcultos: [], tiposOcultos: [], aislado: nil)) }

    /// Rehace los indices fuera del hilo principal; los vertices se quedan.
    func filtrar(_ f: Filtro3d) {
        guard let d = datos else { return }
        filtro = f
        Task {
            let i = await Task.detached(priority: .userInitiated) { d.modelo.visibles(filtro: f) }.value
            guard self.filtro == f else { return } // ya se pidio otro
            d.poner(i)
            self.vista?.repintar()
        }
    }

    // MARK: Elegir

    func elegir(_ e: Eleccion3d?) {
        elegido = e.flatMap { datos?.modelo.elemento(id: $0.elemento) }
        if elegido != nil && panelAlElegir { verPanel = true }
        vista?.repintar()
    }

    // MARK: Medir

    /// Un punto de la medida: el tercero empieza otra.
    func anadirPuntoMedida(_ p: Punto3d) {
        if puntosMedida.count >= 2 { puntosMedida = [] }
        puntosMedida.append(p)
        vista?.repintar()
    }

    var enMetros: Bool { (datos?.resumen.metros ?? 0) == 1 }

    /// Lo medido, como Android: «d · en altura dz», en la unidad elegida (si
    /// el modelo esta en metros); sin dos puntos, la pista.
    var textoMedida: String {
        guard puntosMedida.count == 2 else {
            return puntosMedida.isEmpty ? "Toca dos puntos del modelo" : "Toca el segundo punto"
        }
        let (a, b) = (puntosMedida[0], puntosMedida[1])
        let d = Self.distancia(a, b)
        let c = ConversorDeMedida(mmPorUnidad: enMetros ? 1000 : nil, unidad: MedidasDePlanos.compartidas.unidad)
        return "\(c.texto(d)) · en altura \(c.texto(abs(b.z - a.z)))"
    }

    nonisolated static func distancia(_ a: Punto3d, _ b: Punto3d) -> Double {
        let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z)
        return (dx * dx + dy * dy + dz * dz).squareRoot()
    }

    /// Lo escondido por el filtro (niveles, categorias o aislado).
    var hayEscondido: Bool {
        !filtro.nivelesOcultos.isEmpty || !filtro.tiposOcultos.isEmpty || filtro.aislado != nil
    }

    /// Suelta lo aislado; si no, lo elegido.
    func soltar() {
        if filtro.aislado != nil { aislar() } else if elegido != nil { elegir(nil) }
    }

    func encuadrar() { vista?.encuadrar() }
    func planta() { vista?.planta() }
    func irAVista(_ i: Int) { vista?.irAVista(i) }

    // MARK: El estado de la vista (`Estado3d` de Windows)

    /// **Lo que se ve, como `Estado3d` de Windows**: camara, corte en
    /// coordenadas absolutas, aislado y ocultos (`n:=<clave>`, `t:<Tipo>`).
    func estado3d() -> [String: Any]? {
        guard let c = vista?.camara else { return nil }
        var e: [String: Any] = ["objetivo": [c.objetivo.x, c.objetivo.y, c.objetivo.z], "rumbo": c.rumbo,
                                "altura": c.altura, "dist": c.dist, "claro": claro, "aristas": aristas]
        if let k = cajaDeCorte {
            e["seccion"] = [k.x0, k.y0, k.z0, k.x1, k.y1, k.z1].map { Double($0) }
            e["caja_oculta"] = cajaOculta
        } else {
            e["seccion"] = NSNull()
        }
        e["aislado"] = filtro.aislado.map { NSNumber(value: $0) } ?? NSNull()
        // Claves estables: iguales en otro PC y en el movil.
        if let a = filtro.aislado, let k = datos?.modelo.claveDeElemento(id: a) { e["aislado_clave"] = k }
        e["ocultos"] = (filtro.nivelesOcultos.map { n in datos?.modelo.claveDeNivel(k: n).map { "n:=\($0)" } ?? "n:\(n)" }
            + filtro.tiposOcultos.map { "t:\($0)" }).sorted()
        return e
    }

    /// Vuelve a un `Estado3d`: camara, corte y filtros.
    func aplicar(estado e: [String: Any]) {
        if let c = camaraDeEstado3d(e) { vista?.ponerCamara(c) }
        if let a = e["aristas"] as? Bool, a != aristas { aristas = a }
        if let k = (e["seccion"] as? [NSNumber])?.map(\.doubleValue), k.count == 6, let c = datos?.resumen.caja {
            func f(_ v: Double, _ a0: Float, _ b0: Float) -> Double {
                let a = Double(a0), b = Double(b0)
                return b > a ? min(max((v - a) / (b - a), 0), 1) : 0
            }
            corte = [f(k[0], c.x0, c.x1), f(k[1], c.y0, c.y1), f(k[2], c.z0, c.z1),
                     f(k[3], c.x0, c.x1), f(k[4], c.y0, c.y1), f(k[5], c.z0, c.z1)]
            conCorte = true
            cajaOculta = e["caja_oculta"] as? Bool ?? false
        } else {
            conCorte = false
        }
        let ocultos = e["ocultos"] as? [String] ?? []
        let m = datos?.modelo
        // `n:=<clave>` manda; `n:<i>` (de antes) se sigue entendiendo.
        let niveles: [UInt32] = ocultos.compactMap { o -> UInt32? in
            guard o.hasPrefix("n:"), o != "n:-" else { return nil }
            let r = o.dropFirst(2)
            return r.hasPrefix("=") ? m?.nivelDeClave(clave: String(r.dropFirst())) : UInt32(r)
        }
        let aislado: UInt32? = if let k = e["aislado_clave"] as? String { m?.elementoDeClave(clave: k) }
            else { (e["aislado"] as? NSNumber)?.uint32Value }
        let f = Filtro3d(nivelesOcultos: niveles,
                         tiposOcultos: ocultos.compactMap { $0.hasPrefix("t:") ? String($0.dropFirst(2)) : nil },
                         aislado: aislado)
        if f != filtro { filtrar(f) }
    }

    // MARK: Marcadores (`Ctrl M` de Windows)

    /// Un marcador con la vista de ahora (todo su estado).
    @discardableResult
    func ponerMarcador(_ emoji: String = "") -> String? {
        guard let e = estado3d() else { return nil }
        let id = marcadores.poner3d(estado: e, nombre: emoji)
        alMoverLaCamara()
        return id
    }

    func irAMarcador(_ i: Int) {
        let l = marcadores.del3d
        guard i < l.count else { return }
        aplicar(estado: l[i].estado)
    }

    func quitarMarcador(_ id: String) {
        if vista?.tinta.marcador == id, modeloAnotar != nil { terminarAnotar() }
        marcadores.quitar3d(id)
        alMoverLaCamara()
    }

    /// Quita el `i` de la lista; lo que da, lo devuelve.
    func quitarMarcador(en i: Int) -> (() -> Void)? {
        let l = marcadores.del3d
        guard l.indices.contains(i) else { return nil }
        let m = l[i]
        quitarMarcador(m.id)
        return { [weak self] in
            self?.marcadores.devolver3d(id: m.id, nombre: m.nombre, estado: m.estado, en: i)
            self?.alMoverLaCamara()
        }
    }

    /// El marcador que es la vista de ahora, si lo hay.
    func marcadorDeAhora() -> String? {
        guard let c = vista?.camara else { return nil }
        return marcadores.del3d.first { m in camaraDeEstado3d(m.estado).map { mismaCamara3d(c, $0) } ?? false }?.id
    }

    /// Tras mover la camara: la tinta del marcador de ahora (o ninguna);
    /// saliendo de su vista se deja de anotar.
    func alMoverLaCamara() {
        guard let v = vista else { return }
        let m = marcadorDeAhora()
        guard m != v.tinta.marcador else { return }
        if modeloAnotar != nil { terminarAnotar() }
        v.tinta.marcador = m
        v.tinta.leido = nil
        guard let m, let nucleo else { return }
        let r = nucleo.rutaDeTintaDeMarcador3d(modelo: ruta, id: m)
        let hay = FileManager.default.fileExists(atPath: r) || FileManager.default.fileExists(atPath: r + ".gz")
        guard hay else { return }
        Task {
            let leido = await Task.detached(priority: .utility) { () -> LienzoLeido? in
                guard let l = try? Lienzo.deFichero(ruta: r) else { return nil }
                return try? leerLienzo(l.plano())
            }.value
            guard v.tinta.marcador == m, self.modeloAnotar == nil else { return }
            v.tinta.leido = leido
        }
    }

    // MARK: Anotar sobre un marcador

    /// **Anotar sobre la vista de ahora** con el lienzo (su barra, sus
    /// colores, texto...). Si no es la de un marcador, se pone uno: lo
    /// anotado va siempre con su vista.
    func alternarAnotar() {
        if modeloAnotar != nil { return terminarAnotar() }
        guard let nucleo, let v = vista, datos != nil else { return }
        eligiendoMarcador = false
        if marcadorDeAhora() == nil { ponerMarcador() }
        alMoverLaCamara()
        guard let m = marcadorDeAhora() else { return }
        let r = nucleo.rutaDeTintaDeMarcador3d(modelo: ruta, id: m)
        guard let ed = try? EditorLienzo.deFichero(ruta: r, crear: true) else { return }
        let modelo = ModeloEditorLienzo(editor: ed, referencia: "modelo3d|" + r, nucleo: nucleo, titulo: titulo, nocheDeLaApp: true)
        modelo.elegir("lapiz")
        // Trazo limpio: sobre un modelo se senala, no se boceta.
        modelo.cambiarEstilo(.rugosidad(valor: 0))
        modelo.alCerrar = { [weak self] in self?.terminarAnotar() }
        modelo.alDeshacer = { [weak v, weak ed] in
            _ = ed?.deshacer()
            v?.tinta.setNeedsDisplay()
        }
        modelo.alRehacer = { [weak v, weak ed] in
            _ = ed?.rehacer()
            v?.tinta.setNeedsDisplay()
        }
        modeloAnotar = modelo
        v.tinta.modelo = modelo
        v.alCambiarAnotar()
    }

    /// Deja de anotar: lo escrito se guarda y se ve como la tinta de siempre.
    func terminarAnotar() {
        guard let modelo = modeloAnotar, let v = vista else { return }
        _ = modelo.editor.terminarTexto()
        let leido = try? leerLienzo(modelo.editor.plano())
        modelo.guardarAhora()
        modeloAnotar = nil
        v.tinta.modelo = nil
        v.tinta.leido = leido
        v.alCambiarAnotar()
    }

    // MARK: Marcos numerados

    func alternarMarcos3D() {
        if modeloAnotar != nil { terminarAnotar() }
        eligiendoMarcador = false
        objectWillChange.send()
        marcos3d.activo.toggle()
        vista?.alCambiarAnotar()
    }

    /// **Imprimir los marcos**: cada uno con su vista, fotografiado y
    /// recortado a su recuadro; una hoja por marco. Sin marcos, lo que se ve.
    func imprimirMarcos3D() {
        guard let v = vista, datos != nil, !preparando else { return }
        let lista = marcos3d.lista
        let antes = estado3d()
        var hojas: [UIImage] = []
        preparando = true
        func listo() {
            if let antes { aplicar(estado: antes) }
            preparando = false
            guard !hojas.isEmpty else { return }
            let impresora = UIPrintInteractionController.shared
            let info = UIPrintInfo.printInfo()
            info.jobName = titulo
            info.outputType = .photo
            if let h = hojas.first { info.orientation = h.size.width >= h.size.height ? .landscape : .portrait }
            impresora.printInfo = info
            impresora.printPageRenderer = nil
            impresora.printingItem = nil
            impresora.printingItems = hojas
            _ = impresora.present(from: CGRect(x: v.bounds.maxX - 60, y: 60, width: 1, height: 1), in: v,
                                  animated: true, completionHandler: nil)
        }
        guard !lista.isEmpty else {
            v.foto { img in
                if let img = img.map({ v.tinta.conTinta($0) }) { hojas.append(UIImage(cgImage: img)) }
                listo()
            }
            return
        }
        func siguiente(_ i: Int) {
            guard i < lista.count else { return listo() }
            let m = lista[i]
            aplicar(estado: m.estado)
            // Que lleguen los indices del filtro antes de la foto.
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) {
                v.foto { img in
                    if let img = img.map({ v.tinta.conTinta($0) }) {
                        let r = Marcos3D.rect(m.caja, en: CGSize(width: img.width, height: img.height)).integral
                        if let c = img.cropping(to: r) { hojas.append(UIImage(cgImage: c)) }
                    }
                    siguiente(i + 1)
                }
            }
        }
        siguiente(0)
    }

    // MARK: Exportar

    /// **Compartir lo que se ve** (la foto de la vista, como Windows, que
    /// pinta con la tarjeta), en pagina web, PDF o imagen, y el original.
    func compartir() {
        guard let v = vista, datos != nil else { return }
        let p = PreparadoCompartir(titulo: ExportarPlanoIPad.base(titulo))
        let origen = URL(fileURLWithPath: ruta)
        v.foto { img in
            // Con la tinta del marcador encima, si la vista es la de uno.
            if let img = img.map({ v.tinta.conTinta($0) }) {
                p.anadir(PiezasCompartir.foto(img, clave: "vista", nombre: "Lo que se ve"))
            }
            PrepararCompartir.anadirOriginales(p, [origen])
            HojaCompartir.abrir(p)
        }
    }
}

// MARK: - La vista de Metal

final class VistaModeloMetal: MTKView, UIGestureRecognizerDelegate {
    let visor: VisorModelo3D
    private let motor: MotorMetal
    private let muestras: Int
    private(set) var camara = Camara3d(objetivo: Punto3d(x: 0, y: 0, z: 0), rumbo: -0.8, altura: 0.5, dist: 10) {
        didSet { visor.alMoverLaCamara() }
    }
    var radio = 10.0
    /// La tinta del marcador que es la vista de ahora (y anotar encima).
    let tinta = CapaTintaMarcador3DIPad()
    /// Lo que se pidio fotografiar: se lee tras el siguiente pintado.
    private var pedidoDeFoto: ((CGImage?) -> Void)?
    private var encuadrado = false
    let encima = CapaEncimaModelo()
    /// El punto sobre el que se gira mientras se arrastra (Windows lo ensena).
    var pivoteVisible: Punto3d?

    private let arrastre = UIPanGestureRecognizer()
    private let pellizco = UIPinchGestureRecognizer()
    private let toque = UITapGestureRecognizer()
    private let dobleToque = UITapGestureRecognizer()
    /// Girando: el pivote; o moviendo un asa.
    private var giro: Punto3d?
    private var asa: (cara: Int, p: CGPoint, corte: [Double])?
    private var ultimoArrastre: CGPoint?
    private var dedosArrastre = 0
    private var fijoPellizco: Punto3d?

    init(visor: VisorModelo3D, motor: MotorMetal) {
        self.visor = visor
        self.motor = motor
        muestras = motor.muestras
        super.init(frame: CGRect(x: 0, y: 0, width: 800, height: 600), device: motor.dispositivo)
        colorPixelFormat = .bgra8Unorm
        depthStencilPixelFormat = .depth32Float
        clearDepth = 0 // la profundidad va al reves (`SombreadoresCAD.modelo`)
        sampleCount = muestras
        isPaused = true
        enableSetNeedsDisplay = true
        autoResizeDrawable = true
        isMultipleTouchEnabled = true
        // Para leer lo pintado (la foto de la vista).
        framebufferOnly = false
        encima.vista = self
        visor.paseo.vista = self
        encima.frame = bounds
        encima.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        addSubview(encima)
        tinta.frame = bounds
        tinta.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        addSubview(tinta)

        arrastre.addTarget(self, action: #selector(alArrastrar(_:)))
        arrastre.maximumNumberOfTouches = 2
        pellizco.addTarget(self, action: #selector(alPellizcar(_:)))
        toque.addTarget(self, action: #selector(alTocar(_:)))
        dobleToque.addTarget(self, action: #selector(alDobleToque(_:)))
        dobleToque.numberOfTapsRequired = 2
        toque.require(toFail: dobleToque)
        for g in [arrastre, pellizco, toque, dobleToque] as [UIGestureRecognizer] {
            g.delegate = self
            addGestureRecognizer(g)
        }
        // Con raton o trackpad, la rueda mueve.
        arrastre.allowedScrollTypesMask = .continuous
        visor.vista = self
    }

    @available(*, unavailable)
    required init(coder: NSCoder) { fatalError("init(coder:) no se usa") }

    func repintar() {
        setNeedsDisplay()
        encima.setNeedsDisplay()
        tinta.setNeedsDisplay()
    }

    /// Volver a una camara guardada (un marcador, un marco).
    func ponerCamara(_ c: Camara3d) {
        encuadrado = true
        camara = c
        repintar()
    }

    /// Anotando o poniendo marcos, los dedos no mueven el modelo (salir de
    /// la vista del marcador dejaria de verse lo anotado).
    func alCambiarAnotar() {
        let quieto = visor.modeloAnotar != nil || visor.marcos3d.activo
        for g in [arrastre, pellizco, toque, dobleToque] as [UIGestureRecognizer] { g.isEnabled = !quieto }
        repintar()
    }

    /// **La foto de lo que se ve** (pinta una vez y lee el dibujable).
    func foto(_ listo: @escaping @MainActor (CGImage?) -> Void) {
        pedidoDeFoto = { img in MainActor.assumeIsolated { listo(img) } }
        draw()
    }

    /// Copia lo pintado a la memoria y, al terminar la tarjeta, lo da como
    /// imagen (BGRA, el formato de la vista).
    private func leerFoto(_ t: MTLTexture, _ cb: MTLCommandBuffer, _ listo: @escaping (CGImage?) -> Void) {
        let w = t.width, h = t.height, fila = w * 4
        guard let bufer = motor.dispositivo.makeBuffer(length: fila * h, options: .storageModeShared),
              let blit = cb.makeBlitCommandEncoder() else { return listo(nil) }
        blit.copy(from: t, sourceSlice: 0, sourceLevel: 0, sourceOrigin: MTLOrigin(x: 0, y: 0, z: 0),
                  sourceSize: MTLSize(width: w, height: h, depth: 1), to: bufer, destinationOffset: 0,
                  destinationBytesPerRow: fila, destinationBytesPerImage: fila * h)
        blit.endEncoding()
        cb.addCompletedHandler { _ in
            let datos = Data(bytes: bufer.contents(), count: fila * h)
            let img = CGDataProvider(data: datos as CFData).flatMap { prov -> CGImage? in
                guard let espacio = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
                return CGImage(width: w, height: h, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: fila,
                               space: espacio,
                               bitmapInfo: CGBitmapInfo(rawValue: CGBitmapInfo.byteOrder32Little.rawValue
                                   | CGImageAlphaInfo.noneSkipFirst.rawValue),
                               provider: prov, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
            }
            DispatchQueue.main.async { listo(img) }
        }
    }

    /// Un cuadro por refresco, aunque lleguen dos gestos (como en el plano).
    private func repintarYa() {
        setNeedsDisplay()
        encima.setNeedsDisplay()
    }

    var escala: Double {
        bounds.width > 0 && drawableSize.width > 0 ? Double(drawableSize.width) / Double(bounds.width) : Double(contentScaleFactor)
    }

    var ancho: UInt32 { UInt32(max(drawableSize.width > 0 ? drawableSize.width : bounds.width * contentScaleFactor, 1)) }
    var alto: UInt32 { UInt32(max(drawableSize.height > 0 ? drawableSize.height : bounds.height * contentScaleFactor, 1)) }

    /// Claro u oscuro: el del croquis si lo dice; si no, el modo noche.
    var claro: Bool {
        if ModoNoche.compartido.activo { return false }
        return visor.datos?.croquis?.claro ?? visor.claro
    }

    func alLlegarElModelo() {
        guard let d = visor.datos else { return }
        let c = d.resumen.caja
        radio = max(Double(hypot(hypot(c.x1 - c.x0, c.y1 - c.y0), c.z1 - c.z0)) / 2, 1e-3)
        encuadrado = false
        encuadrar()
    }

    /// El ancho donde encajar el modelo: en el iPhone, sin lo que tapa el riel
    /// (a los dos lados, que el 3D gira por su centro).
    private var anchoLibre: UInt32 {
        guard bounds.width > 200, bounds.width < 500 else { return ancho }
        return UInt32(Double(ancho) * Double((bounds.width - 90) / bounds.width))
    }

    func encuadrar() {
        guard let d = visor.datos, bounds.width > 0 else { return }
        if let c = d.croquis, let caja = c.encuadre {
            camara = camaraEncuadrarDesde(caja: caja, ancho: anchoLibre, alto: alto, rumbo: c.rumbo, altura: c.altura)
        } else {
            camara = camaraEncuadrar(caja: d.resumen.cajaUtil, ancho: anchoLibre, alto: alto)
        }
        encuadrado = true
        repintar()
    }

    /// La planta (desde arriba), encuadrada.
    func planta() {
        guard let d = visor.datos else { return }
        let caja = visor.cajaDeCorte ?? d.croquis?.encuadre ?? d.resumen.cajaUtil
        camara = camaraEncuadrarDesde(caja: caja, ancho: anchoLibre, alto: alto, rumbo: -Double.pi / 2, altura: 1.5697)
        encuadrado = true
        repintar()
    }

    /// La vista guardada `i` del croquis, como la mira el movil.
    func irAVista(_ i: Int) {
        guard i >= 0, let d = visor.datos,
              let c = d.modelo.camaraDeVista(indice: UInt32(i), ancho: ancho, alto: alto, escala: escala) else { return }
        camara = c
        encuadrado = true
        repintar()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        if !encuadrado { encuadrar() }
        repintar()
    }

    // MARK: Pintar

    /// Lo que el sombreador 3D sabe de la vista (`Vista3d`, 176 bytes).
    static func vista(_ c: Camara3d, ancho: UInt32, alto: UInt32, radio: Double, corte: Caja3d?,
                      elegido: UInt32?, aislado: UInt32?, claro: Bool, radioPuntos: Float,
                      paseo: VistaPaseo? = nil) -> PalabrasUniforme {
        var u = PalabrasUniforme()
        if let p = paseo {
            // Paseando: la camara, la luz y el ojo del paseo.
            for x in p.matriz { u.f(x) }
            u.f4(Float(p.luz.x), Float(p.luz.y), Float(p.luz.z), 0)
            u.f4(Float(p.ojo.x), Float(p.ojo.y), Float(p.ojo.z), 1)
        } else {
            for x in camaraMatriz(camara: c, ancho: ancho, alto: alto, radio: radio) { u.f(x) }
            let l = luzDeCamara(c)
            u.f4(l.x, l.y, l.z, 0)
            let o = camaraOjo(camara: c)
            u.f4(Float(o.x), Float(o.y), Float(o.z), 1)
        }
        u.f4(corte == nil ? 0 : 1, 0, radioPuntos, 0)
        u.f4(corte?.x0 ?? 0, corte?.y0 ?? 0, corte?.z0 ?? 0, 0)
        u.f4(corte?.x1 ?? 0, corte?.y1 ?? 0, corte?.z1 ?? 0, 0)
        u.u(elegido.map { $0 + 1 } ?? 0)
        u.f(Float(claro ? 1 : 0))
        u.f(Float(ancho))
        u.f(Float(alto))
        u.u(aislado.map { $0 + 1 } ?? 0)
        u.f(cerca(paseo?.matriz ?? camaraMatriz(camara: c, ancho: ancho, alto: alto, radio: radio)))
        u.f(Float(0))
        u.f(Float(0))
        return u
    }

    /// El plano cercano de una matriz de Rust (`p * M`, por filas): de sus
    /// columnas de la z y la w, `z = q·w - q·cerca`.
    static func cerca(_ m: [Float]) -> Float {
        guard m.count == 16 else { return 0.05 }
        let q = hypot(hypot(Double(m[2]), Double(m[6])), Double(m[10]))
        guard q > 0 else { return 0.05 }
        let n = Double(m[15]) - Double(m[14]) / q
        // Nunca cero (con coordenadas enormes la resta se queda sin cifras).
        return Float(max(n, abs(Double(m[15])) * 1e-6, 1e-6))
    }

    private func tuberia(_ v: String, _ f: String, mezcla: Bool) throws -> MTLRenderPipelineState {
        try motor.tuberia(fuente: SombreadoresCAD.modelo, claveFuente: "modelo", vertice: v, fragmento: f,
                          color: colorPixelFormat, profundidad: depthStencilPixelFormat, muestras: muestras, mezcla: mezcla)
    }

    override func draw(_ rect: CGRect) {
        let claro = self.claro
        if let f = visor.datos?.croquis?.fondo, !ModoNoche.compartido.activo {
            clearColor = MTLClearColor(red: Double(f.r), green: Double(f.g), blue: Double(f.b), alpha: 1)
        } else {
            clearColor = TonoDelVisor.metal(claro ? TonoDelVisor.mesaClara : TonoDelVisor.oscuro)
        }
        guard let pasada = currentRenderPassDescriptor, let dibujable = currentDrawable,
              let cb = motor.cola.makeCommandBuffer() else { return }
        // El ojo de pez del paseo: se pinta recto en un lienzo y una pasada
        // lo curva en la pantalla (Windows `curvar`, Mac 506ccde).
        if let curva = visor.paseo.ultima?.curva, curva.count == 4,
           let lienzo = OjoDePez.compartido.lienzo(motor: motor, ancho: Int(ancho), alto: Int(alto),
                                                   muestras: muestras, color: colorPixelFormat,
                                                   profundidad: depthStencilPixelFormat, fondo: clearColor),
           let enc0 = cb.makeRenderCommandEncoder(descriptor: lienzo.pasada) {
            if let d = visor.datos, let vb = d.vertices {
                do { try pintar(d, vb, enc0, claro: claro) } catch { NSLog("PixPin 3D: \(error)") }
            }
            enc0.endEncoding()
            guard let enc = cb.makeRenderCommandEncoder(descriptor: pasada) else { return }
            do {
                try OjoDePez.compartido.curvar(enc, motor: motor, lienzo: lienzo.textura, curva: curva,
                                               color: colorPixelFormat, profundidad: depthStencilPixelFormat,
                                               muestras: muestras)
            } catch {
                NSLog("PixPin 3D: ojo de pez: \(error)")
            }
            enc.endEncoding()
        } else {
            guard let enc = cb.makeRenderCommandEncoder(descriptor: pasada) else { return }
            if let d = visor.datos, let vb = d.vertices {
                do {
                    try pintar(d, vb, enc, claro: claro)
                } catch {
                    NSLog("PixPin 3D: \(error)")
                }
            }
            enc.endEncoding()
        }
        if let pedido = pedidoDeFoto {
            pedidoDeFoto = nil
            leerFoto(dibujable.texture, cb, pedido)
        }
        cb.present(dibujable)
        cb.commit()
    }

    private func pintar(_ d: ModeloEnTarjeta, _ vb: MTLBuffer, _ enc: MTLRenderCommandEncoder, claro: Bool) throws {
        let corte = visor.cajaDeCorte
        let u = VistaModeloMetal.vista(camara, ancho: ancho, alto: alto, radio: radio, corte: corte,
                                       elegido: visor.elegido?.id, aislado: visor.filtro.aislado, claro: claro,
                                       radioPuntos: Float(4.5 * escala), paseo: visor.paseo.ultima)
        let largo = u.bytes
        u.palabras.withUnsafeBytes { b in
            if let base = b.baseAddress {
                enc.setVertexBytes(base, length: largo, index: 1)
                enc.setFragmentBytes(base, length: largo, index: 0)
            }
        }
        enc.setCullMode(.none)
        enc.setVertexBuffer(vb, offset: 0, index: 0)
        let escribe = motor.profundidad(escribe: true), lee = motor.profundidad(escribe: false)
        func dibujar(_ c: ModeloEnTarjeta.Clase, _ tipo: MTLPrimitiveType) {
            guard let par = d.bufer(c) else { return }
            let (ib, n) = par
            enc.drawIndexedPrimitives(type: tipo, indexCount: n, indexType: .uint32, indexBuffer: ib, indexBufferOffset: 0)
        }
        // 1. Lo opaco, un poco hacia atras para que las aristas queden encima.
        enc.setRenderPipelineState(try tuberia("vs_3d", "ps_3d", mezcla: false))
        enc.setDepthStencilState(escribe)
        enc.setDepthBias(0, slopeScale: -1, clamp: 0)
        dibujar(.opacos, .triangle)
        // 2. Las aristas, encima.
        enc.setDepthBias(0, slopeScale: 0, clamp: 0)
        if visor.aristas {
            enc.setRenderPipelineState(try tuberia("vs_raya3d", "ps_arista", mezcla: true))
            enc.setDepthStencilState(lee)
            dibujar(.aristas, .line)
        }
        // 2a. Las tapas de la caja de seccion.
        if corte != nil {
            enc.setRenderPipelineState(try tuberia("vs_3d", "ps_tapa", mezcla: false))
            enc.setDepthStencilState(escribe)
            enc.setDepthBias(0, slopeScale: -1, clamp: 0)
            dibujar(.opacos, .triangle)
            enc.setDepthBias(0, slopeScale: 0, clamp: 0)
        }
        // 2b. Las rayas sueltas (curvas de nivel, ejes) y los puntos.
        enc.setRenderPipelineState(try tuberia("vs_raya3d", "ps_linea", mezcla: true))
        enc.setDepthStencilState(escribe)
        dibujar(.lineas, .line)
        enc.setRenderPipelineState(try tuberia("vs_punto", "ps_punto", mezcla: false))
        dibujar(.puntos, .triangle)
        // 3. Los vidrios, al final y sin tapar.
        enc.setRenderPipelineState(try tuberia("vs_3d", "ps_vidrio", mezcla: true))
        enc.setDepthStencilState(lee)
        dibujar(.transparentes, .triangle)
    }

    // MARK: Gestos

    /// El pixel (desde arriba a la izquierda, como `camara_rayo`).
    private func pixel(_ p: CGPoint) -> (Double, Double) {
        (Double(p.x) * escala, Double(p.y) * escala)
    }

    /// Lo que hay bajo un punto de la vista.
    private func elegir(_ p: CGPoint) -> Eleccion3d? {
        guard let d = visor.datos else { return nil }
        let (x, y) = pixel(p)
        let r = camaraRayo(camara: camara, x: x, y: y, ancho: ancho, alto: alto)
        return d.modelo.elegir(origen: camaraOjo(camara: camara), direccion: r, filtro: visor.filtro, corte: visor.cajaDeCorte)
    }

    /// El punto bajo el dedo o, sin nada, el del rayo a la distancia del objetivo.
    private func puntoBajo(_ p: CGPoint) -> Punto3d {
        if let e = elegir(p) { return e.punto }
        let (x, y) = pixel(p)
        let r = camaraRayo(camara: camara, x: x, y: y, ancho: ancho, alto: alto)
        let o = camaraOjo(camara: camara)
        return Punto3d(x: o.x + r.x * camara.dist, y: o.y + r.y * camara.dist, z: o.z + r.z * camara.dist)
    }

    func gestureRecognizer(_ g: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith otro: UIGestureRecognizer) -> Bool {
        (g === pellizco && otro === arrastre) || (g === arrastre && otro === pellizco)
    }

    /// Un dedo gira alrededor de lo tocado (o mueve un asa de la caja); dos
    /// dedos (o la rueda del trackpad) mueven. Un solo gesto para los dos:
    /// al poner o quitar un dedo cambia lo que hace, sin saltos.
    @objc private func alArrastrar(_ g: UIPanGestureRecognizer) {
        visor.quietud.mueve(g)
        // Paseando, arrastrar es mirar.
        if visor.paseo.activo {
            switch g.state {
            case .began: visor.paseo.bajar(g.location(in: self))
            case .changed: visor.paseo.arrastrar(g.location(in: self))
            default: visor.paseo.subir()
            }
            return
        }
        let t = g.translation(in: self)
        let dedos = g.numberOfTouches
        switch g.state {
        case .began:
            let inicio = CGPoint(x: g.location(in: self).x - t.x, y: g.location(in: self).y - t.y)
            if dedos == 1, let cara = asaBajo(inicio) {
                asa = (cara, inicio, visor.corte)
            }
            empezar(dedos: dedos, en: g.location(in: self), t)
        case .changed:
            if let a = asa {
                moverAsa(a, hasta: CGPoint(x: a.p.x + t.x, y: a.p.y + t.y))
                return
            }
            if dedos != dedosArrastre {
                empezar(dedos: dedos, en: g.location(in: self), t)
                return
            }
            let a = ultimoArrastre ?? t
            let dx = Double(t.x - a.x) * escala, dy = Double(t.y - a.y) * escala
            ultimoArrastre = t
            if dedos == 1, let pivote = giro {
                // Media vuelta por el lado corto de la vista, sea del tamano que sea.
                let k = Double.pi / Double(max(min(ancho, alto), 1))
                camara = camaraGirar(camara: camara, dRumbo: -dx * k, dAltura: dy * k, pivote: pivote)
                pivoteVisible = pivote
            } else {
                camara = camaraMover(camara: camara, dx: dx, dy: dy, alto: alto)
                pivoteVisible = nil
            }
            encuadrado = true
            repintarYa()
        default:
            giro = nil
            asa = nil
            ultimoArrastre = nil
            pivoteVisible = nil
            encima.setNeedsDisplay()
        }
    }

    private func empezar(dedos: Int, en p: CGPoint, _ t: CGPoint) {
        dedosArrastre = dedos
        ultimoArrastre = t
        giro = dedos == 1 ? puntoBajo(p) : nil
    }

    /// Pellizcar: acercar hacia lo que hay entre los dedos.
    @objc private func alPellizcar(_ g: UIPinchGestureRecognizer) {
        if visor.paseo.activo { return }
        visor.quietud.mueve(g)
        switch g.state {
        case .began:
            fijoPellizco = puntoBajo(g.location(in: self))
            fallthrough
        case .changed:
            guard g.scale > 0, let fijo = fijoPellizco else { return }
            let escala = Double(g.scale)
            g.scale = 1
            // Al levantar un dedo, lo que quede no es zoom.
            guard g.numberOfTouches >= 2 else { return }
            camara = camaraZoom(camara: camara, factor: 1 / escala, fijo: fijo)
            encuadrado = true
            repintarYa()
        default:
            fijoPellizco = nil
        }
    }

    @objc private func alTocar(_ g: UITapGestureRecognizer) {
        if visor.paseo.activo { return }
        let e = elegir(g.location(in: self))
        if visor.midiendo {
            // Midiendo, el toque pone un punto (sobre el modelo).
            if let e { visor.anadirPuntoMedida(e.punto) }
            return
        }
        // En el iPhone, un toque en el vacio trae o esconde las barras.
        if e == nil && visor.elegido == nil { visor.barrasALaVista.toggle() } else { visor.barrasALaVista = true }
        visor.elegir(e)
    }

    @objc private func alDobleToque(_ g: UITapGestureRecognizer) {
        if visor.paseo.activo { return }
        encuadrar()
    }

    // MARK: El teclado del paseo (W A S D, flechas, Espacio, Mayus, Tab)

    override var canBecomeFirstResponder: Bool { true }

    override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        var usadas = false
        for p in presses {
            if let k = p.key, !k.modifierFlags.contains(.command), visor.paseo.teclaAbajo(k) { usadas = true }
        }
        if !usadas { super.pressesBegan(presses, with: event) }
    }

    override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        var usadas = false
        for p in presses {
            if let k = p.key, visor.paseo.teclaArriba(k) { usadas = true }
        }
        if !usadas { super.pressesEnded(presses, with: event) }
    }

    // MARK: La caja de seccion en la pantalla

    /// Un punto del modelo en la vista (puntos, y hacia abajo); `nil` si
    /// queda detras del ojo.
    func aPantalla(_ p: Punto3d) -> CGPoint? {
        let m = camaraMatriz(camara: camara, ancho: ancho, alto: alto, radio: radio)
        guard m.count == 16 else { return nil }
        let v = [p.x, p.y, p.z, 1.0]
        var c = [0.0, 0.0, 0.0, 0.0]
        for i in 0 ..< 4 { for j in 0 ..< 4 { c[i] += Double(m[j * 4 + i]) * v[j] } }
        guard c[3] > 1e-9 else { return nil }
        return CGPoint(x: (c[0] / c[3] + 1) / 2 * bounds.width, y: (1 - (c[1] / c[3] + 1) / 2) * bounds.height)
    }

    /// Las seis caras de la caja de seccion: su centro, su eje y si es la
    /// de abajo de ese eje.
    func carasDelCorte() -> [(centro: Punto3d, eje: Int, minimo: Bool)] {
        guard let k = visor.cajaDeCorte else { return [] }
        let cx = Double(k.x0 + k.x1) / 2, cy = Double(k.y0 + k.y1) / 2, cz = Double(k.z0 + k.z1) / 2
        return [
            (Punto3d(x: Double(k.x0), y: cy, z: cz), 0, true), (Punto3d(x: cx, y: Double(k.y0), z: cz), 1, true),
            (Punto3d(x: cx, y: cy, z: Double(k.z0)), 2, true), (Punto3d(x: Double(k.x1), y: cy, z: cz), 0, false),
            (Punto3d(x: cx, y: Double(k.y1), z: cz), 1, false), (Punto3d(x: cx, y: cy, z: Double(k.z1)), 2, false),
        ]
    }

    /// Lo que mide la caja del modelo en el eje `e`.
    private func largo(_ e: Int) -> Double {
        guard let c = visor.datos?.resumen.caja else { return 1 }
        return max([Double(c.x1 - c.x0), Double(c.y1 - c.y0), Double(c.z1 - c.z0)][e], 1e-6)
    }

    /// La flecha de una cara en la pantalla: hacia donde crece su eje
    /// (puntos por unidad del modelo).
    func flecha(_ cara: (centro: Punto3d, eje: Int, minimo: Bool)) -> CGVector? {
        let l = largo(cara.eje) * 0.1
        var q = cara.centro
        switch cara.eje { case 0: q.x += l; case 1: q.y += l; default: q.z += l }
        guard let a = aPantalla(cara.centro), let b = aPantalla(q) else { return nil }
        return CGVector(dx: (b.x - a.x) / l, dy: (b.y - a.y) / l)
    }

    /// El asa bajo `p` (su numero de cara), si la caja esta puesta (a un
    /// dedo de distancia).
    func asaBajo(_ p: CGPoint) -> Int? {
        guard visor.conCorte, !visor.cajaOculta else { return nil }
        var mejor: (Int, CGFloat)?
        for (i, c) in carasDelCorte().enumerated() {
            guard let q = aPantalla(c.centro) else { continue }
            let d = hypot(q.x - p.x, q.y - p.y)
            if d < 24, d < (mejor?.1 ?? .infinity) { mejor = (i, d) }
        }
        return mejor?.0
    }

    /// Arrastrando un asa: su cara sigue al dedo a lo largo de su eje.
    private func moverAsa(_ a: (cara: Int, p: CGPoint, corte: [Double]), hasta p: CGPoint) {
        let caras = carasDelCorte()
        guard a.cara < caras.count, let f = flecha(caras[a.cara]) else { return }
        let n2 = f.dx * f.dx + f.dy * f.dy
        guard n2 > 1e-12 else { return }
        let unidades = (Double(p.x - a.p.x) * f.dx + Double(p.y - a.p.y) * f.dy) / n2
        let e = caras[a.cara].eje
        let delta = unidades / largo(e)
        var c = a.corte
        let (lo, hi) = (min(c[e], c[e + 3]), max(c[e], c[e + 3]))
        if caras[a.cara].minimo {
            c[e] = min(max(lo + delta, 0), hi - 0.01); c[e + 3] = hi
        } else {
            c[e + 3] = max(min(hi + delta, 1), lo + 0.01); c[e] = lo
        }
        visor.corte = c
    }
}

/// Pinta el punto de giro y la caja de seccion con sus asas. No recibe los
/// toques: los atiende la vista de Metal.
final class CapaEncimaModelo: UIView {
    weak var vista: VistaModeloMetal?

    static let azul = UIColor(red: 0, green: 0x78 / 255.0, blue: 0xD4 / 255.0, alpha: 1)

    override init(frame: CGRect) {
        super.init(frame: frame)
        isOpaque = false
        backgroundColor = .clear
        isUserInteractionEnabled = false
        contentMode = .redraw
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) no se usa") }

    override func draw(_ rect: CGRect) {
        guard let v = vista, let ctx = UIGraphicsGetCurrentContext() else { return }
        if v.visor.conCorte, !v.visor.cajaOculta, let k = v.visor.cajaDeCorte { caja(v, k, ctx) }
        if v.visor.midiendo { medida(v, ctx) }
        if let p = v.pivoteVisible, let q = v.aPantalla(p) {
            ctx.setFillColor(UIColor.white.cgColor)
            ctx.fillEllipse(in: CGRect(x: q.x - 6, y: q.y - 6, width: 12, height: 12))
            ctx.setFillColor(UIColor.systemOrange.cgColor)
            ctx.fillEllipse(in: CGRect(x: q.x - 4, y: q.y - 4, width: 8, height: 8))
        }
    }

    /// Los puntos de la medida y la raya entre ellos.
    private func medida(_ v: VistaModeloMetal, _ ctx: CGContext) {
        let puntos = v.visor.puntosMedida.compactMap { v.aPantalla($0) }
        if puntos.count == 2 {
            ctx.setStrokeColor(UIColor.systemOrange.cgColor)
            ctx.setLineWidth(2)
            ctx.move(to: puntos[0])
            ctx.addLine(to: puntos[1])
            ctx.strokePath()
        }
        for q in puntos {
            ctx.setFillColor(UIColor.white.cgColor)
            ctx.fillEllipse(in: CGRect(x: q.x - 6, y: q.y - 6, width: 12, height: 12))
            ctx.setFillColor(UIColor.systemOrange.cgColor)
            ctx.fillEllipse(in: CGRect(x: q.x - 4, y: q.y - 4, width: 8, height: 8))
        }
    }

    private func caja(_ v: VistaModeloMetal, _ k: Caja3d, _ ctx: CGContext) {
        let xs = [Double(k.x0), Double(k.x1)], ys = [Double(k.y0), Double(k.y1)], zs = [Double(k.z0), Double(k.z1)]
        func p(_ i: Int, _ j: Int, _ l: Int) -> CGPoint? { v.aPantalla(Punto3d(x: xs[i], y: ys[j], z: zs[l])) }
        var aristas: [(CGPoint?, CGPoint?)] = []
        for a in 0 ..< 2 {
            for b in 0 ..< 2 {
                aristas.append((p(0, a, b), p(1, a, b)))
                aristas.append((p(a, 0, b), p(a, 1, b)))
                aristas.append((p(a, b, 0), p(a, b, 1)))
            }
        }
        ctx.setStrokeColor(CapaEncimaModelo.azul.withAlphaComponent(0.85).cgColor)
        ctx.setLineWidth(1.2)
        for case let (a?, b?) in aristas {
            ctx.move(to: a)
            ctx.addLine(to: b)
        }
        ctx.strokePath()
        // Un asa por cara: el punto y sus dos flechas a lo largo del eje.
        for c in v.carasDelCorte() {
            guard let q = v.aPantalla(c.centro), let f = v.flecha(c) else { continue }
            let n = max(hypot(f.dx, f.dy), 1e-9)
            let d = CGVector(dx: f.dx / n, dy: f.dy / n)
            ctx.setStrokeColor(CapaEncimaModelo.azul.cgColor)
            ctx.setLineWidth(1.8)
            for s in [-1.0, 1.0] {
                let punta = CGPoint(x: q.x + d.dx * 22 * s, y: q.y + d.dy * 22 * s)
                ctx.move(to: CGPoint(x: q.x + d.dx * 10 * s, y: q.y + d.dy * 10 * s))
                ctx.addLine(to: punta)
                let ax = -d.dy, ay = d.dx
                ctx.move(to: punta)
                ctx.addLine(to: CGPoint(x: punta.x - d.dx * 6 * s + ax * 5, y: punta.y - d.dy * 6 * s + ay * 5))
                ctx.move(to: punta)
                ctx.addLine(to: CGPoint(x: punta.x - d.dx * 6 * s - ax * 5, y: punta.y - d.dy * 6 * s - ay * 5))
            }
            ctx.strokePath()
            ctx.setFillColor(UIColor.white.cgColor)
            ctx.fillEllipse(in: CGRect(x: q.x - 8, y: q.y - 8, width: 16, height: 16))
            ctx.setFillColor(CapaEncimaModelo.azul.cgColor)
            ctx.fillEllipse(in: CGRect(x: q.x - 6, y: q.y - 6, width: 12, height: 12))
        }
    }
}

// MARK: - SwiftUI

struct LienzoMetalModelo: UIViewRepresentable {
    let visor: VisorModelo3D
    let motor: MotorMetal
    /// Solo para que SwiftUI repinte al cambiar el modo noche.
    let oscuro: Bool

    func makeUIView(context _: Context) -> VistaModeloMetal { VistaModeloMetal(visor: visor, motor: motor) }
    func updateUIView(_ v: VistaModeloMetal, context _: Context) { v.repintar() }
}

/// **El visor de un modelo 3D** (IFC, Revit, LandXML, puntos...) a pantalla
/// completa: la barra comun arriba, el modelo en Metal y el panel flotante
/// (lo elegido, la caja de seccion, niveles y categorias).
public struct Visor3DIPad: View {
    let url: URL
    let titulo: String
    let nucleo: Nucleo
    @StateObject private var visor: VisorModelo3D
    @ObservedObject private var noche = ModoNoche.compartido
    @Environment(\.horizontalSizeClass) private var clase

    public init(url: URL, titulo: String, nucleo: Nucleo) {
        self.url = url
        self.titulo = titulo
        self.nucleo = nucleo
        _visor = StateObject(wrappedValue: VisorModelo3D(ruta: url.path, titulo: titulo, nucleo: nucleo))
    }

    public var body: some View {
        ZStack(alignment: .top) {
            Color(uiColor: noche.activo ? TonoDelVisor.oscuro : TonoDelVisor.mesaClara).ignoresSafeArea()
            contenido.ignoresSafeArea()
            if visor.datos != nil {
                CapaMarcos3DIPad(visor: visor, marcos: visor.marcos3d)
                    .ignoresSafeArea()
            }
            if let m = visor.modeloAnotar {
                BarrasLienzoEncima(modelo: m, arriba: AltoBarraVisor.bajo(clase)) { visor.vista?.tinta.setNeedsDisplay() }
                    .seVaAlMoverse(visor.moviendo)
                ImagenAlAnotar(modelo: m) { visor.vista?.tinta.meterImagen($0) }
            }
            BarraVisorIPad(tipo: "Modelo 3D", icono: "cube", titulo: titulo, formato: url.lastPathComponent,
                           masOpciones: masDeLaBarra) { botones }
                .seVaAlMoverse(!barrasVisibles)
            MandosDelPaseoSiActivo(paseo: visor.paseo)
            if visor.datos != nil, !visor.paseando {
                riel
                if visor.modeloAnotar == nil {
                    abajoDelVisor.modifier(SeQuedaMidiendo(quietud: visor.quietud, midiendo: visor.midiendo))
                }
            }
            if visor.verPanel && visor.datos != nil && clase != .compact && !visor.paseando {
                PanelFlotantePlano(alto: 520) { panel }
                    .seVaAlMoverse(visor.moviendo)
            }
            if visor.preparando {
                ProgressView("Preparando…")
                    .padding(16)
                    .cristal(RoundedRectangle(cornerRadius: 12))
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .overlay { botonDeLimpio }
        .pantallaCompleta(!barrasVisibles)
        .onAppear {
            visor.panelAlElegir = clase != .compact
            visor.cargar()
        }
        .onChange(of: clase) { _, c in visor.panelAlElegir = c != .compact }
        // En el iPhone el panel (lo elegido, la caja, niveles y categorias) va en su hoja.
        .sheet(isPresented: panelEnHoja) { hojaPanel }
        .onDisappear { if visor.modeloAnotar != nil { visor.terminarAnotar() } }
        .onChange(of: noche.tono) { _, _ in visor.vista?.repintar() }
        .onChange(of: visor.datos == nil) { _, vacio in
            // Las capturas (`-PixPinModo paseo`).
            if !vacio, UserDefaults.standard.string(forKey: "PixPinModo") == "paseo" { visor.paseo.entrar() }
        }
    }

    @ViewBuilder private var botonDeLimpio: some View {
        if visor.datos != nil {
            BotonDeLimpio(quietud: visor.quietud, puede: visor.modeloAnotar == nil && !visor.paseando
                && !visor.marcos3d.activo && !visor.eligiendoMarcador, opciones: rapidas)
        }
    }

    /// Lo del boton de pantalla completa, al tirar de el.
    private var rapidas: [OpcionRapida] {
        [
            OpcionRapida(icono: "ruler", nombre: "Medir", puesta: visor.midiendo) { visor.midiendo.toggle() },
            OpcionRapida(icono: "square.split.bottomrightquarter", nombre: "Corte", puesta: visor.conCorte) { visor.tijeras() },
            OpcionRapida(icono: "viewfinder", nombre: "Entero") { visor.encuadrar() },
            OpcionRapida(icono: "map", nombre: "Planta") { visor.planta() },
            .noche,
        ]
    }

    @ViewBuilder private var botones: some View {
        Group {
            if clase == .compact {
                botonesCompactos
            } else {
                // El modo paseo (V, Windows/Android, Mac e31bbbe).
                BotonPaseo3D(paseo: visor.paseo)
                // Lo de al lado de un Revit (datos, vistas, laminas, tablas).
                if !revit.isEmpty { MenuRevit(visor: visor, entradas: revit) }
                botonesDeVista
            }
            botonExportar
        }
        .disabled(visor.datos == nil)
        .task(id: visor.datos == nil) { await cargarRevit() }
    }

    /// Lo de al lado de un Revit (Windows e4fece4c, Mac ffae35e), si lo trae.
    @State private var revit: [EntradaRevit] = []

    private func cargarRevit() async {
        guard visor.datos != nil, let nucleo = visor.nucleo else { return }
        let ruta = visor.ruta
        revit = await Task.detached(priority: .utility) {
            nucleo.menuRevit(ruta: ruta, textos: Lengua.catalogo)
        }.value
    }

    /// Exportar, siempre el ultimo (como en todos los visores).
    private var botonExportar: some View {
        Button { visor.compartir() } label: { IconoDeBarra("square.and.arrow.up") }
            .accessibilityLabel("Compartir")
    }

    /// Un USDZ, tambien como lo ensena iOS: con sus texturas y en realidad
    /// aumentada.
    @ViewBuilder private var botonDeIOS: some View {
        if url.pathExtension.lowercased() == "usdz" {
            Button { Navegacion.compartida.abrir(.vistaRapida(url: url)) } label: {
                Label("Con sus texturas y en AR", systemImage: "arkit")
            }
        }
    }

    /// **En el iPhone, tres** (caben en la fila con el nombre): medir, la
    /// caja de seccion y exportar. Lo demas, en «⋯»; marcador, anotar y
    /// marcos, en el riel.
    @ViewBuilder private var botonesCompactos: some View {
        Button { visor.midiendo.toggle() } label: { IconoDeBarra("ruler", puesto: visor.midiendo) }
            .accessibilityLabel(visor.midiendo ? "Dejar de medir" : "Medir")
        // Las tijeras: sin corte → con caja → solo el corte; mantener quita
        // el corte.
        Button { visor.tijeras() } label: {
            IconoDeBarra(visor.cajaOculta ? "scissors" : "square.split.bottomrightquarter", puesto: visor.conCorte)
        }
            .accessibilityLabel("Caja de sección")
            .contextMenu {
                if visor.conCorte {
                    Button(role: .destructive) { visor.conCorte = false } label: { Label("Quitar corte", systemImage: "xmark.square") }
                }
            }
    }

    /// Lo de vez en cuando en el iPhone, en el unico «⋯» de la barra.
    @ViewBuilder private var masCompacto: some View {
        Group {
            Section {
                if !visor.niveles.isEmpty || !visor.categorias.isEmpty {
                    Button { visor.verPanel = true } label: { Label("Niveles y categorías", systemImage: "square.3.layers.3d") }
                }
                Button { visor.encuadrar() } label: { Label("Ver el modelo entero", systemImage: "viewfinder") }
                Button { visor.planta() } label: { Label("Vista en planta", systemImage: "map") }
                Toggle(isOn: $visor.aristas) { Label("Aristas", systemImage: "cube.transparent") }
                BotonPaseo3D(paseo: visor.paseo, enMenu: true)
                if !revit.isEmpty { MenuRevit(visor: visor, entradas: revit, enMenu: true) }
                if visor.elegido != nil || visor.filtro.aislado != nil {
                    Button { visor.aislar() } label: {
                        Label(visor.filtro.aislado == nil ? "Aislar lo elegido" : "Ver todo", systemImage: "scope")
                    }
                }
                if !visor.vistas.isEmpty {
                    Menu {
                        ForEach(Array(visor.vistas.prefix(9).enumerated()), id: \.offset) { i, n in
                            Button("\(i + 1)  \(n)") { visor.irAVista(i) }
                        }
                    } label: { Label("Vistas guardadas", systemImage: "camera.viewfinder") }
                }
            }
            Section {
                botonDeIOS
                Button { visor.imprimirMarcos3D() } label: {
                    Label(visor.marcos3d.lista.isEmpty ? "Imprimir lo que se ve…" : "Imprimir los marcos…", systemImage: "printer")
                }
            }
        }
        .disabled(visor.datos == nil)
    }

    /// Si se ven las barras: con el modelo quieto (un toque en el vacio las
    /// quita y las trae); al girarlo, a pantalla completa.
    private var barrasVisibles: Bool {
        !visor.paseando && !visor.moviendo && BarrasALaVista.visibles(
            aLaVista: visor.barrasALaVista,
            enModo: visor.midiendo || visor.modeloAnotar != nil || visor.marcos3d.activo || visor.eligiendoMarcador || visor.elegido != nil,
            cargando: visor.datos == nil || visor.error != nil)
    }

    private var panelEnHoja: Binding<Bool> {
        Binding(get: { clase == .compact && visor.verPanel }, set: { visor.verPanel = $0 })
    }

    private var hojaPanel: some View {
        NavigationStack {
            panel
                .navigationTitle("Niveles y categorías")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .topBarLeading) {
                        Button("Mostrar todo") { visor.verTodo() }.disabled(!visor.hayEscondido)
                    }
                    ToolbarItem(placement: .confirmationAction) { Button("Listo") { visor.verPanel = false } }
                }
        }
        .presentationDetents([.medium, .large])
    }

    /// **El riel de la derecha** (Android: `RielDelVisor`): los tres de
    /// siempre.
    private var riel: some View {
        RielCompacto(visible: barrasVisibles) {
            TresDelRiel(
                marcando: visor.eligiendoMarcador, anotando: visor.modeloAnotar != nil, enmarcando: visor.marcos3d.activo,
                marcar: { visor.eligiendoMarcador.toggle() },
                anotar: { visor.alternarAnotar() },
                enmarcar: { visor.alternarMarcos3D() },
                menuMarcador: {},
                // Mantener: imprimir.
                menuMarco: {
                    Button { visor.imprimirMarcos3D() } label: {
                        Label(visor.marcos3d.lista.isEmpty ? "Imprimir lo que se ve" : "Imprimir los marcos",
                              systemImage: "printer")
                    }
                    if !visor.marcos3d.lista.isEmpty {
                        Button(role: .destructive) { visor.marcos3d.borrar() } label: {
                            Label("Borrar los marcos", systemImage: "trash")
                        }
                    }
                })
        }
        .background { atajosDelRiel }
    }

    /// La tecla del marcador (⌘M).
    private var atajosDelRiel: some View {
        Button("") { visor.eligiendoMarcador.toggle() }
            .keyboardShortcut("m", modifiers: .command)
            .opacity(0)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }

    /// Abajo: los marcadores, los marcos, la medida, lo elegido (con aislar
    /// y su ficha) y lo oculto. En el iPad lo elegido va en su panel.
    @ViewBuilder private var abajoDelVisor: some View {
        if visor.eligiendoMarcador {
            MarcadoresDelVisor(marcadores: visor.marcadores, del3d: true, ir: { visor.irAMarcador($0) },
                               quitar: { visor.quitarMarcador(en: $0) }, poner: { visor.ponerMarcador($0) })
        } else if visor.marcos3d.activo {
            MarcosDelModelo(marcos: visor.marcos3d, ir: { visor.aplicar(estado: $0) }, imprimir: { visor.imprimirMarcos3D() })
        } else if visor.midiendo {
            PastillaAbajoCompacta(pista: visor.textoMedida) {
                if visor.enMetros { MenuDeUnidad() }
                BotonPastillaCompacta(simbolo: "arrow.counterclockwise", ayuda: "Otra medida",
                                      activo: !visor.puntosMedida.isEmpty) { visor.midiendo = true }
            }
        } else if clase == .compact, let e = visor.elegido {
            PastillaAbajoCompacta(pista: e.nombre.isEmpty ? e.categoria : "\(e.categoria) · \(e.nombre)") {
                BotonPastillaCompacta(simbolo: "info.circle", ayuda: "Sus datos") { visor.verPanel = true }
                BotonPastillaCompacta(simbolo: visor.filtro.aislado == nil ? "scope" : "eye",
                                      ayuda: visor.filtro.aislado == nil ? "Aislar" : "Ver todo") { visor.aislar() }
                BotonPastillaCompacta(simbolo: "xmark", ayuda: "Soltar") { visor.elegir(nil) }
            }
        } else if clase == .compact, visor.hayEscondido && !visor.verPanel {
            PastillaAbajoCompacta(pista: "Hay partes ocultas") {
                Button("Mostrar todo") { visor.verTodo() }
                    .font(.footnote.weight(.semibold))
                    .padding(.horizontal, 10)
            }
        }
    }

    /// Lo del visor en el «⋯» de la barra (uno solo).
    private var masDeLaBarra: AnyView {
        clase == .compact ? AnyView(masCompacto) : AnyView(Group { opcionesMas }.disabled(visor.datos == nil))
    }

    /// Exportar e imprimir, en el iPad.
    @ViewBuilder private var opcionesMas: some View {
            Button { visor.imprimirMarcos3D() } label: {
                Label(visor.marcos3d.lista.isEmpty ? "Imprimir lo que se ve…" : "Imprimir los marcos…", systemImage: "printer")
            }
            .keyboardShortcut("p", modifiers: .command)
            botonDeIOS
            if !visor.marcos3d.lista.isEmpty {
                Divider()
                Button(role: .destructive) { visor.marcos3d.borrar() } label: {
                    Label("Borrar los marcos", systemImage: "rectangle.dashed")
                }
            }
    }

    /// Ver entero, planta, aristas, caja, aislar, vistas y el panel.
    @ViewBuilder private var botonesDeVista: some View {
        Group {
            Button { visor.encuadrar() } label: { Image(systemName: "viewfinder") }
                .keyboardShortcut("f", modifiers: [])
                .help("Ver el modelo entero")
            Button { visor.planta() } label: { Image(systemName: "square.grid.3x3.topleft.filled") }
                .keyboardShortcut("p", modifiers: [])
                .help("Planta: desde arriba")
            Button { visor.aristas.toggle() } label: { Image(systemName: "cube.transparent") }
                .foregroundStyle(visor.aristas ? Paleta.v2.acento : Color.primary)
                .keyboardShortcut("e", modifiers: [])
                .help("Aristas")
            Button { visor.tijeras() } label: {
                Image(systemName: visor.cajaOculta ? "scissors" : "square.split.bottomrightquarter")
            }
                .foregroundStyle(visor.conCorte ? Paleta.v2.acento : Color.primary)
                .keyboardShortcut("c", modifiers: [])
                .help("Caja de sección · Quitar corte")
            if visor.conCorte {
                Button { visor.conCorte = false } label: { Image(systemName: "xmark.square") }
                    .keyboardShortcut("c", modifiers: [.shift])
                    .help("Quitar corte")
            }
            if visor.elegido != nil || visor.filtro.aislado != nil {
                Button { visor.aislar() } label: { Image(systemName: "scope") }
                    .foregroundStyle(visor.filtro.aislado != nil ? Paleta.v2.acento : Color.primary)
                    .keyboardShortcut("i", modifiers: [])
                    .help(visor.filtro.aislado == nil ? "Aislar lo elegido" : "Ver todo")
            }
            if !visor.vistas.isEmpty {
                Menu {
                    ForEach(Array(visor.vistas.prefix(9).enumerated()), id: \.offset) { i, n in
                        Button("\(i + 1)  \(n)") { visor.irAVista(i) }
                    }
                } label: { Image(systemName: "camera.viewfinder") }
                    .help("Las vistas guardadas en el móvil")
            }
            Button { visor.verPanel.toggle() } label: { Image(systemName: "sidebar.right") }
                .foregroundStyle(visor.verPanel ? Paleta.v2.acento : Color.primary)
                .keyboardShortcut("l", modifiers: [])
                .help("Niveles y categorías")
        }
        .disabled(visor.datos == nil)
    }

    @ViewBuilder private var contenido: some View {
        if let error = visor.error {
            ContentUnavailableView("No se puede ver el modelo", systemImage: "exclamationmark.triangle",
                                   description: Text(error))
        } else if let motor = MotorMetal.compartido {
            ZStack {
                LienzoMetalModelo(visor: visor, motor: motor, oscuro: noche.activo)
                if visor.datos == nil { ProgressView("Leyendo el modelo…") }
            }
        } else {
            ContentUnavailableView("Sin Metal", systemImage: "cpu",
                                   description: Text("Este \(esteAparato) no tiene una tarjeta gráfica con Metal."))
        }
    }

    private var panel: some View {
        List {
            if let e = visor.elegido {
                Section {
                    LabeledContent("Categoría", value: e.categoria)
                    if !e.nombre.isEmpty { LabeledContent("Nombre", value: e.nombre) }
                    if let n = e.nivel { LabeledContent("Nivel", value: n) }
                    LabeledContent("Clase", value: e.tipo)
                    if e.volumen > 0 {
                        LabeledContent(e.cerrado ? "Volumen" : "Volumen (aprox.)", value: String(format: "%.2f", e.volumen))
                    }
                    if e.planta > 0 { LabeledContent("Área en planta", value: String(format: "%.2f", e.planta)) }
                    if e.alzado > 0 { LabeledContent("Área en alzado", value: String(format: "%.2f", e.alzado)) }
                    LabeledContent("Superficie", value: String(format: "%.2f", e.superficie))
                    Button(visor.filtro.aislado == nil ? "Aislar" : "Ver todo") { visor.aislar() }
                } header: {
                    HStack {
                        Text("Elegido")
                        Spacer()
                        Button { visor.elegir(nil) } label: { Image(systemName: "xmark.circle.fill") }
                            .buttonStyle(.borderless)
                            .foregroundStyle(.secondary)
                    }
                }
            }
            if visor.conCorte {
                Section("Caja de sección") {
                    ForEach(0 ..< 3, id: \.self) { k in
                        let eje = ["X", "Y", "Z"][k]
                        LabeledContent("\(eje) desde") { Slider(value: $visor.corte[k], in: 0 ... 1) }
                        LabeledContent("\(eje) hasta") { Slider(value: $visor.corte[k + 3], in: 0 ... 1) }
                    }
                }
            }
            if !visor.niveles.isEmpty {
                Section("Niveles") {
                    ForEach(visor.niveles, id: \.indice) { n in
                        Toggle(isOn: Binding(get: { !visor.filtro.nivelesOcultos.contains(n.indice) },
                                             set: { visor.verNivel(n.indice, $0) })) {
                            Text("\(n.nombre) · \(String(format: "%.2f", n.cota)) m").lineLimit(1)
                        }
                    }
                }
            }
            if !visor.categorias.isEmpty {
                Section("Categorías") {
                    ForEach(visor.categorias, id: \.tipo) { c in
                        Toggle(isOn: Binding(get: { !visor.filtro.tiposOcultos.contains(c.tipo) },
                                             set: { visor.verCategoria(c.tipo, $0) })) {
                            Text("\(c.nombre) (\(c.elementos))").lineLimit(1)
                        }
                    }
                }
            }
        }
        .listStyle(.insetGrouped)
        .scrollContentBackground(.hidden)
    }
}

/// **La capa de los marcos sobre el modelo**: con ellos puestos, arrastrar
/// pone uno con la vista de ahora; se ven los de esa vista (azules,
/// numerados). Su lista va abajo (`MarcosDelModelo`).
struct CapaMarcos3DIPad: View {
    @ObservedObject var visor: VisorModelo3D
    @ObservedObject var marcos: Marcos3D
    @State private var arrastre: (CGPoint, CGPoint)?

    private static let azul = Color(uiColor: CapaEncimaPlano.azul)

    var body: some View {
        GeometryReader { g in
            ZStack(alignment: .topLeading) {
                if marcos.activo {
                    Color.black.opacity(0.001)
                        .gesture(DragGesture(minimumDistance: 1)
                            .onChanged { arrastre = ($0.startLocation, $0.location) }
                            .onEnded { v in
                                arrastre = nil
                                poner(v.startLocation, v.location, en: g.size)
                            })
                }
                TimelineView(.periodic(from: .now, by: 0.25)) { _ in
                    recuadros(en: g.size)
                }
                .allowsHitTesting(false)
                if let (a, b) = arrastre {
                    Rectangle().stroke(CapaMarcos3DIPad.azul, lineWidth: 1)
                        .frame(width: abs(a.x - b.x), height: abs(a.y - b.y))
                        .offset(x: min(a.x, b.x), y: min(a.y, b.y))
                        .allowsHitTesting(false)
                }
            }
        }
    }

    private func poner(_ a: CGPoint, _ b: CGPoint, en tamano: CGSize) {
        guard abs(a.x - b.x) > 8, abs(a.y - b.y) > 8, let c = visor.vista?.camara, let e = visor.estado3d() else { return }
        marcos.poner(caja: Marcos3D.caja(a, b, en: tamano), camara: c, estado: e)
    }

    /// Los marcos de la vista de ahora.
    private func recuadros(en tamano: CGSize) -> some View {
        let camara = visor.vista?.camara
        return ZStack(alignment: .topLeading) {
            ForEach(Array(marcos.lista.enumerated()), id: \.element.id) { i, m in
                if let camara, mismaCamara3d(camara, m.camara) {
                    let r = Marcos3D.rect(m.caja, en: tamano)
                    Rectangle().stroke(CapaMarcos3DIPad.azul, lineWidth: 1.2)
                        .frame(width: r.width, height: r.height).offset(x: r.minX, y: r.minY)
                    Text("\(i + 1)").font(.system(size: 10, weight: .semibold)).foregroundStyle(.white)
                        .frame(width: 16, height: 16).background(CapaMarcos3DIPad.azul)
                        .offset(x: r.minX, y: r.minY)
                }
            }
        }
        .frame(width: tamano.width, height: tamano.height, alignment: .topLeading)
    }
}

/// Los marcos de un modelo, abajo: la lista (ir y quitar) y la pista con
/// imprimirlos.
struct MarcosDelModelo: View {
    @ObservedObject var marcos: Marcos3D
    let ir: ([String: Any]) -> Void
    let imprimir: () -> Void

    var body: some View {
        PastillaAbajoCompacta(
            pista: marcos.lista.isEmpty ? "Arrastra para poner un marco con esta vista" : "Arrastra para otro marco",
            encima: AnyView(ListaDelVisor(
                filas: marcos.lista.enumerated().map { i, m in
                    FilaDeVisor(id: m.id, insignia: "\(i + 1)", titulo: "Marco \(i + 1)")
                },
                numeros: true, quitado: "Marco quitado",
                ir: { i in if marcos.lista.indices.contains(i) { ir(marcos.lista[i].estado) } },
                quitar: { marcos.quitar(en: $0) }))) {
            if !marcos.lista.isEmpty {
                BotonPastillaCompacta(simbolo: "printer", ayuda: "Imprimir los marcos", accion: imprimir)
            }
        }
    }
}

/// **El menu «Revit»** del visor 3D (Windows e4fece4c, Android 0.209-0.216,
/// Mac ffae35e y 80c81d3): los datos del proyecto y las propiedades de lo
/// elegido, la planta de cada nivel, las vistas y laminas (DXF, al visor de
/// planos), las tablas (CSV, al visor de hojas) y todas las laminas en un PDF.
struct MenuRevit: View {
    @ObservedObject var visor: VisorModelo3D
    let entradas: [EntradaRevit]
    /// Dentro de «⋯»: con su nombre.
    var enMenu = false

    var body: some View {
        Menu {
            ForEach(Array(entradas.filter { $0.grupo.isEmpty }.enumerated()), id: \.offset) { _, e in
                Button(e.texto) { hacer(e) }
            }
            if let el = visor.elegido {
                Button(Lengua.t("revit-propiedades")) {
                    hacer(EntradaRevit(que: "propiedades", indice: el.id, texto: "", grupo: ""))
                }
            }
            if entradas.contains(where: { $0.grupo == Lengua.t("revit-clase-laminas") }) {
                Button(Lengua.t("revit-laminas-pdf")) { laminasEnPdf() }
            }
            ForEach(grupos, id: \.self) { g in
                Menu(g) {
                    ForEach(Array(entradas.filter { $0.grupo == g }.enumerated()), id: \.offset) { _, e in
                        Button(e.texto) { hacer(e) }
                    }
                }
            }
        } label: {
            // Un modelo de calculo de estructuras no es «Revit» (Windows 0.24.5).
            Text(esModeloEstructural(ruta: visor.ruta) ? Lengua.t("estructural-menu") : "Revit")
                .font(.system(size: 13, weight: .semibold))
        }
            .help(Lengua.t(esModeloEstructural(ruta: visor.ruta) ? "estructural-menu" : "revit-menu"))
    }

    private var grupos: [String] {
        var vistos: [String] = []
        for e in entradas where !e.grupo.isEmpty && !vistos.contains(e.grupo) { vistos.append(e.grupo) }
        return vistos
    }

    private func hacer(_ e: EntradaRevit) {
        guard let nucleo = visor.nucleo else { return }
        let ruta = visor.ruta
        Task {
            let r = await Task.detached(priority: .userInitiated) {
                Result { try nucleo.hacerRevit(ruta: ruta, que: e.que, indice: e.indice, textos: Lengua.catalogo) }
            }.value
            switch r {
            case .success(let f) where e.que == "vista" || e.que == "nivel":
                // Con las otras vistas del modelo (Windows 143767fb, Mac 6366624).
                let planos = entradas.filter { $0.que == "vista" || $0.que == "nivel" }
                let k = planos.firstIndex { $0.que == e.que && $0.indice == e.indice } ?? 0
                VistasDelModelo.abrirPlano(f, titulo: e.texto,
                                           vistas: VistasDelModelo(modelo: ruta, entradas: planos, actual: k, nucleo: nucleo))
            case .success(let f): _ = HacerPedidos.compartidos.abrir(fichero: URL(fileURLWithPath: f))
            case .failure(let error): CuadrosIPad.avisar(error.localizedDescription)
            }
        }
    }

    /// **Todas las laminas en un PDF** (Windows e4fece4c): cada lamina (su
    /// DXF) pintada en vectores en su pagina con el pintor de los planos.
    private func laminasEnPdf() {
        guard let nucleo = visor.nucleo, let motor = MotorMetal.compartido else { return }
        let ruta = visor.ruta
        let nombre = URL(fileURLWithPath: ruta).deletingPathExtension().lastPathComponent
            + " - " + Lengua.t("revit-clase-laminas") + ".pdf"
        Task {
            let dxfs = await Task.detached(priority: .userInitiated) { nucleo.laminasRevit(ruta: ruta) }.value
            let todo = PDFDocument()
            for dxf in dxfs {
                guard let d = await Task.detached(priority: .userInitiated, operation: {
                    try? PlanoEnTarjeta.cargar(ruta: dxf, nucleo: nucleo, motor: motor)
                }).value,
                    let datos = ExportarPlanoIPad.pdf(d, visibles: Set(d.plano.gruposVisibles()), marcos: [],
                                                      util: d.resumen.cajaUtil, encima: nil),
                    let hoja = PDFDocument(data: datos) else { continue }
                for i in 0 ..< hoja.pageCount {
                    if let p = hoja.page(at: i) { todo.insert(p, at: todo.pageCount) }
                }
            }
            guard todo.pageCount > 0 else {
                CuadrosIPad.avisar(Lengua.t("revit-laminas-pdf-fallo"))
                return
            }
            let destino = FileManager.default.temporaryDirectory.appendingPathComponent(nombre)
            if todo.write(to: destino) { _ = HacerPedidos.compartidos.abrir(fichero: destino) }
        }
    }
}


/// El boton del modo paseo (encendido mientras se pasea).
struct BotonPaseo3D: View {
    @ObservedObject var paseo: PaseoDelVisor
    var enMenu = false

    var body: some View {
        Button { paseo.alternar() } label: {
            RotuloDeMenu(texto: Lengua.t("cad-paseo"), simbolo: "figure.walk", entero: enMenu)
        }
            .foregroundStyle(paseo.activo ? Paleta.v2.acento : Color.primary)
            .keyboardShortcut("v", modifiers: [])
            .help(Lengua.t("cad-paseo"))
    }
}

/// Los mandos del paseo, solo mientras se pasea.
private struct MandosDelPaseoSiActivo: View {
    @ObservedObject var paseo: PaseoDelVisor

    var body: some View {
        if paseo.activo { MandosPaseoIPad(paseo: paseo) }
    }
}
