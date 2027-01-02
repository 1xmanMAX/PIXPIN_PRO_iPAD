// El visor de planos DWG y DXF del iPad (`ventana.rs` de Windows,
// `VisorPlano.swift` del Mac) con Metal y el tacto:
//
// - pellizcar acerca donde estan los dedos, uno o dos dedos mueven el plano
//   (midiendo o marcando, dos), doble toque lo ve entero;
// - la regla con enganche (`Plano.enganchar`): cada toque pone un punto (o
//   se arrastra un dedo y se suelta donde se quiere); doble toque o «✓» la
//   guarda como cota en la capa que viaja;
// - los marcos para imprimir (arrastrar), las capas (encender y apagar) y
//   el modo noche comun (`ModoNoche`);
// - anotar con todas las herramientas del lienzo (`AnotarPlanoIPad.swift`);
// - imprimir los marcos (con lamina y membrete o sin marco) y exportar en
//   HTML, PDF, PNG, JPG y DXF (`PapelPlanoIPad.swift`);
// - buscar en los textos del plano, las letras SHX del usuario («Aa») y el
//   aviso de los objetos de Civil 3D guardados sin su dibujo;
// - los marcadores con su vista (`MarcadoresPlanoIPad.swift`).
//
// **Solo se pinta cuando algo cambia** (§4bis): la `MTKView` esta parada
// (`isPaused`) y pinta al pedirselo (`enableSetNeedsDisplay`). Lo de encima
// (cotas, la mira, la tinta) va en una vista transparente con Core Graphics,
// que tambien se pinta solo al cambiar.
//
// Las coordenadas: la camara del plano (`CamaraPlano`) cuenta los pixeles
// desde abajo a la izquierda (la y del dibujo sube); UIKit los cuenta desde
// arriba, asi que aqui se da la vuelta a la y al pasar de uno a otro.

import Combine
import Metal
import MetalKit
import PixPinCore
import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// Que hacen el dedo y el lapiz en el visor.
public enum ModoVisorPlano: String, CaseIterable, Sendable {
    /// Arrastrar mueve el plano.
    case mover
    /// Cada toque pone un punto de la regla (con enganche); doble toque la
    /// termina y la guarda como cota.
    case medir
    /// Arrastrar dibuja un marco para imprimir.
    case marco
}

/// **El estado del visor de un plano**: lo leido, las capas, lo anotado y lo
/// que se esta midiendo. La vista de Metal lo pinta.
@MainActor
final class VisorPlano: ObservableObject {
    @Published private(set) var datos: PlanoEnTarjeta?
    @Published private(set) var error: String?
    @Published private(set) var capas: [CapaPlano] = []
    @Published private(set) var anotado = AnotadoPlano(cotas: [], marcos: [])
    @Published var modo: ModoVisorPlano = .mover {
        didSet {
            guard modo != oldValue else { return }
            // Medir y marcar no van a la vez que anotar.
            if modo != .mover, anotador != nil { terminarDeAnotar() }
            if modo != .mover { eligiendoMarcador = false }
            vista?.cambioDeModo()
        }
    }
    /// La lista de los marcadores con la tira para poner otro.
    @Published var eligiendoMarcador = false {
        didSet {
            guard eligiendoMarcador, !oldValue else { return }
            if modo != .mover { modo = .mover }
            if anotador != nil { terminarDeAnotar() }
        }
    }
    /// El panel de las capas.
    @Published var verCapas = false
    /// La medida de la regla en curso (o una ayuda), para la barra.
    @Published private(set) var medida = ""
    /// Cuantos puntos lleva la regla en curso.
    @Published private(set) var puntosEnCurso = 0
    /// Anotando con el lapiz encima.
    @Published private(set) var anotando = false
    /// El modelo del lienzo mientras se anota (sus barras).
    @Published private(set) var modeloAnotar: ModeloEditorLienzo?
    /// El buscador de textos a la vista, lo hallado y si se busca.
    @Published var buscando = false
    @Published private(set) var hallados: [TextoHallado] = []
    @Published private(set) var buscandoAhora = false
    @Published private(set) var sinResultado = false
    /// El texto hallado que se ensena (con una marca encima).
    @Published private(set) var hallado: TextoHallado?
    /// La hoja de las letras («Aa»).
    @Published var verLetras = false
    /// Las letras que el plano pide y no estan.
    @Published private(set) var faltan: [String] = []
    /// **Las presentaciones del plano** (Windows y Android 0.237, Mac
    /// 7451efc: las pestanas de AutoCAD con algo dibujado) y la que se ve
    /// (`nil`: el modelo). Cada una abre el plano otra vez, con su anotado.
    @Published private(set) var presentaciones: [String] = []
    @Published private(set) var presentacion: UInt32?
    /// **Lo de Civil 3D** (Windows y Android 0.236): el sistema de
    /// coordenadas, los puntos COGO y la ortofoto.
    @Published private(set) var extras: ExtrasDelPlano?
    /// Las coordenadas bajo el dedo o el puntero (lat/lon con sistema; si
    /// no, las del dibujo), con «Coordenadas» encendido.
    @Published var verCoordenadas = false { didSet { if !verCoordenadas { coordenadas = "" } } }
    @Published private(set) var coordenadas = ""
    /// La ortofoto leida (textura y esquinas), si se pidio, y su opacidad.
    @Published private(set) var ortofoto: (textura: MTLTexture, esquinas: [Double])?
    @Published var verOrtofoto = false { didSet { cambioDeOrtofoto() } }
    @Published var opacidadOrtofoto: Double = 0.85 { didSet { vista?.repintar() } }
    @Published private(set) var avisoOrtofoto: String?
    private var leyendoOrtofoto = false
    /// **El fondo de satelite** (Windows 4123e1a2, Mac 083e2ef): las teselas
    /// de Esri debajo de las rayas, con el sistema del plano (o UTM 19S
    /// WGS84 si no trae) y el velo.
    @Published var verSatelite = false { didSet { cambioDeSatelite() } }
    @Published var veloSatelite = true { didSet { vista?.repintar() } }
    @Published private(set) var avisoSatelite: String?
    let satelite = FondoSatelite()
    private var llegadasDelSatelite: AnyCancellable?
    /// Cuantos objetos de Civil 3D se guardaron sin su dibujo
    /// (`PROXYGRAPHICS = 0`), y si el aviso se ve.
    @Published private(set) var sinDibujoCivil: UInt32 = 0
    @Published var avisoCivil = false
    /// Algo se esta preparando para exportar o imprimir.
    @Published private(set) var preparando = false
    /// Se ha visto un Apple Pencil: desde entonces solo el pinta (la palma no).
    @Published var vistoLapiz = false
    /// **En el iPhone, si se ven las barras** (Android: `aLaVista`): mover
    /// el plano las esconde y un toque las trae (`BarrasALaVista`).
    @Published var barrasALaVista = true
    /// Si el plano se esta moviendo: entonces, a pantalla completa.
    @Published private(set) var moviendo = false
    private(set) lazy var quietud: QuietudDelVisor = {
        let q = QuietudDelVisor()
        q.alCambiar = { [weak self] m in
            self?.moviendo = m
            if !m { self?.barrasALaVista = true }
        }
        return q
    }()

    let titulo: String
    let ruta: String
    /// **Las otras vistas del mismo modelo** (Windows 143767fb): un plano que
    /// sale de una vista de un Revit trae las demas.
    @Published var vistasDelModelo: VistasDelModelo?
    /// Los grupos que se ven.
    private(set) var visibles: Set<UInt32> = []
    /// Lo anotado con el lapiz (la capa del lienzo), para verlo.
    private(set) var tinta: LienzoLeido?
    private(set) var encaje: EncajePlano?
    /// Los textos de cada tramo de cada cota.
    private(set) var etiquetas: [[String]] = []
    weak var vista: VistaPlanoMetal?
    private(set) var anotador: AnotadorPlanoIPad?
    /// El nucleo con que se abrio (letras, el lienzo, los marcadores).
    private(set) var nucleo: Nucleo?
    /// Para no pisar una busqueda con la anterior.
    private var turnoBusqueda = 0
    /// Los marcadores con su vista (`.vistas.json` de Windows).
    private(set) lazy var marcadores = MarcadoresDeVista(documento: URL(fileURLWithPath: ruta), nucleo: nucleo)

    init(ruta: String, titulo: String) {
        self.ruta = ruta
        vistasDelModelo = VistasDelModelo.tomar(ruta)
        self.titulo = titulo
        prepararElBuscador()
    }

    /// El fondo: el modo noche comun de los visores.
    var oscuro: Bool { ModoNoche.compartido.activo }

    /// Lee el plano fuera del hilo principal y lo sube a la tarjeta.
    func cargar(nucleo: Nucleo) {
        guard datos == nil, error == nil else { return }
        guard let motor = MotorMetal.compartido else {
            error = "Este \(esteAparato) no tiene una tarjeta gráfica con Metal."
            return
        }
        self.nucleo = nucleo
        let ruta = self.ruta
        let presentacion = self.presentacion
        Task {
            let hecho = await Task.detached(priority: .userInitiated) { () -> Result<PlanoEnTarjeta, Error> in
                Result { try PlanoEnTarjeta.cargar(ruta: ruta, nucleo: nucleo, motor: motor, presentacion: presentacion) }
            }.value
            // Las presentaciones y lo de Civil 3D, una vez (vuelve a leer el
            // plano: de fondo).
            if self.extras == nil, ["dwg", "dxf"].contains((ruta as NSString).pathExtension.lowercased()) {
                let textos = Lengua.catalogo
                Task {
                    let x = await Task.detached(priority: .utility) { nucleo.extrasDelPlano(ruta: ruta, textos: textos) }.value
                    self.extras = x
                    self.presentaciones = x.presentaciones
                }
            }
            switch hecho {
            case let .success(d): self.poner(d)
            case let .failure(e): self.error = "No se pudo abrir el plano: \(e)"
            }
        }
    }

    private func poner(_ d: PlanoEnTarjeta) {
        datos = d
        visibles = Set(d.plano.gruposVisibles())
        capas = d.plano.capas()
        anotado = d.plano.anotado()
        faltan = d.plano.letrasQueFaltan()
        sinDibujoCivil = VisorPlano.cuantosSinDibujo(d.resumen.sinDibujar)
        avisoCivil = sinDibujoCivil > 0
        rehacerEtiquetas()
        leerTinta()
        vista?.alLlegarElPlano()
        aplicarZonaPendiente()
        if let q = buscarPendiente {
            buscarPendiente = nil
            buscando = true
            buscar(q)
        }
        #if targetEnvironment(simulator)
        ponerModoDeCapturas()
        #endif
    }

    #if targetEnvironment(simulator)
    /// `-PixPinModo medir|marcos|marcadores|anotar` al arrancar: las fotos de
    /// `herramientas/app.sh capturas`, con algo puesto que ver.
    private func ponerModoDeCapturas() {
        guard let modo = UserDefaults.standard.string(forKey: "PixPinModo"), let c = datos?.resumen.cajaUtil else { return }
        let ancho = c.x1 - c.x0, alto = c.y1 - c.y0
        Task { @MainActor [weak self] in
            try? await Task.sleep(for: .milliseconds(800))
            guard let self else { return }
            switch modo {
            case "medir":
                self.modo = .medir
                self.vista?.medirDePrueba([PuntoPlano(x: c.x0, y: c.y0), PuntoPlano(x: c.x0 + ancho / 2, y: c.y0)],
                                          mira: PuntoPlano(x: c.x0 + ancho / 2, y: c.y0 + alto / 2))
            case "buscar": self.buscador.abrir("jirón")
            case "puntero":
                // El agente marca el dibujo entero y luego se mueve el plano: la
                // marca tiene que seguir en su sitio.
                guard let v = self.vista, let t = v.window?.bounds.size else { return }
                AgenteGlobal.compartido.conversar(deMuestra: true, plegada: true)
                let p = [(c.x0, c.y1), (c.x1, c.y1), (c.x1, c.y0), (c.x0, c.y0)].map { x, y -> PuntoDePantalla in
                    let q = v.convert(v.aVista(PuntoPlano(x: x, y: y)), to: nil)
                    return PuntoDePantalla(x: Double(q.x / t.width), y: Double(q.y / t.height))
                }
                for (g, e) in [(GestoDelAgente.numero, [p[0]]), (.flecha, [p[3], p[1]]), (.caja, p)] {
                    PunteroDelAgente.compartido.mostrar(SenalDelAgente(gesto: g, texto: nil, enPantalla: e, hoja: nil, enHoja: []))
                }
                try? await Task.sleep(for: .milliseconds(900))
                v.mirar(centroX: c.x0 + ancho * 0.6, centroY: c.y0 + alto * 0.35, ancho: ancho * 1.7)
            case "marcos":
                self.modo = .marco
                for i in 0 ..< 2 {
                    let x = c.x0 + ancho * (Double(i) * 0.5 + 0.05)
                    self.anadirMarco(CajaPlano(x0: x, y0: c.y0 + alto * 0.1, x1: x + ancho * 0.4, y1: c.y0 + alto * 0.7))
                }
            case "marcadores":
                self.eligiendoMarcador = true
                for e in ["⭐️", "🔴", "✅"] { self.ponerMarcador(e) }
            case "anotar": self.alternarAnotar()
            default: break
            }
        }
    }
    #endif

    // MARK: Abrir mirando a una zona (el asistente: `abrir` con `zona`)

    /// La zona pedida que aun no se pudo mirar (el plano o la vista no
    /// estaban), y el texto pedido que buscar al llegar el plano.
    private var zonaPendiente: (x: Double, y: Double, ancho: Double)?
    private(set) var buscarPendiente: String?

    /// **Lo que pide un pedido** (`IrEnElLector`): mirar a una zona del
    /// dibujo (el centro y lo que cabe a lo ancho) y, si lo dice, buscar.
    func pedir(_ p: IrEnElLector.Peticion) {
        if let z = p.zona {
            zonaPendiente = z
            aplicarZonaPendiente()
        }
        if let q = p.buscar {
            if datos != nil {
                buscando = true
                buscar(q)
            } else {
                buscarPendiente = q
            }
        }
    }

    /// Mira a la zona pedida si ya se puede (el plano leido y la vista con
    /// su tamano); si no, queda para luego.
    func aplicarZonaPendiente() {
        guard let z = zonaPendiente, datos != nil, let v = vista, v.anchoPx > 1, v.altoPx > 1 else { return }
        zonaPendiente = nil
        v.mirar(centroX: z.x, centroY: z.y, ancho: z.ancho)
    }

    /// Los objetos de otras aplicaciones (Civil 3D...) guardados sin su
    /// dibujo de reserva: Rust los apunta con «sin dibujo: <clase>».
    nonisolated static func cuantosSinDibujo(_ l: [NoDibujado]) -> UInt32 {
        l.filter { $0.tipo.hasPrefix("sin dibujo: ") }.reduce(0) { $0 + $1.cuantos }
    }

    /// El aviso de Civil 3D, con los textos de Windows.
    var textoAvisoCivil: String {
        "\(sinDibujoCivil) objetos de Civil 3D se guardaron sin su dibujo: guárdalo con PROXYGRAPHICS = 1 o exporta a LandXML"
    }

    // MARK: Civil 3D y presentaciones (Mac 7451efc)

    /// Las coordenadas de un punto del dibujo, para la barra.
    func ponerCoordenadas(de p: PuntoPlano) {
        guard verCoordenadas else { return }
        let sep = Lengua.t("civil-separador-decimal")
        func n(_ v: Double, _ d: Int) -> String { String(format: "%.\(d)f", v).replacingOccurrences(of: ".", with: sep) }
        if let x = extras, let s = x.sistema,
           let g = geograficasDelPlano(sistema: s, datum: x.datum, unidades: unidadesDelMapa, x: p.x, y: p.y), g.count == 2 {
            coordenadas = "\(n(g[0], 6)), \(n(g[1], 6))"
        } else {
            coordenadas = "X \(n(p.x, 3))  Y \(n(p.y, 3))"
        }
    }

    /// «Abrir en el mapa» del ultimo punto con lat/lon.
    func abrirEnElMapa() {
        let t = coordenadas.replacingOccurrences(of: Lengua.t("civil-separador-decimal"), with: ".")
        let partes = t.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }
        guard partes.count == 2, let u = URL(string: "https://maps.apple.com/?ll=\(partes[0]),\(partes[1])") else { return }
        UIApplication.shared.open(u, options: [:], completionHandler: nil)
    }

    /// Los puntos COGO en CSV (numero, x, y, z) al portapapeles.
    func copiarPuntosCogo() {
        guard let p = extras?.puntos, !p.isEmpty else { return }
        let csv = (["numero,x,y,z"] + p.map { "\($0.numero),\($0.x),\($0.y),\($0.z)" }).joined(separator: "\n")
        UIPasteboard.general.string = csv
        CuadrosIPad.avisar(Lengua.t("civil-puntos", ["n": p.count]))
    }

    private func cambioDeSatelite() {
        avisoSatelite = nil
        if verSatelite {
            if let v = vista, let x = extras,
               let motivo = motivoSinSateliteEnPlano(x: v.camara.centroX, y: v.camara.centroY, sistema: x.sistema,
                                                     datum: x.datum, unidades: unidadesDelMapa, textos: Lengua.catalogo) {
                avisoSatelite = motivo
                verSatelite = false
                return
            }
            if llegadasDelSatelite == nil {
                llegadasDelSatelite = satelite.$llegadas.sink { [weak self] _ in
                    DispatchQueue.main.async { self?.vista?.repintar() }
                }
            }
        } else {
            satelite.apagar()
        }
        vista?.repintar()
    }

    private func cambioDeOrtofoto() {
        vista?.repintar()
        guard verOrtofoto, ortofoto == nil, !leyendoOrtofoto, let nucleo, let x = extras, x.conOrtofoto,
              let motor = MotorMetal.compartido else { return }
        leyendoOrtofoto = true
        avisoOrtofoto = Lengua.t("civil-ortofoto-leyendo")
        let (ruta, civil, textos) = (self.ruta, x.civil, Lengua.catalogo)
        Task {
            let o = await Task.detached(priority: .userInitiated) {
                nucleo.ortofotoDelPlano(ruta: ruta, civil: civil, transparente: true, textos: textos)
            }.value
            leyendoOrtofoto = false
            avisoOrtofoto = o?.aviso
            if let o, o.aviso == nil, o.ancho > 0, o.alto > 0, o.esquinas.count == 8 {
                let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: Int(o.ancho),
                                                                 height: Int(o.alto), mipmapped: false)
                d.usage = .shaderRead
                if let t = motor.dispositivo.makeTexture(descriptor: d) {
                    o.rgba.withUnsafeBytes { b in
                        if let base = b.baseAddress {
                            t.replace(region: MTLRegionMake2D(0, 0, Int(o.ancho), Int(o.alto)), mipmapLevel: 0,
                                      withBytes: base, bytesPerRow: Int(o.ancho) * 4)
                        }
                    }
                    ortofoto = (t, o.esquinas)
                }
            }
            vista?.repintar()
        }
    }

    /// **Ver otra presentacion** (`nil`: el modelo).
    func verPresentacion(_ n: UInt32?) {
        guard n != presentacion else { return }
        presentacion = n
        releer()
    }

    /// La presentacion de antes o la de despues (⌃RePág / ⌃AvPág).
    func otraPresentacion(_ paso: Int) {
        let n = presentaciones.count
        guard n > 0 else { return }
        let actual = presentacion.map { Int($0) + 1 } ?? 0 // 0: el modelo
        let otra = min(max(actual + paso, 0), n)
        verPresentacion(otra == 0 ? nil : UInt32(otra - 1))
    }

    /// **Vuelve a leer el plano** (con letras nuevas): fuera lo de la
    /// tarjeta y otra vez desde el principio (la cache lo lee de nuevo).
    func releer() {
        guard let nucleo else { return }
        if anotador != nil { terminarDeAnotar() }
        datos = nil
        error = nil
        capas = []
        visibles = []
        tinta = nil
        hallados = []
        hallado = nil
        vista?.repintar()
        cargar(nucleo: nucleo)
    }

    /// Otra persona dibujo en este plano: se ve ya, o al terminar de anotar.
    func llegaronTrazos() {
        if anotador == nil { leerTinta() } else { anotador?.modelo.traerDelDisco() }
    }

    /// Lo anotado con el lapiz (aqui, en Windows o en Android) se ve encima.
    private func leerTinta() {
        guard let d = datos else { return }
        let ruta = d.plano.rutaDeLaCapa()
        encaje = d.plano.encaje()
        guard FileManager.default.fileExists(atPath: ruta) else {
            tinta = nil
            vista?.repintar()
            return
        }
        Task {
            let leida = await Task.detached(priority: .utility) { () -> LienzoLeido? in
                guard let l = try? Lienzo.deFichero(ruta: ruta) else { return nil }
                return try? leerLienzo(l.plano())
            }.value
            self.tinta = leida
            self.vista?.repintar()
        }
    }

    func rehacerEtiquetas() {
        let c = conversor
        etiquetas = anotado.cotas.map { k in
            zip(k.puntos, k.puntos.dropFirst()).map { a, b in c.texto(hypot(b.x - a.x, b.y - a.y)) }
        }
    }

    /// Las unidades que dice el plano (`$INSUNITS`).
    var unidadesDelPlano: UInt32 { datos?.resumen.unidades ?? 0 }

    /// Las de situarlo en el mapa: las que se dijeron para este plano o las
    /// suyas. En una presentacion (papel), las del modelo.
    var unidadesDelMapa: Int32 {
        if let u = MedidasDePlanos.compartidas.dibujado(ruta) { return Int32(u.insunits) }
        let delModelo = extras?.unidades ?? 0
        return presentacion == nil && unidadesDelPlano > 0 ? Int32(unidadesDelPlano) : delModelo
    }

    /// De unidades del dibujo a la unidad elegida.
    var conversor: ConversorDeMedida { MedidasDePlanos.compartidas.conversor(ruta: ruta, unidades: unidadesDelPlano) }

    /// Se eligio otra unidad: las cotas y la regla en curso, en ella.
    func cambioDeUnidad() {
        rehacerEtiquetas()
        vista?.cambioDeUnidad()
    }

    // MARK: Capas

    func ponerCapa(_ nombre: String, encendida: Bool) {
        guard let p = datos?.plano, p.ponerCapa(nombre: nombre, encendida: encendida) else { return }
        visibles = Set(p.gruposVisibles())
        capas = p.capas()
        vista?.repintar()
    }

    func todasLasCapas(_ encendidas: Bool) {
        guard let p = datos?.plano else { return }
        for c in capas { _ = p.ponerCapa(nombre: c.nombre, encendida: encendidas) }
        visibles = Set(p.gruposVisibles())
        capas = p.capas()
        vista?.repintar()
    }

    // MARK: Regla, cotas y marcos

    /// El texto de una medida, en la unidad elegida.
    func texto(_ d: Double) -> String { conversor.texto(d) }

    func ponerMedida(_ t: String, puntos: Int) {
        if medida != t { medida = t }
        if puntosEnCurso != puntos { puntosEnCurso = puntos }
    }

    /// Guarda en la capa (la que viaja) una cota nueva.
    func anadirCota(_ puntos: [PuntoPlano]) {
        guard puntos.count >= 2 else { return }
        var a = anotado
        a.cotas.append(CotaPlano(puntos: puntos))
        guardar(a)
    }

    func anadirMarco(_ c: CajaPlano) {
        var a = anotado
        a.marcos.append(c)
        guardar(a)
    }

    func borrarCotas() {
        var a = anotado
        a.cotas = []
        guardar(a)
    }

    func borrarMarcos() {
        var a = anotado
        a.marcos = []
        guardar(a)
    }

    /// Quita el marco `i`; lo que da, lo devuelve a su sitio.
    func quitarMarco(en i: Int) -> (() -> Void)? {
        guard anotado.marcos.indices.contains(i) else { return nil }
        var a = anotado
        let m = a.marcos.remove(at: i)
        guardar(a)
        return { [weak self] in
            guard let self else { return }
            var b = self.anotado
            b.marcos.insert(m, at: min(i, b.marcos.count))
            self.guardar(b)
        }
    }

    /// Mira el marco `i` entero, con un margen.
    func irAMarco(_ i: Int) {
        guard i < anotado.marcos.count, let v = vista else { return }
        let m = anotado.marcos[i]
        let ancho = max(m.x1 - m.x0, (m.y1 - m.y0) * v.anchoPx / max(v.altoPx, 1)) * 1.1
        v.mirar(centroX: (m.x0 + m.x1) / 2, centroY: (m.y0 + m.y1) / 2, ancho: ancho)
    }

    /// Lo anotado se ve al momento y se escribe fuera del hilo principal.
    private func guardar(_ a: AnotadoPlano) {
        guard let p = datos?.plano else { return }
        anotado = a
        rehacerEtiquetas()
        vista?.repintar()
        Task.detached(priority: .utility) {
            _ = try? p.guardarAnotado(anotado: a)
            await MainActor.run { NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil) }
        }
    }

    func encuadrar() { vista?.encuadrar() }

    // MARK: Imprimir y exportar

    /// Las cotas y lo anotado, para el papel (imprimir y exportar).
    func encimaParaPapel() -> EncimaPapel {
        let c = conversor
        return EncimaPapel(cotas: anotado.cotas, medida: { c.texto($0) },
                           tinta: tinta, encaje: encaje)
    }

    /// Primero lo anotado, guardado y leido (va en el papel); luego `hacer`.
    func conLoAnotado(_ hacer: @escaping () -> Void) {
        if anotador != nil { terminarDeAnotar(hacer) } else { hacer() }
    }

    /// **Imprimir los marcos** (`Ctrl P` de Windows): cada marco en su hoja
    /// (sin marcos, lo que se ve), con la lamina y el membrete o sin marco.
    /// Va en vectores por la hoja de imprimir del sistema.
    func imprimir(conMembrete: Bool) {
        conLoAnotado { [weak self] in
            guard let self, let d = self.datos, let v = self.vista else { return }
            let marcos = self.anotado.marcos.isEmpty ? [v.cajaVisible()] : self.anotado.marcos
            let lamina = LaminaPlano(conMembrete: conMembrete, proyecto: CuentasLamina.proyecto(de: self.ruta),
                                     titulo: (self.titulo as NSString).deletingPathExtension,
                                     autor: self.quienDibuja(),
                                     fecha: CuentasLamina.hoy())
            let impresora = UIPrintInteractionController.shared
            let info = UIPrintInfo.printInfo()
            info.jobName = self.titulo
            info.outputType = .general
            if let m = marcos.first { info.orientation = (m.x1 - m.x0) >= (m.y1 - m.y0) ? .landscape : .portrait }
            impresora.printInfo = info
            impresora.printingItem = nil
            impresora.printingItems = nil
            impresora.printPageRenderer = ImpresoraPlano(datos: d, visibles: self.visibles, marcos: marcos,
                                                         encima: self.encimaParaPapel(), lamina: lamina)
            // Al cerrar, fuera el pintor: la hoja de imprimir es compartida.
            _ = impresora.present(from: CGRect(x: v.bounds.maxX - 60, y: 60, width: 1, height: 1), in: v,
                                  animated: true) { c, _, _ in c.printPageRenderer = nil }
        }
    }

    /// El «Dibujó» del membrete: el nombre de quien imprime (Windows pone el
    /// usuario de la sesion; aqui, el de los chats compartidos).
    func quienDibuja() -> String {
        ((try? nucleo?.nombreEnCompartidos()) ?? nil)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
    }

    /// Los formatos que este plano puede dar (el DXF, solo de un DWG).
    var formatosDeExportar: [ExportarPlanoIPad.Formato] {
        ExportarPlanoIPad.Formato.allCases.filter { $0 != .dxf || (datos?.plano.esDwg() ?? false) }
    }

    /// **El plano en `formato`**, en `carpeta`, con las capas como se ven, las
    /// cotas, los marcos y lo anotado (lo pide la hoja de compartir,
    /// `CompartirDocumentos.swift`). Vacio si no se pudo.
    func hacer(_ formato: ExportarPlanoIPad.Formato, en carpeta: URL) async -> [URL] {
        guard let d = datos else { return [] }
        let plano = d.plano
        let salida = carpeta.appendingPathComponent("\(ExportarPlanoIPad.base(titulo)).\(formato.rawValue)")
        switch formato {
        case .html:
            let anotado = self.anotado, claro = !oscuro
            return await Task.detached(priority: .userInitiated) { () -> [URL] in
                guard let html = try? plano.paginaWeb(anotado: anotado, claro: claro),
                      (try? Data(html.utf8).write(to: salida)) != nil else { return [] }
                return [salida]
            }.value
        case .pdf:
            let datos = ExportarPlanoIPad.pdf(d, visibles: visibles, marcos: anotado.marcos, util: d.resumen.cajaUtil,
                                              encima: encimaParaPapel())
            return datos.flatMap { (try? $0.write(to: salida)) != nil ? [salida] : nil } ?? []
        case .png, .jpg:
            let img = ExportarPlanoIPad.imagen(d, visibles: visibles, region: d.resumen.cajaUtil, encima: encimaParaPapel())
            let datos = img.flatMap { ExportarPlanoIPad.codificar($0, jpg: formato == .jpg) }
            return datos.flatMap { (try? $0.write(to: salida)) != nil ? [salida] : nil } ?? []
        case .dxf:
            return await Task.detached(priority: .userInitiated) { () -> [URL] in
                (try? plano.exportarDxf(salida: salida.path)) != nil ? [salida] : []
            }.value
        case .original:
            let origen = URL(fileURLWithPath: ruta)
            let copia = carpeta.appendingPathComponent(origen.lastPathComponent)
            return (try? FileManager.default.copyItem(at: origen, to: copia)) != nil ? [copia] : []
        }
    }

    // MARK: Buscar en los textos

    /// La barra del nombre, buscando.
    let buscador = BuscarEnElVisor()

    func prepararElBuscador() {
        buscador.invitacion = "Buscar en el plano"
        buscador.alAbrir = { [weak self] in
            self?.buscando = true
            self?.quietud.buscando = true
        }
        buscador.alBuscar = { [weak self] q in self?.buscar(q) }
        buscador.alMover = { [weak self] p in self?.otroHallado(p) }
        buscador.alCerrar = { [weak self] in
            self?.cerrarBusqueda()
            self?.quietud.buscando = false
        }
    }

    /// Busca `consulta` en los textos del plano (la primera vez los lee:
    /// fuera del hilo principal) y lleva al primero.
    func buscar(_ consulta: String) {
        guard let p = datos?.plano else { return }
        let q = consulta.trimmingCharacters(in: .whitespacesAndNewlines)
        turnoBusqueda += 1
        let turno = turnoBusqueda
        guard !q.isEmpty else {
            hallados = []
            hallado = nil
            sinResultado = false
            buscandoAhora = false
            vista?.repintar()
            return
        }
        buscandoAhora = true
        buscador.trabajando = true
        Task {
            let r = await Task.detached(priority: .userInitiated) { try? p.buscarTextos(consulta: q, max: 50) }.value
            guard turno == self.turnoBusqueda else { return }
            self.buscandoAhora = false
            self.hallados = r ?? []
            self.sinResultado = (r ?? []).isEmpty
            self.buscador.trabajando = false
            self.buscador.decir(self.hallados.count, self.hallados.isEmpty ? 0 : 1)
            if let h = self.hallados.first { self.mirar(h) } else { self.hallado = nil; self.vista?.repintar() }
        }
    }

    /// Lleva la vista a un texto hallado y lo marca.
    func mirar(_ h: TextoHallado) {
        hallado = h
        buscador.decir(hallados.count, posicionHallado)
        vista?.mirar(centroX: h.centroX, centroY: h.centroY, ancho: h.ancho)
    }

    /// El siguiente (o el anterior) de lo hallado.
    func otroHallado(_ paso: Int) {
        guard !hallados.isEmpty else { return }
        let i = hallado.flatMap { h in hallados.firstIndex(of: h) } ?? -paso
        mirar(hallados[((i + paso) % hallados.count + hallados.count) % hallados.count])
    }

    /// Que numero (desde 1) es lo hallado que se ensena; 0 si ninguno.
    var posicionHallado: Int {
        guard let h = hallado, let i = hallados.firstIndex(of: h) else { return 0 }
        return i + 1
    }

    func cerrarBusqueda() {
        buscando = false
        turnoBusqueda += 1
        hallados = []
        hallado = nil
        sinResultado = false
        buscandoAhora = false
        vista?.repintar()
    }

    // MARK: Letras («Aa»)

    /// Añade letras (SHX, TTF, OTF, TTC) y vuelve a leer el plano con ellas.
    func anadirLetras(_ urls: [URL]) {
        guard let nucleo, !urls.isEmpty else { return }
        // Lo elegido en Archivos puede estar fuera de la caja de la app: se
        // copia mientras se tiene permiso para leerlo.
        let carpeta = FileManager.default.temporaryDirectory
            .appendingPathComponent("pixpin-letras-\(UUID().uuidString)", isDirectory: true)
        try? FileManager.default.createDirectory(at: carpeta, withIntermediateDirectories: true)
        var rutas: [String] = []
        for u in urls {
            let permiso = u.startAccessingSecurityScopedResource()
            defer { if permiso { u.stopAccessingSecurityScopedResource() } }
            let destino = carpeta.appendingPathComponent(u.lastPathComponent)
            if (try? FileManager.default.copyItem(at: u, to: destino)) != nil { rutas.append(destino.path) }
        }
        guard !rutas.isEmpty else { return }
        Task {
            let n = await Task.detached(priority: .userInitiated) { nucleo.anadirLetrasDePlanos(rutas: rutas) }.value
            try? FileManager.default.removeItem(at: carpeta)
            if n > 0 { self.releer() } else { UINotificationFeedbackGenerator().notificationOccurred(.error) }
        }
    }

    /// Quita las letras del usuario y vuelve a leer el plano.
    func quitarLetras() {
        guard let nucleo else { return }
        Task {
            let n = await Task.detached(priority: .userInitiated) { nucleo.quitarLetrasDePlanos() }.value
            if n > 0 { self.releer() }
        }
    }

    /// Cuantas letras puso el usuario.
    var letrasMias: UInt32 { nucleo?.letrasDePlanos() ?? 0 }

    // MARK: Marcadores con su vista

    /// **Marcador aqui** (`Ctrl M` de Windows): el centro y lo que se ve,
    /// con su emoticono (como Android: en el nombre).
    func ponerMarcador(_ emoji: String = "") {
        guard let v = vista, datos != nil else { return }
        let c = v.camara
        marcadores.poner(x: c.centroX, y: c.centroY, ancho: c.px * v.anchoPx, alto: c.px * v.altoPx, nombre: emoji)
    }

    /// Volver a un marcador: cabe todo lo que se veia.
    func ir(a m: MarcadorDeVista) {
        guard let v = vista, v.anchoPx > 0, v.altoPx > 0 else { return }
        v.mirar(centroX: m.x, centroY: m.y, ancho: max(m.ancho, m.alto * v.anchoPx / v.altoPx))
    }

    // MARK: Anotar (las herramientas del lienzo)

    func alternarAnotar() {
        if anotador != nil { terminarDeAnotar() } else { empezarAnotar() }
    }

    private func empezarAnotar() {
        guard let d = datos else { return }
        if modo != .mover { modo = .mover }
        eligiendoMarcador = false
        do {
            let a = try AnotadorPlanoIPad(plano: d.plano, nucleo: nucleo, titulo: titulo)
            let m = a.modelo
            m.alCerrar = { [weak self] in self?.terminarDeAnotar() }
            // Deshacer y rehacer de la barra: el plano se pinta otra vez.
            m.alDeshacer = { [weak self, weak a] in
                a?.deshacer()
                self?.vista?.repintar()
            }
            m.alRehacer = { [weak self, weak a] in
                a?.rehacer()
                self?.vista?.repintar()
            }
            anotador = a
            modeloAnotar = m
            anotando = true
            vista?.alCambiarAnotar()
        } catch {
            NSLog("PixPin planos: no se puede anotar: \(error)")
        }
    }

    /// El doble toque del Pencil: la goma, y otra vez lo de antes.
    func alternarGoma() {
        anotador?.modelo.alternarGoma()
        vista?.repintar()
    }

    /// Termina de anotar: guarda y vuelve a leer lo anotado (las cotas y los
    /// marcos pudieron cambiar con el lienzo).
    func terminarDeAnotar(_ despues: (() -> Void)? = nil) {
        guard let a = anotador else { despues?(); return }
        // Mientras se guarda, lo anotado sigue a la vista.
        _ = a.editor.terminarTexto()
        a.releer()
        tinta = a.leido
        anotador = nil
        modeloAnotar = nil
        anotando = false
        vista?.alCambiarAnotar()
        Task {
            await a.terminar()
            if let p = self.datos?.plano {
                self.anotado = p.anotado()
                self.rehacerEtiquetas()
            }
            self.leerTinta()
            self.vista?.repintar()
            despues?()
        }
    }
}

// MARK: - La vista de Metal

/// **El plano en Metal.** Una `MTKView` parada que pinta solo al cambiar
/// algo; los gestos mueven la camara (`CamaraPlano`).
final class VistaPlanoMetal: MTKView, UIGestureRecognizerDelegate, UIPencilInteractionDelegate, UIKeyInput,
    EscribeSinCampo {
    let visor: VisorPlano
    private let motor: MotorMetal
    private let pintor: PintorPlano
    private(set) var camara = CamaraPlano(centroX: 0, centroY: 0, px: 1) {
        didSet {
            seguirAnotador()
            if !pegatinas.pegatinas.isEmpty { pegatinas.setNeedsDisplay() }
        }
    }
    private var encuadrado = false
    let encima = CapaEncimaPlano()
    /// **Las pegatinas de comentario del plano** (Windows `plano_cad/anotar.rs`,
    /// Mac 8a26e9d): en las unidades del dibujo, solo moviendo (sin medir,
    /// marcar ni anotar). Se pegan con 💬 en la barra.
    let pegatinas = CapaPegatinasIPad()

    // La regla y el marco.
    private(set) var cadena: [PuntoPlano] = []
    private(set) var mira: Enganche?
    /// El dedo mientras apunta (para la rayita que lo une con la mira).
    private(set) var dedo: CGPoint?
    /// Midiendo con el dedo: la mira va aparte y cada punto tiene su asa.
    private(set) var conDedo = false
    /// El punto de la cadena que se esta cambiando de sitio, y lo que
    /// llevaba el dedo de mas al cogerlo.
    private var asa: Int?
    private var desvioDelAsa = CGSize.zero
    private var cadenaTerminada: CFTimeInterval = 0
    private let tacto = UISelectionFeedbackGenerator()
    /// **La mira no va bajo el dedo**, que la taparia, sino arriba y a la
    /// izquierda (lo mismo que en Android).
    nonisolated static let apartado = CGSize(width: -34, height: -52)
    /// Lo que se puede errar al coger el asa de un punto.
    nonisolated static let radioDelAsa: CGFloat = 26
    private(set) var marcoEnCurso: (PuntoPlano, PuntoPlano)?

    // Los gestos.
    private let mover = UIPanGestureRecognizer()
    private let herramienta = UIPanGestureRecognizer()
    private let pellizco = UIPinchGestureRecognizer()
    /// Medir: la mira sale al posar el dedo, lo sigue y deja el punto al soltar.
    private let apuntar = UILongPressGestureRecognizer()
    private let dobleToque = UITapGestureRecognizer()
    /// Moviendo, un toque esconde o trae las barras (el iPhone, como Android).
    private let toqueBarras = UITapGestureRecognizer()
    private var ultimoMover: CGPoint?
    private var dedosMover = 0
    /// El plano sigue un poco al soltar el dedo, y frena.
    private var inercia: (reloj: CADisplayLink, v: CGPoint, antes: CFTimeInterval)?
    /// El trazo del lapiz en curso.
    private weak var trazando: UITouch?
    /// La forma rapida: quedarse quieto trazando a mano convierte el trazo
    /// en figura (como en el lienzo).
    private let reloj = RelojFormaRapida(temblorPx: CGFloat(formaRapidaTemblorPx()))

    init(visor: VisorPlano, motor: MotorMetal) {
        self.visor = visor
        self.motor = motor
        pintor = PintorPlano(motor: motor, color: .bgra8Unorm, muestras: motor.muestras)
        super.init(frame: CGRect(x: 0, y: 0, width: 800, height: 600), device: motor.dispositivo)
        colorPixelFormat = .bgra8Unorm
        depthStencilPixelFormat = .invalid
        sampleCount = motor.muestras
        isPaused = true
        enableSetNeedsDisplay = true
        // El plano y lo de encima salen a la vez en la pantalla.
        presentsWithTransaction = true
        autoResizeDrawable = true
        isMultipleTouchEnabled = true
        encima.vista = self
        encima.frame = bounds
        encima.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        addSubview(encima)
        pegatinas.frame = bounds
        pegatinas.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        pegatinas.ruta = { [weak visor] in visor?.ruta ?? "" }
        pegatinas.leyendo = { [weak visor] in visor.map { $0.modo == .mover && $0.anotador == nil } ?? false }
        pegatinas.ubicar = { [weak self] p in
            guard let self else { return nil }
            return self.pegatinas.convert(self.aVista(PuntoPlano(x: p.x, y: p.y)), from: self)
        }
        pegatinas.situar = { [weak self] q in
            guard let self else { return nil }
            let d = self.aDibujo(self.convert(q, from: self.pegatinas))
            return (0, d.x, d.y)
        }
        addSubview(pegatinas)

        mover.addTarget(self, action: #selector(alMover(_:)))
        herramienta.addTarget(self, action: #selector(alArrastrarHerramienta(_:)))
        herramienta.maximumNumberOfTouches = 1
        pellizco.addTarget(self, action: #selector(alPellizcar(_:)))
        apuntar.addTarget(self, action: #selector(alApuntar(_:)))
        apuntar.minimumPressDuration = 0
        apuntar.allowableMovement = .greatestFiniteMagnitude
        dobleToque.addTarget(self, action: #selector(alDobleToque(_:)))
        dobleToque.numberOfTapsRequired = 2
        toqueBarras.addTarget(self, action: #selector(alTocarBarras(_:)))
        toqueBarras.require(toFail: dobleToque)
        for g in [mover, herramienta, pellizco, apuntar, dobleToque, toqueBarras] as [UIGestureRecognizer] {
            g.delegate = self
            g.delaysTouchesEnded = false
            addGestureRecognizer(g)
        }
        // Con raton o trackpad, la rueda mueve el plano.
        mover.allowedScrollTypesMask = .continuous
        // Las coordenadas de Civil 3D bajo el puntero (Mac 7451efc).
        addGestureRecognizer(UIHoverGestureRecognizer(target: self, action: #selector(alPasar(_:))))
        reloj.alPararse = { [weak self] in
            // Vence en la cola principal (`RelojFormaRapida.conDispatch`).
            MainActor.assumeIsolated { self?.alPararse() }
        }
        // El doble toque del Pencil (o apretarlo): goma y vuelta.
        let lapiz = UIPencilInteraction()
        lapiz.delegate = self
        addInteraction(lapiz)
        visor.vista = self
        try? pintor.preparar()
        actualizarGestos()
    }

    @available(*, unavailable)
    required init(coder: NSCoder) { fatalError("init(coder:) no se usa") }

    /// Pinta otra vez (y lo de encima).
    func repintar() {
        setNeedsDisplay()
        encima.pintarDeNuevo()
    }

    /// Al mover la camara con los dedos. **Un solo cuadro por refresco**: el
    /// pellizco y el arrastre llegan los dos en cada uno, y pintar con cada
    /// uno ensenaba el plano a medio mover (vibraba). Lo de encima, si es
    /// costoso de pintar, acompana estirado y se rehace al soltar.
    private func repintarYa() {
        setNeedsDisplay()
        encima.seguir()
    }

    /// Pixeles por punto de la pantalla.
    var escala: Double {
        bounds.width > 0 && drawableSize.width > 0 ? Double(drawableSize.width) / Double(bounds.width) : Double(contentScaleFactor)
    }

    var anchoPx: Double { drawableSize.width > 0 ? Double(drawableSize.width) : Double(bounds.width * contentScaleFactor) }
    var altoPx: Double { drawableSize.height > 0 ? Double(drawableSize.height) : Double(bounds.height * contentScaleFactor) }

    /// El punto del dibujo bajo un punto de la vista (y hacia abajo).
    func aDibujo(_ p: CGPoint) -> PuntoPlano {
        camara.aDibujo(x: Double(p.x) * escala, y: Double(bounds.height - p.y) * escala, ancho: anchoPx, alto: altoPx)
    }

    /// El punto de la vista (y hacia abajo) de un punto del dibujo.
    func aVista(_ p: PuntoPlano) -> CGPoint {
        let q = camara.aPixel(p, ancho: anchoPx, alto: altoPx)
        let e = escala
        return CGPoint(x: q.x / e, y: bounds.height - q.y / e)
    }

    func alLlegarElPlano() {
        if pegatinas.nucleo == nil, let n = visor.nucleo {
            pegatinas.nucleo = n
            pegatinas.recargar()
        }
        encuadrado = false
        encuadrar()
    }

    func encuadrar() {
        pararInercia()
        guard let d = visor.datos, bounds.width > 0, bounds.height > 0 else { return }
        // El plano entero a la izquierda del riel, que si no lo tapa.
        let riel = 60 * anchoPx / bounds.width
        camara = CamaraPlano.encuadrar(d.resumen.cajaUtil, ancho: anchoPx - riel, alto: altoPx)
        camara.centroX += riel / 2 * camara.px
        encuadrado = true
        repintar()
    }

    /// Mira a `(centroX, centroY)` con `ancho` del dibujo a lo ancho.
    func mirar(centroX: Double, centroY: Double, ancho: Double) {
        guard anchoPx > 0, ancho > 0 else { return }
        pararInercia()
        camara = CamaraPlano(centroX: centroX, centroY: centroY, px: ancho / anchoPx)
        encuadrado = true
        repintar()
    }

    func cambioDeModo() {
        // Salir de medir con una regla puesta la guarda.
        if cadena.count >= 2 { terminarCadena() }
        soltarMira()
        cadena = []
        marcoEnCurso = nil
        visor.ponerMedida(ayuda(), puntos: 0)
        actualizarGestos()
        repintar()
    }

    func cambioDeUnidad() {
        actualizarMedida()
        repintar()
    }

    func alCambiarAnotar() {
        cancelarTrazo()
        ajustarTeclado()
        seguirAnotador()
        actualizarGestos()
        repintar()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        encima.colocar(en: bounds)
        if !encuadrado { encuadrar() }
        // Una zona pedida antes de que la vista tuviera tamano.
        visor.aplicarZonaPendiente()
        seguirAnotador()
        repintar()
    }

    // MARK: Pintar

    private var texturaDelVelo: (MTLTexture, Bool, Bool)?

    /// El satelite, debajo de todo: cada cuadro con su trozo de tesela y,
    /// encima, el velo del color del fondo para que se lean las rayas.
    private func pintarSatelite(_ x: ExtrasDelPlano, oscuro: Bool, en enc: MTLRenderCommandEncoder) {
        let v = VistaDelPlanoSatelite(ancho: UInt32(max(anchoPx, 1)), alto: UInt32(max(altoPx, 1)),
                                      centroX: camara.centroX, centroY: camara.centroY, px: camara.px,
                                      sistema: x.sistema, datum: x.datum, unidades: visor.unidadesDelMapa)
        let f = visor.satelite.capa.fondoDelPlano(v: v)
        do {
            for c in f.cuadros {
                guard let t = visor.satelite.textura(c.ruta, dispositivo: motor.dispositivo) else { continue }
                try OrtofotoMetal.pintar(t, esquinas: c.esquinas, camara: camara, ancho: anchoPx, alto: altoPx,
                                         opacidad: 1, motor: motor, color: colorPixelFormat, muestras: sampleCount,
                                         uv: c.uv, en: enc)
            }
            if visor.veloSatelite, let velo = velo(oscuro) {
                let (w, h) = (anchoPx * camara.px / 2, altoPx * camara.px / 2)
                let (cx, cy) = (camara.centroX, camara.centroY)
                try OrtofotoMetal.pintar(velo, esquinas: [cx - w, cy + h, cx + w, cy + h, cx + w, cy - h, cx - w, cy - h],
                                         camara: camara, ancho: anchoPx, alto: altoPx, opacidad: veloDeSatelite(),
                                         motor: motor, color: colorPixelFormat, muestras: sampleCount, en: enc)
            }
        } catch {
            NSLog("PixPin planos: satelite: \(error)")
        }
        visor.satelite.trasPintar(pendientes: f.pendientes, sinRed: f.sinRed)
    }

    /// Un pixel del color del fondo (claro u oscuro), para el velo.
    private func velo(_ oscuro: Bool) -> MTLTexture? {
        let negro = oscuro && NegroPuro.activo
        if let (t, o, n) = texturaDelVelo, o == oscuro, n == negro { return t }
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: 1, height: 1, mipmapped: false)
        d.usage = .shaderRead
        guard let t = motor.dispositivo.makeTexture(descriptor: d) else { return nil }
        var p: [UInt8] = negro ? [0, 0, 0, 255] : oscuro ? [31, 31, 34, 255] : [255, 255, 255, 255]
        t.replace(region: MTLRegionMake2D(0, 0, 1, 1), mipmapLevel: 0, withBytes: &p, bytesPerRow: 4)
        texturaDelVelo = (t, oscuro, negro)
        return t
    }

    override func draw(_ rect: CGRect) {
        let oscuro = visor.oscuro
        clearColor = TonoDelVisor.metal(oscuro ? TonoDelVisor.oscuro : .white)
        guard let pasada = currentRenderPassDescriptor, let dibujable = currentDrawable,
              let cb = motor.cola.makeCommandBuffer(),
              let enc = cb.makeRenderCommandEncoder(descriptor: pasada) else { return }
        if let d = visor.datos {
            // La ortofoto, debajo del plano (Windows `gpu_orto`, Mac 7451efc).
            if visor.verOrtofoto, let o = visor.ortofoto {
                do {
                    try OrtofotoMetal.pintar(o.textura, esquinas: o.esquinas, camara: camara, ancho: anchoPx, alto: altoPx,
                                             opacidad: Float(visor.opacidadOrtofoto), motor: motor,
                                             color: colorPixelFormat, muestras: sampleCount, en: enc)
                } catch {
                    NSLog("PixPin planos: ortofoto: \(error)")
                }
            }
            if visor.verSatelite, let x = visor.extras { pintarSatelite(x, oscuro: oscuro, en: enc) }
            do {
                try pintor.pintar(d, visibles: visor.visibles, camara: camara, ancho: anchoPx, alto: altoPx,
                                  oscuro: oscuro, grosor: PintorPlano.grosor(escala: escala), en: enc)
            } catch {
                NSLog("PixPin planos: \(error)")
            }
        }
        enc.endEncoding()
        // Con `presentsWithTransaction`, en este orden.
        cb.commit()
        cb.waitUntilScheduled()
        dibujable.present()
    }

    // MARK: Gestos

    /// Que gesto atiende que segun el modo: moviendo, uno o dos dedos mueven;
    /// midiendo o marcando, un dedo es la herramienta y dos mueven;
    /// anotando, el lapiz pinta (fuera de los gestos) y dos dedos mueven.
    private func actualizarGestos() {
        let dedos: [NSNumber] = [NSNumber(value: UITouch.TouchType.direct.rawValue),
                                 NSNumber(value: UITouch.TouchType.indirectPointer.rawValue),
                                 NSNumber(value: UITouch.TouchType.indirect.rawValue)]
        let todos = dedos + [NSNumber(value: UITouch.TouchType.pencil.rawValue)]
        let anotando = visor.anotando
        for g in [mover, herramienta, pellizco, apuntar, dobleToque, toqueBarras] as [UIGestureRecognizer] {
            g.allowedTouchTypes = anotando ? dedos : todos
        }
        toqueBarras.isEnabled = visor.modo == .mover && !anotando
        // Anotando sin Pencil, un dedo pinta: mover pide dos.
        let unDedoMueve = visor.modo == .mover && !(anotando && !visor.vistoLapiz)
        mover.minimumNumberOfTouches = unDedoMueve ? 1 : 2
        mover.maximumNumberOfTouches = 2
        herramienta.isEnabled = visor.modo == .marco && !anotando
        apuntar.isEnabled = visor.modo == .medir && !anotando
        dobleToque.isEnabled = !(anotando && !visor.vistoLapiz)
    }

    func gestureRecognizer(_ g: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith otro: UIGestureRecognizer) -> Bool {
        // Pellizcar y mover a la vez (el plano sigue a los dos dedos). La
        // mira empieza al tocar: no puede quitarles el sitio a los demas.
        (g === pellizco && otro === mover) || (g === mover && otro === pellizco) || g === apuntar || otro === apuntar
    }

    func gestureRecognizer(_ g: UIGestureRecognizer, shouldReceive t: UITouch) -> Bool {
        if g === apuntar { conDedo = t.type == .direct }
        return true
    }

    // MARK: Inercia

    private func seguirSolo(_ v: CGPoint) {
        pararInercia()
        guard hypot(v.x, v.y) > 120, !UIAccessibility.isReduceMotionEnabled else { return terminarGesto() }
        let r = CADisplayLink(target: self, selector: #selector(pasoDeInercia(_:)))
        inercia = (r, v, CACurrentMediaTime())
        r.add(to: .main, forMode: .common)
    }

    @objc private func pasoDeInercia(_ r: CADisplayLink) {
        guard var i = inercia else { return r.invalidate() }
        let ahora = CACurrentMediaTime(), dt = min(ahora - i.antes, 0.05)
        i.antes = ahora
        // El freno de las listas de iOS, un poco mas fuerte.
        let k = CGFloat(pow(0.995, dt * 1000))
        i.v = CGPoint(x: i.v.x * k, y: i.v.y * k)
        guard hypot(i.v.x, i.v.y) > 18, window != nil else { pararInercia(); return terminarGesto() }
        inercia = i
        visor.quietud.movido()
        camara = camara.mover(dx: Double(i.v.x) * dt * escala, dy: -Double(i.v.y) * dt * escala)
        repintarYa()
    }

    private func pararInercia() {
        inercia?.reloj.invalidate()
        inercia = nil
    }

    /// Ya quieto: lo de encima, pintado a su tamano.
    private func terminarGesto() { encima.pintarDeNuevo() }

    /// Acercar `factor` dejando quieto el punto `p` de la vista.
    private func zoom(_ factor: Double, en p: CGPoint) {
        camara = camara.zoom(factor, x: Double(p.x) * escala, y: Double(bounds.height - p.y) * escala,
                             ancho: anchoPx, alto: altoPx)
        encuadrado = true
        repintarYa()
    }

    /// Las coordenadas bajo el puntero (trackpad o raton) o el dedo.
    @objc private func alPasar(_ g: UIHoverGestureRecognizer) {
        guard visor.verCoordenadas, visor.datos != nil else { return }
        visor.ponerCoordenadas(de: aDibujo(g.location(in: self)))
    }

    @objc private func alMover(_ g: UIPanGestureRecognizer) {
        visor.quietud.mueve(g)
        if visor.verCoordenadas, visor.datos != nil { visor.ponerCoordenadas(de: aDibujo(g.location(in: self))) }
        let p = g.translation(in: self)
        switch g.state {
        case .began:
            pararInercia()
            cancelarMira()
            ultimoMover = p
            dedosMover = g.numberOfTouches
        case .changed:
            // Al poner o quitar un dedo el centro salta: no se mueve.
            if g.numberOfTouches != dedosMover {
                dedosMover = g.numberOfTouches
                ultimoMover = p
                return
            }
            let a = ultimoMover ?? p
            // La y de la pantalla baja; la de la camara sube.
            camara = camara.mover(dx: Double(p.x - a.x) * escala, dy: -Double(p.y - a.y) * escala)
            ultimoMover = p
            encuadrado = true
            repintarYa()
        default:
            ultimoMover = nil
            // La rueda del trackpad ya trae su propia inercia.
            if g.state == .ended, dedosMover == 1 { seguirSolo(g.velocity(in: self)) } else { terminarGesto() }
        }
    }

    @objc private func alPellizcar(_ g: UIPinchGestureRecognizer) {
        visor.quietud.mueve(g)
        switch g.state {
        case .began:
            pararInercia()
            cancelarMira()
        case .changed:
            break
        default:
            return terminarGesto()
        }
        // Al levantar un dedo, el centro salta al que queda: eso no es zoom.
        let factor = Double(g.scale)
        g.scale = 1
        guard g.numberOfTouches >= 2, factor.isFinite, factor > 0 else { return }
        zoom(factor, en: g.location(in: self))
    }

    @objc private func alDobleToque(_ g: UITapGestureRecognizer) {
        if visor.modo == .medir {
            // El primer toque del doble ya puso su punto: se guarda la cota.
            terminarCadena()
        } else {
            encuadrar()
        }
    }

    /// Un toque moviendo: esconde o trae las barras.
    @objc private func alTocarBarras(_ g: UITapGestureRecognizer) {
        visor.barrasALaVista.toggle()
    }

    /// **Apuntar para medir.** Con el dedo, la mira sale a un lado de el; con
    /// el lapiz o el puntero, debajo. Posarse en el asa de un punto lo coge
    /// para moverlo; si no, al soltar se pone uno nuevo.
    @objc private func alApuntar(_ g: UILongPressGestureRecognizer) {
        guard visor.modo == .medir, visor.datos != nil else { return }
        let p = g.location(in: self)
        switch g.state {
        case .began:
            asa = conDedo ? Self.asaBajo(p, puntos: cadena.map { aVista($0) }) : nil
            if let k = asa {
                let q = aVista(cadena[k])
                desvioDelAsa = CGSize(width: q.x - p.x, height: q.y - p.y)
            } else {
                desvioDelAsa = conDedo ? Self.apartado : .zero
            }
            tacto.prepare()
            apunta(p)
        case .changed:
            apunta(p)
        case .ended:
            guard mira != nil else { return }
            apunta(p)
            if let m = mira {
                let q = PuntoPlano(x: m.x, y: m.y)
                if let k = asa, cadena.indices.contains(k) {
                    cadena[k] = q
                } else if cadena.last != q, CACurrentMediaTime() - cadenaTerminada > 0.15 {
                    // (El segundo toque del doble, que acaba de guardar, no.)
                    cadena.append(q)
                }
            }
            soltarMira()
        default:
            soltarMira()
        }
        encima.pintarDeNuevo()
    }

    private func apunta(_ p: CGPoint) {
        let antes = mira?.tipo ?? .libre
        dedo = conDedo ? p : nil
        let m = enganche(CGPoint(x: p.x + desvioDelAsa.width, y: p.y + desvioDelAsa.height))
        mira = m
        if m.tipo != antes, m.tipo != .libre { tacto.selectionChanged() }
        actualizarMedida()
    }

    #if targetEnvironment(simulator)
    /// La regla a medias con el dedo puesto, para las capturas.
    func medirDePrueba(_ puntos: [PuntoPlano], mira q: PuntoPlano) {
        conDedo = true
        cadena = puntos
        mira = Enganche(x: q.x, y: q.y, tipo: .punto)
        dedo = Self.asaDe(aVista(q))
        actualizarMedida()
        encima.pintarDeNuevo()
    }
    #endif

    /// Fuera la mira (al soltar, o si entra otro dedo para mover el plano).
    private func soltarMira() {
        guard mira != nil || dedo != nil || asa != nil else { return }
        mira = nil
        dedo = nil
        asa = nil
        actualizarMedida()
        encima.pintarDeNuevo()
    }

    /// Entra otro dedo: era para mover el plano, y ese toque ya no apunta.
    private func cancelarMira() {
        guard apuntar.isEnabled else { return }
        apuntar.isEnabled = false
        apuntar.isEnabled = true
        soltarMira()
    }

    /// El asa de un punto: donde iria el dedo para tenerlo en la mira.
    nonisolated static func asaDe(_ p: CGPoint) -> CGPoint {
        CGPoint(x: p.x - apartado.width, y: p.y - apartado.height)
    }

    /// El punto cuya asa esta bajo `p` (el mas cercano), si hay.
    nonisolated static func asaBajo(_ p: CGPoint, puntos: [CGPoint]) -> Int? {
        puntos.enumerated()
            .map { ($0.offset, hypot(asaDe($0.element).x - p.x, asaDe($0.element).y - p.y)) }
            .filter { $0.1 <= radioDelAsa }
            .min { $0.1 < $1.1 }?.0
    }

    /// La cadena como se ve ahora: con el punto que se mueve o el que se pone.
    var cadenaViva: [PuntoPlano] {
        guard let m = mira, visor.modo == .medir else { return cadena }
        let q = PuntoPlano(x: m.x, y: m.y)
        var puntos = cadena
        if let k = asa, puntos.indices.contains(k) {
            puntos[k] = q
        } else if puntos.last != q {
            puntos.append(q)
        }
        return puntos
    }

    /// Un dedo marcando: el marco de la esquina de inicio al dedo.
    @objc private func alArrastrarHerramienta(_ g: UIPanGestureRecognizer) {
        guard visor.datos != nil, visor.modo == .marco else { return }
        let p = g.location(in: self)
        switch g.state {
        case .began:
            // Desde donde empezo el dedo, no desde donde se reconocio.
            let t = g.translation(in: self)
            let m = enganche(CGPoint(x: p.x - t.x, y: p.y - t.y))
            let q = PuntoPlano(x: m.x, y: m.y)
            marcoEnCurso = (q, q)
        case .changed:
            guard let a = marcoEnCurso?.0 else { return }
            let m = enganche(p)
            mira = m
            marcoEnCurso = (a, PuntoPlano(x: m.x, y: m.y))
        case .ended:
            if case let (a, b)? = marcoEnCurso {
                let c = CajaPlano(x0: min(a.x, b.x), y0: min(a.y, b.y), x1: max(a.x, b.x), y1: max(a.y, b.y))
                // Un toque sin arrastrar no es un marco.
                if (c.x1 - c.x0) / camara.px > 8 && (c.y1 - c.y0) / camara.px > 8 { visor.anadirMarco(c) }
            }
            marcoEnCurso = nil
            mira = nil
        default:
            marcoEnCurso = nil
            mira = nil
        }
        encima.pintarDeNuevo()
    }

    /// El enganche de la regla en `p` (a 20 puntos de la pantalla con el
    /// dedo, que es menos preciso; a 14 con el lapiz o el puntero).
    private func enganche(_ p: CGPoint) -> Enganche {
        let d = aDibujo(p)
        guard let plano = visor.datos?.plano else { return Enganche(x: d.x, y: d.y, tipo: .libre) }
        let radio = (conDedo && visor.modo == .medir ? 20 : 14) * escala * camara.px
        // La perpendicular, desde el punto de antes.
        let desde: PuntoPlano?
        if let k = asa { desde = k > 0 ? cadena[k - 1] : nil } else { desde = cadena.last }
        return plano.enganchar(x: d.x, y: d.y, radio: radio, desde: desde)
    }

    private func ayuda() -> String {
        switch visor.modo {
        case .medir: "Posa el dedo, lleva la mira al punto y suelta"
        case .marco: "Arrastra para poner un marco"
        case .mover: ""
        }
    }

    private func actualizarMedida() {
        let puntos = cadenaViva
        guard puntos.count >= 2 else {
            visor.ponerMedida(ayuda(), puntos: cadena.count)
            return
        }
        var total = 0.0
        for (a, b) in zip(puntos, puntos.dropFirst()) { total += hypot(b.x - a.x, b.y - a.y) }
        let ultimo = hypot(puntos[puntos.count - 1].x - puntos[puntos.count - 2].x,
                           puntos[puntos.count - 1].y - puntos[puntos.count - 2].y)
        visor.ponerMedida(puntos.count > 2 ? "\(visor.texto(ultimo)) · total \(visor.texto(total))" : visor.texto(ultimo),
                          puntos: cadena.count)
    }

    /// Guarda la regla en curso como cota.
    func terminarCadena() {
        var puntos = cadena
        // El segundo toque de un doble toque cae casi en el mismo sitio.
        while puntos.count >= 2 {
            let a = aVista(puntos[puntos.count - 1]), b = aVista(puntos[puntos.count - 2])
            if hypot(a.x - b.x, a.y - b.y) < (conDedo ? 20 : 12) { puntos.removeLast() } else { break }
        }
        cadena = []
        cadenaTerminada = CACurrentMediaTime()
        soltarMira()
        if puntos.count >= 2 { visor.anadirCota(puntos) }
        actualizarMedida()
        encima.pintarDeNuevo()
    }

    func quitarUltimoPunto() {
        guard !cadena.isEmpty else { return }
        cadena.removeLast()
        mira = nil
        actualizarMedida()
        encima.pintarDeNuevo()
    }

    func soltarLoDeAMedias() {
        cadena = []
        mira = nil
        marcoEnCurso = nil
        actualizarMedida()
        encima.pintarDeNuevo()
    }

    // MARK: El lapiz (anotando)

    /// Unidades del dibujo por punto de la pantalla.
    var unidadesPorPunto: Double { camara.px * escala }

    private func seguirAnotador() {
        guard let a = visor.anotador, a.encaje.u > 0, unidadesPorPunto > 0 else { return }
        a.escalaDeLoNuevo(zoom: a.encaje.u / unidadesPorPunto)
    }

    /// Un punto de la vista en la capa del plano.
    private func aCapa(_ p: CGPoint, encaje e: EncajePlano) -> (x: Double, y: Double) {
        let d = aDibujo(p)
        return ((d.x - e.ceroX) / e.u, (e.ceroY - d.y) / e.u)
    }

    private func puedePintar(_ t: UITouch, _ event: UIEvent?) -> Bool {
        guard visor.anotando else { return false }
        if t.type == .pencil { return true }
        return !visor.vistoLapiz && t.type == .direct && (event?.allTouches?.count ?? 1) == 1
    }

    private func modificadores(_ evento: UIEvent?) -> UInt32 {
        guard let f = evento?.modifierFlags else { return 0 }
        var m: UInt32 = 0
        if f.contains(.shift) { m |= 1 }
        if f.contains(.alternate) { m |= 2 }
        return m
    }

    private func mandar(_ fase: FasePuntero, _ t: UITouch, _ event: UIEvent?) {
        guard let a = visor.anotador, a.encaje.u > 0, unidadesPorPunto > 0 else { return }
        let zoom = a.encaje.u / unidadesPorPunto
        let toques = (fase == .mover ? event?.coalescedTouches(for: t) : nil) ?? [t]
        let mods = modificadores(event)
        for c in toques {
            let punto = c.type == .pencil ? c.preciseLocation(in: self) : c.location(in: self)
            let q = aCapa(punto, encaje: a.encaje)
            let presion: Float? = c.type == .pencil && c.maximumPossibleForce > 0
                ? Float(c.force / c.maximumPossibleForce) : nil
            a.puntero(fase, x: q.x, y: q.y, presion: presion, modificadores: mods, zoom: zoom)
        }
        encima.pintarDeNuevo()
        // El gesto de pararse, solo trazando a mano.
        let donde = t.type == .pencil ? t.preciseLocation(in: self) : t.location(in: self)
        switch fase {
        case .pulsar:
            if HerramientaLienzo.aMano.contains(a.modelo.herramienta) {
                reloj.pulsar(en: donde, esperaMs: a.editor.esperaFormaMs())
            } else {
                reloj.soltar()
            }
        case .mover: reloj.mover(a: donde)
        default: reloj.soltar()
        }
        if fase == .pulsar || fase == .soltar {
            a.trasCambio()
            ajustarTeclado()
        }
        if fase == .soltar { atenderPeticion(a) }
    }

    /// Quieto con el lapiz: el trazo se vuelve figura.
    private func alPararse() {
        guard let a = visor.anotador, a.editor.formaRapida() else { return }
        a.trasCambio()
        encima.pintarDeNuevo()
    }

    /// **El boton de imagen** de la barra del lienzo: la foto en el centro
    /// de lo que se ve, a la escala de la vista (como en el lienzo).
    func meterImagen(_ datos: Data) {
        guard let a = visor.anotador, a.encaje.u > 0, unidadesPorPunto > 0 else { return }
        let centro = aCapa(CGPoint(x: bounds.midX, y: bounds.midY), encaje: a.encaje)
        let zoom = a.encaje.u / unidadesPorPunto
        let ancho = Float(Double(bounds.width) / zoom), alto = Float(Double(bounds.height) / zoom)
        let editor = a.editor
        Task { [weak self, weak a] in
            let hecho = await Task.detached(priority: .userInitiated) { () -> ImagenDelLienzo? in
                guard let png = ImagenPegadaLienzo.png(de: .datos(datos)) else { return nil }
                return try? editor.pegarImagen(png: png, centroX: Float(centro.x), centroY: Float(centro.y),
                                               anchoVista: ancho, altoVista: alto)
            }.value
            guard let self, let a else { return }
            guard let foto = hecho else {
                UINotificationFeedbackGenerator().notificationOccurred(.error)
                return
            }
            let url = URL(fileURLWithPath: foto.ruta)
            a.modelo.anadirFoto(foto.idObjeto, url)
            a.trasCambio()
            a.olvidarLeido()
            self.encima.pintarDeNuevo()
            if await Miniaturas.compartidas.cargar(url, lado: 2048) != nil {
                a.olvidarLeido()
                self.encima.pintarDeNuevo()
            }
        }
    }

    /// **La foto de una zona** (la herramienta «zona» del lienzo): lo que
    /// hay dentro de la caja (el plano con lo anotado), en papel; va al chat
    /// si se pidio asi o entra encima como una copia, como en el lienzo.
    private func sacarZona(_ a: AnotadorPlanoIPad, x0: Float, y0: Float, x1: Float, y1: Float) {
        guard let d = visor.datos, a.encaje.u > 0, x1 > x0, y1 > y0 else { return }
        let e = a.encaje
        // De la capa al dibujo: x = cero_x + x * u, y = cero_y - y * u.
        let region = CajaPlano(x0: e.ceroX + Double(x0) * e.u, y0: e.ceroY - Double(y1) * e.u,
                               x1: e.ceroX + Double(x1) * e.u, y1: e.ceroY - Double(y0) * e.u)
        var papel = visor.encimaParaPapel()
        papel.tinta = try? leerLienzo(a.editor.plano())
        papel.encaje = e
        guard let img = ExportarPlanoIPad.imagen(d, visibles: visor.visibles, region: region, encima: papel),
              let redonda = PintorDeHojas.enRedondo(img, papelDeNoche: false),
              let png = PintorDeHojas.png(redonda) else {
            UINotificationFeedbackGenerator().notificationOccurred(.error)
            return
        }
        if a.modelo.zonaAlChat {
            a.modelo.mandarZonaAlChat(png)
            return
        }
        let zoom = unidadesPorPunto > 0 ? Float(e.u / unidadesPorPunto) : 1
        guard let foto = try? a.editor.ponerCopiaDeZona(png: png, x0: x0, y0: y0, x1: x1, y1: y1, zoom: zoom) else {
            UINotificationFeedbackGenerator().notificationOccurred(.error)
            return
        }
        let url = URL(fileURLWithPath: foto.ruta)
        a.modelo.anadirFoto(foto.idObjeto, url)
        a.trasCambio()
        a.olvidarLeido()
        encima.pintarDeNuevo()
        Task { [weak self, weak a] in
            if await Miniaturas.compartidas.cargar(url, lado: 2048) != nil {
                a?.olvidarLeido()
                self?.encima.pintarDeNuevo()
            }
        }
    }

    /// Tras soltar con una herramienta de medir del lienzo: el cajetin que
    /// pida (calibrar, dictar la cota) o la foto de la zona.
    private func atenderPeticion(_ a: AnotadorPlanoIPad) {
        guard let peticion = a.editor.tomarPeticion() else { return }
        let editor = a.editor
        switch peticion {
        case let .zona(x0, y0, x1, y1):
            sacarZona(a, x0: x0, y0: y0, x1: x1, y1: y1)
        case .vinculo:
            break
        case let .calibrar(largoPx):
            CajetinesLienzo.calibrar(unidades: editor.unidadesDeMedida(), desde: self) { [weak self, weak a] valor, unidad in
                if editor.calibrar(largoPx: largoPx, valor: valor, unidad: unidad) {
                    a?.trasCambio()
                    self?.encima.pintarDeNuevo()
                }
            }
        case let .dictarCota(id, largo, grados, unidad):
            CajetinesLienzo.dictarCota(largo: largo, grados: grados, unidad: unidad, desde: self) { [weak self, weak a] l, g in
                if editor.dictarCota(id: id, largo: l, grados: g) {
                    a?.trasCambio()
                    self?.encima.pintarDeNuevo()
                }
            }
        }
    }

    func pencilInteraction(_ interaction: UIPencilInteraction, didReceiveTap tap: UIPencilInteraction.Tap) {
        guard visor.anotando else { return }
        visor.alternarGoma()
    }

    private func cancelarTrazo() {
        guard trazando != nil else { return }
        trazando = nil
        reloj.soltar()
        visor.anotador?.puntero(.cancelar, x: 0, y: 0, presion: nil, zoom: 1)
        encima.pintarDeNuevo()
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        super.touchesBegan(touches, with: event)
        // Un dedo encima para el plano que sigue solo.
        if inercia != nil { pararInercia(); terminarGesto() }
        guard visor.anotando else { return }
        for t in touches {
            if t.type == .pencil, !visor.vistoLapiz {
                visor.vistoLapiz = true
                actualizarGestos()
            }
            if trazando == nil, puedePintar(t, event) {
                trazando = t
                if visor.modeloAnotar?.desplegado != nil { visor.modeloAnotar?.desplegado = nil }
                mandar(.pulsar, t, event)
            } else if trazando != nil, t.type != .pencil, trazando?.type != .pencil {
                // Un segundo dedo: era para mover, no para pintar.
                cancelarTrazo()
            }
        }
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        super.touchesMoved(touches, with: event)
        guard let t = trazando, touches.contains(t) else { return }
        mandar(.mover, t, event)
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        super.touchesEnded(touches, with: event)
        guard let t = trazando, touches.contains(t) else { return }
        mandar(.soltar, t, event)
        trazando = nil
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        super.touchesCancelled(touches, with: event)
        guard let t = trazando, touches.contains(t) else { return }
        cancelarTrazo()
    }

    // MARK: El teclado (el texto del lienzo)

    private var escribiendo: Bool { visor.anotador?.editor.escribiendo() ?? false }

    override var canBecomeFirstResponder: Bool { escribiendo }

    func dejarDeEscribirAqui() {
        guard let a = visor.anotador else { return }
        _ = a.editor.terminarTexto()
        a.trasCambio()
        encima.pintarDeNuevo()
        ajustarTeclado()
    }

    /// El teclado sale mientras se escribe un texto y se va al terminar.
    func ajustarTeclado() {
        if escribiendo, !isFirstResponder {
            becomeFirstResponder()
        } else if !escribiendo, isFirstResponder {
            resignFirstResponder()
        }
    }

    var hasText: Bool { true }

    func insertText(_ text: String) {
        guard let a = visor.anotador, a.editor.escribiendo() else { return }
        let hecho = text == "\n" ? a.editor.tecla(nombre: "entrar") : a.editor.teclear(texto: text)
        if hecho {
            a.trasCambio()
            encima.pintarDeNuevo()
        }
        ajustarTeclado()
    }

    func deleteBackward() {
        guard let a = visor.anotador, a.editor.tecla(nombre: "retroceso") else { return }
        a.trasCambio()
        encima.pintarDeNuevo()
    }

    var autocorrectionType: UITextAutocorrectionType = .no
    var spellCheckingType: UITextSpellCheckingType = .no
    var smartQuotesType: UITextSmartQuotesType = .no
    var smartDashesType: UITextSmartDashesType = .no

    /// Las flechas, Inicio, Fin, Suprimir y Esc del teclado fisico mientras
    /// se escribe.
    override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        var usadas = false
        // ⌃RePág / ⌃AvPág: la presentacion de antes o la de despues (como las
        // pestanas de AutoCAD; Windows y el Mac igual).
        for p in presses {
            guard let k = p.key, k.modifierFlags.contains(.control), !visor.presentaciones.isEmpty,
                  k.keyCode == .keyboardPageUp || k.keyCode == .keyboardPageDown else { continue }
            visor.otraPresentacion(k.keyCode == .keyboardPageUp ? -1 : 1)
            usadas = true
        }
        // Sin presentaciones, las otras vistas del modelo de Revit (Mac 6366624).
        for p in presses where visor.presentaciones.isEmpty {
            guard let k = p.key, k.modifierFlags.contains(.control), let v = visor.vistasDelModelo,
                  k.keyCode == .keyboardPageUp || k.keyCode == .keyboardPageDown else { continue }
            v.abrirVecina(k.keyCode == .keyboardPageUp ? -1 : 1)
            usadas = true
        }
        if let a = visor.anotador, a.editor.escribiendo() {
            for p in presses {
                guard let k = p.key else { continue }
                let nombre: String? = switch k.keyCode {
                case .keyboardLeftArrow: "izquierda"
                case .keyboardRightArrow: "derecha"
                case .keyboardHome: "inicio"
                case .keyboardEnd: "fin"
                case .keyboardDeleteForward: "suprimir"
                case .keyboardEscape: "escape"
                default: nil
                }
                if let nombre {
                    usadas = true
                    if a.editor.tecla(nombre: nombre) { a.trasCambio() }
                }
            }
            encima.pintarDeNuevo()
            ajustarTeclado()
        }
        if !usadas { super.pressesBegan(presses, with: event) }
    }

    /// Lo que se ve ahora, en el dibujo (para imprimir sin marcos).
    func cajaVisible() -> CajaPlano {
        let mx = anchoPx / 2 * camara.px, my = altoPx / 2 * camara.px
        return CajaPlano(x0: camara.centroX - mx, y0: camara.centroY - my, x1: camara.centroX + mx, y1: camara.centroY + my)
    }
}

extension VistaPlanoMetal: SujetaMarcas {
    func clavador() -> @MainActor ([CGPoint]) -> [Punto3d] {
        let (c, e, w, h, alto) = (camara, escala, anchoPx, altoPx, bounds.height)
        return { v in
            v.map { q in
                let d = c.aDibujo(x: Double(q.x) * e, y: Double(alto - q.y) * e, ancho: w, alto: h)
                return Punto3d(x: d.x, y: d.y, z: 0)
            }
        }
    }

    func enVista(_ p: Punto3d) -> CGPoint? { aVista(PuntoPlano(x: p.x, y: p.y)) }

    func correr(_ d: CGVector) -> Bool {
        pararInercia()
        let c0 = camara, e = escala
        Task { @MainActor [weak self] in
            for i in 1 ... 18 {
                // Si lo mueve el usuario, manda el.
                guard let self, self.ultimoMover == nil else { return }
                let t = Double(i) / 18, s = t * t * (3 - 2 * t)
                self.camara = c0.mover(dx: Double(d.dx) * e * s, dy: -Double(d.dy) * e * s)
                self.repintar()
                try? await Task.sleep(for: .milliseconds(16))
            }
        }
        return true
    }
}

// MARK: - Lo de encima

/// **Lo que va encima del plano**, con Core Graphics: lo anotado con el
/// lapiz, las cotas (naranja, como Windows y Android), los marcos para
/// imprimir (azul), la regla en curso y la mira del enganche. No recibe los
/// toques: los atiende la vista de Metal.
final class CapaEncimaPlano: UIView {
    weak var vista: VistaPlanoMetal?

    static let naranja = UIColor(red: 1, green: 0x8A / 255.0, blue: 0, alpha: 1)
    static let azul = UIColor(red: 0x3D / 255.0, green: 0x8B / 255.0, blue: 1, alpha: 1)

    override init(frame: CGRect) {
        super.init(frame: frame)
        isOpaque = false
        backgroundColor = .clear
        isUserInteractionEnabled = false
        contentMode = .redraw
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) no se usa") }

    /// La camara con que se pinto y lo que costo.
    private var pintada: CamaraPlano?
    private var coste: CFTimeInterval = 0

    /// A pintar en su sitio y a su tamano.
    func pintarDeNuevo() {
        if transform != .identity { transform = .identity }
        setNeedsDisplay()
    }

    /// Al cambiar la vista de tamano (con una transformacion puesta, el
    /// marco no se puede tocar).
    func colocar(en r: CGRect) {
        transform = .identity
        if frame != r { frame = r }
    }

    /// **Seguir a la camara durante un gesto.** Lo ligero se pinta otra vez;
    /// lo que cuesta (mucha tinta) se mueve y se estira con el plano, y se
    /// rehace si ya se nota (muy estirado o falta un trozo del borde).
    func seguir() {
        guard coste > 0.004, let v = vista, let c = pintada, bounds.width > 0,
              let t = Self.acompanar(de: c, a: v.camara, centro: v.aVista(PuntoPlano(x: c.centroX, y: c.centroY)),
                                     en: bounds.size) else { return pintarDeNuevo() }
        transform = t
    }

    /// Lo que mueve y estira lo pintado con `c0` para verse como con `c1`;
    /// `centro`, donde queda ahora el centro de entonces. Nil: rehacerlo.
    nonisolated static func acompanar(de c0: CamaraPlano, a c1: CamaraPlano, centro: CGPoint, en t: CGSize) -> CGAffineTransform? {
        guard c0.px > 0, c1.px > 0 else { return nil }
        let s = CGFloat(c0.px / c1.px)
        let dx = centro.x - t.width / 2, dy = centro.y - t.height / 2
        guard s > 0.75, s < 1.5, abs(dx) < t.width / 4, abs(dy) < t.height / 4 else { return nil }
        return CGAffineTransform(a: s, b: 0, c: 0, d: s, tx: dx, ty: dy)
    }

    override func draw(_ rect: CGRect) {
        guard let v = vista, let ctx = UIGraphicsGetCurrentContext() else { return }
        let visor = v.visor
        let desde = CACurrentMediaTime()
        pintada = v.camara
        defer { coste = CACurrentMediaTime() - desde }
        if let a = visor.anotador {
            // Anotando, la capa entera (tambien las cotas y los marcos) la
            // pinta el lienzo.
            let s = v.unidadesPorPunto
            guard a.encaje.u > 0, s > 0 else { return }
            let t = PintorTintaPlano.transformacion(camara: v.camara, s: s, encaje: a.encaje, tamano: bounds.size)
            let origen = CGPoint.zero.applying(t.inverted())
            a.releer(origen: origen, zoom: a.encaje.u / s, tamano: bounds.size)
            if let l = a.leido {
                pintarCapa(l, a.encaje, v, ctx, imagen: a.modelo.imagenes(escala: CGFloat(a.encaje.u / s) * contentScaleFactor))
            }
            return
        }
        if let t = visor.tinta, let e = visor.encaje { pintarCapa(t, e, v, ctx) }
        // El texto hallado: un recuadro amarillo girado como el texto.
        if let h = visor.hallado {
            var esquinas = stride(from: 0, to: h.recuadro.count - 1, by: 2).map {
                v.aVista(PuntoPlano(x: h.recuadro[$0], y: h.recuadro[$0 + 1]))
            }
            if esquinas.count != 4 {
                let p = v.aVista(PuntoPlano(x: h.x, y: h.y))
                let alto = CGFloat(h.alto / v.unidadesPorPunto), ancho = alto * CGFloat(max(h.texto.count, 1)) * 0.6
                esquinas = [p, CGPoint(x: p.x + ancho, y: p.y), CGPoint(x: p.x + ancho, y: p.y - alto), CGPoint(x: p.x, y: p.y - alto)]
            }
            let marca = CGMutablePath()
            marca.addLines(between: RecuadroDeTexto.conAire(esquinas))
            marca.closeSubpath()
            ctx.setFillColor(UIColor.systemYellow.withAlphaComponent(0.25).cgColor)
            ctx.addPath(marca)
            ctx.fillPath()
            ctx.setStrokeColor(UIColor.systemOrange.cgColor)
            ctx.setLineWidth(2)
            ctx.setLineJoin(.round)
            ctx.addPath(marca)
            ctx.strokePath()
        }
        // Los marcos para imprimir, con su numero abajo a la izquierda.
        ctx.setLineWidth(1.2)
        ctx.setStrokeColor(CapaEncimaPlano.azul.cgColor)
        ctx.setLineDash(phase: 0, lengths: [6, 4])
        for m in visor.anotado.marcos { ctx.stroke(self.rect(v, m)) }
        if case let (a, b)? = v.marcoEnCurso {
            ctx.stroke(self.rect(v, CajaPlano(x0: min(a.x, b.x), y0: min(a.y, b.y), x1: max(a.x, b.x), y1: max(a.y, b.y))))
        }
        ctx.setLineDash(phase: 0, lengths: [])
        for (i, m) in visor.anotado.marcos.enumerated() {
            let r = self.rect(v, m)
            let t = "\(i + 1)" as NSString
            let atr: [NSAttributedString.Key: Any] = [.font: UIFont.systemFont(ofSize: 10, weight: .semibold),
                                                      .foregroundColor: UIColor.white]
            let tam = t.size(withAttributes: atr)
            let caja = CGRect(x: r.minX, y: r.maxY - 16, width: max(16, tam.width + 6), height: 16)
            ctx.setFillColor(CapaEncimaPlano.azul.cgColor)
            ctx.fill(caja)
            t.draw(at: CGPoint(x: caja.midX - tam.width / 2, y: caja.midY - tam.height / 2), withAttributes: atr)
        }
        // Las cotas guardadas y la regla en curso.
        for (k, c) in visor.anotado.cotas.enumerated() {
            cadena(v, c.puntos, textos: k < visor.etiquetas.count ? visor.etiquetas[k] : [], ctx: ctx)
        }
        let puntos = v.cadenaViva
        if !puntos.isEmpty {
            if v.conDedo { asas(v, ctx) }
            let textos = zip(puntos, puntos.dropFirst()).map { a, b in visor.texto(hypot(b.x - a.x, b.y - a.y)) }
            cadena(v, puntos, textos: textos, ctx: ctx)
        }
        guard let m = v.mira, visor.modo != .mover else { return }
        let p = v.aVista(PuntoPlano(x: m.x, y: m.y))
        if visor.modo == .medir { reticula(p, dedo: v.dedo, enganchada: m.tipo != .libre, ctx) }
        pintarMira(p, m.tipo, ctx)
    }

    /// La capa del lienzo en su sitio, con la camara del plano y el pintor
    /// del lienzo (formas, flechas, textos, imagenes...).
    private func pintarCapa(_ l: LienzoLeido, _ e: EncajePlano, _ v: VistaPlanoMetal, _ ctx: CGContext,
                            imagen: @escaping (UInt64) -> CGImage? = { _ in nil }) {
        let s = v.unidadesPorPunto
        guard e.u > 0, s > 0 else { return }
        let t = PintorTintaPlano.transformacion(camara: v.camara, s: s, encaje: e, tamano: bounds.size)
        ctx.saveGState()
        ctx.concatenate(t)
        PintorLienzo(lienzo: l, imagen: imagen).pintar(en: ctx, limites: bounds.applying(t.inverted()))
        ctx.restoreGState()
    }

    private func rect(_ v: VistaPlanoMetal, _ c: CajaPlano) -> CGRect {
        let a = v.aVista(PuntoPlano(x: c.x0, y: c.y0)), b = v.aVista(PuntoPlano(x: c.x1, y: c.y1))
        return CGRect(x: min(a.x, b.x), y: min(a.y, b.y), width: abs(b.x - a.x), height: abs(b.y - a.y))
    }

    /// Una cadena de cotas: la raya, sus puntos y cada medida en su tramo.
    private func cadena(_ v: VistaPlanoMetal, _ puntos: [PuntoPlano], textos: [String], ctx: CGContext) {
        let q = puntos.map { v.aVista($0) }
        guard q.count >= 2 else {
            if let p = q.first { marca(p, ctx) }
            return
        }
        ctx.setStrokeColor(CapaEncimaPlano.naranja.cgColor)
        ctx.setLineWidth(1.5)
        ctx.addLines(between: q)
        ctx.strokePath()
        for p in q { marca(p, ctx) }
        let atributos: [NSAttributedString.Key: Any] = [
            .font: UIFont.monospacedDigitSystemFont(ofSize: 12, weight: .semibold),
            .foregroundColor: UIColor.white,
            .backgroundColor: CapaEncimaPlano.naranja.withAlphaComponent(0.9),
        ]
        for (i, t) in textos.enumerated() where i + 1 < q.count {
            let m = CGPoint(x: (q[i].x + q[i + 1].x) / 2, y: (q[i].y + q[i + 1].y) / 2)
            let s = NSAttributedString(string: " \(t) ", attributes: atributos)
            let tam = s.size()
            s.draw(at: CGPoint(x: m.x - tam.width / 2, y: m.y - tam.height - 3))
        }
    }

    /// **La mira de medir**: una cruz fina en su redondel, verde si engancha
    /// y naranja si va suelta, y la raya tenue que la une con el dedo.
    private func reticula(_ p: CGPoint, dedo: CGPoint?, enganchada: Bool, _ ctx: CGContext) {
        let color = enganchada ? UIColor.systemGreen : CapaEncimaPlano.naranja
        ctx.saveGState()
        if let d = dedo {
            ctx.setStrokeColor(color.withAlphaComponent(0.35).cgColor)
            ctx.setLineWidth(1)
            ctx.addLines(between: [p, d])
            ctx.strokePath()
        }
        let r: CGFloat = 13
        for (ancho, c) in [(CGFloat(3.5), UIColor.white.withAlphaComponent(0.7)), (1.5, color)] {
            ctx.setStrokeColor(c.cgColor)
            ctx.setLineWidth(ancho)
            ctx.strokeEllipse(in: CGRect(x: p.x - r, y: p.y - r, width: 2 * r, height: 2 * r))
            for (dx, dy) in [(CGFloat(1), CGFloat(0)), (-1, 0), (0, 1), (0, -1)] {
                ctx.addLines(between: [CGPoint(x: p.x + dx * 4, y: p.y + dy * 4), CGPoint(x: p.x + dx * (r + 7), y: p.y + dy * (r + 7))])
            }
            ctx.strokePath()
        }
        ctx.setFillColor(color.cgColor)
        ctx.fillEllipse(in: CGRect(x: p.x - 1.5, y: p.y - 1.5, width: 3, height: 3))
        ctx.restoreGState()
    }

    /// Las asas de los puntos ya puestos: por ellas se cogen sin taparlos.
    private func asas(_ v: VistaPlanoMetal, _ ctx: CGContext) {
        ctx.saveGState()
        for q in v.cadena {
            let p = v.aVista(q), a = VistaPlanoMetal.asaDe(p)
            ctx.setStrokeColor(CapaEncimaPlano.naranja.withAlphaComponent(0.4).cgColor)
            ctx.setLineWidth(1)
            ctx.addLines(between: [p, a])
            ctx.strokePath()
            let r = CGRect(x: a.x - 9, y: a.y - 9, width: 18, height: 18)
            ctx.setFillColor(CapaEncimaPlano.naranja.withAlphaComponent(0.25).cgColor)
            ctx.fillEllipse(in: r)
            ctx.setStrokeColor(CapaEncimaPlano.naranja.cgColor)
            ctx.strokeEllipse(in: r)
        }
        ctx.restoreGState()
    }

    private func marca(_ p: CGPoint, _ ctx: CGContext) {
        ctx.setFillColor(CapaEncimaPlano.naranja.cgColor)
        ctx.fillEllipse(in: CGRect(x: p.x - 3.5, y: p.y - 3.5, width: 7, height: 7))
    }

    /// La mira: un cuadrado en un punto, una escuadra en la perpendicular,
    /// una cruz en la raya y un circulo libre (las marcas de AutoCAD).
    private func pintarMira(_ p: CGPoint, _ tipo: TipoEnganche, _ ctx: CGContext) {
        let r: CGFloat = 8
        ctx.setLineWidth(1.5)
        ctx.setStrokeColor(UIColor.systemGreen.cgColor)
        switch tipo {
        case .punto:
            ctx.stroke(CGRect(x: p.x - r, y: p.y - r, width: 2 * r, height: 2 * r))
        case .perpendicular:
            ctx.addLines(between: [CGPoint(x: p.x - r, y: p.y - r), CGPoint(x: p.x - r, y: p.y + r), CGPoint(x: p.x + r, y: p.y + r)])
            ctx.addLines(between: [CGPoint(x: p.x - r, y: p.y), CGPoint(x: p.x, y: p.y), CGPoint(x: p.x, y: p.y + r)])
            ctx.strokePath()
        case .enLaRaya:
            ctx.addLines(between: [CGPoint(x: p.x - r, y: p.y - r), CGPoint(x: p.x + r, y: p.y + r)])
            ctx.addLines(between: [CGPoint(x: p.x - r, y: p.y + r), CGPoint(x: p.x + r, y: p.y - r)])
            ctx.strokePath()
        case .libre:
            ctx.setStrokeColor(UIColor.secondaryLabel.cgColor)
            ctx.strokeEllipse(in: CGRect(x: p.x - r / 2, y: p.y - r / 2, width: r, height: r))
        }
    }
}

// MARK: - SwiftUI

/// La vista de Metal dentro de SwiftUI.
struct LienzoMetalPlano: UIViewRepresentable {
    let visor: VisorPlano
    let motor: MotorMetal
    /// Solo para que SwiftUI repinte al cambiar el modo noche.
    let oscuro: Bool

    func makeUIView(context _: Context) -> VistaPlanoMetal { VistaPlanoMetal(visor: visor, motor: motor) }
    func updateUIView(_ v: VistaPlanoMetal, context _: Context) { v.repintar() }
}

/// **El visor de un plano** (DWG, DXF...) a pantalla completa: la barra
/// comun arriba (mover, medir, ver entero, buscar, capas y el menu:
/// imprimir, exportar, letras, 3D), el riel a la derecha (marcador, anotar
/// y marcos), el plano en Metal y las capas en un panel flotante.
public struct VisorPlanoIPad: View {
    let url: URL
    let titulo: String
    let nucleo: Nucleo
    @StateObject private var visor: VisorPlano
    @ObservedObject private var noche = ModoNoche.compartido
    @ObservedObject private var medidas = MedidasDePlanos.compartidas
    /// La de esta ventana (en otra ventana, la suya).
    @EnvironmentObject private var nav: Navegacion
    /// «Abrir otro plano…»: el selector de Archivos.
    @State private var eligiendoOtro = false
    @Environment(\.horizontalSizeClass) private var clase

    public init(url: URL, titulo: String, nucleo: Nucleo) {
        self.url = url
        self.titulo = titulo
        self.nucleo = nucleo
        _visor = StateObject(wrappedValue: VisorPlano(ruta: url.path, titulo: titulo))
    }

    public var body: some View {
        ZStack(alignment: .top) {
            Color(uiColor: noche.activo ? TonoDelVisor.oscuro : .white).ignoresSafeArea()
            contenido.ignoresSafeArea()
            if visor.verSatelite {
                // De quien es la foto, siempre a la vista (lo pide su licencia).
                Text(MapaDeSatelite.atribucion).font(.system(size: 9)).foregroundStyle(.secondary)
                    .padding(4).background(.thinMaterial, in: RoundedRectangle(cornerRadius: 4)).padding(8)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomLeading)
                    .allowsHitTesting(false)
            }
            if let m = visor.modeloAnotar {
                BarrasLienzoEncima(modelo: m, arriba: AltoBarraVisor.bajo(clase)) { visor.vista?.repintar() }
                    .seVaAlMoverse(visor.moviendo)
                ImagenAlAnotar(modelo: m) { visor.vista?.meterImagen($0) }
            }
            VStack(spacing: 8) {
                BarraVisorIPad(tipo: "Plano", icono: "square.grid.3x3", titulo: titulo, formato: url.lastPathComponent,
                               masOpciones: masDeLaBarra) { botones }
                    .conBuscador(visor.buscador)
                    .seVaAlMoverse(!barrasVisibles)
                if visor.anotando && clase != .compact {
                    // Las barras del lienzo van debajo (`BarrasLienzoEncima`;
                    // en el iPhone, abajo).
                    Color.clear.frame(height: 56)
                }
                Spacer(minLength: 0)
            }
            if visor.datos != nil {
                riel
                mandos.modifier(SeQuedaMidiendo(quietud: visor.quietud, midiendo: visor.modo == .medir))
            }
            if visor.verCapas && visor.datos != nil && clase != .compact {
                PanelFlotantePlano(alto: min(420, 60 + CGFloat(visor.capas.count) * 44)) { panelCapas }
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
        .alBuscar(visor.buscador, quieto: true)
        .onAppear {
            if let p = IrEnElLector.tomar(url) { visor.pedir(p) }
            visor.cargar(nucleo: nucleo)
            if UserDefaults.standard.string(forKey: "PixPinModo") == "limpio" {
                DispatchQueue.main.asyncAfter(deadline: .now() + 4) { visor.quietud.limpiar() }
            }
        }
        .onReceive(NotificationCenter.default.publisher(for: .pindeskTrazosDeOtro)) { _ in visor.llegaronTrazos() }
        // El agente dibujo o marco en la capa.
        .onReceive(NotificationCenter.default.publisher(for: .pixpinDocumentoAnotado)) { n in
            if (n.object as? String) == url.path { visor.llegaronTrazos() }
        }
        .onReceive(NotificationCenter.default.publisher(for: IrEnElLector.cambio)) { n in
            // Un pedido nuevo para este plano, ya abierto.
            guard IrEnElLector.esPara(n, url), let p = IrEnElLector.tomar(url) else { return }
            visor.pedir(p)
        }
        .onDisappear { if visor.anotando { visor.terminarDeAnotar() } }
        .onChange(of: noche.tono) { _, _ in visor.vista?.repintar() }
        .onChange(of: medidas.unidad) { _, _ in visor.cambioDeUnidad() }
        .onChange(of: medidas.dibujados) { _, _ in visor.cambioDeUnidad() }
        // Un aviso que se va solo, no otra fila bajo la barra.
        .onChange(of: visor.avisoCivil) { _, hay in
            guard hay else { return }
            CuadrosIPad.avisar(visor.textoAvisoCivil)
            visor.avisoCivil = false
        }
        .sheet(isPresented: $visor.verLetras) { LetrasDelPlanoIPad(visor: visor) }
        // En el iPhone las capas van en su hoja (el panel flotante no cabe).
        .sheet(isPresented: capasEnHoja) { hojaCapas }
        .fileImporter(isPresented: $eligiendoOtro, allowedContentTypes: OtroPlanoIPad.tipos,
                      allowsMultipleSelection: true) { r in
            guard case let .success(urls) = r else { return }
            OtroPlanoIPad.abrir(urls)
        }
    }

    @ViewBuilder private var botonDeLimpio: some View {
        if visor.datos != nil {
            BotonDeLimpio(quietud: visor.quietud, puede: !visor.anotando && visor.modo != .marco
                && !visor.eligiendoMarcador && !visor.buscando, opciones: rapidas)
        }
    }

    /// Lo del boton de pantalla completa, al tirar de el.
    private var rapidas: [OpcionRapida] {
        let midiendo = visor.modo == .medir
        return [
            OpcionRapida(icono: "ruler", nombre: "Regla", puesta: midiendo) { visor.modo = midiendo ? .mover : .medir },
            OpcionRapida(icono: "square.3.layers.3d", nombre: "Capas") {
                // En el iPad son un panel de los de encima.
                if clase != .compact { visor.quietud.mostrar() }
                visor.verCapas = true
            },
            OpcionRapida(icono: "viewfinder", nombre: "Entero") { visor.encuadrar() },
            OpcionRapida(icono: "magnifyingglass", nombre: "Buscar") {
                visor.buscador.abrir()
            },
            .noche,
        ]
    }

    @ViewBuilder private var botones: some View {
        Group {
            if clase == .compact {
                botonesCompactos
            } else {
                botonesDeModo
                botonesDeVer
            }
            // En el iPhone, todo esto va en «⋯» (`masCompacto`).
            if clase != .compact {
                menusPropios(enMenu: false)
                botonExportar
            }
        }
        .disabled(visor.datos == nil)
    }

    /// Exportar, siempre el ultimo (como en todos los visores).
    private var botonExportar: some View {
        Button { visor.compartir() } label: { IconoDeBarra("square.and.arrow.up") }
            .keyboardShortcut("e", modifiers: .command)
            .accessibilityLabel("Compartir")
    }

    /// Lo que trae el plano y no tienen todos: Civil 3D y las presentaciones
    /// (Mac 7451efc), las otras vistas del modelo de Revit (Windows
    /// 143767fb) y las pegatinas de comentario (Mac 8a26e9d).
    @ViewBuilder private func menusPropios(enMenu: Bool) -> some View {
        MenusCivilDelPlano(visor: visor, compacto: enMenu)
        if let v = visor.vistasDelModelo { MenuOtrasVistas(v: v, enMenu: enMenu) }
        if let capa = visor.vista?.pegatinas { BotonPegatinas(capa: capa, enMenu: enMenu) }
    }

    /// **En el iPhone, tres** (caben en la fila con el nombre): el 3D, acotar
    /// y exportar. Lo demas, en «⋯»; marcador, anotar y marcos, en el riel.
    @ViewBuilder private var botonesCompactos: some View {
        Button { nav.abrir(.modelo3d(url: url, titulo: titulo)) } label: {
            Text("3D").font(.system(size: 15, weight: .bold)).foregroundStyle(Color.primary)
                .frame(width: 38, height: 38).contentShape(Rectangle())
        }
        .accessibilityLabel("Ver en 3D")
        Button { visor.modo = visor.modo == .medir ? .mover : .medir } label: {
            IconoDeBarra("ruler", puesto: visor.modo == .medir)
        }
        .accessibilityLabel(visor.modo == .medir ? "Dejar de acotar" : "Acotar plano")
        botonExportar
    }

    /// Lo de vez en cuando en el iPhone, en el unico «⋯» de la barra.
    @ViewBuilder private var masCompacto: some View {
        Group {
            Section {
                Button {
                    visor.buscador.alternar()
                } label: { Label("Buscar en los textos", systemImage: "magnifyingglass") }
                Button { visor.verCapas = true } label: { Label("Capas", systemImage: "square.3.layers.3d") }
                Button { visor.encuadrar() } label: { Label("Ver el plano entero", systemImage: "viewfinder") }
                Button { visor.verLetras = true } label: {
                    Label(visor.faltan.isEmpty ? "Letras del plano" : "Letras del plano (faltan \(visor.faltan.count))",
                          systemImage: "textformat")
                }
            }
            Section { menusPropios(enMenu: true) }
            Section {
                Button { visor.imprimir(conMembrete: true) } label: {
                    Label("Imprimir con marco y membrete…", systemImage: "printer")
                }
                Button { visor.imprimir(conMembrete: false) } label: {
                    Label("Imprimir sin marco…", systemImage: "printer.dotmatrix")
                }
            }
            Button { eligiendoOtro = true } label: { Label("Abrir otro plano…", systemImage: "doc.badge.plus") }
            Section {
                Button(role: .destructive) { visor.borrarCotas() } label: { Label("Borrar las cotas", systemImage: "ruler") }
                    .disabled(visor.anotado.cotas.isEmpty)
                Button(role: .destructive) { visor.borrarMarcos() } label: {
                    Label("Borrar los marcos", systemImage: "rectangle.dashed")
                }
                .disabled(visor.anotado.marcos.isEmpty)
            }
        }
        .disabled(visor.datos == nil)
    }

    /// Si se ven las barras: con el plano quieto (un toque las quita y las
    /// trae); al moverlo, a pantalla completa.
    private var barrasVisibles: Bool {
        !visor.moviendo && BarrasALaVista.visibles(
            aLaVista: visor.barrasALaVista,
            enModo: visor.modo != .mover || visor.anotando || visor.buscando,
            cargando: visor.datos == nil || visor.error != nil)
    }

    private var capasEnHoja: Binding<Bool> {
        Binding(get: { clase == .compact && visor.verCapas }, set: { visor.verCapas = $0 })
    }

    /// **El riel de la derecha** (Android: `RielDelVisor`): los tres de
    /// siempre. Anotando, se queda con el lapiz puesto para salir.
    private var riel: some View {
        RielCompacto(visible: barrasVisibles) {
            TresDelRiel(
                marcando: visor.eligiendoMarcador, anotando: visor.anotando, enmarcando: visor.modo == .marco,
                marcar: { visor.eligiendoMarcador.toggle() },
                anotar: { visor.alternarAnotar() },
                enmarcar: { visor.modo = visor.modo == .marco ? .mover : .marco },
                menuMarcador: {},
                // Mantener: imprimir.
                menuMarco: {
                    if !visor.anotado.marcos.isEmpty {
                        Button { visor.imprimir(conMembrete: true) } label: {
                            Label("Imprimir los marcos", systemImage: "rectangle.dashed")
                        }
                    }
                    Button { visor.imprimir(conMembrete: false) } label: { Label("Imprimir todo", systemImage: "printer") }
                })
        }
        .background { atajosDelRiel }
    }

    /// Las teclas de los tres: ⌘M, A e I.
    private var atajosDelRiel: some View {
        Group {
            Button("") { visor.eligiendoMarcador.toggle() }.keyboardShortcut("m", modifiers: .command)
            Button("") { visor.alternarAnotar() }.keyboardShortcut(tecla("a"))
            Button("") { visor.modo = visor.modo == .marco ? .mover : .marco }.keyboardShortcut(tecla("i"))
        }
        .opacity(0)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    /// **Lo de abajo**, segun el boton pulsado (con el mismo se quita): los
    /// marcadores y su tira, la medida o los marcos con su lista.
    @ViewBuilder private var mandos: some View {
        if visor.eligiendoMarcador {
            MarcadoresDelVisor(marcadores: visor.marcadores,
                               ir: { i in
                                   if visor.marcadores.lista.indices.contains(i) { visor.ir(a: visor.marcadores.lista[i]) }
                               },
                               quitar: { visor.marcadores.quitar(en: $0) },
                               poner: { visor.ponerMarcador($0) })
        } else if visor.modo == .medir {
            pastillaAcotar
        } else if visor.modo == .marco {
            pastillaMarcos
        }
    }

    /// Acotando: la medida (o la pista), su unidad, quitar el punto,
    /// guardar y borrar.
    private var pastillaAcotar: some View {
        PastillaAbajoCompacta(pista: visor.medida.isEmpty ? "Posa el dedo, lleva la mira al punto y suelta" : visor.medida) {
            MenuDeUnidad(plano: (visor.ruta, visor.unidadesDelPlano))
            BotonPastillaCompacta(simbolo: "arrow.uturn.backward", ayuda: "Quitar el último punto",
                                  activo: visor.puntosEnCurso > 0) { visor.vista?.quitarUltimoPunto() }
            BotonPastillaCompacta(simbolo: "checkmark", ayuda: "Guardar la cota",
                                  activo: visor.puntosEnCurso >= 2) { visor.vista?.terminarCadena() }
            BotonPastillaCompacta(simbolo: "trash", ayuda: "Borrar las cotas",
                                  activo: !visor.anotado.cotas.isEmpty || visor.puntosEnCurso > 0) {
                visor.vista?.soltarLoDeAMedias()
                visor.borrarCotas()
            }
        }
    }

    /// Marcando: la lista de los marcos (ir y quitar) y, debajo, la pista
    /// con imprimirlos.
    private var pastillaMarcos: some View {
        let n = visor.anotado.marcos.count
        return PastillaAbajoCompacta(
            pista: n == 0 ? "Arrastra para marcar una parte · dos dedos mueven el plano" : "Arrastra para otro marco",
            encima: AnyView(ListaDelVisor(
                filas: visor.anotado.marcos.enumerated().map { i, m in
                    FilaDeVisor(id: "\(i)-\(m.x0)-\(m.y0)-\(m.x1)-\(m.y1)", insignia: "\(i + 1)", titulo: "Marco \(i + 1)")
                },
                numeros: true, quitado: "Marco quitado",
                ir: { visor.irAMarco($0) }, quitar: { visor.quitarMarco(en: $0) }))) {
            if n > 0 {
                BotonPastillaCompacta(simbolo: "printer", ayuda: "Imprimir los marcos") { visor.imprimir(conMembrete: true) }
            }
        }
    }

    /// Las capas en el iPhone: una hoja con «Todas», «Ninguna» y «Listo».
    private var hojaCapas: some View {
        NavigationStack {
            List(visor.capas, id: \.nombre) { c in
                Toggle(isOn: Binding(get: { c.encendida }, set: { visor.ponerCapa(c.nombre, encendida: $0) })) {
                    Text(c.enElPlano ? c.nombre : "\(c.nombre) (apagada en el plano)")
                        .foregroundStyle(c.enElPlano ? .primary : .secondary)
                        .lineLimit(1)
                }
            }
            .navigationTitle("Capas (\(visor.capas.count))")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItemGroup(placement: .topBarLeading) {
                    Button("Todas") { visor.todasLasCapas(true) }
                    Button("Ninguna") { visor.todasLasCapas(false) }
                }
                ToolbarItem(placement: .confirmationAction) { Button("Listo") { visor.verCapas = false } }
            }
        }
        .presentationDetents([.medium, .large])
    }

    /// Mover, medir, marcos y anotar.
    @ViewBuilder private var botonesDeModo: some View {
            Button { visor.modo = .mover } label: { Image(systemName: "hand.raised") }
                .foregroundStyle(visor.modo == .mover && !visor.anotando ? Paleta.v2.acento : Color.primary)
                .help("Mover")
            Button { visor.modo = visor.modo == .medir ? .mover : .medir } label: { Image(systemName: "ruler") }
                .foregroundStyle(visor.modo == .medir ? Paleta.v2.acento : Color.primary)
                .keyboardShortcut(tecla("m"))
                .help("Medir")
    }

    /// Ver entero, buscar, letras y capas.
    @ViewBuilder private var botonesDeVer: some View {
            Button { visor.encuadrar() } label: { Image(systemName: "viewfinder") }
                .keyboardShortcut(tecla("f"))
                .help("Ver el plano entero")
            Button {
                visor.buscador.alternar()
            } label: { Image(systemName: "magnifyingglass") }
                .foregroundStyle(visor.buscando ? Paleta.v2.acento : Color.primary)
                .keyboardShortcut("f", modifiers: .command)
                .help("Buscar en los textos")
            Button { visor.verLetras = true } label: {
                Text("Aa").font(.system(size: 15, weight: .semibold))
                    .overlay(alignment: .topTrailing) {
                        if !visor.faltan.isEmpty { Circle().fill(Color.orange).frame(width: 7, height: 7).offset(x: 4, y: -2) }
                    }
            }
            .keyboardShortcut(tecla("l"))
            .help(visor.faltan.isEmpty ? "Letras del plano" : "Faltan \(visor.faltan.count) letras")
            Button { visor.verCapas.toggle() } label: { Image(systemName: "square.3.layers.3d") }
                .foregroundStyle(visor.verCapas ? Paleta.v2.acento : Color.primary)
                .help("Capas")
    }

    /// Lo del plano en el «⋯» de la barra (uno solo).
    private var masDeLaBarra: AnyView {
        clase == .compact ? AnyView(masCompacto) : AnyView(Group { opcionesMas }.disabled(visor.datos == nil))
    }

    /// En el iPad: imprimir, exportar, 3D y borrar.
    @ViewBuilder private var opcionesMas: some View {
                Section {
                    Button { visor.imprimir(conMembrete: true) } label: {
                        Label("Imprimir con marco y membrete…", systemImage: "printer")
                    }
                    .keyboardShortcut("p", modifiers: .command)
                    Button { visor.imprimir(conMembrete: false) } label: {
                        Label("Imprimir sin marco…", systemImage: "printer.dotmatrix")
                    }
                }
                Divider()
                Button { nav.abrir(.modelo3d(url: url, titulo: titulo)) } label: {
                    Label("Ver en 3D", systemImage: "cube")
                }
                .keyboardShortcut(tecla("3"))
                if VentanasDeVisor.sePuede {
                    Button { VentanasDeVisor.abrir(.modelo3d(url: url, titulo: titulo)) } label: {
                        Label("Ver en 3D en otra ventana", systemImage: "macwindow.on.rectangle")
                    }
                }
                Button { eligiendoOtro = true } label: {
                    Label(VentanasDeVisor.sePuede ? "Abrir otro plano en otra ventana…" : "Abrir otro plano…",
                          systemImage: "doc.badge.plus")
                }
                .keyboardShortcut("o", modifiers: .command)
                Divider()
                Button(role: .destructive) { visor.borrarCotas() } label: { Label("Borrar las cotas", systemImage: "ruler") }
                    .disabled(visor.anotado.cotas.isEmpty)
                Button(role: .destructive) { visor.borrarMarcos() } label: {
                    Label("Borrar los marcos", systemImage: "rectangle.dashed")
                }
                .disabled(visor.anotado.marcos.isEmpty)
    }

    /// Una tecla sola (sin ⌘) como atajo, salvo anotando: entonces las
    /// letras son del texto que se escribe.
    private func tecla(_ k: KeyEquivalent) -> KeyboardShortcut? {
        visor.anotando || visor.buscando ? nil : KeyboardShortcut(k, modifiers: [])
    }

    @ViewBuilder private var contenido: some View {
        if let error = visor.error {
            ContentUnavailableView("No se puede ver el plano", systemImage: "exclamationmark.triangle",
                                   description: Text(error))
        } else if let motor = MotorMetal.compartido {
            ZStack {
                LienzoMetalPlano(visor: visor, motor: motor, oscuro: noche.activo)
                if visor.datos == nil { ProgressView("Leyendo el plano…") }
            }
        } else {
            ContentUnavailableView("Sin Metal", systemImage: "cpu",
                                   description: Text("Este \(esteAparato) no tiene una tarjeta gráfica con Metal."))
        }
    }

    private var panelCapas: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text("Capas").font(.headline)
                Spacer()
                Button("Todas") { visor.todasLasCapas(true) }
                Button("Ninguna") { visor.todasLasCapas(false) }
            }
            .buttonStyle(.borderless)
            .padding(12)
            List(visor.capas, id: \.nombre) { c in
                Toggle(isOn: Binding(get: { c.encendida }, set: { visor.ponerCapa(c.nombre, encendida: $0) })) {
                    Text(c.enElPlano ? c.nombre : "\(c.nombre) (apagada en el plano)")
                        .foregroundStyle(c.enElPlano ? .primary : .secondary)
                        .lineLimit(1)
                }
                .listRowBackground(Color.clear)
            }
            .listStyle(.plain)
            .scrollContentBackground(.hidden)
        }
    }
}

/// Los marcadores de un plano o de un modelo, abajo: la lista y la tira.
struct MarcadoresDelVisor: View {
    @ObservedObject var marcadores: MarcadoresDeVista
    var del3d = false
    let ir: (Int) -> Void
    let quitar: (Int) -> (() -> Void)?
    let poner: (String) -> Void

    var body: some View {
        let todos = del3d ? marcadores.del3d.map { ($0.id, $0.nombre) } : marcadores.lista.map { ($0.id, $0.nombre) }
        PanelDeMarcadores(filas: todos.enumerated().map { i, m in
            FilaDeVisor.marcador(m.0, m.1, sitio: "Vista \(i + 1)")
        }, ir: ir, quitar: quitar, nombrar: { marcadores.nombrar($0, $1, del3d: del3d) }, poner: poner)
            .padding(.bottom, 12)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
    }
}

/// **Las letras del plano** («Aa», `L` de Windows y Android): las que el
/// plano pide y no estan, y añadir o quitar las del usuario (SHX, TTF, OTF,
/// TTC). Las que se añaden mandan sobre las del iPad y las de PixPin.
struct LetrasDelPlanoIPad: View {
    @ObservedObject var visor: VisorPlano
    @Environment(\.dismiss) private var cerrar
    @State private var eligiendo = false

    /// Lo que se deja elegir en Archivos.
    static var tipos: [UTType] {
        ["shx", "ttf", "otf", "ttc"].compactMap { UTType(filenameExtension: $0) } + [.font]
    }

    var body: some View {
        NavigationStack {
            List {
                Section {
                    if visor.faltan.isEmpty {
                        Text("No falta ninguna letra que el plano diga por su nombre.")
                    } else {
                        Text("Este plano pide letras que no están; sus textos salen con otras parecidas y pueden no caber en sus recuadros:")
                        ForEach(visor.faltan, id: \.self) { Text($0).font(.body.monospaced()) }
                    }
                }
                Section {
                    Text("Las SHX suelen estar en la carpeta Fonts de AutoCAD o junto al plano que te pasaron; las TrueType, en Archivos. Las que añadas aquí mandan sobre las del \(esteAparato) y las de PinDesk.")
                        .font(.callout).foregroundStyle(.secondary)
                    Button("Añadir letras (SHX, TTF, OTF, TTC)…") { eligiendo = true }
                    Button("Quitar las mías (\(visor.letrasMias))", role: .destructive) {
                        visor.quitarLetras()
                        cerrar()
                    }
                    .disabled(visor.letrasMias == 0)
                }
            }
            .navigationTitle("Letras del plano")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Listo") { cerrar() } } }
            .fileImporter(isPresented: $eligiendo, allowedContentTypes: LetrasDelPlanoIPad.tipos,
                          allowsMultipleSelection: true) { r in
                if case let .success(urls) = r, !urls.isEmpty {
                    visor.anadirLetras(urls)
                    cerrar()
                }
            }
        }
    }
}

/// Un panel que flota arriba a la derecha, bajo la barra del visor: las
/// capas del plano o los niveles del modelo, solo al pedirlos.
struct PanelFlotantePlano<Contenido: View>: View {
    var alto: CGFloat = 420
    @ViewBuilder let contenido: () -> Contenido
    @Environment(\.horizontalSizeClass) private var clase

    var body: some View {
        contenido()
            .frame(width: 300)
            .frame(height: alto)
            .cristal(RoundedRectangle(cornerRadius: 12))
            .padding(.top, 64 + AltoBarraVisor.extra(clase))
            // A la izquierda del riel.
            .padding(.trailing, 64)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
    }
}

/// **Lo de Civil 3D y las presentaciones** en la barra del plano (Windows
/// 0.24.2-0.24.3, Android 0.236-0.237, Mac 7451efc): las coordenadas bajo
/// el dedo con abrir en el mapa, los puntos COGO a CSV, la ortofoto con su
/// opacidad y el menu de las presentaciones.
struct MenusCivilDelPlano: View {
    @ObservedObject var visor: VisorPlano
    let compacto: Bool

    var body: some View {
        if visor.verCoordenadas, !visor.coordenadas.isEmpty, !compacto {
            Text(visor.coordenadas).font(.callout.monospacedDigit()).foregroundStyle(.secondary)
                .lineLimit(1).fixedSize()
        }
        if let x = visor.extras {
            Menu {
                if MapaDeSatelite.sePuede() { Toggle(Lengua.t("satelite-boton"), isOn: $visor.verSatelite) }
                if visor.verSatelite {
                    Toggle(Lengua.t("satelite-velo"), isOn: $visor.veloSatelite)
                    if visor.satelite.capa.sinRed() { Text(Lengua.t("satelite-sin-red")) }
                }
                if let a = visor.avisoSatelite { Text(a) }
                Divider()
                Toggle(Lengua.t("civil-coordenadas"), isOn: $visor.verCoordenadas)
                if compacto, visor.verCoordenadas, !visor.coordenadas.isEmpty { Text(visor.coordenadas) }
                if x.sistema != nil {
                    Text(x.sistemaNombre ?? (x.sistema ?? ""))
                    Button(Lengua.t("civil-abrir-mapa")) { visor.abrirEnElMapa() }
                        .disabled(visor.coordenadas.isEmpty)
                } else {
                    Text(Lengua.t("civil-sin-sistema"))
                }
                if !x.puntos.isEmpty {
                    Divider()
                    Text(Lengua.t("civil-puntos", ["n": x.puntos.count]))
                    Button(Lengua.t("civil-copiar-puntos")) { visor.copiarPuntosCogo() }
                }
                if x.conOrtofoto {
                    Divider()
                    Toggle(Lengua.t("civil-ortofoto"), isOn: $visor.verOrtofoto)
                    Picker(Lengua.t("civil-opacidad"), selection: $visor.opacidadOrtofoto) {
                        ForEach([0.25, 0.5, 0.85, 1.0], id: \.self) { v in Text("\(Int(v * 100)) %").tag(v) }
                    }
                    if let a = visor.avisoOrtofoto { Text(a) }
                }
            } label: {
                RotuloDeMenu(texto: Lengua.t("civil-sistema"), simbolo: "globe.americas", entero: compacto)
            }
            .accessibilityLabel(Lengua.t("civil-sistema"))
        }
        if !visor.presentaciones.isEmpty {
            Menu {
                Button((visor.presentacion == nil ? "✓ " : "") + Lengua.t("cad-presentacion-modelo")) { visor.verPresentacion(nil) }
                Divider()
                ForEach(Array(visor.presentaciones.enumerated()), id: \.offset) { i, n in
                    Button((visor.presentacion == UInt32(i) ? "✓ " : "") + n) { visor.verPresentacion(UInt32(i)) }
                }
            } label: {
                RotuloDeMenu(texto: Lengua.t("cad-presentaciones"), simbolo: "doc.richtext", entero: compacto)
            }
            .accessibilityLabel(Lengua.t("cad-presentaciones"))
        }
    }
}

/// **Las otras vistas del mismo modelo de Revit** (Windows 143767fb, Mac
/// 6366624, `pindesk_cad::otras_vistas`): las vistas del menu «Revit», la que
/// se ve y como abrir otra (se dibuja con el nucleo y se abre en el visor de
/// planos con la misma lista). Con ⌃RePág / ⌃AvPág, la de antes o la de
/// despues.
@MainActor
final class VistasDelModelo {
    let modelo: String
    let entradas: [EntradaRevit]
    let actual: Int
    weak var nucleo: Nucleo?
    /// Las del plano que se va a abrir (por su ruta), hasta que el visor las tome.
    private static var pendientes: [String: VistasDelModelo] = [:]

    init(modelo: String, entradas: [EntradaRevit], actual: Int, nucleo: Nucleo) {
        self.modelo = modelo
        self.entradas = entradas
        self.actual = actual
        self.nucleo = nucleo
    }

    var grupos: [String] {
        var v: [String] = []
        for e in entradas where !v.contains(e.grupo) { v.append(e.grupo) }
        return v
    }

    /// Abre el plano `ruta` en el visor con estas vistas.
    static func abrirPlano(_ ruta: String, titulo: String, vistas: VistasDelModelo) {
        pendientes[ruta] = vistas
        Navegacion.compartida.abrir(.plano(url: URL(fileURLWithPath: ruta), titulo: titulo))
    }

    /// Las que pidio quien abrio `ruta` (una vez).
    static func tomar(_ ruta: String) -> VistasDelModelo? {
        pendientes.removeValue(forKey: ruta)
    }

    /// La de antes (`-1`) o la de despues (`1`), si la hay.
    func abrirVecina(_ paso: Int) {
        let k = actual + paso
        guard entradas.indices.contains(k) else { return }
        abrir(k)
    }

    /// **Abre la vista `k`** (dibujarla puede tardar: un aviso lo dice).
    func abrir(_ k: Int) {
        guard k != actual, entradas.indices.contains(k), let nucleo else { return }
        let e = entradas[k]
        let modelo = self.modelo, entradas = self.entradas
        CuadrosIPad.avisar(Lengua.t("revit-dibujando", ["vista": e.texto]))
        Task {
            let r = await Task.detached(priority: .userInitiated) {
                Result { try nucleo.hacerRevit(ruta: modelo, que: e.que, indice: e.indice, textos: Lengua.catalogo) }
            }.value
            guard case .success(let f) = r else { return }
            VistasDelModelo.abrirPlano(f, titulo: e.texto,
                                       vistas: VistasDelModelo(modelo: modelo, entradas: entradas, actual: k, nucleo: nucleo))
        }
    }
}

/// El menu de las otras vistas del modelo, en la barra del plano.
struct MenuOtrasVistas: View {
    let v: VistasDelModelo
    /// Dentro de «⋯»: con su nombre.
    var enMenu = false

    var body: some View {
        Menu {
            ForEach(v.grupos, id: \.self) { g in
                Menu(g.isEmpty ? Lengua.t("revit-menu") : g) {
                    ForEach(Array(v.entradas.enumerated()).filter { $0.element.grupo == g }, id: \.offset) { k, e in
                        Button((k == v.actual ? "✓ " : "") + e.texto) { v.abrir(k) }
                    }
                }
            }
        } label: {
            RotuloDeMenu(texto: Lengua.t("revit-otras-vistas"), simbolo: "square.stack.3d.up", entero: enMenu)
        }
        .accessibilityLabel(Lengua.t("revit-otras-vistas"))
    }
}
