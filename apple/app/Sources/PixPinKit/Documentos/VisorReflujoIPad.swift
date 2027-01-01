// **La lectura seguida de Word y libros, con su tinta** (EPUB y Word): es
// `visor.rs` de Windows (el `VisorHtmlActivity` del movil) y el
// `VisorReflujo.swift` del Mac, con UIKit y el Apple Pencil. Una columna de
// texto que se adapta, con la letra que uno quiere, y se anota encima sin
// que nada tiemble.
//
// - **La maqueta es la del movil, Windows y el Mac** (`DocumentoReflujo` del
//   nucleo): las mismas letras (Noto Serif y Roboto, incrustadas en el
//   nucleo y abiertas aqui con Core Text) y los mismos cortes de renglon.
//   Core Text solo dice lo que avanza cada letra (`MedidorCoreTextReflujo`);
//   los renglones los parte Rust y aqui se pintan por donde se partieron.
//   Con la columna fijada (`anot-<uid>.maqueta`) los aparatos parten igual y
//   la tinta cae en la misma palabra.
// - **La tinta** es un `EditorLienzo` de Rust (`Nucleo.anotarReflujo`) en las
//   unidades del lector (el cero en el borde de la columna, la Y hacia abajo)
//   y se guarda donde la guardan Windows y Android (`anot-<uid>`), asi
//   viaja. La primera vez que se anota se fijan la columna y la letra.
// - Lo de los lectores: buscar, el indice, marcadores, escuchar (`LeerEnVoz`,
//   con el verde), la pagina que sube sola, el modo noche comun, compartir
//   e imprimir con lo anotado.
// - **Elegir y marcar el texto leyendo** (Windows `visor/marcar.rs`, el Mac
//   245b68c): tocar y mantener elige la palabra y arrastrando se alarga, el
//   doble toque elige la palabra, ⌘C copia, ⎋ lo suelta; con algo elegido
//   sale la barrita de marcar (`BarritaMarcarIPad.swift`). Las marcas van a
//   la tinta del documento con el grupo `marca-texto-<ms>`; la primera fija
//   la columna y la letra, como anotar, y se pone al volver a colocar.
//
// Rendimiento: abrir y colocar van fuera del hilo principal; colocar se
// repite solo si cambian la columna o la letra. Se pinta solo lo que se ve
// (una capa del tamano de la pantalla que se repinta al desplazar): los
// bloques estan en orden de altura y se busca el primero que asoma. Los
// renglones de cada bloque se guardan ya hechos (`CTLine`) hasta que cambie
// la maqueta o el tono, y las imagenes se descodifican al verse.

import Combine
import CoreText
import ImageIO
import PDFKit
import PixPinCore
import SwiftUI
import UIKit

// MARK: - Las letras del movil

/// **Las letras del lector** con Core Text: las del movil incrustadas en el
/// nucleo (`letrasDeLectura`), abiertas en memoria una vez, y Courier New
/// del sistema. Mide y pinta el mismo sitio. Con cerrojo: se usa desde el
/// hilo que coloca y desde el que pinta.
final class LetrasDeLecturaIPad: @unchecked Sendable {
    static let compartidas = LetrasDeLecturaIPad()

    private struct Clave: Hashable {
        let familia: String
        let negrita: Bool
        let cursiva: Bool
    }

    private struct ConTam: Hashable {
        let clave: Clave
        let tam: CGFloat
    }

    private let cerrojo = NSLock()
    private var descriptores: [Clave: CTFontDescriptor]?
    private var letras: [ConTam: CTFont] = [:]

    /// Un peso de CSS pinta con la negrita de 600 para arriba.
    static func esNegrita(_ peso: UInt16) -> Bool { peso >= 600 }

    private func cargarSinCerrojo() -> [Clave: CTFontDescriptor] {
        if let d = descriptores { return d }
        var d: [Clave: CTFontDescriptor] = [:]
        for l in letrasDeLectura() {
            guard let lista = CTFontManagerCreateFontDescriptorsFromData(l.datos as CFData) as? [CTFontDescriptor],
                  let primero = lista.first else { continue }
            d[Clave(familia: l.familia, negrita: l.negrita, cursiva: l.cursiva)] = primero
        }
        descriptores = d
        return d
    }

    func letra(familia: String, negrita: Bool, cursiva: Bool, tam: CGFloat) -> CTFont {
        let k = Clave(familia: familia, negrita: negrita, cursiva: cursiva)
        cerrojo.lock()
        defer { cerrojo.unlock() }
        if let f = letras[ConTam(clave: k, tam: tam)] { return f }
        let d = cargarSinCerrojo()
        let f: CTFont
        if let desc = d[k] ?? d[Clave(familia: familia, negrita: negrita, cursiva: false)]
            ?? d[Clave(familia: familia, negrita: false, cursiva: false)] {
            f = CTFontCreateWithFontDescriptor(desc, tam, nil)
        } else {
            var base = CTFontCreateWithName((familia == "Courier New" ? "CourierNewPSMT" : familia) as CFString, tam, nil)
            var rasgos: CTFontSymbolicTraits = []
            if negrita { rasgos.insert(.traitBold) }
            if cursiva { rasgos.insert(.traitItalic) }
            if !rasgos.isEmpty, let con = CTFontCreateCopyWithSymbolicTraits(base, tam, nil, rasgos, rasgos) {
                base = con
            }
            f = base
        }
        letras[ConTam(clave: k, tam: tam)] = f
        return f
    }

    /// **El parrafo con su letra y sus tramos**, listo para Core Text.
    func atribuido(_ texto: String, familia: String, peso: UInt16, tam: CGFloat, tramos: [TramoReflujo],
                   color: CGColor? = nil) -> NSAttributedString {
        let s = NSMutableAttributedString(string: texto)
        let largo = (texto as NSString).length
        let negrita = LetrasDeLecturaIPad.esNegrita(peso)
        var base: [NSAttributedString.Key: Any] = [
            NSAttributedString.Key(kCTFontAttributeName as String): letra(familia: familia, negrita: negrita,
                                                                           cursiva: false, tam: tam),
        ]
        if let color { base[NSAttributedString.Key(kCTForegroundColorAttributeName as String)] = color }
        s.setAttributes(base, range: NSRange(location: 0, length: largo))
        for t in tramos {
            let r = NSRange(location: Int(t.inicio), length: Int(t.longitud))
            guard r.location < largo else { continue }
            let rr = NSRange(location: r.location, length: min(r.length, largo - r.location))
            let f = letra(familia: t.mono ? "Courier New" : familia, negrita: t.negrita || negrita,
                          cursiva: t.cursiva, tam: tam)
            s.addAttribute(NSAttributedString.Key(kCTFontAttributeName as String), value: f, range: rr)
        }
        return s
    }

    /// Lo que avanza cada unidad UTF-16 (el racimo entero en su primera).
    func avances(_ texto: String, familia: String, peso: UInt16, tam: CGFloat, tramos: [TramoReflujo]) -> [Float] {
        let largo = (texto as NSString).length
        var v = [Float](repeating: 0, count: largo)
        guard largo > 0 else { return v }
        let linea = CTLineCreateWithAttributedString(atribuido(texto, familia: familia, peso: peso, tam: tam,
                                                               tramos: tramos))
        guard let corridas = CTLineGetGlyphRuns(linea) as? [CTRun] else { return v }
        for run in corridas {
            let n = CTRunGetGlyphCount(run)
            guard n > 0 else { continue }
            var indices = [CFIndex](repeating: 0, count: n)
            var avances = [CGSize](repeating: .zero, count: n)
            CTRunGetStringIndices(run, CFRange(location: 0, length: n), &indices)
            CTRunGetAdvances(run, CFRange(location: 0, length: n), &avances)
            for k in 0 ..< n where indices[k] >= 0 && indices[k] < largo {
                v[indices[k]] += Float(avances[k].width)
            }
        }
        return v
    }
}

/// **El medidor del nucleo**: Core Text con las letras del movil.
final class MedidorCoreTextReflujo: MedidorReflujo, @unchecked Sendable {
    func avances(texto: String, familia: String, peso: UInt16, tam: Float, tramos: [TramoReflujo]) -> [Float] {
        LetrasDeLecturaIPad.compartidas.avances(texto, familia: familia, peso: peso, tam: CGFloat(tam), tramos: tramos)
    }
}

// MARK: - El tono de la pagina

/// Los colores de la pagina: en claro, papel blanco; en oscuro, el papel
/// oscuro de las hojas con los colores del modo noche de Windows.
struct ColoresReflujo: Equatable {
    var papel: CGColor
    var texto: CGColor
    var apagado: CGColor
    var raya: CGColor
    var celda: CGColor
    var cristal: CGColor
    var oscuro: Bool

    static func de(_ t: TonoHojas) -> ColoresReflujo {
        let rgb = { (r: Int, g: Int, b: Int) in
            CGColor(srgbRed: CGFloat(r) / 255, green: CGFloat(g) / 255, blue: CGFloat(b) / 255, alpha: 1)
        }
        if t.oscuro != t.negativo {
            return ColoresReflujo(papel: TonoHojas.papelOscuro.cg,
                                  texto: rgb(0xE4, 0xE2, 0xE6), apagado: rgb(0x9A, 0x9A, 0xA2),
                                  raya: rgb(0x3A, 0x3A, 0x42), celda: rgb(0x4A, 0x4A, 0x52),
                                  cristal: rgb(0x26, 0x26, 0x2C), oscuro: true)
        }
        return ColoresReflujo(papel: rgb(0xFF, 0xFF, 0xFF), texto: rgb(0x1E, 0x1E, 0x22),
                              apagado: rgb(0x6A, 0x6A, 0x72), raya: rgb(0xCF, 0xCF, 0xD6),
                              celda: rgb(0xA8, 0xA8, 0xB0), cristal: rgb(0xF1, 0xF1, 0xF4), oscuro: false)
    }

    func de(_ t: TinteReflujo) -> CGColor {
        switch t {
        case .texto: texto
        case .apagado: apagado
        case .raya: raya
        }
    }
}

// MARK: - Lo que ve la barra

@MainActor
final class ModeloReflujoIPad: ObservableObject {
    @Published var nombre = ""
    /// `leer`, `lapiz`, `resaltador` o `borrador`.
    @Published var herramienta = "leer"
    /// En el iPhone (sin Pencil) se anota con el dedo de entrada.
    @Published var conDedo = DedoSinLapiz.pintaDeEntrada
    @Published var tamano: UInt32 = 100
    @Published var tipo: UInt8 = 0
    @Published var grosor: UInt8 = 1
    /// La columna fijada (hay tinta): la letra no se puede cambiar.
    @Published var fijada = false
    @Published var indice: [EntradaIndiceReflujo] = []
    @Published var colocando = true
    @Published var marcas: [MarcadorReflujo] = []
    @Published var poniendoMarca = false
    @Published var viendoIndice = false
    /// Las hojas de papel del documento, para «Miniaturas».
    @Published var enHojas: DocumentoEnHojas?
    @Published var aviso: String?
    @Published var nota: String?
    /// Buscar: la caja puesta, lo escrito, cuantas y la actual.
    @Published var buscando = false
    @Published var actual: Int?
    /// Escribiendo el nombre nuevo (F2, «Cambiar el nombre…»).
    @Published var renombrando = false
    @Published var nombreNuevo = ""
    /// **El candado del lado** (Android): con el puesto el dedo solo sube y
    /// baja, y a lo ancho se queda donde se dejo. Se recuerda.
    /// El espacio para anotar que se ve a cada lado, en partes de la columna.
    @Published var espacioIzq: CGFloat = 0
    @Published var espacioDer: CGFloat = 0
    @Published var tirandoEspacio = false
    @Published var sinLado = UserDefaults.standard.bool(forKey: "pixpin.lector.sinLado") {
        didSet { UserDefaults.standard.set(sinLado, forKey: "pixpin.lector.sinLado") }
    }
    /// Por donde se va, de 0 a 1 (el riel de lectura de la izquierda).
    @Published var progreso: Double = 0
    /// La pastilla y el riel a la vista (en el iPhone se van al mover y
    /// vuelven con un toque, como Android).
    @Published var aLaVista = true

    var anotando: Bool { herramienta != "leer" }

    static let tipos = ["Serif", "Sans", "Ancho fijo", "A mano"]
    static let grosores = ["Fina", "Normal", "Gruesa", "Negra"]
}

// MARK: - La pagina

/// **Lo que se ve de la pagina**: una capa del tamano de la vista que se
/// desplaza, encima de ella, que pinta lo que cae dentro (las letras y la
/// tinta en unidades del lector). No recibe toques.
final class PaginaReflujoIPad: UIView {
    weak var visor: ControladorReflujoIPad?

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        isOpaque = true
        contentMode = .redraw
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) no se usa") }

    override func draw(_ sucio: CGRect) {
        guard let ctx = UIGraphicsGetCurrentContext() else { return }
        visor?.pintarVista(en: ctx, sucio: sucio)
    }
}

/// La vista que se desplaza: coloca la capa de pintar en lo que se ve cada
/// vez que se mueve.
final class DesplazarReflujoIPad: UIScrollView {
    var alColocar: (() -> Void)?

    override func layoutSubviews() {
        super.layoutSubviews()
        alColocar?()
    }
}

// MARK: - El visor

/// **Un Word o un libro abierto en la lectura seguida.**
@MainActor
final class ControladorReflujoIPad: NSObject, ObservableObject {
    /// Cambia si se renombra un documento suelto (se mueve con sus hermanos).
    private(set) var url: URL
    let nucleo: Nucleo
    let modelo = ModeloReflujoIPad()
    /// Los marcos numerados para imprimir (`MarcosDocIPad.swift`), en las
    /// unidades del lector (las de la tinta).
    let marcos: MarcosDoc
    private var inicioMarco: CGPoint?
    private var finMarco: CGPoint?
    let avance = AvanceLectorIPad()
    let desplazar = DesplazarReflujoIPad()
    /// Donde estaba a lo ancho al empezar a arrastrar (el candado del lado).
    fileprivate var xAlArrastrar: CGFloat?
    /// Un toque ensena la pastilla (Android).
    private let toqueBarras = ToqueQueEnsena()
    private let contenido = UIView()
    let pagina = PaginaReflujoIPad()
    private let gesto = GestoDeTinta(target: nil, action: nil)
    /// **Elegir y marcar el texto leyendo**: la barrita y su color, lo
    /// elegido, la palabra de donde se empezo a arrastrar y la marca que
    /// espera a la columna fijada (la primera marca la fija y el texto se
    /// vuelve a colocar).
    let marcar = ModeloMarcar()
    private let elegirConToques = ElegirTextoConToques()
    private let toqueMarca = ToqueEnMarca()
    /// Marcando una casilla: hasta que se guarde y se vea, otra no.
    private var marcandoCasilla = false
    fileprivate var eleccion: EleccionReflujo?
    /// Los dos extremos de lo elegido, y el que se arrastra.
    fileprivate let tiradores = [TiradorDeTexto(fin: false), TiradorDeTexto(fin: true)]
    fileprivate var enLaMano: TiradorEnLaMano?
    fileprivate var palabraDeInicio: EleccionReflujo?
    fileprivate var pendiente: (eleccion: EleccionReflujo?, deMarca: String?, que: String?)?
    private lazy var reloj = RelojAvanceIPad(avance: avance) { [weak self] in self?.desplazar }

    private(set) var documento: DocumentoReflujo?
    private(set) var maqueta: MaquetaReflujo?
    private(set) var lectura: LecturaReflujo?
    private var colocadoCon: (Float, UInt32, UInt8, UInt8)?
    private var colocandoAhora: (Float, UInt32, UInt8, UInt8)?
    private var lineas: [Int: [(CTLine, CGFloat)]] = [:]
    private var imagenes: [UInt32: CGImage] = [:]
    private var descodificando: Set<UInt32> = []
    private var colores = ColoresReflujo.de(TonoHojas())
    /// De donde a donde va la pagina a lo ancho (unidades).
    private var izq: CGFloat = 0
    private var anchoPagina: CGFloat = 1
    private var altoPagina: CGFloat = 1

    private var editor: EditorLienzo?
    private var leido: (version: UInt64, lienzo: LienzoLeido)?
    private var adaptada: (version: UInt64, lienzo: LienzoLeido)?
    private var coloresAdaptados: [ColorLienzo: ColorLienzo] = [:]
    private var trazando = false
    private var ultimaHerramienta = "lapiz"
    private let alDia = AlDiaLector()
    private var mirarDisco: Timer?

    private var coincidencias: [CoincidenciaReflujo] = []
    /// Escuchar: el colocado que suena y la palabra.
    private(set) var sonando: Int? { didSet { pagina.setNeedsDisplay() } }
    private var palabra: NSRange? { didSet { pagina.setNeedsDisplay() } }
    private var enganchada = false
    private var engancharAlColocar = true

    private let colaGuardar = DispatchQueue(label: "pixpin.reflujo.guardar", qos: .utility)
    private var guardadoPendiente: DispatchWorkItem?
    private var lecturaPendiente: DispatchWorkItem?
    private var recolocar: DispatchWorkItem?
    private var tareaNota: DispatchWorkItem?
    private var vigias: [NSObjectProtocol] = []
    private var anchoVisto: CGFloat = 0
    private var abierto = false
    private var cerrado = false

    init(url: URL, nucleo: Nucleo, titulo: String) {
        self.url = url
        self.nucleo = nucleo
        marcos = MarcosDoc(documento: url, nucleo: nucleo)
        super.init()
        prepararElBuscador()
        modelo.nombre = titulo
        montar()
        DocumentosDelIPad.activar()
    }

    /// La barra de herramientas del lienzo y su panel.
    private(set) lazy var tinta = HerramientasDeTinta(nucleo: nucleo)
    /// Las zonas vinculadas del documento.
    let vinculos = ModeloVinculos()
    /// Si el texto se esta moviendo (entonces, a pantalla completa).
    let quietud = QuietudDelVisor()
    /// Buscar, en la barra del nombre.
    let buscador = BuscarEnElVisor()

    /// Lo que la barra de herramientas hace con la tinta del libro.
    private func montarTinta() {
        tinta.editores = { [weak self] in (self?.editor).map { [$0] } ?? [] }
        tinta.anotando = { [weak self] in self?.modelo.anotando ?? false }
        tinta.elegir = { [weak self] h in self?.elegir(h) }
        tinta.deshacer = { [weak self] in self?.deshacer() }
        tinta.rehacer = { [weak self] in self?.rehacer() }
        tinta.repintar = { [weak self] in self?.pagina.setNeedsDisplay() }
        tinta.alCambiar = { [weak self] in self?.programarGuardado() }
        tinta.desplazador = { [weak self] in self?.desplazar }
    }

    private func montar() {
        desplazar.delegate = self
        desplazar.minimumZoomScale = 0.3
        desplazar.maximumZoomScale = CGFloat(aumentoMaximoDeLectura())
        desplazar.alwaysBounceVertical = true
        desplazar.contentInsetAdjustmentBehavior = .never
        desplazar.addSubview(contenido)
        pagina.visor = self
        desplazar.addSubview(pagina)
        desplazar.alColocar = { [weak self] in self?.alColocarLaVista() }
        gesto.cancelsTouchesInView = true
        gesto.delaysTouchesBegan = false
        gesto.aceptar = { [weak self] t in self?.aceptar(t) ?? false }
        gesto.trazo = { [weak self] fase, toques in self?.trazo(fase, toques) }
        desplazar.addGestureRecognizer(gesto)
        toqueBarras.alTocar = { [weak self] in
            self?.quietud.tocado()
            if let self, !self.quietud.limpio, !self.modelo.aLaVista { self.modelo.aLaVista = true }
        }
        quietud.alCambiar = { [weak self] moviendo in self?.modelo.aLaVista = !moviendo }
        quietud.vigilar(desplazar, sola: { [weak self] in
            guard let a = self?.avance else { return false }
            return a.activo && a.enMarcha
        })
        montarTinta()
        toqueBarras.poner(en: desplazar)
        montarMarcar()
        let lapiz = UIPencilInteraction()
        lapiz.delegate = self
        desplazar.addInteraction(lapiz)
        reloj.quieta = { [weak self] in self?.modelo.anotando ?? true }
        actualizarGestos()
        let centro = NotificationCenter.default
        vigias.append(centro.addObserver(forName: .pixpinDocumentoAnotado, object: nil, queue: .main) { [weak self] n in
            let ruta = n.object as? String
            MainActor.assumeIsolated {
                if let self, ruta == self.url.path { self.mirarElDisco() }
            }
        })
        vigias.append(centro.addObserver(forName: UIApplication.willResignActiveNotification, object: nil,
                                         queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self, !self.cerrado else { return }
                self.guardarLectura()
                if self.guardadoPendiente != nil { self.programarGuardado(espera: 0) }
            }
        })
    }

    // MARK: Abrir y colocar

    func abrir() {
        guard !abierto else { return }
        abierto = true
        aplicarTono()
        let ruta = url.path, nucleo = self.nucleo
        Task {
            let (doc, lectura, nombre) = await Task.detached(priority: .userInitiated) {
                (try? DocumentoReflujo.abrir(ruta: ruta), nucleo.lecturaDeReflujo(documento: ruta),
                 nucleo.nombreDeDocumento(documento: ruta))
            }.value
            guard !self.cerrado else { return }
            if !nombre.isEmpty { self.modelo.nombre = nombre }
            guard let doc else {
                self.modelo.colocando = false
                self.modelo.aviso = "No se puede abrir este documento."
                return
            }
            self.documento = doc
            self.modelo.indice = doc.indice()
            self.avance.palabras = Int(doc.palabras())
            self.ponerLectura(lectura)
            if lectura.zoom.isFinite, lectura.zoom > 0 { self.desplazar.zoomScale = CGFloat(lectura.zoom) }
            self.colocarSiHaceFalta(irA: lectura.sitio)
            if lectura.columna > 0 { self.abrirTinta(siHay: true) }
        }
    }

    private func ponerLectura(_ l: LecturaReflujo) {
        lectura = l
        modelo.tamano = l.tamano
        modelo.tipo = l.tipo
        modelo.grosor = l.grosor
        modelo.fijada = l.columna > 0
        modelo.marcas = l.marcadores
    }

    /// La columna que toca: la fijada si hay tinta; si no, la que cabe.
    var columna: Float {
        if let l = lectura, l.columna > 0 { return Float(l.columna) }
        return columnaDeLecturaQueCabe(ancho: Float(max(desplazar.bounds.width, 320)))
    }

    private func colocarSiHaceFalta(irA: Float? = nil) {
        guard let doc = documento, let l = lectura else { return }
        let clave = (columna, l.tamano, l.tipo, l.grosor)
        if let c = colocadoCon, c == clave, irA == nil { return }
        if let c = colocandoAhora, c == clave { return }
        colocandoAhora = clave
        modelo.colocando = true
        let donde = irA ?? fraccion()
        Task {
            let m = await Task.detached(priority: .userInitiated) {
                doc.colocar(columna: clave.0, tamano: clave.1, tipo: clave.2, grosor: clave.3,
                            medidor: MedidorCoreTextReflujo())
            }.value
            guard !self.cerrado, let c = self.colocandoAhora, c == clave else { return }
            self.colocandoAhora = nil
            self.colocadoCon = clave
            self.maqueta = m
            self.lineas = [:]
            self.coincidencias = []
            self.modelo.colocando = false
            self.ponerLimites()
            self.irA(fraccion: donde)
            if self.modelo.buscando, !self.buscador.texto.isEmpty { self.buscar(self.buscador.texto) }
            self.alColocarLaVoz()
            self.alColocarMarcar()
        }
    }

    /// **De donde a donde va el documento a lo ancho** (`visor::limites`):
    /// sin tinta, la columna; con tinta o anotando, sus dos espacios.
    private func limites() -> (CGFloat, CGFloat) {
        guard let m = maqueta, let l = lectura else { return (0, CGFloat(columna)) }
        let c = CGFloat(m.columna)
        let tablas = m.colocados.compactMap { $0.caja.map { CGFloat($0.x + $0.ancho) } }.max() ?? c
        var (a, b) = (CGFloat(0), c)
        if l.columna > 0 || modelo.anotando {
            let lados = ladosDeLaColumna(lectura: l, columna: m.columna)
            a = -CGFloat(lados.first ?? 0)
            b = c + CGFloat(lados.last ?? 0)
        }
        return (a, max(b, tablas))
    }

    /// La pagina a la medida de lo colocado y el aumento dentro de sus topes.
    private func ponerLimites() {
        guard let m = maqueta else { return }
        let (a, b) = limites()
        let renglon = CGFloat(16 * Float(lectura?.tamano ?? 100) / 100 * 1.45)
        let antes = fraccion()
        izq = a
        anchoPagina = max(b - a, 1)
        let c = max(CGFloat(m.columna), 1)
        let hay = (lectura?.columna ?? 0) > 0 || modelo.anotando
        let lados = hay ? lectura.map { ladosDeLaColumna(lectura: $0, columna: m.columna) } ?? [] : []
        modelo.espacioIzq = CGFloat(lados.first ?? 0) / c
        modelo.espacioDer = CGFloat(lados.last ?? 0) / c
        altoPagina = CGFloat(m.alto) + renglon * 4
        let z = desplazar.zoomScale
        contenido.bounds = CGRect(x: 0, y: 0, width: anchoPagina, height: altoPagina)
        contenido.transform = CGAffineTransform(scaleX: z, y: z)
        contenido.center = CGPoint(x: anchoPagina * z / 2, y: altoPagina * z / 2)
        desplazar.contentSize = CGSize(width: anchoPagina * z, height: altoPagina * z)
        let minimo = CGFloat(aumentoMinimoDeLectura(anchoDoc: Float(anchoPagina), vista: Float(desplazar.bounds.width)))
        desplazar.minimumZoomScale = max(min(minimo, 1), 0.1)
        centrar()
        irA(fraccion: antes)
        pagina.setNeedsDisplay()
    }

    /// El texto va de borde a borde y empieza por debajo de la barra.
    private var huecoDeArriba: CGFloat { 70 + MargenDelReloj.arriba(de: desplazar) }

    /// Con la pagina mas estrecha que la vista, en medio.
    private func centrar() {
        let ancho = desplazar.contentSize.width
        let lado = max((desplazar.bounds.width - ancho) / 2, 0)
        let nuevo = UIEdgeInsets(top: huecoDeArriba, left: lado, bottom: 90, right: lado)
        guard desplazar.contentInset != nuevo else { return }
        let alPrincipio = desplazar.contentOffset.y <= 1 - desplazar.contentInset.top
        desplazar.contentInset = nuevo
        if alPrincipio { desplazar.contentOffset.y = -nuevo.top }
    }

    /// La vista se movio o cambio de tamano: la capa de pintar en lo que se
    /// ve y, sin tinta, la columna sigue al ancho.
    private func alColocarLaVista() {
        let visto = desplazar.bounds
        if pagina.frame != visto {
            pagina.frame = visto
        }
        pagina.setNeedsDisplay()
        ponerBarrita()
        if abs(desplazar.contentInset.top - huecoDeArriba) > 0.5 { centrar() }
        if abs(visto.width - anchoVisto) > 1 {
            anchoVisto = visto.width
            centrar()
            guard lectura?.columna == 0 else { return }
            recolocar?.cancel()
            let t = DispatchWorkItem { [weak self] in MainActor.assumeIsolated { self?.colocarSiHaceFalta() } }
            recolocar = t
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.25, execute: t)
        }
    }

    // MARK: Donde se esta

    private var altoDoc: CGFloat { CGFloat(maqueta?.alto ?? 0) }

    /// Lo de arriba de lo que se ve, en unidades.
    private var arriba: CGFloat {
        (desplazar.contentOffset.y + desplazar.contentInset.top) / max(desplazar.zoomScale, 0.0001)
    }

    private var altoVisto: CGFloat {
        (desplazar.bounds.height - desplazar.contentInset.top) / max(desplazar.zoomScale, 0.0001)
    }

    func fraccion() -> Float {
        guard altoDoc > 0 else { return lectura?.sitio ?? 0 }
        return Float(min(max(arriba / altoDoc, 0), 1))
    }

    func irA(y: CGFloat) {
        let z = desplazar.zoomScale
        let tope = max(desplazar.contentSize.height + desplazar.contentInset.bottom - desplazar.bounds.height,
                       -desplazar.contentInset.top)
        let o = min(max(y * z - desplazar.contentInset.top, -desplazar.contentInset.top), tope)
        desplazar.contentOffset = CGPoint(x: desplazar.contentOffset.x, y: o)
    }

    func irA(fraccion f: Float) { irA(y: CGFloat(f) * altoDoc) }

    func ir(a m: MarcadorReflujo) { irA(fraccion: m.fraccion) }

    func ir(aBloque b: UInt32) {
        guard let m = maqueta, let c = m.colocados.first(where: { ($0.bloque ?? 0) >= b && $0.bloque != nil }) else {
            return
        }
        irA(y: CGFloat(c.y) - 12)
    }

    /// El indice para la hoja del indice (el destino es el bloque).
    var entradasDelIndice: [EntradaIndice] {
        modelo.indice.enumerated().map { i, e in
            EntradaIndice(id: i, titulo: e.titulo, nivel: max(Int(e.nivel) - 1, 0), destino: Int(e.bloque))
        }
    }

    /// El bloque que se ve arriba (para marcar el capitulo en el indice).
    var bloqueDeArriba: Int {
        guard let m = maqueta else { return 0 }
        let y = arriba
        return Int(m.colocados.last(where: { CGFloat($0.y) <= y + 4 && $0.bloque != nil })?.bloque ?? 0)
    }

    // MARK: Pintar

    /// Pinta lo que se ve en la capa (sus coordenadas: las de la pantalla).
    func pintarVista(en ctx: CGContext, sucio: CGRect) {
        ctx.setFillColor(colores.papel)
        ctx.fill(sucio)
        // De la capa al contenido: la capa esta donde se ve (su origen es el
        // desplazamiento) y el contenido empieza en el borde izquierdo.
        let z = max(desplazar.zoomScale, 0.0001)
        let o = pagina.frame.origin
        ctx.saveGState()
        ctx.translateBy(x: -o.x, y: -o.y)
        ctx.scaleBy(x: z, y: z)
        ctx.translateBy(x: -izq, y: 0)
        let enUnidades = CGRect(x: (sucio.minX + o.x) / z + izq, y: (sucio.minY + o.y) / z,
                                width: sucio.width / z, height: sucio.height / z)
        if let c = maqueta.map({ CGFloat($0.columna) }), modelo.espacioIzq + modelo.espacioDer > 0 {
            for (r, x) in [(CGRect(x: -modelo.espacioIzq * c, y: 0, width: modelo.espacioIzq * c, height: altoPagina), CGFloat(0) - 8),
                           (CGRect(x: c + 8, y: 0, width: modelo.espacioDer * c, height: altoPagina), c + 8)] where r.width > 12 {
                PapelDeLosLados.pintar(r, hoja: x, paso: 22, tinta: colores.texto, fondo: nil, u: 1 / z, en: ctx, sucio: enUnidades)
            }
        }
        pintar(en: ctx, sucio: enUnidades, linea: 1 / z, conTinta: true, marcar: true)
        pintarMarcos(en: ctx, k: z)
        if let ed = editor {
            vinculos.pintar(ed.vinculos(), hoja: 0, herramienta: modelo.anotando ? modelo.herramienta : nil, en: ctx, u: 1 / z)
        }
        ctx.restoreGState()
    }

    /// Los marcos (y el que se arrastra), en unidades del lector.
    private func pintarMarcos(en ctx: CGContext, k: CGFloat) {
        for (i, m) in marcos.lista.enumerated() {
            PintarMarcos.pintar(m.rect, numero: i + 1, en: ctx, k: k)
        }
        if let a = inicioMarco, let b = finMarco {
            let r = CGRect(x: min(a.x, b.x), y: min(a.y, b.y), width: abs(a.x - b.x), height: abs(a.y - b.y))
            ctx.saveGState()
            ctx.setStrokeColor(PintarMarcos.azul.cgColor)
            ctx.setLineWidth(1.2 / max(k, 0.0001))
            ctx.setLineDash(phase: 0, lengths: [5 / max(k, 0.0001), 3 / max(k, 0.0001)])
            ctx.stroke(r)
            ctx.setFillColor(PintarMarcos.azul.withAlphaComponent(0.08).cgColor)
            ctx.fill(r)
            ctx.restoreGState()
        }
    }

    /// Pinta, en unidades del lector, lo que cae en `sucio`: el papel, cada
    /// bloque, lo encontrado, lo que suena y la tinta.
    private func pintar(en ctx: CGContext, sucio: CGRect, linea: CGFloat, conTinta: Bool, marcar: Bool) {
        guard let m = maqueta else { return }
        let cs = m.colocados
        var i = 0, hasta = cs.count
        while i < hasta {
            let mitad = (i + hasta) / 2
            let c = cs[mitad]
            let fondo = max(CGFloat(c.y + c.alto), c.caja.map { CGFloat($0.y + $0.alto) } ?? 0)
            if fondo < sucio.minY - 400 { i = mitad + 1 } else { hasta = mitad }
        }
        if marcar, let s = sonando, s < cs.count {
            let c = cs[s]
            let r = CGRect(x: CGFloat(c.sangria) - 4, y: CGFloat(c.y) - 2, width: CGFloat(c.ancho) + 8,
                           height: CGFloat(c.alto) + 4)
            ctx.setFillColor(UIColor(red: 1, green: 0.78, blue: 0.2, alpha: 0.22).cgColor)
            ctx.fill(r)
            if let p = palabra {
                ctx.setFillColor(UIColor(red: 1, green: 0.7, blue: 0.1, alpha: 0.45).cgColor)
                for q in cajas(de: s, p) { ctx.fill(q) }
            }
        }
        // Lo elegido leyendo, en el azul de elegir de Windows, debajo del texto.
        if marcar, let e = eleccion {
            ctx.setFillColor(UIColor(red: 0, green: 0.47, blue: 0.84, alpha: 0.30).cgColor)
            for (c, r) in rangos(e) where c < cs.count && CGFloat(cs[c].y) < sucio.maxY + 40
                && CGFloat(cs[c].y + cs[c].alto) > sucio.minY - 40 {
                for q in cajas(de: c, r) { ctx.fill(q) }
            }
        }
        if marcar, modelo.buscando, !coincidencias.isEmpty {
            for (k, e) in coincidencias.enumerated() {
                let c = Int(e.colocado)
                guard c < cs.count, CGFloat(cs[c].y) < sucio.maxY + 40,
                      CGFloat(cs[c].y + cs[c].alto) > sucio.minY - 40 else { continue }
                ctx.setFillColor(k == modelo.actual
                    ? UIColor(red: 1, green: 0.6, blue: 0, alpha: 0.55).cgColor
                    : UIColor(red: 1, green: 0.9, blue: 0.2, alpha: 0.45).cgColor)
                for q in cajas(de: c, NSRange(location: Int(e.inicio), length: Int(e.largo))) {
                    ctx.addPath(CGPath(roundedRect: q, cornerWidth: 2, cornerHeight: 2, transform: nil))
                    ctx.fillPath()
                }
            }
        }
        var k = i
        while k < cs.count {
            let c = cs[k]
            if CGFloat(c.y) > sucio.maxY + 40, c.caja.map({ CGFloat($0.y) > sucio.maxY }) ?? true { break }
            pintarColocado(k, c, en: ctx, linea: linea)
            k += 1
        }
        if conTinta { pintarTinta(en: ctx, sucio: sucio) }
    }

    private func pintarColocado(_ k: Int, _ c: ColocadoReflujo, en ctx: CGContext, linea: CGFloat) {
        if let caja = c.caja {
            let r = CGRect(x: CGFloat(caja.x), y: CGFloat(caja.y), width: CGFloat(caja.ancho), height: CGFloat(caja.alto))
            if caja.relleno {
                ctx.setFillColor(colores.cristal)
                ctx.fill(r)
            }
            ctx.setFillColor(colores.celda)
            ctx.fill(CGRect(x: r.minX, y: r.minY, width: linea, height: r.height))
            ctx.fill(CGRect(x: r.maxX - linea, y: r.minY, width: linea, height: r.height))
            if caja.arriba { ctx.fill(CGRect(x: r.minX, y: r.minY, width: r.width, height: linea)) }
            if caja.abajo { ctx.fill(CGRect(x: r.minX, y: r.maxY - linea, width: r.width, height: linea)) }
        }
        switch c.clase {
        case .regla, .capitulo:
            ctx.setFillColor(colores.raya)
            ctx.fill(CGRect(x: CGFloat(c.sangria), y: CGFloat(c.y), width: CGFloat(c.ancho), height: CGFloat(c.alto)))
            return
        default: break
        }
        let hueco = CGRect(x: CGFloat(c.sangria), y: CGFloat(c.y), width: CGFloat(c.ancho), height: CGFloat(c.alto))
        if c.recuadro {
            if let n = c.imagen {
                if let img = imagen(n) {
                    ctx.saveGState()
                    ctx.translateBy(x: hueco.minX, y: hueco.maxY)
                    ctx.scaleBy(x: 1, y: -1)
                    ctx.interpolationQuality = .high
                    ctx.draw(img, in: CGRect(origin: .zero, size: hueco.size))
                    ctx.restoreGState()
                } else {
                    ctx.setFillColor(colores.cristal)
                    ctx.fill(hueco)
                }
                return
            }
            ctx.setStrokeColor(colores.apagado)
            ctx.setLineWidth(linea)
            ctx.stroke(hueco.insetBy(dx: linea / 2, dy: linea / 2))
        }
        guard !c.texto.isEmpty else { return }
        let renglon = CGFloat(c.tam * c.interlineado)
        let f = LetrasDeLecturaIPad.compartidas.letra(familia: c.familia, negrita: LetrasDeLecturaIPad.esNegrita(c.peso),
                                                       cursiva: false, tam: CGFloat(c.tam))
        let asc = CTFontGetAscent(f), desc = CTFontGetDescent(f)
        for (n, (l, x)) in lineas(de: k, c).enumerated() {
            let y0 = CGFloat(c.y) + CGFloat(n) * renglon
            // El medio interlineado de CSS arriba y abajo de la letra.
            let base = y0 + (renglon - (asc + desc)) / 2 + asc
            ctx.saveGState()
            ctx.textMatrix = .identity
            ctx.translateBy(x: x, y: base)
            ctx.scaleBy(x: 1, y: -1)
            ctx.textPosition = .zero
            CTLineDraw(l, ctx)
            ctx.restoreGState()
        }
    }

    /// Los renglones de un colocado, partidos donde los partio Rust.
    private func lineas(de k: Int, _ c: ColocadoReflujo) -> [(CTLine, CGFloat)] {
        if let l = lineas[k] { return l }
        let todo = LetrasDeLecturaIPad.compartidas.atribuido(c.texto, familia: c.familia, peso: c.peso,
                                                              tam: CGFloat(c.tam), tramos: c.tramos,
                                                              color: colores.de(c.tinte))
        let largo = todo.length
        var pares: [(Int, Int)] = stride(from: 0, to: c.renglones.count - 1, by: 2).map {
            (Int(c.renglones[$0]), Int(c.renglones[$0 + 1]))
        }
        if pares.isEmpty { pares = [(0, largo)] }
        let salida: [(CTLine, CGFloat)] = pares.map { a, b in
            let a = min(a, largo), b = min(max(b, a), largo)
            let l = CTLineCreateWithAttributedString(todo.attributedSubstring(from: NSRange(location: a, length: b - a)))
            let w = CGFloat(CTLineGetTypographicBounds(l, nil, nil, nil))
            let x: CGFloat
            switch c.alineacion {
            case .izquierda: x = CGFloat(c.sangria)
            case .centro: x = CGFloat(c.sangria) + (CGFloat(c.ancho) - w) / 2
            case .derecha: x = CGFloat(c.sangria) + CGFloat(c.ancho) - w
            }
            return (l, x)
        }
        lineas[k] = salida
        return salida
    }

    /// Las cajas de unas letras de un colocado, en unidades del documento.
    private func cajas(de k: Int, _ r: NSRange) -> [CGRect] {
        guard let m = maqueta, k < m.colocados.count else { return [] }
        let c = m.colocados[k]
        let renglon = CGFloat(c.tam * c.interlineado)
        var pares: [(Int, Int)] = stride(from: 0, to: c.renglones.count - 1, by: 2).map {
            (Int(c.renglones[$0]), Int(c.renglones[$0 + 1]))
        }
        if pares.isEmpty { pares = [(0, (c.texto as NSString).length)] }
        var v: [CGRect] = []
        for (n, ((a, b), (l, x))) in zip(pares, lineas(de: k, c)).enumerated() {
            let i = max(r.location, a), f = min(NSMaxRange(r), b)
            guard f > i else { continue }
            let x0 = CTLineGetOffsetForStringIndex(l, i - a, nil)
            let x1 = CTLineGetOffsetForStringIndex(l, f - a, nil)
            v.append(CGRect(x: x + x0, y: CGFloat(c.y) + CGFloat(n) * renglon, width: max(x1 - x0, 2), height: renglon))
        }
        return v
    }

    private func imagen(_ n: UInt32) -> CGImage? {
        if let i = imagenes[n] { return i }
        guard !descodificando.contains(n), let doc = documento else { return nil }
        descodificando.insert(n)
        Task {
            let img = await Task.detached(priority: .utility) { () -> CGImage? in
                guard let datos = doc.imagen(n: n),
                      let fuente = CGImageSourceCreateWithData(datos as CFData, nil) else { return nil }
                return CGImageSourceCreateImageAtIndex(fuente, 0, nil)
            }.value
            if let img { self.imagenes[n] = img }
            self.pagina.setNeedsDisplay()
        }
        return nil
    }

    /// A que aumento se leyo la tinta con sus tiradores (`nil`, sin ellos).
    private var leidoCon: CGFloat?

    private func pintarTinta(en ctx: CGContext, sucio: CGRect) {
        guard let ed = editor else { return }
        let v = ed.version()
        // Con los tiradores, tambien lo de encima, a la medida de la pantalla.
        let z: CGFloat? = HerramientasDeTinta.conTiradores(modelo.herramienta) ? desplazar.zoomScale : nil
        if leido?.version != v || leidoCon != z {
            let caja = CGRect(x: izq - 200, y: -400, width: anchoPagina + 400, height: altoPagina + 800)
            if let l = HerramientasDeTinta.leer(ed, tiradores: z != nil, zoom: z ?? 1, caja: caja) {
                leido = (v, l)
                leidoCon = z
                adaptada = nil
            }
        }
        guard var l = leido?.lienzo, !l.figuras.isEmpty else { return }
        if colores.oscuro {
            if let a = adaptada, a.version == v {
                l = a.lienzo
            } else {
                l = l.sobrePapel(TonoHojas.papelOscuro, cache: &coloresAdaptados)
                adaptada = (v, l)
            }
        }
        PintorTintaHoja(lienzo: l).pintar(en: ctx, limites: sucio)
    }

    // MARK: Tono

    func aplicarTono() {
        colores = ColoresReflujo.de(TonoHojas(oscuro: ModoNoche.compartido.activo))
        desplazar.backgroundColor = UIColor(cgColor: colores.papel)
        lineas = [:]
        adaptada = nil
        coloresAdaptados = [:]
        pagina.setNeedsDisplay()
    }

    // MARK: La letra

    /// Cambia algo de la letra, **si se puede**: con tinta encima la letra
    /// esta fijada (lo anotado quedaria sobre otras palabras).
    private func cambiarLetra(_ cambio: (inout LecturaReflujo) -> Void) {
        guard var l = lectura else { return }
        if l.columna > 0 {
            avisar("La letra está fijada: hay tinta encima y el texto no puede moverse de su sitio")
            return
        }
        cambio(&l)
        ponerLectura(l)
        guardarLectura()
        colocarSiHaceFalta()
    }

    func cambiarTamano(_ mas: Bool) {
        cambiarLetra { $0.tamano = tamanoDeLetraVecino(actual: $0.tamano, mas: mas) }
    }

    func ponerTipo(_ t: UInt8) { cambiarLetra { $0.tipo = t } }
    func ponerGrosor(_ g: UInt8) { cambiarLetra { $0.grosor = g } }

    /// **El espacio para anotar de un lado**: `f` partes de la columna (0,
    /// ninguno). La primera vez fija la columna (`otro_espacio_de_lado`).
    func ponerEspacio(izquierda: Bool, _ f: CGFloat, fin: Bool) {
        guard var l = lectura else { return }
        let encajada = desplazar.contentSize.width <= desplazar.bounds.width + 2
        let fijaAhora = l.columna == 0
        let deAntes = modelo.espacioIzq
        // Lo que se ve ahora (sin tocar, anotando, los dos tercios).
        let i = izquierda ? f : modelo.espacioIzq, d = izquierda ? modelo.espacioDer : f
        if fijaAhora {
            if f <= 0 { return }
            l.columna = UInt32(max(columna.rounded(), 1))
        }
        let c = CGFloat(l.columna)
        l.lados = LadosReflujo(izq: UInt32((min(max(i, 0), CuentasDeEspacio.topeDeLectura) * c).rounded(.down)),
                               der: UInt32((min(max(d, 0), CuentasDeEspacio.topeDeLectura) * c).rounded(.down)))
        if l != lectura {
            let donde = fraccion(), x = desplazar.contentOffset.x, z = desplazar.zoomScale
            ponerLectura(l)
            ponerLimites()
            if encajada {
                // Todo a la vista: la hoja se encoge lo justo.
                desplazar.zoomScale = max(desplazar.minimumZoomScale, min(1, desplazar.bounds.width / anchoPagina))
                irA(fraccion: donde)
            } else {
                // Ampliada, el texto no se mueve.
                desplazar.contentOffset.x = max(-desplazar.contentInset.left, x + (modelo.espacioIzq - deAntes) * c * z)
            }
        }
        if fin { if fijaAhora { guardarLecturaYa() } else { guardarLectura() } }
    }

    /// El ancho de la columna en pantalla si no se ve todo a lo ancho.
    var hojaAmpliada: CGFloat? {
        guard let m = maqueta, desplazar.contentSize.width > desplazar.bounds.width + 2 else { return nil }
        return CGFloat(m.columna) * desplazar.zoomScale
    }

    // MARK: Anotar

    private func abrirTinta(siHay: Bool) {
        guard editor == nil else { return }
        let ruta = url.path, nucleo = self.nucleo
        Task {
            let ed = await Task.detached(priority: .userInitiated) { () -> EditorLienzo? in
                if siHay, !nucleo.hayTintaDeReflujo(documento: ruta) { return nil }
                return try? nucleo.anotarReflujo(documento: ruta)
            }.value
            guard let ed, self.editor == nil, !self.cerrado else { return }
            self.ponerEditor(ed)
        }
    }

    private func ponerEditor(_ ed: EditorLienzo) {
        editor = ed
        leido = nil
        adaptada = nil
        aplicarHerramienta(ed)
        empezarAMirarElDisco()
        pagina.setNeedsDisplay()
    }

    private func aplicarHerramienta(_ ed: EditorLienzo) {
        let h = modelo.anotando ? modelo.herramienta : "lapiz"
        tinta.aplicar(a: ed, herramienta: h, color: HerramientasDeTinta.color(de: h))
    }

    func alternarAnotar() {
        elegir(modelo.anotando ? "leer" : ultimaHerramienta)
    }

    /// **Elegir una herramienta**. La primera vez que se anota se fija la
    /// columna (y con ella la letra).
    func elegir(_ h: String) {
        if h != "leer", var l = lectura, l.columna == 0, maqueta != nil {
            l.columna = UInt32(columna.rounded())
            ponerLectura(l)
            guardarLecturaYa()
        }
        if HerramientasDeTinta.dibuja(h) { ultimaHerramienta = h }
        if h == "leer" { tinta.terminar() }
        modelo.herramienta = h
        tinta.ensenar(h)
        if h != "leer" {
            modelo.poniendoMarca = false
            if let ed = editor {
                aplicarHerramienta(ed)
            } else {
                do {
                    ponerEditor(try nucleo.anotarReflujo(documento: url.path))
                } catch {
                    modelo.aviso = "No se puede anotar aquí: \(error)"
                }
            }
        } else {
            programarGuardado()
        }
        ponerLimites()
        actualizarGestos()
        if h != "leer" { soltarElegido() } else { ponerBarrita() }
    }

    /// El primer Pencil que se apoya en este iPad: desde ahi el dedo mueve.
    private func verLapiz() {
        guard DedoSinLapiz.llegoUnLapiz() else { return }
        modelo.conDedo = false
        actualizarGestos()
    }

    func alternarDedo() {
        modelo.conDedo.toggle()
        actualizarGestos()
    }

    private func actualizarGestos() {
        var tipos: [UITouch.TouchType] = [.pencil]
        if marcos.activo {
            // Poniendo marcos: el lapiz, el dedo y el raton dibujan el marco
            // (se desplaza con dos dedos).
            tipos += [.direct, .indirectPointer]
        } else if modelo.anotando {
            tipos.append(.indirectPointer)
            if modelo.conDedo { tipos.append(.direct) }
        }
        gesto.allowedTouchTypes = tipos.map { NSNumber(value: $0.rawValue) }
        desplazar.panGestureRecognizer.minimumNumberOfTouches =
            marcos.activo || (modelo.anotando && modelo.conDedo) ? 2 : 1
    }

    private func aceptar(_ t: UITouch) -> Bool {
        guard maqueta != nil else { return false }
        if marcos.activo { return true }
        switch t.type {
        case .pencil:
            verLapiz()
            if !modelo.anotando { elegir(ultimaHerramienta) }
            return editor != nil
        case .direct:
            return modelo.anotando && modelo.conDedo && editor != nil
        default:
            return modelo.anotando && editor != nil
        }
    }

    private func trazo(_ fase: FasePuntero, _ toques: [UITouch]) {
        if marcos.activo || inicioMarco != nil {
            if let t = toques.last { trazoDeMarco(fase, t) }
            return
        }
        guard let ed = editor else { return }
        trazando = fase == .pulsar || fase == .mover
        if fase == .pulsar { tinta.alApoyar(en: ed, herramienta: modelo.herramienta) }
        for t in toques {
            let p = t.preciseLocation(in: contenido)
            let presion: Float? = t.type == .pencil && t.maximumPossibleForce > 0
                ? Float(min(max(t.force / t.maximumPossibleForce, 0), 1)) : nil
            _ = ed.puntero(fase: fase, x: Float(p.x + izq), y: Float(p.y), presion: presion, modificadores: 0,
                           zoom: Float(desplazar.zoomScale))
        }
        pagina.setNeedsDisplay()
        if fase == .soltar || fase == .cancelar {
            trazando = false
            // Una forma recien hecha vuelve a la flecha: la barra, con ella.
            let h = tinta.alLevantar(de: ed, en: toques.last?.location(in: desplazar), vista: desplazar)
            if modelo.anotando, !h.isEmpty, h != modelo.herramienta { modelo.herramienta = h }
            programarGuardado()
        }
    }

    func deshacer() {
        if editor?.deshacer() == true {
            pagina.setNeedsDisplay()
            tinta.modelo?.refrescarBarra()
            programarGuardado()
        }
    }

    func rehacer() {
        if editor?.rehacer() == true {
            pagina.setNeedsDisplay()
            tinta.modelo?.refrescarBarra()
            programarGuardado()
        }
    }

    // MARK: Guardar

    private func programarGuardado(espera: TimeInterval = 1.0) {
        guardadoPendiente?.cancel()
        guard let ed = editor else { return }
        let ruta = url.path, alDia = self.alDia
        let tarea = DispatchWorkItem { [weak self] in
            let junto = ControladorReflujoIPad.guardarTinta(ed, ruta: ruta, alDia: alDia)
            guard junto else { return }
            DispatchQueue.main.async { MainActor.assumeIsolated { self?.releer() } }
        }
        guardadoPendiente = tarea
        colaGuardar.asyncAfter(deadline: .now() + DibujarJuntos.espera(espera), execute: tarea)
    }

    private nonisolated static func guardarTinta(_ ed: EditorLienzo, ruta: String, alDia: AlDiaLector) -> Bool {
        guard ed.sinGuardar() else { return false }
        do {
            let r = try alDia.guardar(0, ed)
            if r.escrito {
                DispatchQueue.main.async {
                    NotificationCenter.default.post(name: .pixpinDocumentoAnotado, object: ruta)
                    NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
                }
            }
            return r.junto
        } catch {
            NSLog("PixPin: no se pudo guardar la tinta del visor: %@", "\(error)")
            return false
        }
    }

    private func lecturaDeAhora() -> LecturaReflujo? {
        guard var l = lectura else { return nil }
        if maqueta != nil { l.sitio = fraccion() }
        l.zoom = Float(desplazar.zoomScale)
        return l
    }

    func guardarLectura() {
        guard let l = lecturaDeAhora() else { return }
        lectura = l
        let ruta = url.path, nucleo = self.nucleo
        colaGuardar.async { try? nucleo.guardarLecturaDeReflujo(documento: ruta, lectura: l) }
    }

    /// Lo mismo, ya (antes de abrir la tinta, que necesita la columna).
    private func guardarLecturaYa() {
        guard let l = lecturaDeAhora() else { return }
        lectura = l
        let ruta = url.path, nucleo = self.nucleo
        colaGuardar.sync { _ = try? nucleo.guardarLecturaDeReflujo(documento: ruta, lectura: l) }
    }

    private func programarLectura() {
        lecturaPendiente?.cancel()
        let t = DispatchWorkItem { [weak self] in MainActor.assumeIsolated { self?.guardarLectura() } }
        lecturaPendiente = t
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.5, execute: t)
    }

    func cerrar() {
        guard !cerrado else { return }
        cerrado = true
        reloj.parar()
        avance.activo = false
        LeerEnVoz.compartida.desenganchar(self)
        guardadoPendiente?.cancel()
        lecturaPendiente?.cancel()
        recolocar?.cancel()
        guardarLectura()
        if let ed = editor {
            let ruta = url.path, alDia = self.alDia
            colaGuardar.async { _ = ControladorReflujoIPad.guardarTinta(ed, ruta: ruta, alDia: alDia) }
        }
        for v in vigias { NotificationCenter.default.removeObserver(v) }
        vigias = []
        mirarDisco?.invalidate()
        mirarDisco = nil
    }

    // MARK: Al dia con el disco

    private func empezarAMirarElDisco() {
        guard mirarDisco == nil, !cerrado else { return }
        let r = Timer(timeInterval: 1.5, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.mirarElDisco() }
        }
        RunLoop.main.add(r, forMode: .common)
        mirarDisco = r
    }

    private func mirarElDisco() {
        guard let ed = editor else { return }
        let abiertas = [0: ed.ruta()]
        let alDia = self.alDia
        colaGuardar.async { [weak self] in
            guard !alDia.cambiadas(abiertas).isEmpty else { return }
            DispatchQueue.main.async { MainActor.assumeIsolated { self?.releer() } }
        }
    }

    private func releer() {
        guard let viejo = editor, !viejo.sinGuardar(), !trazando else { return }
        let ruta = url.path, nucleo = self.nucleo, rutaTinta = viejo.ruta(), cola = colaGuardar
        Task {
            let (visto, ed) = await withCheckedContinuation { cont in
                cola.async {
                    let v = AlDiaLector.ver(rutaTinta)
                    cont.resume(returning: (v, try? nucleo.anotarReflujo(documento: ruta)))
                }
            }
            guard let ed, self.editor === viejo, !viejo.sinGuardar(), !self.trazando else { return }
            self.ponerEditor(ed)
            let alDia = self.alDia
            cola.async { alDia.apuntar(0, visto) }
        }
    }

    // MARK: Marcos para imprimir

    private func trazoDeMarco(_ fase: FasePuntero, _ t: UITouch) {
        let p = t.preciseLocation(in: contenido)
        let u = CGPoint(x: p.x + izq, y: p.y)
        switch fase {
        case .pulsar:
            inicioMarco = u
            finMarco = u
        case .mover:
            finMarco = u
        case .soltar:
            if let a = inicioMarco, abs(a.x - u.x) > 8, abs(a.y - u.y) > 8 {
                marcos.poner(CGRect(x: min(a.x, u.x), y: min(a.y, u.y), width: abs(a.x - u.x),
                                    height: abs(a.y - u.y)), parte: 0)
            }
            inicioMarco = nil
            finMarco = nil
        default:
            inicioMarco = nil
            finMarco = nil
        }
        pagina.setNeedsDisplay()
    }

    /// El boton del marco del riel (o la I): entra y sale de poner marcos.
    func alternarMarcos() {
        if modelo.anotando { elegir("leer") }
        modelo.poniendoMarca = false
        marcos.activo.toggle()
        actualizarGestos()
        pagina.setNeedsDisplay()
        ponerBarrita()
    }

    /// La ficha de un marco: a el.
    func irAMarco(_ i: Int) {
        guard i < marcos.lista.count else { return }
        irA(y: max(marcos.lista[i].rect.minY - 20, 0))
    }

    func quitarUltimoMarco() {
        if marcos.quitarUltimo() { pagina.setNeedsDisplay() }
    }

    /// **Los marcos en grupo** (⌘P con marcos): cada uno en su hoja, con lo
    /// anotado, en claro.
    func pdfDeMarcos() -> Data? {
        guard maqueta != nil, !marcos.lista.isEmpty else { return nil }
        let guardados = (colores, lineas, adaptada)
        colores = ColoresReflujo.de(TonoHojas())
        lineas = [:]
        adaptada = nil
        defer {
            (colores, lineas, adaptada) = guardados
            pagina.setNeedsDisplay()
        }
        let datos = NSMutableData()
        guard let consumidor = CGDataConsumer(data: datos as CFMutableData),
              let ctx = CGContext(consumer: consumidor, mediaBox: nil, nil) else { return nil }
        for m in marcos.lista {
            let r = m.rect
            guard r.width > 1, r.height > 1 else { continue }
            // Una hoja A4 a lo ancho del marco, con la Y hacia abajo.
            let k = 595 / r.width
            var caja = CGRect(x: 0, y: 0, width: 595, height: r.height * k)
            ctx.beginPage(mediaBox: &caja)
            ctx.saveGState()
            ctx.translateBy(x: 0, y: caja.height)
            ctx.scaleBy(x: k, y: -k)
            ctx.translateBy(x: -r.minX, y: -r.minY)
            ctx.clip(to: r)
            UIGraphicsPushContext(ctx)
            pintar(en: ctx, sucio: r, linea: 1 / k, conTinta: true, marcar: false)
            UIGraphicsPopContext()
            ctx.restoreGState()
            ctx.endPage()
        }
        ctx.closePDF()
        return datos as Data
    }

    func imprimirMarcos() {
        guard let d = pdfDeMarcos() else { return }
        SalidaDocumentoIPad.imprimir(d, titulo: (modelo.nombre as NSString).deletingPathExtension, desde: desplazar)
    }

    // MARK: Cambiar el nombre (F2)

    func empezarRenombrar() {
        modelo.nombreNuevo = (modelo.nombre as NSString).deletingPathExtension
        modelo.renombrando = true
    }

    /// La tinta y lo que se recuerda se guardan antes: un documento suelto se
    /// mueve con sus hermanos y todo va con el.
    func confirmarNombre(_ escrito: String) {
        modelo.renombrando = false
        guardadoPendiente?.cancel()
        guardarLectura()
        let ed = editor, ruta = url.path, alDia = self.alDia, nucleo = self.nucleo, cola = colaGuardar
        Task {
            let r: DocumentoRenombrado? = await withCheckedContinuation { cont in
                cola.async {
                    if let ed { _ = ControladorReflujoIPad.guardarTinta(ed, ruta: ruta, alDia: alDia) }
                    cont.resume(returning: try? nucleo.renombrarDocumento(documento: ruta, escrito: escrito))
                }
            }
            self.renombrado(r)
        }
    }

    private func renombrado(_ r: DocumentoRenombrado?) {
        let sinExtension = { (n: String) in (n as NSString).deletingPathExtension }
        switch r {
        case .sinCambios:
            return
        case let .enElChat(nombre):
            modelo.nombre = nombre
            avisar("Ahora se llama «\(sinExtension(nombre))»")
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
        case let .enDisco(nombre, ruta):
            url = URL(fileURLWithPath: ruta)
            modelo.nombre = nombre
            // La tinta abierta era de la ruta de antes: se vuelve a abrir.
            let habia = editor != nil
            editor = nil
            leido = nil
            adaptada = nil
            let alDia = self.alDia
            colaGuardar.async { alDia.olvidar() }
            marcos.mudar(a: url, nucleo: nucleo)
            if habia { abrirTinta(siHay: true) }
            pagina.setNeedsDisplay()
            avisar("Ahora se llama «\(sinExtension(nombre))»")
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
        case let .yaExiste(nombre):
            avisar("Ya hay un archivo que se llama «\(nombre)»")
        case .noSePuede, nil:
            avisar("No se pudo cambiar el nombre")
        }
    }

    // MARK: Marcadores

    func ponerMarca(emoji: String) {
        guard var l = lectura else { return }
        if emoji == VozAlta.emojiDeVoz { return leerDesdeAqui() }
        l.marcadores = conMarcadorDeLectura(marcadores: l.marcadores, fraccion: fraccion(), emoji: emoji,
                                            ahora: UInt64(Date().timeIntervalSince1970 * 1000))
        modelo.poniendoMarca = false
        ponerLectura(l)
        guardarLectura()
    }

    func nombrarMarca(_ m: MarcadorReflujo, _ nombre: String) {
        guard var l = lectura, let i = l.marcadores.firstIndex(where: { $0.id == m.id }) else { return }
        l.marcadores[i].emoji = NombreDeMarca.poner(nombre, a: m.emoji)
        ponerLectura(l)
        guardarLectura()
    }

    func quitarMarca(_ m: MarcadorReflujo) {
        guard var l = lectura else { return }
        l.marcadores.removeAll { $0.id == m.id }
        ponerLectura(l)
        guardarLectura()
    }

    func quitarMarcas() {
        guard var l = lectura else { return }
        l.marcadores = []
        ponerLectura(l)
        guardarLectura()
    }

    private func ponerVerde(_ v: VozReflujo?) {
        guard var l = lectura else { return }
        l.voz = v
        ponerLectura(l)
        guardarLectura()
    }

    // MARK: Buscar

    func buscar(_ q: String) {
        guard let doc = documento else { return }
        let consulta = q.trimmingCharacters(in: .whitespaces)
        coincidencias = consulta.isEmpty ? [] : doc.buscar(consulta: consulta)
        let cs = maqueta?.colocados ?? []
        let y = arriba
        modelo.actual = coincidencias.isEmpty ? nil : (coincidencias.firstIndex { e in
            Int(e.colocado) < cs.count && CGFloat(cs[Int(e.colocado)].y + cs[Int(e.colocado)].alto) >= y
        } ?? 0)
        mostrarBuscada()
    }

    func siguiente(_ paso: Int) {
        guard !coincidencias.isEmpty else { return }
        let n = coincidencias.count
        modelo.actual = ((modelo.actual ?? -paso) + paso + n) % n
        mostrarBuscada()
    }

    /// La barra de buscar, con lo suyo.
    func prepararElBuscador() {
        buscador.alAbrir = { [weak self] in
            self?.modelo.buscando = true
            self?.quietud.buscando = true
        }
        buscador.alBuscar = { [weak self] q in self?.buscar(q) }
        buscador.alMover = { [weak self] p in self?.siguiente(p) }
        buscador.alCerrar = { [weak self] in
            self?.dejarDeBuscar()
            self?.quietud.buscando = false
        }
    }

    private func mostrarBuscada() {
        if !buscador.texto.isEmpty { buscador.decir(coincidencias.count, (modelo.actual ?? -1) + 1) }
        pagina.setNeedsDisplay()
        guard let i = modelo.actual, i < coincidencias.count, let m = maqueta else { return }
        let c = Int(coincidencias[i].colocado)
        guard c < m.colocados.count else { return }
        let y = CGFloat(m.colocados[c].y)
        if y < arriba + 20 || y > arriba + altoVisto * 0.8 { irA(y: max(y - altoVisto * 0.3, 0)) }
    }

    func dejarDeBuscar() {
        modelo.buscando = false
        coincidencias = []
        modelo.actual = nil
        pagina.setNeedsDisplay()
    }

    // MARK: Desplazar sola

    func alternarAvance() {
        if avance.activo {
            avance.activo = false
            reloj.parar()
            return
        }
        guard maqueta != nil else { return }
        if LeerEnVoz.compartida.suena(url.path) { LeerEnVoz.compartida.soltar() }
        avance.ppm = nucleo.palabrasPorMinuto()
        avance.enMarcha = true
        avance.antes = nil
        avance.activo = true
        if (avance.palabras ?? 0) <= 0 { avance.palabras = max(Int(documento?.palabras() ?? 0), 250) }
        reloj.empezar()
    }

    func cambiarVelocidad(_ sentido: Int32) {
        avance.ppm = otraVelocidadDeLeer(ppm: avance.ppm, sentido: sentido)
        reloj.reponerQuedan()
        let ppm = avance.ppm, nucleo = self.nucleo
        colaGuardar.async { try? nucleo.guardarPalabrasPorMinuto(ppm: ppm) }
    }

    // MARK: Escuchar

    private var voz: LeerEnVoz { .compartida }

    var escuchando: Bool { enganchada && voz.suena(url.path) }

    private func fracciones(_ m: MaquetaReflujo) -> [Float] {
        let alto = max(m.alto, 1)
        return m.paraLeer.map { Int($0) < m.colocados.count ? min(max(m.colocados[Int($0)].y / alto, 0), 1) : 0 }
    }

    /// **El verde, aqui** (Android `ponerElVerdeAqui`): se leera desde lo que
    /// asoma arriba; si ya se escucha, sigue desde ahi.
    private func leerDesdeAqui() {
        guard var l = lectura, let m = maqueta else { return }
        modelo.poniendoMarca = false
        let idx = m.paraLeer.map { Int($0) }.filter { $0 < m.colocados.count }
        guard !idx.isEmpty else { return avisar("Este documento no tiene texto que leer") }
        let y = arriba, fr = fracciones(m)
        let i = idx.firstIndex { CGFloat(m.colocados[$0].y + m.colocados[$0].alto) > y + 4 } ?? 0
        l.voz = VozReflujo(parrafo: UInt32(i), fraccion: i < fr.count ? fr[i] : 0)
        ponerLectura(l)
        guardarLecturaYa()
        if escuchando { voz.leer(desde: i) }
        pagina.setNeedsDisplay()
        avisar("Se leerá desde aquí")
    }

    /// **Escuchar**: con la voz puesta, play/pausa; si no, se empieza por el
    /// verde o, si no hay, por lo que asoma arriba.
    func escuchar() {
        if escuchando {
            voz.alternar()
            return
        }
        guard let m = maqueta else { return }
        let idx = m.paraLeer.map { Int($0) }.filter { $0 < m.colocados.count }
        guard !idx.isEmpty else {
            avisar("Este documento no tiene texto que leer")
            return
        }
        if avance.activo { alternarAvance() }
        let fr = fracciones(m)
        let y = arriba
        let porArriba = idx.firstIndex { CGFloat(m.colocados[$0].y + m.colocados[$0].alto) > y + 4 } ?? 0
        let desde = lectura?.voz.flatMap { parrafoDelVerde(fracciones: fr, verde: $0) }.map { Int($0) } ?? porArriba
        let parrafos = idx.map { m.colocados[$0].texto }
        let muestra = String(parrafos.dropFirst(desde).prefix(40).joined(separator: " ").prefix(4000))
        let idioma = VozAlta.idiomaParaLeer(muestra: muestra, lang: "", delEquipo: "es")
        let titulo = documento.map { $0.titulo() }.flatMap { $0.isEmpty ? nil : $0 }
            ?? (modelo.nombre as NSString).deletingPathExtension
        let ruta = url.path, nucleo = self.nucleo
        let cola = DispatchQueue(label: "pixpin.voz.verde.reflujo", qos: .utility)
        let doc = LeerEnVoz.Documento(clave: ruta, titulo: titulo, parrafos: parrafos, idioma: idioma) { i in
            let verde = i.map { VozReflujo(parrafo: UInt32($0), fraccion: $0 < fr.count ? fr[$0] : 0) }
            cola.async {
                var l = nucleo.lecturaDeReflujo(documento: ruta)
                l.voz = verde
                try? nucleo.guardarLecturaDeReflujo(documento: ruta, lectura: l)
            }
        }
        guard voz.arrancar(doc, lector: self) else {
            avisar("El \(esteAparato) no tiene voz para «\(VozAlta.partes(idioma).lengua)»: Ajustes › Accesibilidad › Contenido leído")
            return
        }
        enganchada = true
        voz.leer(desde: min(desde, parrafos.count - 1))
        modelo.poniendoMarca = false
        objectWillChange.send()
    }

    /// Ya hay algo colocado: si se estaba escuchando este documento con el
    /// visor cerrado, se engancha.
    private func alColocarLaVoz() {
        guard engancharAlColocar, let m = maqueta else { return }
        engancharAlColocar = false
        guard voz.suena(url.path), !enganchada else { return }
        enganchada = voz.enganchar(self, clave: url.path, cuantos: m.paraLeer.count)
    }

    // MARK: Compartir e imprimir

    /// Donde empieza cada hoja del ultimo `pdf()`.
    private var cortesDelPdf: [CGFloat] = []

    /// **Miniaturas**: el documento en hojas de papel, con lo anotado.
    func verHojas() {
        guard !ConClave.noDeja(url), let u = pdf() else { return }
        guard let doc = PDFDocument(url: u) else { return SalidaDocumentoIPad.olvidar(u) }
        let y = (desplazar.contentOffset.y + desplazar.contentInset.top) / max(desplazar.zoomScale, 0.01)
        modelo.enHojas = DocumentoEnHojas(pdf: u, doc: doc, actual: max(cortesDelPdf.lastIndex { $0 <= y + 1 } ?? 0, 0))
    }

    func ir(aHoja i: Int) {
        if cortesDelPdf.indices.contains(i) { irA(y: cortesDelPdf[i]) }
    }

    /// Las hojas en otro orden, en un PDF nuevo (lo anotado ya va pintado).
    func guardarReorganizado(_ h: DocumentoEnHojas, _ orden: [Int], chat: String?) async -> Bool {
        guard let salida = GuardarHojas.temporal((modelo.nombre as NSString).deletingPathExtension),
              await GuardarHojas.escribir(h.doc, pdf: h.pdf, orden: orden, en: salida),
              let (u, m) = await GuardarHojas.colocar(salida, junto: url, chat: chat) else { return false }
        let fuera = HojasSinImprimir.leer(url, de: h.doc.pageCount)
        HojasSinImprimir.guardar(u, Set(orden.indices.filter { fuera.contains(orden[$0]) }), de: orden.count)
        GuardarHojas.abrir(u, chat: chat, mensaje: m)
        return true
    }

    /// **El documento en hojas de papel**, con lo anotado: cada hoja corta
    /// entre dos bloques (sin partir renglones), en claro.
    func pdf(conTinta: Bool = true) -> URL? {
        guard let m = maqueta else { return nil }
        let (a, b) = limites()
        let ancho = max(b - a, 1)
        let margen = ancho * 0.06
        let papel = CGRect(x: 0, y: 0, width: 595, height: 842)
        let k = papel.width / (ancho + 2 * margen)
        let util = (papel.height / k) - 2 * margen
        // Los cortes: donde empieza cada hoja.
        var cortes: [CGFloat] = [0]
        var desde: CGFloat = 0
        let fin = CGFloat(m.alto)
        while desde + util < fin {
            var corte = desde + util
            if let c = m.colocados.first(where: { CGFloat($0.y) < corte && CGFloat($0.y + $0.alto) > corte }),
               CGFloat(c.y) > desde + util * 0.5 {
                corte = CGFloat(c.y)
            }
            cortes.append(corte)
            desde = corte
        }
        cortesDelPdf = cortes
        let guardados = (colores, lineas, adaptada)
        colores = ColoresReflujo.de(TonoHojas())
        lineas = [:]
        adaptada = nil
        defer {
            (colores, lineas, adaptada) = guardados
            pagina.setNeedsDisplay()
        }
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("anotado-\(UUID().uuidString)")
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let nombre = (modelo.nombre as NSString).deletingPathExtension
        let salida = dir.appendingPathComponent("\(nombre.isEmpty ? "Documento" : nombre).pdf")
        let pintor = UIGraphicsPDFRenderer(bounds: papel)
        // Las zonas vinculadas, en la hoja donde cae cada una.
        let zonas = conTinta ? editor?.vinculos() ?? [] : []
        let enlaces = EnlacesDelPdf(hojas: cortes.indices.map { n in
            let y0 = cortes[n], y1 = n + 1 < cortes.count ? cortes[n + 1] : fin + 40
            return EnlacesDelPdf.deLaHoja(zonas, caja: CGRect(x: a - margen, y: y0, width: ancho + 2 * margen, height: y1 - y0), k: k)
                .map { (zona: $0.zona, caja: $0.caja.offsetBy(dx: 0, dy: margen * k)) }
        })
        do {
            try pintor.writePDF(to: salida) { c in
                for (n, y0) in cortes.enumerated() {
                    c.beginPage()
                    enlaces.poner(en: c.cgContext, hoja: n, alto: papel.height, girado: true)
                    let y1 = n + 1 < cortes.count ? cortes[n + 1] : fin + 40
                    let ctx = c.cgContext
                    ctx.saveGState()
                    ctx.scaleBy(x: k, y: k)
                    ctx.translateBy(x: margen - a, y: margen - y0)
                    let zona = CGRect(x: a, y: y0, width: ancho, height: y1 - y0)
                    ctx.clip(to: zona.insetBy(dx: -margen, dy: 0))
                    pintar(en: ctx, sucio: zona, linea: 1 / k, conTinta: conTinta, marcar: false)
                    ctx.restoreGState()
                }
            }
        } catch {
            return nil
        }
        return salida
    }

    /// Si hay algo anotado que quitar o llevar.
    var hayAnotado: Bool { (editor?.cuantosElementos() ?? 0) > 0 || !modelo.marcas.isEmpty }

    /// Lo ultimo anotado, al disco, y luego `hacer`.
    func guardarTodoYa(_ hacer: @escaping @MainActor () -> Void) {
        let (ed, ruta, alDia) = (editor, url.path, self.alDia)
        colaGuardar.async {
            if let ed { _ = ControladorReflujoIPad.guardarTinta(ed, ruta: ruta, alDia: alDia) }
            DispatchQueue.main.async { MainActor.assumeIsolated { hacer() } }
        }
    }

    func imprimir() {
        if !marcos.lista.isEmpty {
            imprimirMarcos()
            return
        }
        guard let hecho = pdf(), var d = try? Data(contentsOf: hecho) else { return }
        SalidaDocumentoIPad.olvidar(hecho)
        // Las hojas marcadas «no imprimir», fuera.
        if let doc = PDFDocument(data: d) {
            let fuera = HojasSinImprimir.leer(url, de: doc.pageCount)
            if !fuera.isEmpty {
                guard let otro = HojasSinImprimir.sinEllas(doc, fuera)?.dataRepresentation() else {
                    return avisar("Todas las hojas están marcadas para no imprimir")
                }
                d = otro
            }
        }
        SalidaDocumentoIPad.imprimir(d, titulo: (modelo.nombre as NSString).deletingPathExtension, desde: desplazar)
    }

    func avisar(_ texto: String) {
        modelo.nota = texto
        tareaNota?.cancel()
        let t = DispatchWorkItem { [weak self] in MainActor.assumeIsolated { self?.modelo.nota = nil } }
        tareaNota = t
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.5, execute: t)
    }
}

extension ControladorReflujoIPad: UIScrollViewDelegate {
    func viewForZooming(in scrollView: UIScrollView) -> UIView? { contenido }

    func scrollViewDidZoom(_ scrollView: UIScrollView) {
        centrar()
        pagina.setNeedsDisplay()
        programarLectura()
    }

    func scrollViewDidScroll(_ scrollView: UIScrollView) {
        // El candado del lado: arrastrando, a lo ancho se queda donde estaba.
        if modelo.sinLado, !scrollView.isZooming, scrollView.isDragging || scrollView.isDecelerating,
           let x = xAlArrastrar, abs(scrollView.contentOffset.x - x) > 0.5 {
            scrollView.contentOffset.x = x
        }
        let f = Double(fraccion())
        if abs(f - modelo.progreso) > 0.004 || (f >= 1 && modelo.progreso < 1) { modelo.progreso = f }
        programarLectura()
    }

    func scrollViewWillBeginDragging(_ scrollView: UIScrollView) {
        xAlArrastrar = scrollView.contentOffset.x
    }
}

extension ControladorReflujoIPad: UIPencilInteractionDelegate {
    func pencilInteraction(_ interaction: UIPencilInteraction, didReceiveTap tap: UIPencilInteraction.Tap) {
        guard UIPencilInteraction.preferredTapAction != .ignore else { return }
        elegir(modelo.herramienta == "borrador" ? ultimaHerramienta : "borrador")
    }
}

extension ControladorReflujoIPad: LectorEnganchado {
    func vozSuena(_ i: Int, primero: Bool) {
        guard let m = maqueta, i >= 0, i < m.paraLeer.count else { return }
        let k = Int(m.paraLeer[i])
        guard k < m.colocados.count else { return }
        sonando = k
        palabra = nil
        let c = m.colocados[k]
        let y = CGFloat(c.y), abajo = CGFloat(c.y + c.alto)
        if !modelo.anotando, y < arriba + altoVisto * 0.08 || abajo > arriba + altoVisto * 0.85 {
            irA(y: max(y - altoVisto * 0.25, 0))
        }
        ponerVerde(VozReflujo(parrafo: UInt32(i), fraccion: min(max(c.y / max(m.alto, 1), 0), 1)))
    }

    func vozPalabra(_ r: NSRange?) { palabra = r }

    func vozAcabo() {
        sonando = nil
        palabra = nil
        ponerVerde(nil)
    }

    func vozFuera() {
        enganchada = false
        sonando = nil
        palabra = nil
    }
}

// MARK: - Elegir y marcar el texto (Windows `visor/marcar.rs`)

/// Un sitio del texto del visor: el colocado y la letra (en UTF-16).
struct LetraReflujo: Comparable {
    var colocado: Int
    var letra: Int

    static func < (a: LetraReflujo, b: LetraReflujo) -> Bool {
        (a.colocado, a.letra) < (b.colocado, b.letra)
    }
}

/// Lo elegido leyendo: de donde se empezo (la ancla) a donde va el dedo.
typealias EleccionReflujo = (ancla: LetraReflujo, punta: LetraReflujo)

extension ControladorReflujoIPad {
    private func montarVinculos() {
        tinta.vinculos = vinculos
        vinculos.todas = { [weak self] in self?.editor?.vinculos() ?? [] }
        vinculos.editor = { [weak self] _ in self?.editor }
        vinculos.repintar = { [weak self] in self?.pagina.setNeedsDisplay() }
        vinculos.alCambiar = { [weak self] _ in
            self?.pagina.setNeedsDisplay()
            self?.programarGuardado()
        }
        vinculos.irA = { [weak self] z in
            guard let self else { return }
            self.irA(y: max(z.caja.midY - self.altoVisto * 0.4, 0))
        }
    }

    fileprivate func montarMarcar() {
        montarVinculos()
        marcar.pulsar = { [weak self] b in self?.pulsarBarrita(b) }
        elegirConToques.debeEmpezar = { [weak self] g in
            guard let self, !self.modelo.anotando, !self.marcos.activo, self.maqueta != nil,
                  !self.enTirador(g.location(in: self.desplazar)) else { return false }
            return self.letra(en: self.enUnidades(g), cerca: false) != nil
        }
        elegirConToques.alMantener = { [weak self] g in self?.mantenerLeyendo(g) }
        elegirConToques.alDobleToque = { [weak self] g in self?.dobleToqueLeyendo(g) }
        elegirConToques.poner(en: desplazar)
        toqueMarca.debeEmpezar = { [weak self] p in self?.toqueLeyendo(p) ?? false }
        toqueMarca.alTocar = { [weak self] p in self?.tocarLeyendo(p) }
        toqueMarca.poner(en: desplazar)
        elegirParaLasCapturas()
        for t in tiradores {
            desplazar.addSubview(t)
            // La hoja no se desplaza con un tirador en la mano.
            desplazar.panGestureRecognizer.require(toFail: t.arrastre)
            t.alArrastrar = { [weak self, weak t] g in if let t { self?.arrastrarTirador(t, g) } }
        }
    }

    // MARK: Los tiradores

    private func enTirador(_ p: CGPoint) -> Bool {
        tiradores.contains { !$0.isHidden && $0.point(inside: $0.convert(p, from: desplazar), with: nil) }
    }

    /// Las capturas (`-PixPinModo elegido`): un trozo ya elegido.
    private func elegirParaLasCapturas() {
        guard UserDefaults.standard.string(forKey: "PixPinModo") == "elegido" else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + 4) { [weak self] in
            guard let self, let m = self.maqueta,
                  let k = m.colocados.firstIndex(where: { self.deTexto($0) && ($0.texto as NSString).length > 24 }) else { return }
            self.eleccion = (ancla: LetraReflujo(colocado: k, letra: 3), punta: LetraReflujo(colocado: k, letra: 22))
            self.pagina.setNeedsDisplay()
            self.ponerBarrita()
        }
    }

    /// Los renglones de los extremos de lo elegido, en la hoja que se desplaza.
    private func extremos() -> (CGRect, CGRect)? {
        guard let e = eleccion else { return nil }
        let r = rangos(e)
        guard let p = r.first, let u = r.last, let a = cajas(de: p.0, p.1).first, let b = cajas(de: u.0, u.1).last else { return nil }
        func enHoja(_ c: CGRect) -> CGRect { contenido.convert(c.offsetBy(dx: -izq, dy: 0), to: desplazar) }
        return (enHoja(a), enHoja(b))
    }

    /// Pone los tiradores en su sitio (o los quita): leyendo, con algo
    /// elegido y ya levantado el dedo que lo eligio.
    fileprivate func colocarTiradores() {
        guard !modelo.anotando, !marcos.activo, marcar.deMarca == nil, palabraDeInicio == nil, let (a, b) = extremos() else {
            for t in tiradores where !t.isHidden { t.isHidden = true }
            return
        }
        tiradores[0].poner(en: a)
        tiradores[1].poner(en: b)
    }

    private func arrastrarTirador(_ t: TiradorDeTexto, _ g: UIPanGestureRecognizer) {
        let p = g.location(in: desplazar)
        switch g.state {
        case .began:
            guard let e = eleccion, let (a, b) = extremos() else { return }
            let caja = t.fin ? b : a
            let borde = CGPoint(x: t.fin ? caja.maxX : caja.minX, y: caja.midY)
            let m = TiradorEnLaMano(fija: t.fin ? min(e.ancla, e.punta) : max(e.ancla, e.punta),
                                    desvio: CGPoint(x: borde.x - p.x, y: borde.y - p.y))
            m.lupa = UITextLoupeSession.begin(at: borde, fromSelectionWidgetView: t, in: desplazar)
            m.reloj = Timer.scheduledTimer(withTimeInterval: 1.0 / 60, repeats: true) { [weak self, weak g] _ in
                MainActor.assumeIsolated { if let g { self?.empujarLaHoja(g) } }
            }
            enLaMano = m
            ponerBarrita()
        case .changed:
            alargar(hasta: p)
        default:
            enLaMano?.soltar()
            enLaMano = nil
            ponerBarrita()
        }
    }

    /// Lo elegido, del extremo fijo a donde va el dedo.
    private func alargar(hasta p: CGPoint) {
        guard let m = enLaMano else { return }
        let q = CGPoint(x: p.x + m.desvio.x, y: p.y + m.desvio.y)
        if let l = letra(en: enUnidades(desdeVista: q), cerca: true), l != m.fija, l != eleccion?.punta || eleccion?.ancla != m.fija {
            eleccion = (ancla: m.fija, punta: l)
            pagina.setNeedsDisplay()
            colocarTiradores()
        }
        guard let e = eleccion, let (a, b) = extremos() else { return }
        let alFinal = e.punta > e.ancla, caja = alFinal ? b : a
        m.lupa?.move(to: q, withCaretRect: CGRect(x: alFinal ? caja.maxX : caja.minX, y: caja.minY, width: 2, height: caja.height),
                     trackingCaret: false)
    }

    /// Cerca del borde de arriba o de abajo, la hoja sigue sola.
    private func empujarLaHoja(_ g: UIPanGestureRecognizer) {
        guard enLaMano != nil else { return }
        let p = g.location(in: desplazar)
        let d = TiradorEnLaMano.empuje(p.y - desplazar.contentOffset.y, alto: desplazar.bounds.height)
        guard d != 0 else { return }
        let tope = max(-desplazar.contentInset.top,
                       desplazar.contentSize.height + desplazar.contentInset.bottom - desplazar.bounds.height)
        let y = min(tope, max(-desplazar.contentInset.top, desplazar.contentOffset.y + d))
        guard abs(y - desplazar.contentOffset.y) > 0.1 else { return }
        desplazar.contentOffset.y = y
        alargar(hasta: g.location(in: desplazar))
    }

    /// Un punto de un toque, en unidades del lector (las de la tinta).
    private func enUnidades(_ g: UIGestureRecognizer) -> CGPoint {
        let p = g.location(in: contenido)
        return CGPoint(x: p.x + izq, y: p.y)
    }

    private func enUnidades(desdeVista p: CGPoint) -> CGPoint {
        let q = contenido.convert(p, from: desplazar)
        return CGPoint(x: q.x + izq, y: q.y)
    }

    /// Si un colocado tiene texto que elegir (no una raya, una imagen o un
    /// recuadro).
    private func deTexto(_ c: ColocadoReflujo) -> Bool {
        guard !c.texto.isEmpty, !c.recuadro else { return false }
        switch c.clase {
        case .regla, .capitulo: return false
        default: return true
        }
    }

    /// Los renglones de un colocado: de que letra a que letra (UTF-16).
    private func paresDe(_ c: ColocadoReflujo) -> [(Int, Int)] {
        let pares: [(Int, Int)] = stride(from: 0, to: c.renglones.count - 1, by: 2).map {
            (Int(c.renglones[$0]), Int(c.renglones[$0 + 1]))
        }
        return pares.isEmpty ? [(0, (c.texto as NSString).length)] : pares
    }

    /// **La letra bajo un punto** del documento (unidades), preguntada a los
    /// mismos renglones que se pintan. `cerca`: arrastrando, la del texto
    /// mas cercano aunque el dedo se salga de el.
    fileprivate func letra(en p: CGPoint, cerca: Bool) -> LetraReflujo? {
        guard let m = maqueta else { return nil }
        let cs = m.colocados
        var i = 0, hasta = cs.count
        while i < hasta {
            let mitad = (i + hasta) / 2
            if CGFloat(cs[mitad].y + cs[mitad].alto) < p.y - 400 { i = mitad + 1 } else { hasta = mitad }
        }
        var mejor: (d: CGFloat, k: Int)?
        var k = i
        while k < cs.count {
            let c = cs[k]
            if CGFloat(c.y) > p.y + 400 { break }
            if deTexto(c) {
                let caja = CGRect(x: CGFloat(c.sangria) - 4, y: CGFloat(c.y), width: CGFloat(c.ancho) + 8,
                                  height: CGFloat(c.alto))
                let dy = p.y < caja.minY ? caja.minY - p.y : (p.y > caja.maxY ? p.y - caja.maxY : 0)
                let dx = p.x < caja.minX ? caja.minX - p.x : (p.x > caja.maxX ? p.x - caja.maxX : 0)
                if dx == 0, dy == 0 {
                    mejor = (0, k)
                    break
                }
                if cerca, mejor.map({ dy * 4 + dx < $0.d }) ?? true { mejor = (dy * 4 + dx, k) }
            }
            k += 1
        }
        guard let j = mejor?.k else { return nil }
        let c = cs[j]
        let ls = lineas(de: j, c), ps = paresDe(c)
        let n = min(ls.count, ps.count)
        guard n > 0 else { return nil }
        let renglon = max(CGFloat(c.tam * c.interlineado), 1)
        let r = min(max(Int(((p.y - CGFloat(c.y)) / renglon).rounded(.down)), 0), n - 1)
        let (linea, x) = ls[r]
        let (a, b) = ps[r]
        let largo = (c.texto as NSString).length
        let idx = CTLineGetStringIndexForPosition(linea, CGPoint(x: p.x - x, y: 0))
        let l = idx == kCFNotFound ? (p.x < x ? a : b) : a + idx
        return LetraReflujo(colocado: j, letra: min(max(l, min(a, largo)), min(b, largo)))
    }

    /// La palabra de una letra (doble toque, tocar y mantener).
    private func palabra(en l: LetraReflujo) -> EleccionReflujo {
        guard let m = maqueta, l.colocado < m.colocados.count else { return (l, l) }
        let r = CuentasMarcar.palabra(en: m.colocados[l.colocado].texto, letra: l.letra)
        return (LetraReflujo(colocado: l.colocado, letra: r.location),
                LetraReflujo(colocado: l.colocado, letra: NSMaxRange(r)))
    }

    /// Lo elegido, colocado a colocado.
    fileprivate func rangos(_ e: EleccionReflujo) -> [(Int, NSRange)] {
        guard let m = maqueta else { return [] }
        let a = min(e.ancla, e.punta), b = max(e.ancla, e.punta)
        guard a < b, a.colocado < m.colocados.count else { return [] }
        let hasta = min(b.colocado, m.colocados.count - 1)
        let trozo = m.colocados[a.colocado...hasta]
        return CuentasMarcar.rangos(desde: (0, a.letra), hasta: (b.colocado - a.colocado, b.letra),
                                    largos: trozo.map { ($0.texto as NSString).length },
                                    conTexto: trozo.map(deTexto))
            .map { ($0.0 + a.colocado, $0.1) }
    }

    /// El texto elegido, un parrafo por renglon.
    private func textoElegido() -> String {
        guard let m = maqueta, let e = eleccion else { return "" }
        return rangos(e).map { (m.colocados[$0.0].texto as NSString).substring(with: $0.1) }.joined(separator: "\n")
    }

    /// ⌘C y el boton de copiar: lo elegido al portapapeles.
    func copiarElegido() {
        let t = textoElegido()
        guard !t.isEmpty else { return }
        UIPasteboard.general.string = t
        avisar("Copiado")
    }

    /// ⎋: suelta lo elegido y la marca elegida.
    func soltarElegido() {
        guard eleccion != nil || marcar.deMarca != nil || marcar.visible else { return }
        eleccion = nil
        palabraDeInicio = nil
        marcar.deMarca = nil
        pagina.setNeedsDisplay()
        ponerBarrita()
    }

    /// **Tocar y mantener leyendo**: elige la palabra; arrastrando sin
    /// levantar, se alarga hasta donde va el dedo.
    private func mantenerLeyendo(_ g: UIGestureRecognizer) {
        let p = enUnidades(g)
        switch g.state {
        case .began:
            marcar.deMarca = nil
            guard let l = letra(en: p, cerca: false) else { return }
            let w = palabra(en: l)
            palabraDeInicio = w
            eleccion = w.ancla == w.punta ? (ancla: l, punta: l) : w
            if modelo.aLaVista == false { modelo.aLaVista = true }
        case .changed:
            guard let w = palabraDeInicio, let l = letra(en: p, cerca: true) else { return }
            let (a, b) = CuentasMarcar.estirar(palabra: (w.ancla, w.punta), hasta: l)
            eleccion = (ancla: a, punta: b)
        default:
            palabraDeInicio = nil
            if let e = eleccion, e.ancla == e.punta { eleccion = nil }
        }
        pagina.setNeedsDisplay()
        ponerBarrita()
    }

    private func dobleToqueLeyendo(_ g: UIGestureRecognizer) {
        guard let l = letra(en: enUnidades(g), cerca: false) else { return }
        marcar.deMarca = nil
        let w = palabra(en: l)
        eleccion = w.ancla == w.punta ? nil : w
        pagina.setNeedsDisplay()
        ponerBarrita()
    }

    /// Si un toque leyendo es de marcar: sobre una marca, o con algo
    /// elegido (un toque fuera lo suelta).
    private func toqueLeyendo(_ p: CGPoint) -> Bool {
        guard !modelo.anotando, !marcos.activo else { return false }
        // Tocar un tirador no suelta lo elegido.
        if enTirador(p) { return false }
        if eleccion != nil || marcar.deMarca != nil { return true }
        let u = enUnidades(desdeVista: p)
        return casillaBajo(u) != nil || vinculoBajo(u) != nil || marcaBajo(u) != nil
    }

    /// **Un toque leyendo**: sobre una marca la elige entera (con su
    /// texto); fuera, suelta lo elegido.
    private func tocarLeyendo(_ p: CGPoint) {
        let u = enUnidades(desdeVista: p)
        if eleccion == nil, marcar.deMarca == nil, let k = casillaBajo(u) {
            alternarCasilla(k)
        } else if eleccion == nil, marcar.deMarca == nil, let z = vinculoBajo(u), vinculos.seguir(z) {
            return
        } else if let ed = editor, let g = marcaBajo(u) {
            marcar.deMarca = g
            eleccion = eleccionDeMarca(g, en: ed)
            pagina.setNeedsDisplay()
            ponerBarrita()
        } else {
            soltarElegido()
        }
    }

    private func vinculoBajo(_ u: CGPoint) -> ZonaVinculada? { editor?.vinculoEn(x: Float(u.x), y: Float(u.y)) }

    /// **La casilla de una tarea bajo el dedo**, en un Markdown (o `nil`):
    /// el cuadrito y un poco alrededor; el texto de al lado se elige como
    /// siempre.
    private func casillaBajo(_ u: CGPoint) -> UInt32? {
        guard ["md", "markdown"].contains(url.pathExtension.lowercased()), let m = maqueta else { return nil }
        let aire = 10 / max(desplazar.zoomScale, 0.25)
        for c in m.colocados {
            if CGFloat(c.y) > u.y + aire { break }
            guard c.clase == .parrafo, let bloque = c.bloque,
                  let primera = c.texto.first, primera == "\u{2610}" || primera == "\u{2611}" else { continue }
            let zona = CGRect(x: CGFloat(c.sangria), y: CGFloat(c.y), width: CGFloat(c.tam) * 1.4,
                              height: CGFloat(c.tam * c.interlineado))
            if zona.insetBy(dx: -aire, dy: -aire / 2).contains(u) { return bloque }
        }
        return nil
    }

    /// Marca o desmarca la tarea en el fichero y lo vuelve a leer, sin que la
    /// hoja se mueva.
    private func alternarCasilla(_ bloque: UInt32) {
        guard let doc = documento, !marcandoCasilla else { return }
        marcandoCasilla = true
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        let ruta = url.path
        guard let clave = colocadoCon else {
            marcandoCasilla = false
            return
        }
        Task {
            let nuevo = await Task.detached(priority: .userInitiated) { () -> (DocumentoReflujo, MaquetaReflujo)? in
                guard (try? doc.alternarCasilla(ruta: ruta, bloque: bloque)) != nil,
                      let d = try? DocumentoReflujo.abrir(ruta: ruta) else { return nil }
                return (d, d.colocar(columna: clave.0, tamano: clave.1, tipo: clave.2, grosor: clave.3,
                                     medidor: MedidorCoreTextReflujo()))
            }.value
            self.marcandoCasilla = false
            guard !self.cerrado, self.documento === doc else { return }
            guard let nuevo else {
                self.avisar("No se pudo guardar la casilla")
                return
            }
            self.documento = nuevo.0
            guard let c = self.colocadoCon, c == clave else {
                // La letra cambio mientras tanto: se coloca con la de ahora.
                self.colocadoCon = nil
                self.colocarSiHaceFalta()
                return
            }
            self.maqueta = nuevo.1
            self.lineas = [:]
            self.ponerLimites()
            self.pagina.setNeedsDisplay()
        }
    }

    private func marcaBajo(_ u: CGPoint) -> String? {
        guard let ed = editor else { return nil }
        let holgura = Float(8 / max(desplazar.zoomScale, 0.0001))
        return ed.marcaDeTextoEn(x: Float(u.x), y: Float(u.y), holgura: holgura)
    }

    /// El texto de una marca, elegido de nuevo por las franjas de sus
    /// renglones (`sondasDeMarca`), de la primera a la ultima.
    private func eleccionDeMarca(_ g: String, en ed: EditorLienzo) -> EleccionReflujo? {
        let s = ed.sondasDeMarca(grupo: g)
        guard let primera = s.first, let ultima = s.last,
              let a = letra(en: CGPoint(x: CGFloat(primera.x0), y: CGFloat(primera.y0 + primera.y1) / 2), cerca: false),
              let b = letra(en: CGPoint(x: CGFloat(ultima.x1), y: CGFloat(ultima.y0 + ultima.y1) / 2), cerca: false),
              a != b else { return nil }
        return (a, b)
    }

    /// **Pone, mueve o quita la barrita**: leyendo, con texto elegido o una
    /// marca elegida, junto a lo que se ve de ello.
    func ponerBarrita() {
        colocarTiradores()
        // Con un tirador en la mano, la barrita estorba.
        if enLaMano != nil { return marcar.quitar() }
        let leyendo = !modelo.anotando && !marcos.activo && !modelo.renombrando
        guard leyendo, maqueta != nil else { return marcar.quitar() }
        var cajasVistas: [CGRect] = []
        if let e = eleccion {
            for (k, r) in rangos(e) { cajasVistas += cajas(de: k, r) }
        }
        if let g = marcar.deMarca, let ed = editor {
            cajasVistas += ed.cajasDeMarca(grupo: g).map(CuentasMarcar.rect)
        }
        guard let zona = CuentasMarcar.abarca(cajasVistas) else { return marcar.quitar() }
        // De unidades a la capa que se ve (del tamano de la vista).
        let enVista = contenido.convert(zona.offsetBy(dx: -izq, dy: 0), to: pagina)
        marcar.poner(zona: enVista, en: pagina.bounds.size, arriba: desplazar.contentInset.top)
    }

    /// Un boton de la barrita.
    private func pulsarBarrita(_ b: BotonDeMarcar) {
        switch b.que {
        case "copiar": copiarElegido()
        case "color": marcar.color = b.color
        case "quitar": marcarElegido(nil)
        default: marcarElegido(b.que)
        }
    }

    /// **Marca lo elegido** con `que` (o, sin nada, quita las marcas que
    /// caen en ello o la marca elegida). La primera marca fija la columna y
    /// la letra, como la primera vez que se anota: el texto se vuelve a
    /// colocar con ella y la marca se pone despues, por letras, para que
    /// caiga en su palabra (y en la misma en el movil).
    private func marcarElegido(_ que: String?) {
        guard eleccion != nil || marcar.deMarca != nil else { return }
        if var l = lectura, l.columna == 0, maqueta != nil {
            l.columna = UInt32(columna.rounded())
            ponerLectura(l)
            guardarLecturaYa()
            pendiente = (eleccion, marcar.deMarca, que)
            ponerLimites()
            colocarSiHaceFalta()
            // Con la misma columna no hace falta volver a colocar.
            if colocandoAhora == nil { aplicarPendiente() }
            return
        }
        aplicarMarca(que, eleccion: eleccion, deMarca: marcar.deMarca)
    }

    /// Recien colocado: lo elegido era de la maqueta de antes y se suelta,
    /// salvo la marca que esperaba a esta (por letras, cae en su palabra).
    fileprivate func alColocarMarcar() {
        if pendiente != nil {
            aplicarPendiente()
        } else if eleccion != nil || marcar.deMarca != nil {
            soltarElegido()
        }
    }

    private func aplicarPendiente() {
        guard let p = pendiente else { return }
        pendiente = nil
        aplicarMarca(p.que, eleccion: p.eleccion, deMarca: p.deMarca)
    }

    private func aplicarMarca(_ que: String?, eleccion elegida: EleccionReflujo?, deMarca: String?) {
        defer {
            eleccion = nil
            palabraDeInicio = nil
            marcar.deMarca = nil
            pagina.setNeedsDisplay()
            ponerBarrita()
        }
        let ed: EditorLienzo
        if let ya = editor {
            ed = ya
        } else {
            do {
                ed = try nucleo.anotarReflujo(documento: url.path)
                ponerEditor(ed)
            } catch {
                modelo.aviso = "No se puede anotar aquí: \(error)"
                return
            }
        }
        var lista: [CajaDeMarca] = []
        if let elegida {
            for (k, r) in rangos(elegida) {
                lista += cajas(de: k, r).map(CuentasMarcar.caja)
            }
        }
        if ed.marcarTexto(marca: que, color: marcar.color, cajas: lista, deMarca: deMarca, grupo: grupoDeMarcaNuevo()) {
            programarGuardado()
        }
    }
}

// MARK: - SwiftUI

struct VistaDesplazarReflujo: UIViewRepresentable {
    let c: ControladorReflujoIPad

    func makeUIView(context: Context) -> DesplazarReflujoIPad { c.desplazar }
    func updateUIView(_ v: DesplazarReflujoIPad, context: Context) {}
}

/// **La lectura seguida entera**: el texto, la barra comun arriba y el riel
/// de la tinta a la derecha. `alPaginar`: un Word se puede ver tambien
/// paginado como Office (el lector con tinta por hojas).
struct VisorReflujoIPad: View {
    @StateObject private var c: ControladorReflujoIPad
    var alPaginar: (() -> Void)?
    /// Pasar a escribir (un Markdown o un texto).
    var alEscribir: (() -> Void)?
    private let chat: String?

    init(url: URL, titulo: String, nucleo: Nucleo, alPaginar: (() -> Void)? = nil, alEscribir: (() -> Void)? = nil,
         chat: String? = nil) {
        self.chat = chat
        _c = StateObject(wrappedValue: ControladorReflujoIPad(url: url, nucleo: nucleo, titulo: titulo))
        self.alPaginar = alPaginar
        self.alEscribir = alEscribir
    }

    var body: some View {
        CuerpoReflujoIPad(c: c, modelo: c.modelo, avance: c.avance, voz: LeerEnVoz.compartida, marcos: c.marcos,
                          marcar: c.marcar, alPaginar: alPaginar, alEscribir: alEscribir, chat: chat)
    }
}

private struct CuerpoReflujoIPad: View {
    let c: ControladorReflujoIPad
    @ObservedObject var modelo: ModeloReflujoIPad
    @ObservedObject var avance: AvanceLectorIPad
    @ObservedObject var voz: LeerEnVoz
    @ObservedObject var marcos: MarcosDoc
    /// La barrita de marcar el texto leyendo.
    @ObservedObject var marcar: ModeloMarcar
    var alPaginar: (() -> Void)?
    var alEscribir: (() -> Void)?
    let chat: String?
    @ObservedObject private var noche = ModoNoche.compartido
    @Environment(\.horizontalSizeClass) private var clase

    private var esLibro: Bool { c.url.pathExtension.lowercased() == "epub" }

    private var compacto: Bool { clase == .compact }

    /// La pastilla, el riel, las tintas y los mandos: se van al mover el
    /// texto y vuelven al quedarse quieto.
    private var aLaVista: Bool { modelo.aLaVista }

    var body: some View {
        ZStack(alignment: .top) {
            Color(uiColor: noche.activo ? UIColor(cgColor: TonoHojas.papelOscuro.cg) : .systemBackground)
                .ignoresSafeArea()
            // De borde a borde: la barra y el reloj van encima.
            VistaDesplazarReflujo(c: c).ignoresSafeArea(edges: .vertical)
                // La barrita de marcar, encima de lo elegido (en el iPad).
                .overlay(alignment: .topLeading) {
                    BarritaMarcarIPad(modelo: marcar)
                        .animation(.easeOut(duration: 0.12), value: marcar.barrita)
                        .ignoresSafeArea(edges: .vertical)
                        .seVaAlMoverse(!aLaVista)
                }
            VStack(spacing: 8) {
                BarraVisorIPad(tipo: alEscribir != nil ? "Texto" : esLibro ? "Libro" : "Word", icono: esLibro ? "book" : "doc.text",
                               titulo: modelo.nombre, archivo: c.url.lastPathComponent,
                               alRenombrar: { c.empezarRenombrar() }) {
                    botones
                } mas: {
                    opcionesMas
                }
                .conBuscador(c.buscador)
                .background {
                    // Los atajos de lo que va en «⋯» (dentro de un `Menu` no valen hasta abrirlo).
                    Group {
                        Button("") { c.imprimir() }.keyboardShortcut("p", modifiers: .command)
                        Button("") { c.empezarRenombrar() }.keyboardShortcut("r", modifiers: [.command, .shift])
                        Button("") { alternarBuscar() }.keyboardShortcut("f", modifiers: .command)
                        // Con la barrita a la vista: ⌘C copia lo elegido y ⎋ lo suelta.
                        if marcar.visible {
                            Button("") { c.copiarElegido() }.keyboardShortcut("c", modifiers: .command)
                            Button("") { c.soltarElegido() }.keyboardShortcut(.escape, modifiers: [])
                        }
                    }
                    .opacity(0)
                    .accessibilityHidden(true)
                }
                if let nota = modelo.nota {
                    Text(nota).font(.system(size: 14))
                        .foregroundStyle(Color.primary)
                        .padding(.horizontal, 14).frame(height: 36)
                        .cristal()
                        .allowsHitTesting(false)
                }
            }
            .seVaAlMoverse(!aLaVista)
            riel
                .rielCentrado(margen: AltoPastillaLector.bajo(clase) + 8 + (modelo.buscando ? 52 : 0))
                .seVaAlMoverse(!aLaVista)
            if modelo.anotando {
                BarrasDeTinta(tinta: c.tinta, arriba: AltoPastillaLector.bajo(clase) + (modelo.buscando ? 50 : 0),
                              conDedo: modelo.conDedo, alternarDedo: { c.alternarDedo() })
                    .seVaAlMoverse(!aLaVista)
            }
            // Un tirador en cada canto: el espacio para anotar.
            if !avance.activo, !modelo.poniendoMarca, !marcos.activo, !marcar.visible, !(voz.leyendo && c.escuchando) {
                TiradoresDeEspacio(izquierda: modelo.espacioIzq, derecha: modelo.espacioDer, tope: CuentasDeEspacio.topeDeLectura,
                                   abajo: BarrasDeTinta.bajoLosTiradores(compacto: compacto, anotando: modelo.anotando),
                                   hoja: { c.hojaAmpliada },
                                   poner: { izq, f, fin in c.ponerEspacio(izquierda: izq, f, fin: fin) },
                                   tirando: $modelo.tirandoEspacio)
                    .seVaAlMoverse(!aLaVista && !modelo.tirandoEspacio)
            }
            // **El riel de lectura** a la izquierda (Android): la flechita baja
            // a medida que se lee; escuchando, en ambar.
            if !modelo.anotando { rielDeLectura.seVaAlMoverse(!aLaVista) }
            VStack(spacing: 8) {
                Spacer()
                BarraAvanceIPad(avance: avance, cambiar: { c.cambiarVelocidad($0) }, cerrar: { c.alternarAvance() })
                BarraEscuchar(voz: voz, clave: { c.url.path })
                HStack {
                    FichasDeMarcos(marcos: marcos, ir: { c.irAMarco($0) }, imprimir: { c.imprimirMarcos() })
                    Spacer()
                }
                .padding(.leading, 16)
                if modelo.poniendoMarca {
                    PanelDeMarcadores(
                        filas: modelo.marcas.map { m in
                            FilaDeVisor.marcador("\(m.id)", m.emoji, sitio: "Al \(Int((m.fraccion * 100).rounded())) %")
                        },
                        ir: { i in if modelo.marcas.indices.contains(i) { c.ir(a: modelo.marcas[i]) } },
                        quitar: { i in
                            if modelo.marcas.indices.contains(i) { c.quitarMarca(modelo.marcas[i]) }
                            return nil
                        },
                        nombrar: { i, n in if modelo.marcas.indices.contains(i) { c.nombrarMarca(modelo.marcas[i], n) } },
                        poner: { c.ponerMarca(emoji: $0) }, conVerde: true)
                }
                if modelo.anotando, modelo.herramienta == "vinculo" { BarraDeVinculos(vinculos: c.vinculos) }
                if let aviso = modelo.aviso {
                    Text(aviso).font(.callout).padding(.horizontal, 12).padding(.vertical, 6)
                        .background(Paleta.v2.rojo.opacity(0.25), in: Capsule())
                        .onTapGesture { modelo.aviso = nil }
                } else if modelo.colocando {
                    Label("Colocando…", systemImage: "hourglass").font(.caption)
                        .padding(.horizontal, 12).padding(.vertical, 6)
                        .cristal(Capsule())
                }
                // En el iPhone la barrita de marcar va abajo (no cabe encima).
                if compacto { BarritaMarcarAbajo(modelo: marcar) }
            }
            .padding(.bottom, BarrasDeTinta.abajo(compacto: compacto, anotando: modelo.anotando))
            .animation(.easeOut(duration: 0.15), value: marcar.visible)
            .seVaAlMoverse(!aLaVista)
        }
        .overlay { botonDeLimpio }
        .pantallaCompleta(!aLaVista)
        .alBuscar(c.buscador, quieto: true)
        .onAppear { c.abrir() }
        .onDisappear { c.cerrar() }
        .onReceive(NotificationCenter.default.publisher(for: .pindeskVisorSeEsconde)) { _ in c.avance.activo = false }
        .onChange(of: noche.tono) { _, _ in c.aplicarTono() }
        .onChange(of: marcos.lista.count) { _, _ in c.pagina.setNeedsDisplay() }
        .alert("Cambiar el nombre", isPresented: $modelo.renombrando) {
            TextField("Nombre", text: $modelo.nombreNuevo)
            Button("Guardar") { c.confirmarNombre(modelo.nombreNuevo) }
            Button("Cancelar", role: .cancel) {}
        }
        .sheet(item: $modelo.enHojas) { h in
            HojasDelDocumento(documento: c.url, doc: h.doc, actual: h.actual, ir: { c.ir(aHoja: $0) },
                              guardar: { await c.guardarReorganizado(h, $0, chat: chat) })
                .onDisappear { SalidaDocumentoIPad.olvidar(h.pdf) }
        }
        .sheet(isPresented: $modelo.viendoIndice) {
            HojaIndiceIPad(entradas: c.entradasDelIndice, actual: c.bloqueDeArriba, rotulo: nil,
                           ir: { c.ir(aBloque: UInt32($0.destino)) })
        }
    }

    private var rielDeLectura: some View {
        HStack {
            RielDeLectura(progreso: modelo.progreso, suena: voz.leyendo && c.escuchando)
                .containerRelativeFrame(.vertical) { alto, _ in alto * 0.72 }
                .padding(.leading, 4)
            Spacer()
        }
        .frame(maxHeight: .infinity, alignment: .center)
    }

    @ViewBuilder private var botonDeLimpio: some View {
        BotonDeLimpio(quietud: c.quietud, puede: !modelo.anotando && !modelo.poniendoMarca && !marcos.activo
            && !marcar.visible && !modelo.buscando, opciones: rapidas)
    }

    /// Lo del boton de pantalla completa, al tirar de el.
    private var rapidas: [OpcionRapida] {
        var v = [OpcionRapida(icono: "square.grid.2x2", nombre: "Páginas") { c.verHojas() }]
        if !modelo.indice.isEmpty {
            v.append(OpcionRapida(icono: "list.bullet.indent", nombre: "Índice") { modelo.viendoIndice = true })
        }
        v.append(OpcionRapida(icono: "magnifyingglass", nombre: "Buscar") { alternarBuscar() })
        v.append(.noche)
        return v
    }

    private func alternarBuscar() {
        c.buscador.alternar()
    }

    /// Escribir (si se puede) o la letra, escuchar y, el ultimo, compartir;
    /// lo demas, en «⋯». En el iPad, todo a la vista.
    @ViewBuilder private var botones: some View {
        if let alEscribir {
            Button(action: alEscribir) { IconoDeBarra("pencil") }
                .keyboardShortcut("e", modifiers: .command)
                .help("Escribir")
                .accessibilityLabel("Escribir")
        }
        Button { c.escuchar() } label: {
            IconoDeBarra(voz.leyendo && c.escuchando ? "speaker.wave.2.fill" : "speaker.wave.2")
        }
        .help("Escuchar")
        .accessibilityLabel("Escuchar")
        if !compacto {
            Button { c.alternarAvance() } label: { IconoDeBarra("chevron.down.2", puesto: avance.activo) }
                .help("Desplazar sola")
                .accessibilityLabel("Desplazar sola")
        }
        if !compacto || alEscribir == nil {
            Menu { opcionesDeLetra } label: {
                IconoDeBarra(modelo.fijada ? "textformat.size.larger" : "textformat.size")
            }
            .help(modelo.fijada ? "La letra está fijada: hay tinta encima" : "La letra · \(modelo.tamano) %")
            .accessibilityLabel("Letra")
        }
        if !compacto {
            Button { alternarBuscar() } label: { IconoDeBarra("magnifyingglass", puesto: modelo.buscando) }
                .help("Buscar")
            if !modelo.indice.isEmpty {
                Button { modelo.viendoIndice = true } label: { IconoDeBarra("list.bullet.indent") }
                    .help("Índice")
            }
        }
        Button { c.compartir(chat: chat) } label: { IconoDeBarra("square.and.arrow.up") }
            .keyboardShortcut("s", modifiers: [.command, .shift])
            .help("Compartir con lo anotado")
            .accessibilityLabel("Compartir")
    }

    /// El tamano, el tipo y el grosor de la letra.
    @ViewBuilder private var opcionesDeLetra: some View {
            Button("Letra más grande") { c.cambiarTamano(true) }
            Button("Letra más pequeña") { c.cambiarTamano(false) }
            Section("Tipo") {
                ForEach(0 ..< ModeloReflujoIPad.tipos.count, id: \.self) { i in
                    Toggle(ModeloReflujoIPad.tipos[i], isOn: Binding(get: { Int(modelo.tipo) == i },
                                                                    set: { _ in c.ponerTipo(UInt8(i)) }))
                }
            }
            Section("Grosor") {
                ForEach(0 ..< ModeloReflujoIPad.grosores.count, id: \.self) { i in
                    Toggle(ModeloReflujoIPad.grosores[i], isOn: Binding(get: { Int(modelo.grosor) == i },
                                                                       set: { _ in c.ponerGrosor(UInt8(i)) }))
                }
            }
    }

    /// Lo del «⋯»: en el iPhone buscar y el indice; y siempre imprimir, el
    /// nombre, paginar, el candado del lado y los marcadores.
    @ViewBuilder private var opcionesMas: some View {
            if compacto {
                Button { alternarBuscar() } label: { Label("Buscar", systemImage: "magnifyingglass") }
                Button { c.alternarAvance() } label: {
                    Label(avance.activo ? "Parar de desplazar" : "Desplazar sola", systemImage: "chevron.down.2")
                }
                if alEscribir != nil {
                    Menu { opcionesDeLetra } label: { Label("Letra", systemImage: "textformat.size") }
                }
                if !modelo.indice.isEmpty {
                    Button { modelo.viendoIndice = true } label: { Label("Índice", systemImage: "list.bullet.indent") }
                }
                Divider()
            }
            Button { c.verHojas() } label: { Label("Miniaturas", systemImage: "square.grid.2x2") }
            Button { c.imprimir() } label: {
                Label(marcos.lista.isEmpty ? "Imprimir…" : "Imprimir los marcos…", systemImage: "printer")
            }
            Button { c.empezarRenombrar() } label: { Label("Cambiar el nombre…", systemImage: "pencil") }
            if let alPaginar {
                Button(action: alPaginar) { Label("Ver paginado (como Word)", systemImage: "doc.richtext") }
            }
            Button {
                modelo.sinLado.toggle()
                c.avisar(modelo.sinLado ? "De lado, bloqueado: solo sube y baja" : "Se mueve a todas partes")
            } label: {
                Label(modelo.sinLado ? "Desbloquear el desplazamiento de lado" : "Bloquear el desplazamiento de lado",
                      systemImage: modelo.sinLado ? "lock.open" : "lock")
            }
            if !modelo.marcas.isEmpty {
                Divider()
                Button(role: .destructive) { c.quitarMarcas() } label: {
                    Label("Quitar los marcadores", systemImage: "bookmark.slash")
                }
            }
    }

    private var riel: some View {
        VStack(spacing: 10) {
            IslaDelRiel(tres: TresDelRiel(
                marcando: modelo.poniendoMarca, anotando: modelo.anotando, enmarcando: marcos.activo,
                marcar: { modelo.poniendoMarca.toggle() },
                anotar: {
                    if marcos.activo { c.alternarMarcos() }
                    c.alternarAnotar()
                },
                enmarcar: { c.alternarMarcos() },
                // Mantener: quitar los marcadores (Android).
                menuMarcador: {
                    if !modelo.marcas.isEmpty {
                        Button(role: .destructive) { c.quitarMarcas() } label: {
                            Label("Quitar los marcadores", systemImage: "bookmark.slash")
                        }
                    }
                },
                // Mantener: imprimir (los marcos, si hay; si no, todo), como Android.
                menuMarco: {
                    Button { c.imprimir() } label: {
                        Label(marcos.lista.isEmpty ? "Imprimir todo" : "Imprimir los marcos", systemImage: "printer")
                    }
                }))
        }
        .fixedSize()
    }
}
