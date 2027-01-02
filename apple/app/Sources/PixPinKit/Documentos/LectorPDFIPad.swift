// **El lector de documentos del iPad**: un PDF (o un Word o un PowerPoint
// paginados como Office) con tinta del Apple Pencil, resaltador, goma,
// marcadores, espacios para anotar a cada lado y la voz. Es el
// `LectorDocumento.swift` del Mac (y `lector_pdf.rs` de Windows) con UIKit:
//
// - Las hojas las pinta **PDFKit** (`PDFView`): desplazar, pellizcar,
//   buscar (en la barra del nombre, `Raiz/BuscarEnElVisor.swift`) y elegir texto
//   son suyos. Un Word o un PowerPoint se
//   maquetan en Rust (`DocumentoOffice`) y cada hoja se pinta en un PDF de una
//   pagina (`PintorOffice`), que se va anadiendo mientras se maqueta el resto.
// - La tinta de cada hoja es un `EditorLienzo` de Rust abierto con
//   `Nucleo.anotarHoja`, en las unidades de la hoja (1400 de ancho), y se
//   guarda donde la guardan Windows, Android y el Mac (`anot-<uid>-p<n>` y su
//   marco) para que viaje. Nada de PencilKit: lo que se guarda es del nucleo.
// - **La tinta no tiembla**: cada hoja lleva encima su vista de tinta
//   (`PDFPageOverlayViewProvider`, iOS 16), que se mueve y se acerca con ella.
// - **El Apple Pencil anota siempre**: apoyarlo empieza a anotar con la
//   ultima herramienta; el dedo desplaza (o pinta, con «Dibujar con el dedo»,
//   y entonces se desplaza con dos dedos). El doble toque del lapiz cambia a
//   la goma y vuelta (lo que diga Ajustes del iPad).
//
// Rendimiento (§4bis del plan), como el Mac:
// - solo se abren las tintas de las hojas que se ven y tienen fichero
//   (`hojasConTinta`) o la que se empieza a anotar, con tope;
// - lo que se pinta de cada una se pide a Rust una vez por cambio (`plano`);
//   al trazar solo se repinta el trocito que cambia;
// - guardar va solo, 1 s despues del ultimo trazo, en una cola `.utility`;
// - lo que cambia en el disco con el lector abierto se relee o se junta
//   (`AlDiaLector`).
// - **Marcar lo elegido** (Windows `lector_pdf/marcar.rs`, el Mac 245b68c):
//   leyendo, con texto elegido sale la barrita de los pines
//   (`BarritaMarcarIPad.swift`) y la marca va a la tinta de cada hoja como
//   dibujo normal, con el grupo `marca-texto-<ms>`; un toque en una marca la
//   elige entera; deshacer la quita en todas sus hojas.

import Combine
import PDFKit
import PixPinCore
import SwiftUI
import UIKit
import UIKit.UIGestureRecognizerSubclass

public extension Notification.Name {
    /// Se guardo lo anotado de un documento: `object` es su ruta.
    static let pixpinDocumentoAnotado = Notification.Name("PixPinDocumentoAnotado")
}

/// Los colores de la tinta del lector (la paleta de Excalidraw, como el
/// movil, Windows y el Mac).
public struct ColorTinta: Identifiable, Equatable, Sendable {
    public let id: String
    public let r: Float, g: Float, b: Float

    public static let todos: [ColorTinta] = [
        .init(id: "negro", r: 0.118, g: 0.118, b: 0.118),
        .init(id: "rojo", r: 0.878, g: 0.192, b: 0.192),
        .init(id: "azul", r: 0.098, g: 0.443, b: 0.761),
        .init(id: "verde", r: 0.184, g: 0.620, b: 0.267),
        .init(id: "amarillo", r: 1.0, g: 0.831, b: 0.231),
    ]

    var color: Color { Color(red: Double(r), green: Double(g), blue: Double(b)) }
}

/// Lo que ve la barra y el riel del lector.
@MainActor
final class ModeloLectorIPad: ObservableObject {
    /// `leer`, `lapiz`, `resaltador` o `borrador`.
    @Published var herramienta = "leer"
    /// Solo el texto, como un libro (Windows 4cfbc29a): en vez de las hojas.
    @Published var soloTexto = false
    /// La pastilla y el riel a la vista (en el iPhone se van al mover la hoja
    /// y vuelven con un toque, como Android).
    @Published var aLaVista = true
    /// Los espacios para anotar puestos (1 izquierda, 2 derecha: lo que
    /// viaja) y cuanto mide cada uno, en partes de la hoja.
    @Published var espacios: UInt8 = 0
    @Published var anchoIzq: CGFloat = CuentasDeEspacio.deUnToque
    @Published var anchoDer: CGFloat = CuentasDeEspacio.deUnToque
    /// Tirando de un espacio: los mandos no se van.
    @Published var tirandoEspacio = false
    var espacioIzq: CGFloat { espacios & 1 != 0 ? anchoIzq : 0 }
    var espacioDer: CGFloat { espacios & 2 != 0 ? anchoDer : 0 }
    @Published var marcas: [MarcaDocumento] = []
    /// La que se toco en la hoja: su nombre, o quitarla.
    @Published var marcaTocada: MarcaDocumento?
    @Published var nombreDeMarca = ""
    @Published var pagina = 0
    @Published var paginas = 0
    @Published var maquetando = false
    @Published var aviso: String?
    @Published var nombre = ""
    /// Eligiendo el emoticono de un marcador nuevo.
    @Published var poniendoMarca = false
    @Published var miniaturas = false
    /// El dedo tambien pinta (y se desplaza con dos dedos).
    /// En el iPhone (sin Pencil) se anota con el dedo de entrada.
    @Published var conDedo = DedoSinLapiz.pintaDeEntrada
    @Published var pidiendoPagina = false
    @Published var paginaPedida = ""
    @Published var puedeDeshacer = false
    /// La hoja del indice abierta.
    @Published var viendoIndice = false
    /// Escribiendo el nombre nuevo (F2).
    @Published var renombrando = false
    @Published var nombreNuevo = ""
    /// Un aviso que se va solo («Ahora se llama…»).
    @Published var nota: String?

    var anotando: Bool { herramienta != "leer" }
    /// El tipo de pegatina elegido en el riel: el siguiente toque la pega.
    @Published var pegatinaPorPoner: String?

    /// El nombre con la hoja que se ve: «Tema 3 · 4/20» (como Windows).
    var titulo: String {
        paginas > 1 ? "\(nombre) · \(pagina + 1)/\(paginas)" : nombre
    }
}

// MARK: - La vista de cada hoja

/// **La tinta de una hoja**, encima de ella (la da PDFKit con
/// `PDFPageOverlayViewProvider`). No recibe toques: los recoge el gesto del
/// lector. Su capa se alarga a los lados con los espacios para anotar.
final class HojaTintaIPad: UIView {
    weak var controlador: ControladorLectorIPad?
    let indice: Int
    let capa = CapaHojaTintaIPad()

    init(controlador: ControladorLectorIPad, indice: Int) {
        self.controlador = controlador
        self.indice = indice
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        backgroundColor = .clear
        isOpaque = false
        clipsToBounds = false
        capa.hoja = self
        addSubview(capa)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) no se usa") }

    override func layoutSubviews() {
        super.layoutSubviews()
        colocar()
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        colocar()
    }

    /// La capa: la hoja y sus espacios para anotar.
    func colocar() {
        let bits = controlador?.modelo.espacios ?? 0
        let m = bounds.width * 0.75
        let izq: CGFloat = bits & 1 != 0 ? m : 0
        let der: CGFloat = bits & 2 != 0 ? m : 0
        let marco = CGRect(x: -izq, y: 0, width: bounds.width + izq + der, height: bounds.height)
        if capa.frame != marco {
            capa.frame = marco
            capa.setNeedsDisplay()
        }
        ajustarNitidez()
    }

    /// Al acercar, la capa se pinta con mas puntos (con tope: una capa
    /// enorme se come la memoria).
    func ajustarNitidez() {
        guard window != nil, bounds.width > 0 else { return }
        let enPantalla = convert(bounds, to: nil).width
        let k = max(enPantalla / bounds.width, 1)
        let deseada = traitCollection.displayScale * k
        let tope = max(4096 / max(capa.bounds.width, capa.bounds.height, 1), 1)
        let nueva = min(deseada, tope)
        if abs(capa.contentScaleFactor - nueva) > 0.05 {
            capa.contentScaleFactor = nueva
            capa.setNeedsDisplay()
        }
    }

    func repintar() { capa.setNeedsDisplay() }

    /// Repinta solo `rect` (en las coordenadas de `vista`).
    func repintar(_ rect: CGRect, desde vista: UIView) {
        guard !rect.isNull else { return repintar() }
        capa.setNeedsDisplay(capa.convert(rect, from: vista))
    }
}

final class CapaHojaTintaIPad: UIView {
    weak var hoja: HojaTintaIPad?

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
        guard let ctx = UIGraphicsGetCurrentContext(), let h = hoja, let c = h.controlador else { return }
        // La hoja dentro de la capa (la capa empieza en el espacio izquierdo).
        let pagina = CGRect(x: -frame.minX, y: 0, width: h.bounds.width, height: h.bounds.height)
        c.pintar(h.indice, en: ctx, pagina: pagina, sucio: rect)
    }
}

// MARK: - El controlador

/// **Un documento abierto en el lector.**
@MainActor
final class ControladorLectorIPad: NSObject, ObservableObject {
    /// Cambia si se renombra un documento suelto (se mueve con sus hermanos).
    private(set) var url: URL
    let nucleo: Nucleo
    let modelo = ModeloLectorIPad()
    let voz = VozDocumentoIPad()
    let vistaPDF = PDFViewLectorIPad()
    /// El modo «solo el texto» (se hace la primera vez que se entra).
    private(set) lazy var vistaSoloTexto = SoloTextoLectorIPad()
    private let gesto = GestoDeTinta(target: nil, action: nil)
    /// Un toque ensena la pastilla (Android).
    private let toqueBarras = ToqueQueEnsena()
    /// La pagina que sube sola.
    let avance = AvanceLectorIPad()
    private lazy var reloj = RelojAvanceIPad(avance: avance) { [weak self] in
        self.flatMap { ControladorLectorIPad.desplazador(en: $0.vistaPDF) }
    }
    /// Los marcos numerados para imprimir.
    let marcos: MarcosDoc
    private let goma = GomaDeMarcoIPad()
    private var inicioMarco: CGPoint?
    private var tareaNota: DispatchWorkItem?
    /// Un pedido con una pagina de un Word aun sin maquetar.
    private var peticionEnEspera: IrEnElLector.Peticion?

    /// Las vistas de tinta de las hojas que PDFKit tiene puestas.
    private var hojas: [Int: HojaTintaIPad] = [:]
    /// La tinta de cada hoja abierta, y lo ultimo leido de ella.
    private var editores: [Int: EditorLienzo] = [:]
    private var leidos: [Int: (version: UInt64, lienzo: LienzoLeido)] = [:]
    /// A que aumento se leyo cada una con sus tiradores (`nil`, sin ellos).
    private var conTiradores: [Int: CGFloat] = [:]
    private var cargando: Set<Int> = []
    /// Las hojas con fichero de tinta (las demas no se abren hasta anotarlas).
    private var conTinta: Set<Int> = []
    /// Por orden de uso, para soltar las mas viejas.
    private var usadas: [Int] = []
    private static let topeDeHojas = 16
    private var releyendo: Set<Int> = []

    /// La hoja del trazo en curso y la ultima anotada (deshacer).
    private var hojaDelTrazo: Int?
    private var ultimaAnotada: Int?
    private var ultimoPunto: CGPoint?
    /// Con que se empieza al apoyar el lapiz, y la de antes de la goma.
    private var ultimaHerramienta = "lapiz"
    /// Las hojas de la ultima marca de texto: deshacer la quita entera
    /// aunque pase por varias (Windows `lector_tinta::turnos`).
    private var ultimasMarcadas: [Int]?

    /// **Marcar el texto leyendo**: la barrita y su color.
    let marcar = ModeloMarcar()
    private let toqueMarca = ToqueEnMarca()

    private let alDia = AlDiaLector()
    private let colaGuardar = DispatchQueue(label: "pixpin.lector.guardar", qos: .utility)
    private var guardadoPendiente: DispatchWorkItem?
    private var lecturaPendiente: DispatchWorkItem?
    private var tareaOffice: Task<Void, Never>?
    private var vigias: [NSObjectProtocol] = []
    private var suscripciones: Set<AnyCancellable> = []
    private var mirarDisco: Timer?
    /// La firma del PDF al abrirlo o recargarlo, y la del cambio que se vio.
    private var selloPdf: AlDiaLector.Sello?
    private var cambioPdf: AlDiaLector.Sello?
    private var abierto = false
    private var cerrado = false
    /// Adonde va lo anotado (lo dice el nucleo al abrir).
    private var donde: DondeAnota = .juntoAlDocumento

    init(url: URL, nucleo: Nucleo, titulo: String) {
        self.url = url
        self.nucleo = nucleo
        marcos = MarcosDoc(documento: url, nucleo: nucleo)
        super.init()
        modelo.nombre = titulo
        montar()
        DocumentosDelIPad.activar()
    }

    /// La barra de herramientas del lienzo y su panel, para todas las hojas.
    private(set) lazy var tinta = HerramientasDeTinta(nucleo: nucleo)
    /// Las zonas vinculadas, entre todas las hojas.
    let vinculos = ModeloVinculos()
    /// Las de las hojas que no estan abiertas.
    private var vinculosDelDisco: [ZonaVinculada] = []
    private var habiaMarcas = false
    /// Si las hojas se estan moviendo (entonces, a pantalla completa).
    let quietud = QuietudDelVisor()
    /// Buscar, en la barra del nombre.
    let buscador = BuscarEnElVisor()

    /// Las pegatinas de comentario (solo leyendo; `PegatinasDelLectorIPad`).
    let pegatinas = CapaPegatinasIPad()

    /// «Comentario» del «⋯»: el siguiente toque leyendo pega una de `tipo`.
    func ponerPegatina(_ tipo: String?) {
        if tipo != nil, modelo.anotando { elegir("leer") }
        if tipo != nil, marcos.activo { alternarMarcos() }
        pegatinas.porPoner = tipo
        modelo.pegatinaPorPoner = tipo
    }

    private func montar() {
        pegatinas.nucleo = nucleo
        pegatinas.ruta = { [weak self] in self?.url.path ?? "" }
        pegatinas.leyendo = { [weak self] in
            guard let self else { return false }
            return !self.modelo.anotando && !self.marcos.activo && !self.cerrado
        }
        pegatinas.alPoner = { [weak self] in self?.modelo.pegatinaPorPoner = nil }
        vistaPDF.displayMode = .singlePageContinuous
        vistaPDF.displayDirection = .vertical
        vistaPDF.displaysPageBreaks = true
        vistaPDF.autoScales = true
        vistaPDF.pageOverlayViewProvider = self
        ponerFondo()
        gesto.aceptar = { [weak self] t in self?.aceptar(t) ?? false }
        gesto.trazo = { [weak self] fase, toques in self?.trazo(fase, toques, vista: self?.vistaPDF) }
        gesto.cancelsTouchesInView = true
        gesto.delaysTouchesBegan = false
        gesto.delegate = self
        vistaPDF.addGestureRecognizer(gesto)
        toqueBarras.alTocar = { [weak self] in
            self?.quietud.tocado()
            if let self, !self.quietud.limpio, !self.modelo.aLaVista { self.modelo.aLaVista = true }
        }
        quietud.alCambiar = { [weak self] moviendo in self?.modelo.aLaVista = !moviendo }
        let enPDF = BuscarEnPDF(vistaPDF, buscador)
        buscador.alAbrir = { [weak self] in
            self?.quietud.buscando = true
            self?.modelo.aLaVista = true
        }
        buscador.alCerrar = { [weak self] in
            enPDF.parar()
            self?.quietud.buscando = false
        }
        montarTinta()
        toqueBarras.poner(en: vistaPDF)
        // Marcar leyendo: la barrita, el toque en una marca y, con la
        // barrita a la vista, sin el menu de edicion del sistema encima.
        marcar.pulsar = { [weak self] b in self?.pulsarBarrita(b) }
        toqueMarca.debeEmpezar = { [weak self] p in self?.toqueLeyendo(p) ?? false }
        toqueMarca.alTocar = { [weak self] p in self?.tocarLeyendo(p) }
        toqueMarca.poner(en: vistaPDF)
        vistaPDF.sinMenu = { [weak self] in
            MainActor.assumeIsolated { self?.marcar.visible ?? false }
        }
        let lapiz = UIPencilInteraction()
        lapiz.delegate = self
        vistaPDF.addInteraction(lapiz)
        voz.vistaPDF = vistaPDF
        voz.alParar = { [weak self] pagina, altura in self?.ponerMarcaDeVoz(pagina: pagina, altura: altura) }
        goma.frame = vistaPDF.bounds
        goma.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        vistaPDF.addSubview(goma)
        reloj.quieta = { [weak self] in
            guard let self else { return true }
            return self.modelo.anotando || self.marcos.activo
        }
        // Los marcadores van al lado de su hoja, en la misma capa.
        modelo.$marcas.map { _ in () }.merge(with: modelo.$aLaVista.removeDuplicates().map { _ in () })
            .dropFirst(2).receive(on: RunLoop.main).sink { [weak self] _ in
                MainActor.assumeIsolated {
                    guard let self, !self.modelo.marcas.isEmpty || self.habiaMarcas else { return }
                    self.habiaMarcas = !self.modelo.marcas.isEmpty
                    self.repintarHojas()
                }
            }.store(in: &suscripciones)
        // Los marcos se pintan en la capa de cada hoja.
        marcos.$lista.dropFirst().receive(on: RunLoop.main).sink { [weak self] _ in
            MainActor.assumeIsolated { self?.repintarHojas() }
        }.store(in: &suscripciones)
        marcos.$activo.dropFirst().receive(on: RunLoop.main).sink { [weak self] _ in
            MainActor.assumeIsolated { self?.actualizarGestos() }
        }.store(in: &suscripciones)
        actualizarGestos()
        let centro = NotificationCenter.default
        // Un pedido «abrir» (pagina, buscar) con el documento ya abierto.
        vigias.append(centro.addObserver(forName: IrEnElLector.cambio, object: nil, queue: .main) { [weak self] n in
            MainActor.assumeIsolated {
                if let self, IrEnElLector.esPara(n, self.url) { self.atenderPeticion() }
            }
        })
        // Aligerado en su sitio mientras se lee: se vuelve a abrir.
        vigias.append(centro.addObserver(forName: .pixpinPdfAligerado, object: nil, queue: .main) { [weak self] n in
            let ruta = n.object as? String
            MainActor.assumeIsolated {
                if let self, ruta == self.url.path { self.recargar() }
            }
        })
        // Lo elegido cambia: la barrita de marcar sale, se mueve o se va.
        vigias.append(centro.addObserver(forName: .PDFViewSelectionChanged, object: vistaPDF, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.ponerBarrita() }
        })
        for nombre in [Notification.Name.PDFViewPageChanged, .PDFViewScaleChanged, .PDFViewVisiblePagesChanged] {
            vigias.append(centro.addObserver(forName: nombre, object: vistaPDF, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.alMoverse() }
            })
        }
        // Lo anotado por otro en este documento (el asistente, la
        // sincronizacion): se mira el disco ya.
        vigias.append(centro.addObserver(forName: .pixpinDocumentoAnotado, object: nil, queue: .main) { [weak self] n in
            let ruta = n.object as? String
            MainActor.assumeIsolated {
                if let self, ruta == self.url.path {
                    self.mirarElDisco()
                    self.mirarHojasConTinta()
                }
            }
        })
        // Al irse la app al fondo se guarda ya (iOS puede cerrarla luego).
        vigias.append(centro.addObserver(forName: UIApplication.willResignActiveNotification, object: nil,
                                         queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self, !self.cerrado else { return }
                self.guardarLectura()
                if self.guardadoPendiente != nil { self.programarGuardado(espera: 0) }
            }
        })
    }

    /// Lo que la barra de herramientas hace con las hojas.
    private func montarTinta() {
        tinta.editores = { [weak self] in self.map { Array($0.editores.values) } ?? [] }
        tinta.anotando = { [weak self] in self?.modelo.anotando ?? false }
        tinta.elegir = { [weak self] h in self?.elegir(h) }
        tinta.deshacer = { [weak self] in self?.deshacer() }
        tinta.rehacer = { [weak self] in self?.rehacer() }
        tinta.repintar = { [weak self] in self?.repintarHojas() }
        tinta.alCambiar = { [weak self] in self?.alCambiarTinta() }
        tinta.desplazador = { [weak self] in self?.vistaPDF.hojas }
        tinta.vinculos = vinculos
        tinta.hojaDe = { [weak self] ed in self?.editores.first { $0.value === ed }?.key ?? 0 }
        vinculos.todas = { [weak self] in self?.zonasVinculadas ?? [] }
        vinculos.editor = { [weak self] i in
            guard let self, let p = self.vistaPDF.document?.page(at: i) else { return nil }
            return self.editor(i, pagina: p)
        }
        vinculos.repintar = { [weak self] in self?.repintarHojas() }
        vinculos.alCambiar = { [weak self] hojas in
            guard let self else { return }
            self.conTinta.formUnion(hojas)
            if let i = hojas.last {
                self.ultimaAnotada = i
                self.ultimasMarcadas = hojas
                self.modelo.puedeDeshacer = true
            }
            self.repintarHojas()
            self.programarGuardado()
        }
        vinculos.irA = { [weak self] z in self?.ir(aZona: z) }
    }

    // MARK: Los vinculos entre zonas

    /// Las de las hojas abiertas, como estan ahora, y las de las demas.
    private var zonasVinculadas: [ZonaVinculada] {
        vinculosDelDisco.filter { editores[Int($0.hoja)] == nil } + editores.sorted { $0.key < $1.key }.flatMap { zonas(de: $0.value, $0.key) }
    }

    private func zonas(de ed: EditorLienzo, _ i: Int) -> [ZonaVinculada] {
        ed.vinculos().map { z in
            var z = z
            z.hoja = UInt32(i)
            return z
        }
    }

    /// Lee las de todas las hojas con tinta (fuera del hilo principal).
    private func cargarVinculos() {
        guard !conTinta.isEmpty else { return }
        let ruta = url.path, nucleo = self.nucleo, altos = self.altos()
        Task {
            let v = await Task.detached(priority: .utility) { nucleo.vinculosDelDocumento(documento: ruta, altos: altos) }.value
            self.vinculosDelDisco = v
        }
    }

    /// La zona bajo un punto de la vista que lleva a otra.
    private func vinculoBajo(_ p: CGPoint) -> ZonaVinculada? {
        guard let pag = vistaPDF.page(for: p, nearest: false) else { return nil }
        let i = indice(pag)
        guard let ed = editores[i] else { return nil }
        let q = geometria(pag).aHoja(p)
        guard var z = ed.vinculoEn(x: Float(q.x), y: Float(q.y)) else { return nil }
        z.hoja = UInt32(i)
        return z
    }

    /// Lleva la vista a una zona: su hoja, con ella hacia el medio.
    private func ir(aZona z: ZonaVinculada) {
        guard let p = vistaPDF.document?.page(at: Int(z.hoja)) else { return }
        let b = p.bounds(for: vistaPDF.displayBox)
        let f = z.caja.midY / max(CGFloat(alto(p)), 1)
        let medio = vistaPDF.bounds.height / max(vistaPDF.scaleFactor, 0.1) / 2
        // Girada, a la hoja y ya: su alto es otro eje.
        guard p.rotation % 360 == 0 else { return vistaPDF.go(to: p) }
        let arriba = b.maxY - f * b.height + medio * 0.8
        let x = b.minX + z.caja.minX / GeometriaHoja.ancho * b.width
        vistaPDF.go(to: CGRect(x: max(b.minX, x - 20), y: arriba - 20, width: 1, height: 20), on: p)
    }

    // MARK: Los marcadores, al lado de su hoja

    /// Las pestanas de los marcadores de la hoja `i`: su caja en la capa (la
    /// hoja es `pagina`) a `u` por punto de pantalla. Con sitio a la
    /// izquierda (el espacio para anotar) van fuera de la hoja; si no,
    /// pegadas a su borde, y el nombre solo con los mandos a la vista.
    private func pestanas(_ i: Int, pagina: CGRect, u: CGFloat) -> [(m: MarcaDocumento, caja: CGRect, emoji: String, nombre: String)] {
        let g = GeometriaHoja(rect: pagina)
        let fuera = modelo.espacioIzq * pagina.width > 60 * u
        return modelo.marcas.compactMap { m in
            guard let p = g.punto(de: m, pagina: i) else { return nil }
            var (emoji, nombre) = NombreDeMarca.partes(m.emoji)
            if !fuera, !modelo.aLaVista { nombre = "" }
            let letra = nombre.isEmpty ? 0 : min((nombre as NSString).size(withAttributes: Self.letraDePestana(1)).width + 8, 130)
            let w = (28 + letra) * u, h = 26 * u
            let x = fuera ? pagina.minX - w - 4 * u : pagina.minX + 12 * u
            let y = min(max(p.y, pagina.minY + 2 * u), max(pagina.minY + 2 * u, pagina.maxY - h - 2 * u))
            return (m, CGRect(x: x, y: y, width: w, height: h), emoji, nombre)
        }
    }

    private static func letraDePestana(_ u: CGFloat) -> [NSAttributedString.Key: Any] {
        let corte = NSMutableParagraphStyle()
        corte.lineBreakMode = .byTruncatingTail
        return [.font: UIFont.systemFont(ofSize: 12 * u, weight: .semibold), .foregroundColor: UIColor.white, .paragraphStyle: corte]
    }

    private func pintarPestanas(_ i: Int, en ctx: CGContext, pagina: CGRect) {
        let u = 1 / max(vistaPDF.scaleFactor, 0.2)
        for t in pestanas(i, pagina: pagina, u: u) {
            ctx.setFillColor(UIColor(red: 0x14 / 255, green: 0x18 / 255, blue: 0x2B / 255, alpha: 0.86).cgColor)
            ctx.addPath(CGPath(roundedRect: t.caja, cornerWidth: 8 * u, cornerHeight: 8 * u, transform: nil))
            ctx.fillPath()
            UIGraphicsPushContext(ctx)
            let e = t.emoji as NSString, letra: [NSAttributedString.Key: Any] = [.font: UIFont.systemFont(ofSize: 15 * u)]
            let d = e.size(withAttributes: letra)
            e.draw(at: CGPoint(x: t.caja.minX + 14 * u - d.width / 2, y: t.caja.midY - d.height / 2), withAttributes: letra)
            if !t.nombre.isEmpty {
                let a = Self.letraDePestana(u), alto = (t.nombre as NSString).size(withAttributes: a).height
                (t.nombre as NSString).draw(in: CGRect(x: t.caja.minX + 28 * u, y: t.caja.midY - alto / 2,
                                                       width: t.caja.width - 34 * u, height: alto + 1), withAttributes: a)
            }
            UIGraphicsPopContext()
        }
    }

    /// El marcador cuya pestana esta bajo un punto de la vista (con un poco
    /// de holgura).
    private func pestanaBajo(_ p: CGPoint) -> MarcaDocumento? {
        for pag in vistaPDF.visiblePages {
            if let t = pestanas(indice(pag), pagina: geometria(pag).rect, u: 1).last(where: { $0.caja.insetBy(dx: -7, dy: -7).contains(p) }) {
                return t.m
            }
        }
        return nil
    }

    func nombrarMarca(_ m: MarcaDocumento, _ nombre: String) {
        guard let i = modelo.marcas.firstIndex(where: { $0.id == m.id }) else { return }
        modelo.marcas[i].emoji = NombreDeMarca.poner(nombre, a: m.emoji)
        guardarLectura()
    }

    /// Lo elegido cambio de estilo, o se escribio una letra: a guardar.
    private func alCambiarTinta() {
        let tocada = editores.first { $0.value.escribiendo() || $0.value.cuantosElegidos() > 0 }?.key ?? ultimaAnotada
        if let i = tocada {
            conTinta.insert(i)
            ultimaAnotada = i
            ultimasMarcadas = nil
            modelo.puedeDeshacer = editores[i]?.puedeDeshacer() == true
        }
        programarGuardado()
    }

    // MARK: Abrir y cerrar

    /// Lee lo recordado y pone el documento. Un Word o un PowerPoint se
    /// maquetan en segundo plano, hoja a hoja.
    func abrir() {
        guard !abierto else { return }
        abierto = true
        let ruta = url.path
        let nucleo = self.nucleo
        Task {
            let (lectura, nombre) = await Task.detached(priority: .userInitiated) {
                (nucleo.lecturaDeDocumento(documento: ruta), nucleo.nombreDeDocumento(documento: ruta))
            }.value
            guard !self.cerrado else { return }
            self.modelo.espacios = lectura.espacios
            (self.modelo.anchoIzq, self.modelo.anchoDer) = AnchosDeEspacio.leer(ruta)
            self.modelo.marcas = lectura.marcas
            self.donde = lectura.donde
            if !nombre.isEmpty { self.modelo.nombre = nombre }
            switch TiposDeDocumento.clase(de: self.url) {
            case .officePaginado:
                self.abrirOffice(lectura)
            default:
                if let doc = ControladorLectorIPad.documento(url: self.url), doc.pageCount > 0 {
                    self.poner(doc, lectura: lectura)
                    return
                }
                // Roto: el de un proyecto se rehace desde su copia limpia.
                let roto = self.url
                let sano = await Task.detached(priority: .userInitiated) { PdfSano.reparar(roto) }.value
                guard !self.cerrado, let sano, let doc = ControladorLectorIPad.documento(url: sano),
                      doc.pageCount > 0 else {
                    self.modelo.aviso = "No se puede abrir este PDF."
                    return
                }
                self.poner(doc, lectura: lectura)
                self.avisar(sano == roto ? "El PDF estaba roto: se rehízo desde su copia limpia."
                                         : "El PDF está roto: se enseña su copia limpia.")
            }
        }
    }

    /// Vuelve a abrir el PDF en el mismo sitio (cambio en su sitio al
    /// aligerarse). Un Word o un PowerPoint no cambian asi.
    private func recargar() {
        guard !cerrado, TiposDeDocumento.clase(de: url) == .pdf, vistaPDF.document != nil,
              let nuevo = ControladorLectorIPad.documento(url: url), nuevo.pageCount > 0 else { return }
        let i = modelo.pagina
        let auto = vistaPDF.autoScales, escala = vistaPDF.scaleFactor
        hojas = [:]
        selloPdf = AlDiaLector.sello(url.path)
        cambioPdf = nil
        vistaPDF.document = nuevo
        pegatinas.montar(en: vistaPDF)
        vistaPDF.autoScales = auto
        if !auto { vistaPDF.scaleFactor = escala }
        if let p = nuevo.page(at: min(i, nuevo.pageCount - 1)) { vistaPDF.go(to: p) }
        modelo.paginas = nuevo.pageCount
        ponerMargenes()
        actualizarGestos()
        avance.palabras = nil
        if let r = ColaAligerar.compartida.resultado[url.path] { avisar(r) }
    }

    // MARK: Solo el texto (Windows 4cfbc29a)

    /// **El libro**: entrar o salir. Al entrar se piden los parrafos (la
    /// primera vez) y se empieza por la hoja que se miraba; al salir, el PDF
    /// va a la hoja de lo que se leia.
    func alternarSoloTexto() {
        let v = vistaSoloTexto
        if modelo.soloTexto {
            modelo.soloTexto = false
            if v.cargado, let p = vistaPDF.document?.page(at: v.paginaArriba()) { vistaPDF.go(to: p) }
            return
        }
        guard TiposDeDocumento.clase(de: url) == .pdf, vistaPDF.document != nil else { return }
        // En el libro no se anota: el lapiz vuelve a leer.
        if modelo.anotando { elegir("leer") }
        let desde = modelo.pagina
        modelo.soloTexto = true
        if v.cargado {
            v.pintar(oscuro: ModoNoche.compartido.activo)
            v.ir(aPagina: desde)
            return
        }
        let ruta = url.path
        Task {
            let r = await Task.detached(priority: .userInitiated) { pdfSoloTexto(ruta: ruta) }.value
            guard self.modelo.soloTexto else { return }
            if !r.aviso.isEmpty {
                self.modelo.soloTexto = false
                self.avisar(Lengua.t(r.aviso))
                return
            }
            v.poner(r.parrafos, oscuro: ModoNoche.compartido.activo)
            v.layoutIfNeeded()
            v.ir(aPagina: desde)
        }
    }

    /// **Lo que pide un pedido `abrir`** (`Pedidos/IrEnElLector.swift`): ir
    /// a una pagina y abrir el buscador con un texto.
    func atenderPeticion() {
        guard vistaPDF.document != nil, let p = IrEnElLector.tomar(url) else { return }
        atender(p)
    }

    private func atender(_ p: IrEnElLector.Peticion) {
        guard let doc = vistaPDF.document else { return }
        peticionEnEspera = nil
        if let i = p.indice {
            if let hoja = doc.page(at: min(max(i, 0), doc.pageCount - 1)) { vistaPDF.go(to: hoja) }
            // Un Word o un PowerPoint que aun se maqueta: se va al llegar.
            if i >= doc.pageCount, modelo.maquetando { peticionEnEspera = p }
        }
        if let q = p.buscar {
            buscador.abrir(q)
        }
    }

    /// Un aviso arriba que se va solo a los 2,5 s.
    func avisar(_ texto: String) {
        modelo.nota = texto
        tareaNota?.cancel()
        let t = DispatchWorkItem { [weak self] in MainActor.assumeIsolated { self?.modelo.nota = nil } }
        tareaNota = t
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.5, execute: t)
    }

    private func repintarHojas() {
        for h in hojas.values { h.repintar() }
    }

    static func documento(url: URL) -> PDFDocument? { PDFDocument(url: url) }

    private func poner(_ doc: PDFDocument, lectura: LecturaDocumento) {
        vistaPDF.document = doc
        pegatinas.montar(en: vistaPDF)
        selloPdf = AlDiaLector.sello(url.path)
        empezarAMirarElDisco()
        modelo.paginas = doc.pageCount
        ponerMargenes()
        actualizarGestos()
        let ruta = url.path
        let n = UInt32(doc.pageCount)
        let nucleo = self.nucleo
        Task {
            let hojas = await Task.detached(priority: .userInitiated) {
                nucleo.hojasConTinta(documento: ruta, paginas: n)
            }.value
            self.conTinta = Set(hojas.map { Int($0) })
            self.cargarVisibles()
            self.cargarVinculos()
        }
        // Por donde se iba y a que aumento, con la vista ya colocada.
        DispatchQueue.main.async { [weak self] in
            MainActor.assumeIsolated {
                self?.irA(lectura)
                self?.atenderPeticion()
            }
        }
    }

    /// `-PixPinModo marcadores` y `vinculo`: la foto de los marcadores con su
    /// nombre y la de dos zonas vinculadas.
    private func paraLasCapturas() {
        switch UserDefaults.standard.string(forKey: "PixPinModo") {
        case "marcadores":
            for (e, n, y) in [("⭐", "Introducción", 0.12), ("📌", "Fórmulas del examen", 0.4), ("🔖", "", 1.2)] {
                modelo.marcas = conMarca(modelo.marcas, x: 0.5, y: y, emoji: NombreDeMarca.poner(n, a: e), ahora: Int64(y * 1000))
            }
            modelo.poniendoMarca = true
        case "vinculo":
            guard let p = vistaPDF.document?.page(at: 0), let ed = editor(0, pagina: p) else { return }
            elegir("vinculo")
            vinculos.marcar(.vinculo(x0: 180, y0: 200, x1: 900, y1: 290, elemento: nil, puesto: nil), en: ed, hoja: 0)
            vinculos.marcar(.vinculo(x0: 180, y0: 620, x1: 760, y1: 860, elemento: nil, puesto: nil), en: ed, hoja: 0)
            vinculos.marcar(.vinculo(x0: 180, y0: 200, x1: 900, y1: 290, elemento: nil, puesto: ed.vinculos().first?.par), en: ed, hoja: 0)
        case "puntero":
            // El agente, señalando en la hoja mientras habla.
            AgenteGlobal.compartido.conversar(deMuestra: true, plegada: true)
            let nada = TrozoDePantalla(x: 0, y: 0, ancho: 0, alto: 0)
            PunteroDelAgente.compartido.mostrar(SenalDelAgente(gesto: .caja, texto: "Documento PDF", enPantalla: nada, hoja: nil, enHoja: nada))
        default:
            break
        }
    }

    private func irA(_ lectura: LecturaDocumento) {
        // `-PixPinModo leyendo` al arrancar: la foto de la hoja a pantalla
        // completa, a media lectura.
        if UserDefaults.standard.string(forKey: "PixPinModo") == "leyendo" {
            modelo.aLaVista = false
            if let d = vistaPDF.hojas { d.contentOffset.y += 200 }
            return
        }
        // `tintas`: la foto de la barra de anotar.
        if ["tintas", "estilo"].contains(UserDefaults.standard.string(forKey: "PixPinModo") ?? "") { elegir("lapiz") }
        paraLasCapturas()
        guard let doc = vistaPDF.document else { return }
        vistaPDF.layoutIfNeeded()
        if lectura.zoom.isFinite, abs(lectura.zoom - 1) > 0.01 {
            let ajuste = vistaPDF.scaleFactorForSizeToFit
            if ajuste > 0 {
                vistaPDF.autoScales = false
                vistaPDF.scaleFactor = ajuste * CGFloat(lectura.zoom)
            }
        }
        let i = Int(lectura.pagina.rounded(.down))
        guard i >= 0, i < doc.pageCount, let p = doc.page(at: i), lectura.pagina > 0.1 else {
            return vistaPDF.empezarArriba()
        }
        let b = p.bounds(for: vistaPDF.displayBox)
        let f = CGFloat(lectura.pagina - lectura.pagina.rounded(.down))
        vistaPDF.go(to: CGRect(x: b.minX, y: b.maxY - f * b.height - 1, width: 1, height: 1), on: p)
    }

    private func abrirOffice(_ lectura: LecturaDocumento) {
        modelo.maquetando = true
        let ruta = url.path
        let nucleo = self.nucleo
        tareaOffice = Task { [weak self] in
            let abierto = await Task.detached(priority: .userInitiated) { () -> DocumentoOffice? in
                try? DocumentoOffice.abrir(ruta: ruta, medidor: MedidorCoreText())
            }.value
            guard let office = abierto else {
                self?.modelo.maquetando = false
                self?.modelo.aviso = "No se puede abrir este documento."
                return
            }
            let doc = PDFDocument()
            var n: UInt32 = 0
            while !Task.isCancelled {
                let k = n
                let pagina = await Task.detached(priority: .userInitiated) { () -> Data? in
                    guard let p = office.pagina(n: k),
                          let pintor = try? PintorOffice(pagina: p, imagen: { office.imagen(id: $0) })
                    else { return nil }
                    return pintor.pdf()
                }.value
                let suelta = pagina.flatMap { PDFDocument(data: $0) }
                guard let self, !self.cerrado, let hoja = suelta?.page(at: 0) else { break }
                doc.insert(hoja, at: doc.pageCount)
                if n == 0 {
                    self.poner(doc, lectura: lectura)
                } else {
                    self.modelo.paginas = doc.pageCount
                    if Int(lectura.pagina) == Int(n) { self.vistaPDF.go(to: hoja) }
                    // Una pagina pedida que aun no estaba maquetada.
                    if let p = self.peticionEnEspera, let i = p.indice, i < doc.pageCount { self.atender(p) }
                }
                n += 1
            }
            self?.modelo.maquetando = false
            if let self, doc.pageCount > 0 {
                let total = UInt32(doc.pageCount)
                let hojas = await Task.detached(priority: .utility) {
                    nucleo.hojasConTinta(documento: ruta, paginas: total)
                }.value
                self.conTinta = Set(hojas.map { Int($0) })
                self.cargarVisibles()
                self.cargarVinculos()
            } else if let self, !self.cerrado {
                self.modelo.aviso = "Este documento no tiene hojas."
            }
        }
    }

    /// El visor se cierra: se guarda todo lo pendiente.
    func cerrar() {
        guard !cerrado else { return }
        cerrado = true
        voz.parar()
        buscador.cerrar()
        reloj.parar()
        avance.activo = false
        suscripciones = []
        tareaOffice?.cancel()
        guardadoPendiente?.cancel()
        lecturaPendiente?.cancel()
        guardarLectura()
        let pares = editores.map { ($0.key, $0.value) }
        let ruta = url.path, alDia = self.alDia
        colaGuardar.async { _ = ControladorLectorIPad.guardarTinta(pares, ruta: ruta, alDia: alDia) }
        for v in vigias { NotificationCenter.default.removeObserver(v) }
        vigias = []
        mirarDisco?.invalidate()
        mirarDisco = nil
    }

    // MARK: Hojas y geometria

    /// La hoja en la vista del PDF (Y hacia abajo).
    private func geometria(_ pagina: PDFPage) -> GeometriaHoja {
        GeometriaHoja(rect: vistaPDF.convert(pagina.bounds(for: vistaPDF.displayBox), from: pagina).standardized)
    }

    /// El alto de una hoja en unidades de la tinta (tal como se ve, girada).
    func alto(_ pagina: PDFPage) -> Float {
        let b = pagina.bounds(for: vistaPDF.displayBox)
        let girada = pagina.rotation % 180 != 0
        return GeometriaHoja.altoDeHoja(ancho: girada ? b.height : b.width, alto: girada ? b.width : b.height)
    }

    private func indice(_ p: PDFPage) -> Int {
        vistaPDF.document?.index(for: p) ?? 0
    }

    private func vigilarLasHojas() {
        guard let d = vistaPDF.hojas else { return }
        quietud.vigilar(d, sola: { [weak self] in
            guard let a = self?.avance else { return false }
            return a.activo && a.enMarcha
        })
    }

    private func alMoverse() {
        // PDFKit puede cambiar de desplazador al cambiar de documento.
        vigilarLasHojas()
        if let p = vistaPDF.currentPage {
            let i = indice(p)
            if i != modelo.pagina {
                modelo.pagina = i
                programarLectura()
            }
        }
        cargarVisibles()
        for h in hojas.values { h.ajustarNitidez() }
        ponerBarrita()
    }

    /// Abre (fuera del hilo principal) la tinta de las hojas que se ven y
    /// tienen fichero.
    private func cargarVisibles() {
        for p in vistaPDF.visiblePages {
            let i = indice(p)
            guard conTinta.contains(i), editores[i] == nil, !cargando.contains(i) else { continue }
            cargando.insert(i)
            let ruta = url.path, h = alto(p), nucleo = self.nucleo
            Task {
                let ed = await Task.detached(priority: .userInitiated) {
                    try? nucleo.anotarHoja(documento: ruta, pagina: UInt32(i), alto: h)
                }.value
                self.cargando.remove(i)
                if let ed, self.editores[i] == nil, !self.cerrado {
                    self.guardarEditor(ed, en: i)
                    self.hojas[i]?.repintar()
                }
            }
        }
    }

    /// Una hoja que no tenia tinta y ahora si (la escribio el agente o llego de
    /// otro aparato): sin esto no se veia hasta volver a abrir.
    private func mirarHojasConTinta() {
        guard !cerrado, let n = vistaPDF.document.map({ UInt32($0.pageCount) }) else { return }
        let ruta = url.path, nucleo = self.nucleo
        Task {
            let con = await Task.detached(priority: .userInitiated) { nucleo.hojasConTinta(documento: ruta, paginas: n) }.value
            let nuevas = Set(con.map { Int($0) }).subtracting(self.conTinta)
            guard !self.cerrado, !nuevas.isEmpty else { return }
            self.conTinta.formUnion(nuevas)
            self.cargarVisibles()
            self.cargarVinculos()
        }
    }

    private func guardarEditor(_ ed: EditorLienzo, en i: Int) {
        editores[i] = ed
        aplicarHerramienta(ed)
        usar(i)
        empezarAMirarElDisco()
    }

    /// Apunta que la hoja `i` se uso; si hay demasiadas abiertas, se guarda y
    /// se suelta la mas vieja que no se ve.
    private func usar(_ i: Int) {
        usadas.removeAll { $0 == i }
        usadas.append(i)
        let visibles = Set(vistaPDF.visiblePages.map(indice))
        while usadas.count > ControladorLectorIPad.topeDeHojas,
              let vieja = usadas.first(where: { !visibles.contains($0) && $0 != hojaDelTrazo }) {
            usadas.removeAll { $0 == vieja }
            if let ed = editores.removeValue(forKey: vieja) {
                vinculosDelDisco = vinculosDelDisco.filter { Int($0.hoja) != vieja } + zonas(de: ed, vieja)
                let alDia = self.alDia
                colaGuardar.async { _ = try? alDia.guardar(vieja, ed) }
            }
            leidos[vieja] = nil
            conTiradores[vieja] = nil
        }
    }

    /// La tinta de la hoja `i`, abriendola ya si hace falta (al empezar a
    /// anotar en ella).
    private func editor(_ i: Int, pagina: PDFPage) -> EditorLienzo? {
        if let ed = editores[i] { return ed }
        do {
            let ed = try nucleo.anotarHoja(documento: url.path, pagina: UInt32(i), alto: alto(pagina))
            guardarEditor(ed, en: i)
            return ed
        } catch {
            modelo.aviso = "No se puede anotar aquí: \(error)"
            return nil
        }
    }

    // MARK: Pintar

    /// Pinta la hoja `i` en su capa: el papel de los espacios y la tinta.
    /// `pagina`: la hoja dentro de la capa.
    func pintar(_ i: Int, en ctx: CGContext, pagina: CGRect, sucio: CGRect) {
        let g = GeometriaHoja(rect: pagina)
        let (izq, der) = g.espacios(modelo.espacios, izq: modelo.anchoIzq, der: modelo.anchoDer)
        for (r, x) in [(izq, pagina.minX), (der, pagina.maxX)] {
            guard let r else { continue }
            PapelDeLosLados.pintar(r, hoja: x, paso: pagina.width / 42, tinta: UIColor.black.cgColor,
                                   fondo: UIColor(red: 0.985, green: 0.985, blue: 0.965, alpha: 1).cgColor,
                                   u: 1 / max(vistaPDF.scaleFactor, 0.2), en: ctx, sucio: sucio)
        }
        defer {
            pintarMarcos(i, en: ctx, pagina: pagina, sucio: sucio)
            pintarPestanas(i, en: ctx, pagina: pagina)
        }
        guard let ed = editores[i] else { return }
        let v = ed.version()
        let z: CGFloat? = HerramientasDeTinta.conTiradores(modelo.herramienta) ? geometriaALaVista(i, si: g).escala : nil
        if leidos[i]?.version != v || conTiradores[i] != z {
            let caja = CGRect(x: -GeometriaHoja.ancho, y: -g.alto * 0.25, width: GeometriaHoja.ancho * 3, height: g.alto * 1.5)
            if let l = HerramientasDeTinta.leer(ed, tiradores: z != nil, zoom: z ?? 1, caja: caja) {
                leidos[i] = (v, l)
                conTiradores[i] = z
            }
        }
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.concatenate(g.transformacion)
        let k = max(g.escala, 0.0001)
        defer {
            vinculos.pintar(zonas(de: ed, i), hoja: i, herramienta: modelo.anotando ? modelo.herramienta : nil, en: ctx,
                            u: 1 / max(k * vistaPDF.scaleFactor, 0.0001))
        }
        guard let l = leidos[i]?.lienzo, !l.figuras.isEmpty else { return }
        let visible = CGRect(x: (sucio.minX - g.rect.minX) / k, y: (sucio.minY - g.rect.minY) / k,
                             width: sucio.width / k, height: sucio.height / k)
        PintorTintaHoja(lienzo: l).pintar(en: ctx, limites: visible)
    }

    /// La hoja tal como se ve en pantalla (los tiradores miden siempre lo
    /// mismo en la pantalla, este la hoja al aumento que este).
    private func geometriaALaVista(_ i: Int, si no: GeometriaHoja) -> GeometriaHoja {
        guard let p = vistaPDF.document?.page(at: i) else { return no }
        let g = geometria(p)
        return g.rect.width > 0 ? g : no
    }

    /// Alrededor de las hojas, la mesa: gris claro de dia y oscura de noche.
    /// De noche la vista va como de dia y la oscurece el filtro
    /// (`NocheDeLasHojas`), con todo lo que PDFKit pone en ella.
    private func ponerFondo() {
        let noche = ModoNoche.compartido.activo
        vistaPDF.overrideUserInterfaceStyle = noche ? .light : .unspecified
        vistaPDF.backgroundColor = noche
            ? (NegroPuro.activo ? .white : TonoDelVisor.mesaClara)
            : TonoDelVisor.mesa
        pegatinas.alReves = noche
    }

    /// **El modo noche** (luna/sol de la barra).
    func aplicarNoche() { ponerFondo() }

    // MARK: Anotar

    private func aplicarHerramienta(_ ed: EditorLienzo) {
        let h = modelo.anotando ? modelo.herramienta : "lapiz"
        tinta.aplicar(a: ed, herramienta: h, color: HerramientasDeTinta.color(de: h))
    }

    /// **El lapiz del riel**: anotar con la ultima herramienta, o volver a leer.
    func alternarAnotar() {
        elegir(modelo.anotando ? "leer" : ultimaHerramienta)
    }

    func elegir(_ h: String) {
        if HerramientasDeTinta.dibuja(h) { ultimaHerramienta = h }
        if h == "leer" { tinta.terminar() }
        modelo.herramienta = h
        for ed in editores.values { aplicarHerramienta(ed) }
        tinta.ensenar(h)
        actualizarGestos()
        repintarHojas()
        if modelo.anotando { marcar.deMarca = nil }
        ponerBarrita()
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

    /// Quien se lleva cada toque: el lapiz siempre pinta; el dedo desplaza
    /// (o pinta con «Dibujar con el dedo», y se desplaza con dos).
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
        if let desplazar = ControladorLectorIPad.desplazador(en: vistaPDF) {
            desplazar.panGestureRecognizer.allowedTouchTypes = [
                NSNumber(value: UITouch.TouchType.direct.rawValue),
                NSNumber(value: UITouch.TouchType.indirect.rawValue),
                NSNumber(value: UITouch.TouchType.indirectPointer.rawValue),
            ]
            desplazar.panGestureRecognizer.minimumNumberOfTouches =
                marcos.activo || (modelo.anotando && modelo.conDedo) ? 2 : 1
        }
    }

    /// La vista que desplaza las hojas dentro de PDFKit.
    private static func desplazador(en v: UIView) -> UIScrollView? {
        for s in v.subviews {
            if let d = s as? UIScrollView { return d }
            if let d = desplazador(en: s) { return d }
        }
        return nil
    }

    /// Si un toque es para la tinta. Apoyar el lapiz leyendo empieza a
    /// anotar con la ultima herramienta.
    func aceptar(_ t: UITouch) -> Bool {
        if marcos.activo { return true }
        switch t.type {
        case .pencil:
            verLapiz()
            if !modelo.anotando { elegir(ultimaHerramienta) }
            return true
        case .direct:
            return modelo.anotando && modelo.conDedo
        default:
            return modelo.anotando
        }
    }

    func trazo(_ fase: FasePuntero, _ toques: [UITouch], vista: UIView?) {
        guard let primero = toques.first else { return }
        if marcos.activo || inicioMarco != nil {
            trazoDeMarco(fase, primero)
            return
        }
        if fase == .pulsar {
            let p = primero.location(in: vistaPDF)
            guard let pagina = vistaPDF.page(for: p, nearest: true) else { return }
            hojaDelTrazo = indice(pagina)
            ultimoPunto = nil
            modelo.poniendoMarca = false
        }
        guard let i = hojaDelTrazo, let pagina = vistaPDF.document?.page(at: i),
              let ed = editor(i, pagina: pagina) else { return }
        if fase == .pulsar, tinta.alApoyar(en: ed, herramienta: modelo.herramienta) { repintarHojas() }
        let g = geometria(pagina)
        var sucio = ultimoPunto.map { CGRect(origin: $0, size: .zero) } ?? .null
        for t in toques {
            let p = t.preciseLocation(in: vistaPDF)
            let q = g.aHoja(p)
            let presion: Float? = t.type == .pencil && t.maximumPossibleForce > 0
                ? Float(min(max(t.force / t.maximumPossibleForce, 0), 1)) : nil
            _ = ed.puntero(fase: fase, x: Float(q.x), y: Float(q.y), presion: presion, modificadores: 0,
                           zoom: Float(g.escala))
            sucio = sucio.union(CGRect(origin: p, size: .zero))
            ultimoPunto = p
        }
        if fase == .soltar || fase == .cancelar {
            // Lo cancelado (era para mover con dos dedos) no cuenta.
            if fase == .soltar {
                conTinta.insert(i)
                ultimaAnotada = i
                ultimasMarcadas = nil
                modelo.puedeDeshacer = true
            }
            hojaDelTrazo = nil
            ultimoPunto = nil
            usar(i)
            programarGuardado()
            // Una forma recien hecha vuelve a la flecha: la barra y las
            // demas hojas, con ella.
            let h = tinta.alLevantar(de: ed, en: primero.location(in: vistaPDF), vista: vistaPDF)
            if modelo.anotando, !h.isEmpty, h != modelo.herramienta {
                modelo.herramienta = h
                for otro in editores.values where otro !== ed { aplicarHerramienta(otro) }
            }
            hojas[i]?.repintar()
        } else if HerramientaLienzo.aMano.contains(modelo.herramienta) {
            // Solo el trocito nuevo (con margen para el grosor).
            let margen = max(40, 60 * g.escala)
            hojas[i]?.repintar(sucio.insetBy(dx: -margen, dy: -margen), desde: vistaPDF)
        } else {
            hojas[i]?.repintar()
        }
    }

    func deshacer() {
        deshacerOHacer(true)
    }

    func rehacer() {
        deshacerOHacer(false)
    }

    /// La ultima marca de texto, en todas sus hojas; si no, la ultima hoja
    /// anotada.
    private func deshacerOHacer(_ atras: Bool) {
        let lista = ultimasMarcadas ?? ultimaAnotada.map { [$0] } ?? []
        var algo = false
        for i in lista {
            guard let ed = editores[i] else { continue }
            if atras ? ed.deshacer() : ed.rehacer() {
                algo = true
                hojas[i]?.repintar()
            }
        }
        if algo {
            marcar.deMarca = nil
            programarGuardado()
            ponerBarrita()
            tinta.modelo?.refrescarBarra()
        }
        modelo.puedeDeshacer = lista.contains { editores[$0]?.puedeDeshacer() == true }
    }

    // MARK: Marcar el texto (Windows `lector_pdf/marcar.rs`)

    /// **Pone, mueve o quita la barrita**: leyendo (sin el lapiz, los marcos
    /// ni la caja del nombre), con texto elegido o una marca elegida, junto a
    /// lo que se ve de ello.
    func ponerBarrita() {
        let leyendo = !modelo.anotando && !marcos.activo && !modelo.renombrando && !cerrado
        guard leyendo else { return marcar.quitar() }
        marcar.poner(zona: zonaElegida(), en: vistaPDF.bounds.size)
    }

    /// Lo elegido y la marca elegida, en puntos de la vista del PDF.
    private func zonaElegida() -> CGRect? {
        var zona = CGRect.null
        if let sel = vistaPDF.currentSelection, let t = sel.string, !t.isEmpty {
            for p in sel.pages {
                zona = zona.union(vistaPDF.convert(sel.bounds(for: p), from: p).standardized)
            }
        }
        if let g = marcar.deMarca, let doc = vistaPDF.document {
            for (i, ed) in editores {
                guard let p = doc.page(at: i) else { continue }
                let geo = geometria(p)
                for c in ed.cajasDeMarca(grupo: g) {
                    let r = CuentasMarcar.rect(c)
                    let a = geo.aVista(CGPoint(x: r.minX, y: r.minY))
                    let b = geo.aVista(CGPoint(x: r.maxX, y: r.maxY))
                    zona = zona.union(CGRect(x: min(a.x, b.x), y: min(a.y, b.y),
                                             width: abs(b.x - a.x), height: abs(b.y - a.y)))
                }
            }
        }
        return zona.isNull ? nil : zona
    }

    /// **Las cajas de lo elegido, hoja a hoja**, una por renglon, en
    /// unidades de la tinta de cada hoja (la misma cuenta que el lapiz).
    private func elegidoPorHoja() -> [Int: [CajaDeMarca]] {
        guard let sel = vistaPDF.currentSelection, let doc = vistaPDF.document else { return [:] }
        var v: [Int: [CajaDeMarca]] = [:]
        for linea in sel.selectionsByLine() {
            guard let t = linea.string, !t.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { continue }
            for p in linea.pages {
                let r = linea.bounds(for: p)
                guard r.width > 0, r.height > 0 else { continue }
                let g = geometria(p)
                let enVista = vistaPDF.convert(r, from: p).standardized
                let a = g.aHoja(CGPoint(x: enVista.minX, y: enVista.minY))
                let b = g.aHoja(CGPoint(x: enVista.maxX, y: enVista.maxY))
                v[doc.index(for: p), default: []].append(
                    CuentasMarcar.caja(CGRect(x: min(a.x, b.x), y: min(a.y, b.y),
                                              width: abs(b.x - a.x), height: abs(b.y - a.y))))
            }
        }
        return v
    }

    /// ⌘C y el boton de copiar: lo elegido al portapapeles.
    func copiarElegido() {
        guard let t = vistaPDF.currentSelection?.string, !t.isEmpty else { return }
        UIPasteboard.general.string = t
        avisar("Copiado")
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
    /// caen en ello o la marca elegida). Cada hoja tocada es un paso;
    /// deshacer las quita todas a la vez.
    private func marcarElegido(_ que: String?) {
        let porHoja = elegidoPorHoja()
        let deMarca = marcar.deMarca
        marcar.deMarca = nil
        var tocadas = Set(porHoja.keys)
        if let g = deMarca {
            for (i, ed) in editores where !ed.cajasDeMarca(grupo: g).isEmpty { tocadas.insert(i) }
        }
        guard !tocadas.isEmpty, let doc = vistaPDF.document else { return ponerBarrita() }
        let grupo = grupoDeMarcaNuevo()
        var cambiadas: [Int] = []
        for i in tocadas.sorted() {
            guard let p = doc.page(at: i), let ed = editor(i, pagina: p) else { continue }
            if ed.marcarTexto(marca: que, color: marcar.color, cajas: porHoja[i] ?? [], deMarca: deMarca, grupo: grupo) {
                cambiadas.append(i)
            }
        }
        for i in cambiadas {
            conTinta.insert(i)
            usar(i)
            hojas[i]?.repintar()
        }
        if !cambiadas.isEmpty {
            ultimasMarcadas = cambiadas
            ultimaAnotada = cambiadas.last
            modelo.puedeDeshacer = true
            programarGuardado()
        }
        vistaPDF.clearSelection()
        ponerBarrita()
    }

    /// Si un toque leyendo es de marcar: sobre una marca, o con una marca
    /// elegida (un toque fuera la suelta).
    private func toqueLeyendo(_ p: CGPoint) -> Bool {
        guard !modelo.anotando, !marcos.activo else { return false }
        return marcar.deMarca != nil || pestanaBajo(p) != nil || vinculoBajo(p) != nil || marcaBajo(p) != nil
    }

    /// **Un toque leyendo**: sobre una marca la elige entera (con su texto,
    /// para cambiarla); fuera, suelta la marca elegida.
    private func tocarLeyendo(_ p: CGPoint) {
        if marcar.deMarca == nil {
            if let m = pestanaBajo(p) {
                modelo.nombreDeMarca = NombreDeMarca.partes(m.emoji).nombre
                modelo.marcaTocada = m
                return
            }
            if let z = vinculoBajo(p), vinculos.seguir(z) { return }
        }
        guard let grupo = marcaBajo(p)?.1 else {
            if marcar.deMarca != nil {
                marcar.deMarca = nil
                ponerBarrita()
            }
            return
        }
        marcar.deMarca = grupo
        // Despues del toque de PDFKit (que suelta lo elegido).
        DispatchQueue.main.async { [weak self] in
            MainActor.assumeIsolated {
                guard let self, self.marcar.deMarca == grupo else { return }
                if let sel = self.textoDeMarca(grupo) {
                    self.vistaPDF.setCurrentSelection(sel, animate: false)
                } else {
                    self.vistaPDF.clearSelection()
                }
                self.ponerBarrita()
            }
        }
    }

    /// La marca de texto bajo un punto de la vista: su hoja y su grupo.
    private func marcaBajo(_ p: CGPoint) -> (Int, String)? {
        for pag in vistaPDF.visiblePages {
            let i = indice(pag)
            guard let ed = editores[i] else { continue }
            let g = geometria(pag)
            guard g.rect.insetBy(dx: -8, dy: -8).contains(p) else { continue }
            let q = g.aHoja(p)
            // Un dedo es menos fino que un raton: 8 puntos alrededor.
            let holgura = Float(8 / max(g.escala, 0.0001))
            if let grupo = ed.marcaDeTextoEn(x: Float(q.x), y: Float(q.y), holgura: holgura) { return (i, grupo) }
        }
        return nil
    }

    /// **El texto de una marca**, elegido de nuevo: se va por la franja de
    /// cada renglon que da el nucleo (`sondasDeMarca`), de punta a punta.
    private func textoDeMarca(_ grupo: String) -> PDFSelection? {
        guard let doc = vistaPDF.document else { return nil }
        var todo: PDFSelection?
        for i in editores.keys.sorted() {
            guard let ed = editores[i], let p = doc.page(at: i) else { continue }
            let g = geometria(p)
            for s in ed.sondasDeMarca(grupo: grupo) {
                let medio = CGFloat(s.y0 + s.y1) / 2
                let dentro = CGFloat(s.y1 - s.y0) / 2
                let a = g.aVista(CGPoint(x: CGFloat(s.x0) + dentro, y: medio))
                let b = g.aVista(CGPoint(x: CGFloat(s.x1) - dentro, y: medio))
                let pa = vistaPDF.convert(a, to: p)
                let pb = vistaPDF.convert(b, to: p)
                guard let sel = p.selection(from: pa, to: pb), let t = sel.string, !t.isEmpty else { continue }
                if let ya = todo { ya.add(sel) } else { todo = sel }
            }
        }
        return todo
    }

    /// ⎋: suelta lo elegido y la marca elegida.
    func soltarElegido() {
        marcar.deMarca = nil
        vistaPDF.clearSelection()
        ponerBarrita()
    }

    // MARK: Guardar

    private func programarGuardado(espera: TimeInterval = 1.0) {
        guardadoPendiente?.cancel()
        let pares = editores.map { ($0.key, $0.value) }
        let ruta = url.path, alDia = self.alDia
        let tarea = DispatchWorkItem { [weak self] in
            let juntas = ControladorLectorIPad.guardarTinta(pares, ruta: ruta, alDia: alDia)
            guard !juntas.isEmpty else { return }
            DispatchQueue.main.async { MainActor.assumeIsolated { self?.releer(juntas) } }
        }
        guardadoPendiente = tarea
        colaGuardar.asyncAfter(deadline: .now() + DibujarJuntos.espera(espera), execute: tarea)
    }

    /// Guarda la tinta con cambios (en `colaGuardar`). Devuelve las hojas
    /// que se juntaron con lo que cambio en el disco: hay que releerlas.
    private nonisolated static func guardarTinta(_ editores: [(Int, EditorLienzo)], ruta: String,
                                                 alDia: AlDiaLector) -> [Int] {
        var alguno = false
        var juntas: [Int] = []
        for (i, ed) in editores where ed.sinGuardar() {
            do {
                let r = try alDia.guardar(i, ed)
                alguno = r.escrito || alguno
                if r.junto { juntas.append(i) }
            } catch {
                NSLog("PixPin: no se pudo guardar la tinta: %@", "\(error)")
            }
        }
        if alguno {
            DispatchQueue.main.async {
                NotificationCenter.default.post(name: .pixpinDocumentoAnotado, object: ruta)
                NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
            }
        }
        return juntas
    }

    /// Por donde se va: la hoja de arriba de lo que se ve y en que fraccion
    /// de ella (`2.25`, un cuarto de la tercera).
    private func sitioDeLaVista() -> Double {
        let arriba = CGPoint(x: vistaPDF.bounds.midX, y: vistaPDF.bounds.minY + max(60, vistaPDF.tapado))
        guard let p = vistaPDF.page(for: arriba, nearest: true) else { return Double(modelo.pagina) }
        let g = geometria(p)
        let f = (arriba.y - g.rect.minY) / max(g.rect.height, 1)
        return Double(indice(p)) + Double(min(max(f, 0), 0.999))
    }

    /// El alto de cada hoja en unidades de la tinta (lo pide el marco).
    private func altos() -> [Float] {
        guard let doc = vistaPDF.document else { return [] }
        return (0..<doc.pageCount).compactMap { doc.page(at: $0).map(alto) }
    }

    private func programarLectura() {
        lecturaPendiente?.cancel()
        let tarea = DispatchWorkItem { [weak self] in
            MainActor.assumeIsolated { self?.guardarLectura() }
        }
        lecturaPendiente = tarea
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.5, execute: tarea)
    }

    /// Lo recordado (aumento, por donde iba, espacios y marcadores): el
    /// `.pixpin-lectura` de Windows, fuera del hilo principal.
    private func guardarLectura() {
        guard let doc = vistaPDF.document, doc.pageCount > 0 else { return }
        let ajuste = vistaPDF.scaleFactorForSizeToFit
        let zoom = vistaPDF.autoScales || ajuste <= 0 ? 1 : Float(vistaPDF.scaleFactor / ajuste)
        let lectura = LecturaDocumento(zoom: zoom, pagina: sitioDeLaVista(), espacios: modelo.espacios,
                                       marcas: modelo.marcas, donde: donde)
        let altos = self.altos()
        let ruta = url.path, nucleo = self.nucleo
        colaGuardar.async {
            try? nucleo.guardarLecturaDeDocumento(documento: ruta, lectura: lectura, altos: altos)
        }
    }

    // MARK: Lo que cambia en el disco

    private func empezarAMirarElDisco() {
        guard mirarDisco == nil, !cerrado else { return }
        let r = Timer(timeInterval: 1.5, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.mirarElDisco() }
        }
        RunLoop.main.add(r, forMode: .common)
        mirarDisco = r
    }

    /// Mira (en la cola de guardar) si la tinta de alguna hoja abierta
    /// cambio en el disco; las que no tienen nada a medias se releen.
    private func mirarElDisco() {
        mirarElPdf()
        // Las pegatinas que llegan de otro aparato.
        pegatinas.recargar(sinPrisa: true)
        pegatinas.setNeedsDisplay()
        guard !editores.isEmpty else { return }
        let abiertas = editores.mapValues { $0.ruta() }
        let alDia = self.alDia
        colaGuardar.async { [weak self] in
            let cambiadas = alDia.cambiadas(abiertas)
            guard !cambiadas.isEmpty else { return }
            DispatchQueue.main.async { MainActor.assumeIsolated { self?.releer(cambiadas) } }
        }
    }

    /// **Lo guardado fuera** (Windows 0.25.23, el Mac ef2c9dc2): la firma
    /// del PDF abierto; si cambia y sigue igual en la mirada siguiente, se
    /// vuelve a abrir en la misma hoja y al mismo aumento.
    private func mirarElPdf() {
        guard TiposDeDocumento.clase(de: url) == .pdf else { return }
        let ahora = AlDiaLector.sello(url.path)
        guard let ahora else { return }
        guard let antes = selloPdf else { selloPdf = ahora; return }
        guard ahora != antes else { cambioPdf = nil; return }
        if cambioPdf == ahora {
            cambioPdf = nil
            selloPdf = ahora
            recargar()
            avisar(Lengua.t("visor-actualizado-fuera"))
        } else {
            cambioPdf = ahora
        }
    }

    /// Relee la tinta de las hojas `hojas` si aqui no hay nada a medias.
    private func releer(_ lista: [Int]) {
        for i in lista {
            guard let viejo = editores[i], !viejo.sinGuardar(), hojaDelTrazo != i, !releyendo.contains(i),
                  let pagina = vistaPDF.document?.page(at: i) else { continue }
            releyendo.insert(i)
            let ruta = url.path, h = alto(pagina), nucleo = self.nucleo, rutaTinta = viejo.ruta()
            let cola = colaGuardar
            Task {
                let (visto, ed) = await withCheckedContinuation { cont in
                    cola.async {
                        let v = AlDiaLector.ver(rutaTinta)
                        cont.resume(returning: (v, try? nucleo.anotarHoja(documento: ruta, pagina: UInt32(i), alto: h)))
                    }
                }
                self.releyendo.remove(i)
                guard let ed, self.editores[i] === viejo, !viejo.sinGuardar(), self.hojaDelTrazo != i else { return }
                self.editores[i] = ed
                self.aplicarHerramienta(ed)
                self.leidos[i] = nil
                let alDia = self.alDia
                cola.async { alDia.apuntar(i, visto) }
                self.hojas[i]?.repintar()
            }
        }
    }

    // MARK: Espacios y marcadores

    private func ponerMargenes() {
        guard let p = vistaPDF.document?.page(at: 0) else { return }
        let ancho = p.bounds(for: vistaPDF.displayBox).width
        // En el iPhone la hoja llega a los lados.
        let borde: CGFloat = DedoSinLapiz.esTelefono ? 0 : 4
        let izq: CGFloat = max(borde, ancho * modelo.espacioIzq)
        let der: CGFloat = max(borde, ancho * modelo.espacioDer)
        vistaPDF.pageBreakMargins = UIEdgeInsets(top: 4, left: izq, bottom: 4, right: der)
        vistaPDF.layoutDocumentView()
        for h in hojas.values {
            h.setNeedsLayout()
            h.repintar()
        }
    }

    /// **El espacio para anotar de un lado**: `f` partes de la hoja (0,
    /// ninguno). `fin`: se solto el tirador, se guarda.
    func ponerEspacio(izquierda: Bool, _ f: CGFloat, fin: Bool) {
        let lado: UInt8 = izquierda ? 1 : 2
        let antes = modelo.espacios, ahora = f > 0 ? antes | lado : antes & ~lado
        let ancho = izquierda ? modelo.anchoIzq : modelo.anchoDer
        if ahora != antes || (f > 0 && f != ancho) {
            // Antes de cambiarlos, Rust apunta el marco de la tinta de antes
            // con los espacios de ahora (`fijar_lo_viejo`): se guarda ya.
            if ahora != antes { guardarLectura() }
            let deAntes = modelo.espacioIzq
            modelo.espacios = ahora
            if f > 0 { if izquierda { modelo.anchoIzq = f } else { modelo.anchoDer = f } }
            sinPerderElSitio(alAbrir: modelo.espacioIzq - deAntes) { ponerMargenes() }
        }
        if fin {
            guardarLectura()
            AnchosDeEspacio.guardar(url.path, izq: modelo.anchoIzq, der: modelo.anchoDer)
        }
    }

    /// El ancho de la hoja en pantalla si esta ampliada a mano.
    var hojaAmpliada: CGFloat? {
        guard !vistaPDF.autoScales, let p = vistaPDF.currentPage else { return nil }
        return p.bounds(for: vistaPDF.displayBox).width * vistaPDF.scaleFactor
    }

    /// Hace `cambio` (que mueve las hojas) y deja a la vista lo mismo de
    /// antes: encajada, vuelve a encajar a la misma altura; ampliada, el
    /// texto no se mueve aunque se abra sitio a su izquierda (`alAbrir`).
    private func sinPerderElSitio(alAbrir: CGFloat, _ cambio: () -> Void) {
        guard let d = Self.desplazador(en: vistaPDF), d.contentSize.height > 1 else { return cambio() }
        let encajada = vistaPDF.autoScales, corre = (hojaAmpliada ?? 0) * alAbrir
        let medio = (d.contentOffset.y + d.bounds.height / 2) / d.contentSize.height
        let x = d.contentOffset.x
        cambio()
        if encajada {
            vistaPDF.scaleFactor = vistaPDF.scaleFactorForSizeToFit
            vistaPDF.autoScales = true
        }
        vistaPDF.layoutIfNeeded()
        let arriba = -d.adjustedContentInset.top
        let y = medio * d.contentSize.height - d.bounds.height / 2
        let tope = max(arriba, d.contentSize.height - d.bounds.height + d.adjustedContentInset.bottom)
        d.contentOffset = CGPoint(x: encajada ? d.contentOffset.x : max(0, x + corre), y: min(max(y, arriba), tope))
    }

    func ponerMarca(emoji: String) {
        guard let p = vistaPDF.currentPage else { return }
        let g = geometria(p)
        let centro = CGPoint(x: g.rect.midX, y: max(vistaPDF.bounds.minY + 80, g.rect.minY))
        let (x, y) = g.sitio(de: centro, pagina: indice(p))
        // El verde es uno solo: ponerlo en otro sitio lo mueve, y si se esta
        // escuchando se sigue desde ahi.
        let verde = emoji == VozAlta.emojiDeVoz
        modelo.marcas = conMarca(verde ? modelo.marcas.filter { $0.emoji != emoji } : modelo.marcas, x: x, y: y, emoji: emoji,
                                 ahora: Int64(Date().timeIntervalSince1970 * 1000))
        modelo.poniendoMarca = false
        guardarLectura()
        guard verde else { return }
        voz.irA(pagina: Int(y.rounded(.down)), dentro: y - y.rounded(.down))
        avisar("Se leerá desde aquí")
    }

    /// El verde de la voz: donde se dejo de escuchar (uno por documento).
    private func ponerMarcaDeVoz(pagina: Int, altura: Double) {
        let sin = modelo.marcas.filter { $0.emoji != VozAlta.emojiDeVoz }
        modelo.marcas = conMarca(sin, x: 0.5, y: Double(pagina) + min(max(altura, 0), 0.999),
                                 emoji: VozAlta.emojiDeVoz, ahora: Int64(Date().timeIntervalSince1970 * 1000))
        guardarLectura()
    }

    func ir(a m: MarcaDocumento) {
        guard let doc = vistaPDF.document, let p = doc.page(at: Int(m.y.rounded(.down))) else { return }
        let b = p.bounds(for: vistaPDF.displayBox)
        let f = CGFloat(m.y - m.y.rounded(.down))
        vistaPDF.go(to: CGRect(x: b.minX, y: b.maxY - f * b.height - 40, width: 1, height: 40), on: p)
    }

    func quitarMarca(_ m: MarcaDocumento) {
        modelo.marcas.removeAll { $0.id == m.id }
        guardarLectura()
    }

    func quitarMarcas() {
        modelo.marcas = []
        guardarLectura()
    }

    // MARK: Ir, buscar, voz

    func irAPagina(_ texto: String) {
        guard let n = Int(texto.trimmingCharacters(in: .whitespaces)), let doc = vistaPDF.document,
              let p = doc.page(at: max(0, min(n - 1, doc.pageCount - 1))) else { return }
        vistaPDF.go(to: p)
    }

    func buscar() { buscador.alternar() }

    func escuchar() {
        // Desde el verde, si lo hay; si no, desde la hoja que se ve.
        if let v = modelo.marcas.first(where: { $0.emoji == VozAlta.emojiDeVoz }), v.y.isFinite, v.y >= 0 {
            let hoja = v.y.rounded(.down)
            voz.alternar(doc: vistaPDF.document, pagina: Int(hoja), dentro: v.y - hoja)
        } else {
            voz.alternar(doc: vistaPDF.document, pagina: modelo.pagina)
        }
    }
}

// MARK: - Marcos, desplazar sola, indice, compartir, imprimir y el nombre

extension ControladorLectorIPad {
    private var hojasDelLector: HojasDelLector? {
        vistaPDF.document.map { HojasDelLector($0, caja: vistaPDF.displayBox) }
    }

    /// Los marcos de la hoja `i`, encima de su tinta.
    fileprivate func pintarMarcos(_ i: Int, en ctx: CGContext, pagina: CGRect, sucio: CGRect) {
        guard !marcos.lista.isEmpty, let h = hojasDelLector else { return }
        let vista = hojas[i]
        let k = vista.map { v in v.bounds.width > 0 ? v.convert(v.bounds, to: nil).width / v.bounds.width : 1 } ?? 1
        for (n, m) in marcos.lista.enumerated() {
            guard let r = h.rect(m, enHoja: i, vista: pagina), r.insetBy(dx: -24, dy: -24).intersects(sucio) else {
                continue
            }
            PintarMarcos.pintar(r, numero: n + 1, en: ctx, k: k)
        }
    }

    /// El marco que se arrastra (en la vista del PDF) y, al soltar, el
    /// marco en las unidades del lector.
    fileprivate func trazoDeMarco(_ fase: FasePuntero, _ t: UITouch) {
        let p = t.location(in: vistaPDF)
        switch fase {
        case .pulsar:
            inicioMarco = p
            goma.rect = nil
        case .mover:
            guard let a = inicioMarco else { return }
            goma.rect = CGRect(x: min(a.x, p.x), y: min(a.y, p.y), width: abs(a.x - p.x), height: abs(a.y - p.y))
        case .soltar:
            defer {
                inicioMarco = nil
                goma.rect = nil
            }
            // Menos de 8 puntos de ancho o de alto es un toque.
            guard let a = inicioMarco, abs(a.x - p.x) > 8, abs(a.y - p.y) > 8, let h = hojasDelLector,
                  let ua = unidades(a, h), let ub = unidades(p, h) else { return }
            marcos.poner(CGRect(x: min(ua.x, ub.x), y: min(ua.y, ub.y), width: abs(ua.x - ub.x),
                                height: abs(ua.y - ub.y)), parte: 0)
        default:
            inicioMarco = nil
            goma.rect = nil
        }
    }

    private func unidades(_ p: CGPoint, _ h: HojasDelLector) -> CGPoint? {
        guard let doc = vistaPDF.document, let hoja = vistaPDF.page(for: p, nearest: true) else { return nil }
        return h.unidades(vistaPDF.convert(p, to: hoja), hoja: doc.index(for: hoja),
                          bounds: hoja.bounds(for: vistaPDF.displayBox))
    }

    /// El boton del marco del riel (o la I): poner marcos numerados.
    func alternarMarcos() {
        if modelo.anotando { elegir("leer") }
        marcos.activo.toggle()
        modelo.poniendoMarca = false
        actualizarGestos()
        ponerBarrita()
    }

    /// Una ficha: ir al marco `n`.
    func irAMarco(_ n: Int) {
        guard n >= 0, n < marcos.lista.count, let doc = vistaPDF.document, let h = hojasDelLector else { return }
        let m = marcos.lista[n]
        let i = h.hoja(de: CGFloat(m.caja[1]))
        guard let p = doc.page(at: i) else { return }
        let b = p.bounds(for: vistaPDF.displayBox)
        let a = h.punto(CGPoint(x: m.caja[0], y: m.caja[1]), bounds: b, hoja: i)
        let z = h.punto(CGPoint(x: m.caja[2], y: m.caja[3]), bounds: b, hoja: i)
        vistaPDF.go(to: CGRect(x: min(a.x, z.x), y: min(a.y, z.y), width: abs(a.x - z.x), height: abs(a.y - z.y)), on: p)
    }

    // MARK: Desplazar sola

    /// D: pone o quita la barra de la pagina que sube sola.
    func alternarAvance() {
        if avance.activo {
            avance.activo = false
            reloj.parar()
            return
        }
        guard let doc = vistaPDF.document, doc.pageCount > 0 else { return }
        avance.ppm = nucleo.palabrasPorMinuto()
        avance.enMarcha = true
        avance.antes = nil
        avance.activo = true
        avance.quedan = "Contando las palabras…"
        if avance.palabras == nil { contarPalabrasDelDocumento(doc) }
        reloj.empezar()
    }

    /// Las palabras del documento, fuera del hilo principal. Un escaneo
    /// cuenta 250 por hoja, lo de una pagina corriente.
    private func contarPalabrasDelDocumento(_ doc: PDFDocument) {
        let hojas = doc.pageCount
        let deOffice = TiposDeDocumento.clase(de: url) == .officePaginado
        let texto = deOffice ? (doc.string ?? "") : nil
        let url = self.url
        Task {
            let n = await Task.detached(priority: .utility) { () -> Int in
                let t = texto ?? PDFDocument(url: url)?.string ?? ""
                return Int(contarPalabras(texto: t))
            }.value
            self.avance.palabras = n > 0 ? n : hojas * 250
            self.reloj.reponerQuedan()
        }
    }

    func cambiarVelocidad(_ sentido: Int32) {
        avance.ppm = otraVelocidadDeLeer(ppm: avance.ppm, sentido: sentido)
        reloj.reponerQuedan()
        let ppm = avance.ppm, nucleo = self.nucleo
        colaGuardar.async { try? nucleo.guardarPalabrasPorMinuto(ppm: ppm) }
    }

    // MARK: Indice

    var indice: [EntradaIndice] { EntradaIndice.de(vistaPDF.document) }

    func ir(a e: EntradaIndice) {
        guard let p = vistaPDF.document?.page(at: e.destino) else { return }
        vistaPDF.go(to: p)
    }

    // MARK: Compartir e imprimir

    var hayTinta: Bool { !conTinta.isEmpty || !editores.isEmpty }

    /// **El PDF con la tinta quemada** (en una carpeta temporal).
    func pdfConTinta() -> URL? {
        guard let doc = vistaPDF.document else { return nil }
        return SalidaDocumentoIPad.pdfConTinta(doc, nombre: url.deletingPathExtension().lastPathComponent,
                                               vinculos: zonasVinculadas) { i, _ in
            self.tintaDeLaHoja(i)
        }
    }

    /// Lo anotado en la hoja `i`, si hay.
    func tintaDeLaHoja(_ i: Int) -> LienzoLeido? {
        guard let p = vistaPDF.document?.page(at: i) else { return nil }
        let ed = editores[i] ?? (conTinta.contains(i)
            ? try? nucleo.anotarHoja(documento: url.path, pagina: UInt32(i), alto: alto(p)) : nil)
        return ed.flatMap { try? leerLienzo($0.plano()) }
    }

    /// **Las hojas en otro orden, en un PDF nuevo** con lo anotado de cada
    /// una; se abre en lugar de este, que se queda como esta.
    func guardarReorganizado(_ orden: [Int], chat: String?) async -> Bool {
        guard !ConClave.noDeja(url), let doc = vistaPDF.document,
              let salida = GuardarHojas.temporal((modelo.nombre as NSString).deletingPathExtension) else { return false }
        // Lo ultimo anotado, en el disco antes de copiarlo.
        await withCheckedContinuation { cont in guardarTodoYa { cont.resume() } }
        let (ruta, nucleo) = (url.path, self.nucleo)
        let esPdf = TiposDeDocumento.clase(de: url) == .pdf
        guard await GuardarHojas.escribir(doc, pdf: esPdf ? url : nil, orden: orden, en: salida),
              let (u, m) = await GuardarHojas.colocar(salida, junto: url, chat: chat) else { return false }
        let altos = self.altos()
        let o = orden.map(UInt32.init)
        _ = await Task.detached(priority: .userInitiated) {
            try? nucleo.llevarLoAnotado(documento: ruta, destino: u.path, orden: o, altos: altos)
        }.value
        if !marcos.lista.isEmpty {
            let tam = (0 ..< doc.pageCount).map { doc.page(at: $0)?.bounds(for: vistaPDF.displayBox).size ?? .zero }
            MarcosDoc(documento: u, nucleo: nucleo).reponer(GuardarHojas.marcos(
                marcos.lista, de: HojasDelLector(tamanos: tam), a: HojasDelLector(tamanos: orden.map { tam[$0] }), orden: orden))
        }
        let fuera = HojasSinImprimir.leer(url, de: doc.pageCount)
        HojasSinImprimir.guardar(u, Set(orden.indices.filter { fuera.contains(orden[$0]) }), de: orden.count)
        GuardarHojas.abrir(u, chat: chat, mensaje: m)
        return true
    }

    /// Lo ultimo anotado, al disco, y luego `hacer`.
    func guardarTodoYa(_ hacer: @escaping @MainActor () -> Void) {
        guardadoPendiente?.cancel()
        let pares = editores.map { ($0.key, $0.value) }
        let (ruta, alDia, cola) = (url.path, self.alDia, colaGuardar)
        guardarLectura()
        cola.async {
            _ = ControladorLectorIPad.guardarTinta(pares, ruta: ruta, alDia: alDia)
            DispatchQueue.main.async { MainActor.assumeIsolated { hacer() } }
        }
    }

    /// ⌘P: con lo anotado encima. Con marcos, se imprimen ellos en grupo
    /// (una hoja por marco), como Windows.
    func imprimir() {
        if ConClave.noDeja(url) { return }
        guard let doc = vistaPDF.document else { return }
        let titulo = url.deletingPathExtension().lastPathComponent
        let anotado = hayTinta ? pdfConTinta() : nil
        defer { SalidaDocumentoIPad.olvidar(anotado) }
        if !marcos.lista.isEmpty {
            let fuente = anotado.flatMap { PDFDocument(url: $0) } ?? doc
            guard let d = PintarMarcos.pdf(marcos.lista, documento: fuente) else { return }
            SalidaDocumentoIPad.imprimir(d, titulo: titulo, desde: vistaPDF)
            return
        }
        // Las hojas marcadas «no imprimir», fuera.
        let fuera = HojasSinImprimir.leer(url, de: doc.pageCount)
        if !fuera.isEmpty {
            let entero = anotado.flatMap { PDFDocument(url: $0) } ?? doc.dataRepresentation().flatMap { PDFDocument(data: $0) }
            guard let d = entero.flatMap({ HojasSinImprimir.sinEllas($0, fuera) })?.dataRepresentation() else {
                return avisar("Todas las hojas están marcadas para no imprimir")
            }
            SalidaDocumentoIPad.imprimir(d, titulo: titulo, desde: vistaPDF)
            return
        }
        if let anotado, let d = try? Data(contentsOf: anotado) {
            SalidaDocumentoIPad.imprimir(d, titulo: titulo, desde: vistaPDF)
        } else if TiposDeDocumento.clase(de: url) == .pdf {
            SalidaDocumentoIPad.imprimir(url, titulo: titulo, desde: vistaPDF)
        } else if let d = doc.dataRepresentation() {
            SalidaDocumentoIPad.imprimir(d, titulo: titulo, desde: vistaPDF)
        }
    }

    /// «Aligerar el PDF» a mano: va delante, con el nivel de los ajustes.
    func aligerar() {
        avisar("Aligerando…")
        ColaAligerar.compartida.aMano(url, nucleo: nucleo)
        let ruta = url.path
        Task { [weak self] in
            // Lo que no cambio el fichero tambien se dice.
            while ColaAligerar.compartida.pendiente(URL(fileURLWithPath: ruta)) {
                try? await Task.sleep(nanoseconds: 300_000_000)
            }
            guard let self, let r = ColaAligerar.compartida.resultado[ruta] else { return }
            self.avisar(r)
        }
    }

    // MARK: Cambiar el nombre (F2)

    func empezarRenombrar() {
        modelo.nombreNuevo = (modelo.nombre as NSString).deletingPathExtension
        modelo.renombrando = true
    }

    /// La tinta se guarda antes: un documento suelto se mueve con sus
    /// hermanos y la tinta abierta va con el.
    func confirmarNombre(_ escrito: String) {
        modelo.renombrando = false
        guardadoPendiente?.cancel()
        let pares = editores.map { ($0.key, $0.value) }
        let ruta = url.path, alDia = self.alDia, nucleo = self.nucleo
        let cola = colaGuardar
        Task {
            let r: DocumentoRenombrado? = await withCheckedContinuation { cont in
                cola.async {
                    _ = ControladorLectorIPad.guardarTinta(pares, ruta: ruta, alDia: alDia)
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
            editores = [:]
            leidos = [:]
            usadas = []
            let alDia = self.alDia
            colaGuardar.async { alDia.olvidar() }
            marcos.mudar(a: url, nucleo: nucleo)
            if let n = vistaPDF.document?.pageCount {
                let nucleo = self.nucleo
                Task {
                    let hojas = await Task.detached { nucleo.hojasConTinta(documento: ruta, paginas: UInt32(n)) }.value
                    self.conTinta = Set(hojas.map { Int($0) })
                    self.cargarVisibles()
                    self.repintarHojas()
                }
            }
            avisar("Ahora se llama «\(sinExtension(nombre))»")
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
        case let .yaExiste(nombre):
            avisar("Ya hay un archivo que se llama «\(nombre)»")
        case .noSePuede, nil:
            avisar("No se pudo cambiar el nombre")
        }
    }
}

// MARK: - PDFKit y el Apple Pencil

extension ControladorLectorIPad: @preconcurrency PDFPageOverlayViewProvider {
    func pdfView(_ view: PDFView, overlayViewFor page: PDFPage) -> UIView? {
        let i = indice(page)
        if let h = hojas[i] { return h }
        let h = HojaTintaIPad(controlador: self, indice: i)
        hojas[i] = h
        return h
    }

    func pdfView(_ pdfView: PDFView, willEndDisplayingOverlayView overlayView: UIView, for page: PDFPage) {
        guard let h = overlayView as? HojaTintaIPad, hojas[h.indice] === h else { return }
        hojas[h.indice] = nil
    }
}

extension ControladorLectorIPad: UIPencilInteractionDelegate {
    /// El doble toque (o apretar) del lapiz: la goma y vuelta, o lo que
    /// pida Ajustes del iPad.
    func pencilInteraction(_ interaction: UIPencilInteraction, didReceiveTap tap: UIPencilInteraction.Tap) {
        switch UIPencilInteraction.preferredTapAction {
        case .ignore:
            return
        default:
            elegir(modelo.herramienta == "borrador" ? ultimaHerramienta : "borrador")
        }
    }
}

extension ControladorLectorIPad: UIGestureRecognizerDelegate {
    /// La tinta no se comparte con el desplazamiento de PDFKit.
    func gestureRecognizer(_ g: UIGestureRecognizer,
                           shouldRecognizeSimultaneouslyWith otro: UIGestureRecognizer) -> Bool {
        false
    }
}

// MARK: - SwiftUI

/// El `PDFView` del controlador.
struct VistaPDFIPad: UIViewRepresentable {
    let controlador: ControladorLectorIPad
    /// Lo que ocupa la pastilla sobre las hojas; `nil`, no las tapa.
    var pastilla: CGFloat?

    func makeUIView(context: Context) -> PDFView {
        controlador.vistaPDF.pastilla = pastilla
        return controlador.vistaPDF
    }

    func updateUIView(_ v: PDFView, context: Context) { controlador.vistaPDF.pastilla = pastilla }
}

/// **El lector entero**: el documento, la barra comun arriba y el riel a la
/// derecha, como el pin del lector de Windows.
struct LectorPDFIPad: View {
    @StateObject private var c: ControladorLectorIPad

    private let chat: String?
    private let alLeerSeguido: (() -> Void)?

    /// `chat`: el del documento, si es de uno (alli va el PDF reorganizado).
    /// `alLeerSeguido`: un Word se puede ver tambien como un libro.
    init(url: URL, titulo: String, nucleo: Nucleo, chat: String? = nil, alLeerSeguido: (() -> Void)? = nil) {
        self.chat = chat
        self.alLeerSeguido = alLeerSeguido
        _c = StateObject(wrappedValue: ControladorLectorIPad(url: url, nucleo: nucleo, titulo: titulo))
    }

    var body: some View {
        CuerpoLectorIPad(c: c, modelo: c.modelo, voz: c.voz, marcos: c.marcos, avance: c.avance, marcar: c.marcar, chat: chat,
                         alLeerSeguido: alLeerSeguido)
    }
}

private struct CuerpoLectorIPad: View {
    let c: ControladorLectorIPad
    @ObservedObject var modelo: ModeloLectorIPad
    @ObservedObject var voz: VozDocumentoIPad
    @ObservedObject var marcos: MarcosDoc
    @ObservedObject var avance: AvanceLectorIPad
    /// La barrita de marcar el texto leyendo.
    @ObservedObject var marcar: ModeloMarcar
    let chat: String?
    let alLeerSeguido: (() -> Void)?
    @ObservedObject private var noche = ModoNoche.compartido
    /// Presentando el PowerPoint a pantalla completa.
    @State private var presentando = false
    @Environment(\.horizontalSizeClass) private var clase

    private var icono: String {
        switch c.url.pathExtension.lowercased() {
        case "pptx", "pptm", "potx", "potm", "ppsx", "ppsm": "rectangle.on.rectangle"
        case "pdf": "doc.richtext"
        default: "doc.text"
        }
    }

    private var tipo: String {
        switch c.url.pathExtension.lowercased() {
        case "pptx", "pptm", "potx", "potm", "ppsx", "ppsm": "PowerPoint"
        case "pdf": "PDF"
        default: "Word"
        }
    }

    private var compacto: Bool { clase == .compact }

    /// Lo que ocupa la pastilla de arriba.
    private var arriba: CGFloat { AltoPastillaLector.bajo(clase) }

    /// En el iPad la barra de anotar va arriba: el principio de la hoja,
    /// debajo de ella (en el iPhone va abajo).
    private var barraDeTinta: CGFloat { modelo.anotando && !compacto ? 108 : 0 }

    /// La pastilla, el riel, las tintas y los mandos: se van al mover la
    /// hoja y vuelven al quedarse quieta.
    private var aLaVista: Bool { modelo.aLaVista }

    var body: some View {
        ZStack(alignment: .top) {
            Color(uiColor: noche.activo ? TonoDelVisor.oscuro : TonoDelVisor.papel)
                .ignoresSafeArea()
            // De borde a borde: la pastilla y el reloj van encima.
            VistaPDFIPad(controlador: c, pastilla: arriba + barraDeTinta)
                .modifier(NocheDeLasHojas(activa: noche.activo))
                .ignoresSafeArea(edges: .vertical)
                // Solo el texto, como un libro: encima de las hojas.
                .overlay {
                    if modelo.soloTexto {
                        VistaSoloTextoIPad(vista: c.vistaSoloTexto)
                            .ignoresSafeArea(edges: .vertical)
                            .onAppear {
                                c.vistaSoloTexto.pintar(oscuro: noche.activo)
                                c.vistaSoloTexto.pastilla = arriba
                                c.vistaSoloTexto.vigilar(con: c.quietud)
                            }
                            .onChange(of: noche.tono) { _, t in c.vistaSoloTexto.pintar(oscuro: t > 0) }
                    }
                }
                // La barrita de marcar, encima de lo elegido (en el iPad).
                .overlay(alignment: .topLeading) {
                    BarritaMarcarIPad(modelo: marcar)
                        .animation(.easeOut(duration: 0.12), value: marcar.barrita)
                        .ignoresSafeArea(edges: .vertical)
                        .seVaAlMoverse(!aLaVista)
                }
                .alert("Cambiar el nombre", isPresented: $modelo.renombrando) {
                    TextField("Nombre", text: $modelo.nombreNuevo)
                    Button("Guardar") { c.confirmarNombre(modelo.nombreNuevo) }
                    Button("Cancelar", role: .cancel) {}
                } message: {
                    Text("La extensión no cambia.")
                }
            Group {
                barra
                RielLectorIPad(c: c, modelo: modelo, marcos: marcos)
                    .rielCentrado(margen: arriba + 8)
            }
            .seVaAlMoverse(!aLaVista)
            if modelo.anotando {
                BarrasDeTinta(tinta: c.tinta, arriba: arriba, conDedo: modelo.conDedo,
                              alternarDedo: { c.alternarDedo() })
                    .seVaAlMoverse(!aLaVista)
            }
            // Un tirador en cada canto: el espacio para anotar.
            if !modelo.soloTexto, !modelo.maquetando, !avance.activo, !modelo.poniendoMarca,
               !marcos.activo, !voz.vivo, !marcar.visible {
                TiradoresDeEspacio(izquierda: modelo.espacioIzq, derecha: modelo.espacioDer, tope: CuentasDeEspacio.topeDelPDF,
                                   abajo: BarrasDeTinta.bajoLosTiradores(compacto: compacto, anotando: modelo.anotando),
                                   hoja: { c.hojaAmpliada },
                                   poner: { izq, f, fin in c.ponerEspacio(izquierda: izq, f, fin: fin) },
                                   tirando: $modelo.tirandoEspacio)
                    .seVaAlMoverse(!aLaVista && !modelo.tirandoEspacio)
            }
            // **El riel de lectura** a la izquierda (Android): la flechita baja
            // con las hojas que se van leyendo.
            if modelo.paginas > 1, !modelo.anotando { rielDeLectura.seVaAlMoverse(!aLaVista) }
            if let nota = modelo.nota {
                Text(nota)
                    .font(.system(size: 14))
                    .foregroundStyle(Color.primary)
                    .padding(.horizontal, 14)
                    .frame(height: 36)
                    .cristal()
                    .padding(.top, arriba + 8)
                    .transition(.opacity)
                    .allowsHitTesting(false)
            }
            VStack(spacing: 8) {
                Spacer()
                BarraAvanceIPad(avance: c.avance, cambiar: { c.cambiarVelocidad($0) },
                                cerrar: { c.alternarAvance() })
                if modelo.poniendoMarca {
                    PanelDeMarcadores(
                        filas: modelo.marcas.map { m in
                            FilaDeVisor.marcador("\(m.id)", m.emoji, sitio: "Página \(Int(m.y.rounded(.down)) + 1)" + (m.emoji == VozAlta.emojiDeVoz ? " · leer desde aquí" : ""))
                        },
                        ir: { i in if modelo.marcas.indices.contains(i) { c.ir(a: modelo.marcas[i]) } },
                        quitar: { i in
                            if modelo.marcas.indices.contains(i) { c.quitarMarca(modelo.marcas[i]) }
                            return nil
                        },
                        nombrar: { i, n in if modelo.marcas.indices.contains(i) { c.nombrarMarca(modelo.marcas[i], n) } },
                        poner: { c.ponerMarca(emoji: $0) }, conVerde: true)
                }
                if voz.vivo {
                    BarraVozIPad(voz: voz)
                }
                if modelo.anotando, modelo.herramienta == "vinculo" { BarraDeVinculos(vinculos: c.vinculos) }
                if let aviso = modelo.aviso {
                    Text(aviso).font(.callout).padding(.horizontal, 12).padding(.vertical, 6)
                        .background(Paleta.v2.rojo.opacity(0.25), in: Capsule())
                        .onTapGesture { modelo.aviso = nil }
                } else if modelo.maquetando {
                    Label("Maquetando…", systemImage: "hourglass").font(.caption)
                        .padding(.horizontal, 12).padding(.vertical, 6)
                        .cristal(Capsule())
                }
                // En el iPhone la barrita de marcar va abajo (no cabe encima).
                if compacto { BarritaMarcarAbajo(modelo: marcar) }
            }
            .padding(.bottom, BarrasDeTinta.abajo(compacto: compacto, anotando: modelo.anotando))
            .animation(.easeOut(duration: 0.15), value: marcar.visible)
            .seVaAlMoverse(!aLaVista)
            VStack {
                Spacer()
                HStack {
                    FichasDeMarcos(marcos: marcos, ir: { c.irAMarco($0) }, imprimir: { c.imprimir() })
                    Spacer()
                }
            }
            .padding(.leading, 14)
            .padding(.bottom, 2 + BarrasDeTinta.abajo(compacto: compacto, anotando: modelo.anotando))
            .seVaAlMoverse(!aLaVista)
        }
        .overlay { botonDeLimpio }
        .pantallaCompleta(!aLaVista)
        .alBuscar(c.buscador, quieto: true)
        .fullScreenCover(isPresented: $presentando) {
            PresentarDiapositivasIPad(url: c.url, desde: modelo.pagina) { i in
                presentando = false
                c.irAPagina("\(i + 1)")
            }
        }
        .sheet(isPresented: $modelo.viendoIndice) {
            HojaIndiceIPad(entradas: c.indice, actual: modelo.pagina, ir: { c.ir(a: $0) })
        }
        .sheet(isPresented: $modelo.miniaturas) {
            if let doc = c.vistaPDF.document {
                HojasDelDocumento(documento: c.url, doc: doc, actual: modelo.pagina, tinta: { c.tintaDeLaHoja($0) },
                                  marcas: modelo.marcas,
                                  ir: { c.irAPagina("\($0 + 1)") }, guardar: { await c.guardarReorganizado($0, chat: chat) })
            }
        }
        .onAppear {
            c.abrir()
            // Lo anotado leyendolo seguido va con su letra: aqui no se ve.
            if alLeerSeguido != nil, c.nucleo.hayTintaDeReflujo(documento: c.url.path) {
                c.avisar("Tus notas de antes: ⋯ › Leer seguido")
            }
            if UserDefaults.standard.string(forKey: "PixPinModo") == "espacios" {
                DispatchQueue.main.asyncAfter(deadline: .now() + 3) { c.ponerEspacio(izquierda: false, 0.5, fin: false) }
            }
            if UserDefaults.standard.string(forKey: "PixPinModo") == "dejado" {
                DispatchQueue.main.asyncAfter(deadline: .now() + 2) { Navegacion.compartida.esconderVisor() }
            }
            if UserDefaults.standard.string(forKey: "PixPinModo") .map({ $0.hasPrefix("limpio") }) == true {
                DispatchQueue.main.asyncAfter(deadline: .now() + 2) { c.quietud.limpiar() }
            }
            if UserDefaults.standard.string(forKey: "PixPinModo") == "hojas" {
                DispatchQueue.main.asyncAfter(deadline: .now() + 2) { modelo.miniaturas = true }
            } else if UserDefaults.standard.string(forKey: "PixPinModo") == "buscar" {
                DispatchQueue.main.asyncAfter(deadline: .now() + 2) { c.buscador.abrir("hoja") }
            } else if UserDefaults.standard.string(forKey: "PixPinModo") == "compartir" {
                DispatchQueue.main.asyncAfter(deadline: .now() + 2) { c.compartir(chat: chat) }
            }
        }
        .onDisappear { c.cerrar() }
        // Escondido no se desplaza solo.
        .onReceive(NotificationCenter.default.publisher(for: .pindeskVisorSeEsconde)) { _ in c.avance.activo = false }
        .onChange(of: noche.tono) { _, _ in c.aplicarNoche() }
        .modifier(NombreDelMarcadorTocado(modelo: modelo, c: c))
        .alert("Ir a la página", isPresented: $modelo.pidiendoPagina) {
            TextField("Página (1–\(max(modelo.paginas, 1)))", text: $modelo.paginaPedida)
                .keyboardType(.numberPad)
            Button("Ir") { c.irAPagina(modelo.paginaPedida) }
            Button("Cancelar", role: .cancel) {}
        }
    }

    @ViewBuilder private var botonDeLimpio: some View {
        BotonDeLimpio(quietud: c.quietud,
                      puede: !modelo.anotando && !modelo.poniendoMarca && !marcos.activo && !marcar.visible, opciones: rapidas)
    }

    /// Lo del boton de pantalla completa, al tirar de el.
    private var rapidas: [OpcionRapida] {
        var v: [OpcionRapida] = []
        if !modelo.maquetando, modelo.paginas > 0 {
            v.append(OpcionRapida(icono: "square.grid.2x2", nombre: "Páginas") { modelo.miniaturas = true })
        }
        v.append(OpcionRapida(icono: "list.bullet.indent", nombre: "Índice") { modelo.viendoIndice = true })
        v.append(OpcionRapida(icono: "magnifyingglass", nombre: "Buscar") { c.buscar() })
        v.append(OpcionRapida(icono: "number", nombre: "Ir a") {
            modelo.paginaPedida = "\(modelo.pagina + 1)"
            modelo.pidiendoPagina = true
        })
        v.append(.noche)
        return v
    }

    private var rielDeLectura: some View {
        HStack {
            RielDeLectura(progreso: Double(modelo.pagina) / Double(max(modelo.paginas - 1, 1)))
                .containerRelativeFrame(.vertical) { alto, _ in alto * 0.72 }
                .padding(.leading, 4)
            Spacer()
        }
        .frame(maxHeight: .infinity, alignment: .center)
    }

    private var esPresentacion: Bool { CuentasDiapositivas.sePresenta(c.url) }

    private var barra: some View {
        BarraVisorIPad(tipo: tipo, icono: icono, titulo: modelo.titulo, archivo: c.url.lastPathComponent,
                       alRenombrar: { c.empezarRenombrar() }) {
            botonesDeAndroid
            if !compacto { botonesDelIPad }
            botonCompartir
        } mas: {
            menuMas
        }
        .conBuscador(c.buscador)
        .background {
            // Los atajos de lo que va en «⋯» (dentro de un `Menu` no valen hasta abrirlo).
            Group {
                Button("") { c.imprimir() }.keyboardShortcut("p", modifiers: .command)
                Button("") { c.empezarRenombrar() }.keyboardShortcut("r", modifiers: [.command, .shift])
                if compacto {
                    Button("") { c.buscar() }.keyboardShortcut("f", modifiers: .command)
                }
                // Con la barrita a la vista: ⌘C copia lo elegido y ⎋ lo suelta.
                if marcar.visible {
                    Button("") { c.copiarElegido() }.keyboardShortcut("c", modifiers: .command)
                    Button("") { c.soltarElegido() }.keyboardShortcut(.escape, modifiers: [])
                }
            }
            .opacity(0)
            .accessibilityHidden(true)
        }
    }

    /// **Los de la pastilla de Android**, en su orden: presentar (un
    /// PowerPoint) o escuchar y desplazar sola.
    @ViewBuilder private var botonesDeAndroid: some View {
        if esPresentacion {
            Button { presentando = true } label: { IconoDeBarra("play.rectangle") }
                .keyboardShortcut(.return, modifiers: [.command, .option])
                .help("Presentar")
                .accessibilityLabel("Presentar")
        } else {
            Button { c.escuchar() } label: { IconoDeBarra(voz.leyendo ? "speaker.wave.2.fill" : "speaker.wave.2") }
                .help("Escuchar")
                .accessibilityLabel("Escuchar")
        }
        Button { c.alternarAvance() } label: { IconoDeBarra("chevron.down.2", puesto: avance.activo) }
            .help("Desplazar sola")
            .accessibilityLabel("Desplazar sola")
    }

    /// Compartir, siempre el ultimo (como en todos los visores).
    private var botonCompartir: some View {
        Button { c.compartir(chat: chat) } label: { IconoDeBarra("square.and.arrow.up") }
            .keyboardShortcut("s", modifiers: [.command, .shift])
            .help("Compartir con lo anotado")
            .accessibilityLabel("Compartir")
    }

    /// **Lo que el iPad ademas tiene a la vista** (en el iPhone, en «⋯»).
    @ViewBuilder private var botonesDelIPad: some View {
        Button { c.buscar() } label: { IconoDeBarra("magnifyingglass") }
            .keyboardShortcut("f", modifiers: .command)
            .help("Buscar")
        Button {
            modelo.paginaPedida = "\(modelo.pagina + 1)"
            modelo.pidiendoPagina = true
        } label: { IconoDeBarra("number") }
            .keyboardShortcut("g", modifiers: .command)
            .help("Ir a la página")
        Button { modelo.viendoIndice = true } label: { IconoDeBarra("list.bullet.indent") }
            .help("Índice")
        Button { c.quietud.limpiar() } label: { IconoDeBarra("arrow.up.left.and.arrow.down.right") }
            .help("Pantalla completa")
    }

    /// «⋯»: en el iPhone, lo que no va en la pastilla; y siempre imprimir,
    /// los marcos, cambiar el nombre y aligerar.
    @ViewBuilder private var menuMas: some View {
        if compacto {
            Button { c.buscar() } label: { Label("Buscar", systemImage: "magnifyingglass") }
            Button { modelo.viendoIndice = true } label: { Label("Índice", systemImage: "list.bullet.indent") }
            Button {
                modelo.paginaPedida = "\(modelo.pagina + 1)"
                modelo.pidiendoPagina = true
            } label: { Label("Ir a la página", systemImage: "number") }
            Button { c.quietud.limpiar() } label: {
                Label("Pantalla completa", systemImage: "arrow.up.left.and.arrow.down.right")
            }
            Divider()
        }
        // Todas las hojas: ir a una, moverlas, quitarlas o no imprimirlas.
        if !modelo.maquetando, modelo.paginas > 0 {
            Button { modelo.miniaturas = true } label: { Label("Miniaturas", systemImage: "square.grid.2x2") }
        }
        if let alLeerSeguido {
            Button(action: alLeerSeguido) { Label("Leer seguido (como un libro)", systemImage: "book") }
        }
        if esPresentacion {
            Button { c.escuchar() } label: {
                Label(voz.leyendo ? "Leyendo en voz alta" : "Escuchar",
                      systemImage: voz.leyendo ? "speaker.wave.2.fill" : "speaker.wave.2")
            }
        }
        Button { c.imprimir() } label: {
            Label(marcos.lista.isEmpty ? "Imprimir…" : "Imprimir los marcos…", systemImage: "printer")
        }
        if !marcos.lista.isEmpty {
            Button(role: .destructive) { marcos.borrar() } label: {
                Label("Quitar todos los marcos", systemImage: "trash")
            }
        }
        // El comentario avanzado (pegatinas, Mac c134e44): el tipo y, con el
        // siguiente toque en la hoja, se pega.
        if Disponible.ve(Disponible.comentarios) {
            Menu {
                ForEach(CapaPegatinasIPad.tipos, id: \.0) { t in
                    Button("\(t.1)  \(Lengua.t(t.2))") {
                        Disponible.siSePuede(Disponible.comentarios) { c.ponerPegatina(t.0) }
                    }
                }
                if modelo.pegatinaPorPoner != nil {
                    Button(Lengua.t("clave-cancelar"), role: .cancel) { c.ponerPegatina(nil) }
                }
            } label: {
                Label(Lengua.t("comentario-lista-titulo"),
                      systemImage: modelo.pegatinaPorPoner == nil ? "text.bubble" : "text.bubble.fill")
            }
        }
        Button { c.empezarRenombrar() } label: { Label("Cambiar el nombre…", systemImage: "pencil") }
        if TiposDeDocumento.clase(de: c.url) == .pdf {
            Button { c.alternarSoloTexto() } label: {
                Label(Lengua.t("lector-solo-texto"), systemImage: modelo.soloTexto ? "book.fill" : "book")
            }
            Button { c.aligerar() } label: { Label("Aligerar el PDF", systemImage: "arrow.down.right.and.arrow.up.left.circle") }
        }
    }
}

/// Los mandos de la voz, abajo: pausa, trozo anterior y siguiente,
/// velocidad y parar.
private struct BarraVozIPad: View {
    @ObservedObject var voz: VozDocumentoIPad

    var body: some View {
        HStack(spacing: 14) {
            Button { voz.anterior() } label: { Image(systemName: "backward.end.fill") }
                .accessibilityLabel("Párrafo anterior")
            Button { voz.leyendo ? voz.pausar() : voz.seguir() } label: {
                Image(systemName: voz.leyendo ? "pause.fill" : "play.fill").font(.title2)
            }
            .accessibilityLabel(voz.leyendo ? "Pausa" : "Leer")
            Button { voz.siguiente() } label: { Image(systemName: "forward.end.fill") }
                .accessibilityLabel("Párrafo siguiente")
            Button { voz.otraVelocidad() } label: {
                Text(VozAlta.rotulo(voz.velocidad)).font(.callout.monospacedDigit())
            }
            if !voz.nombreVoz.isEmpty {
                Text(voz.nombreVoz).font(.caption).foregroundStyle(.secondary).lineLimit(1)
            }
            Button { voz.parar() } label: { Image(systemName: "xmark") }
        }
        .buttonStyle(.borderless)
        .padding(.horizontal, 16)
        .padding(.vertical, 8)
        .cristal()
    }
}

/// Tocar la pestana de un marcador en su hoja: su nombre, o quitarlo.
private struct NombreDelMarcadorTocado: ViewModifier {
    @ObservedObject var modelo: ModeloLectorIPad
    let c: ControladorLectorIPad

    func body(content: Content) -> some View {
        let tocada = Binding(get: { modelo.marcaTocada != nil }, set: { if !$0 { modelo.marcaTocada = nil } })
        content.alert("Marcador", isPresented: tocada, presenting: modelo.marcaTocada) { m in
            if m.emoji != VozAlta.emojiDeVoz {
                TextField("Nombre", text: $modelo.nombreDeMarca)
                Button("Guardar") { c.nombrarMarca(m, modelo.nombreDeMarca) }
            }
            Button("Quitar", role: .destructive) { c.quitarMarca(m) }
            Button("Cancelar", role: .cancel) {}
        }
    }
}

/// Elegir el emoticono de un marcador nuevo (los de Windows).
struct TiraEmojisMarca: View {
    let elegir: (String) -> Void
    /// **El verde delante** (Android `conVerde`): desde donde se lee en voz
    /// alta. Hay uno por documento; ponerlo lo mueve.
    var conVerde = false

    var body: some View {
        // Si no caben todos, se desliza (en el iPhone).
        ViewThatFits(in: .horizontal) {
            fila
            ScrollView(.horizontal, showsIndicators: false) { fila }
        }
        .cristal(Capsule())
        .fixedSize(horizontal: false, vertical: true)
    }

    private var fila: some View {
        HStack(spacing: 2) {
            if conVerde {
                Button { elegir(VozAlta.emojiDeVoz) } label: {
                    HStack(spacing: 6) {
                        Text(VozAlta.emojiDeVoz).font(.system(size: 20))
                        Text("Leer aquí").font(.system(size: 14, weight: .medium)).foregroundStyle(Color.primary)
                    }
                    .padding(.horizontal, 12).frame(height: 38)
                    .background(Color.green.opacity(0.2), in: Capsule())
                    .contentShape(Capsule())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Empezar a leer aquí")
            }
            ForEach(Array(emojisDeMarcas().enumerated()), id: \.offset) { _, e in
                Button { elegir(e) } label: {
                    Text(e).font(.system(size: 24)).frame(width: 42, height: 42).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Poner el marcador \(e)")
            }
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 3)
    }
}
