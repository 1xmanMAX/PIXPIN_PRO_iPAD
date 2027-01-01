// El estado del lienzo EDITABLE del iPad que ven SwiftUI (las barras) y la
// vista de UIKit (`VistaEditorLienzoIPad`): el `EditorLienzo` de Rust
// (`pixpin-nucleo/src/editor.rs`, el `Gesto` y la `Escena` de
// `pixpin-motor2d`, los mismos de Windows), la herramienta, el estilo y el
// guardado.
//
// Port del `ModeloEditorLienzo` del Mac (`Lienzo/EditorLienzoView.swift`)
// sin AppKit, con el fondo fijo (`FondoLienzo.swift`) y el papel que sigue
// el dia y la noche de este lienzo (`vistaElegida`), que no son los de la app.
//
// Rendimiento (§4bis del plan):
// - guardar va solo, 1 s despues del ultimo cambio, en una cola de fondo
//   (`.utility`): nada de escribir JSON en el hilo principal;
// - al irse la app al fondo se guarda ya, con un rato pedido a iOS.

import Combine
import Foundation
import PixPinCore
import SwiftUI
import UIKit

public extension Notification.Name {
    /// Un lienzo del chat se guardo: `object` es la referencia del dibujo.
    /// La burbuja que lo ensena se vuelve a leer.
    static let pixpinLienzoGuardado = Notification.Name("PixPinLienzoGuardado")
}

@MainActor
public final class ModeloEditorLienzo: ObservableObject {
    public let editor: EditorLienzo
    /// La referencia del dibujo en el chat (para avisar al guardar), si viene
    /// de un chat.
    public let referencia: String?
    /// La foto de cada `id_objeto`, con su fichero.
    public private(set) var fotos: [UInt64: URL]

    @Published public private(set) var herramienta: String {
        didSet { if oldValue != herramienta { vista?.ajustarArrastre() } }
    }
    /// **Editando** (el usuario, 23-dic): el lienzo se abre limpio, para
    /// mirarlo; el lapiz del riel saca la barra y las herramientas, y el mismo
    /// boton lo quita y lo desactiva todo. Quien usa la barra con otros
    /// editores (la tinta de un documento) esta siempre editando.
    @Published public internal(set) var editando = true {
        didSet { if oldValue != editando { vista?.ajustarArrastre() } }
    }
    /// Si tocar el lienzo hace algo en el dibujo. Mirando, solo con el marco
    /// del riel en la mano.
    /// Es un cuaderno: sus hojas ya son los marcos con que se exporta, y no
    /// hay mas marcos que poner.
    @Published var esCuaderno = false
    var sePinta: Bool { editando || herramienta == "marco" }
    @Published public private(set) var puedeDeshacer = false
    @Published public var error: String?
    /// Lo que ensena la barra de estilo (lo elegido, o el «actual»).
    @Published public private(set) var estilo: EstiloLienzo
    /// Lo de la letra, la flecha y el numero; y los mandos que tienen sentido
    /// con lo elegido o con la herramienta.
    @Published public private(set) var forma: FormaLienzo
    @Published public private(set) var mandos: [MandoDelEstilo] = []
    /// Hay algo elegido: el panel de estilo sale aunque la herramienta no
    /// dibuje (para cambiarle el color a lo elegido).
    @Published public private(set) var hayElegidos = false
    /// Se esta escribiendo un texto: las teclas son del texto y no atajos.
    @Published public private(set) var escribiendo = false
    /// El grupo de la barra con su desplegable abierto, si hay uno.
    @Published public var desplegado: GrupoHerramientaLienzo?
    /// El boton de imagen pidio elegir una foto (lo atiende SwiftUI con el
    /// selector de Fotos).
    @Published public var pidiendoImagen = false
    /// El estilo recogido en su punto (tocarlo, o apretar el Apple Pencil,
    /// lo despliega).
    @Published public var panelEscondido = true
    /// El panel de las piezas de anotar, abierto (Windows 8543a811, Mac eaf09c0).
    @Published public var panelDePiezas = false
    /// El color de las piezas que se ponen.
    @Published public var colorDePieza = "amarillo"
    /// **La zona va al chat** («Zona al chat» del grupo de elegir): lo que
    /// se recorte con la zona no se queda como copia en el lienzo, va al chat
    /// del lienzo como una foto (`zona_al_chat.rs` de Windows).
    @Published public var zonaAlChat = false
    /// **«Dibujar con el dedo»** (el de Notas): el dedo pinta aunque se use
    /// el Apple Pencil, y la vista se mueve con dos dedos. Apagado (de
    /// fabrica), desde que llega el Pencil el dedo mueve la vista y la palma
    /// no pinta. Se recuerda en este iPad (es del aparato, no del dibujo).
    @Published public var dedoPintaSiempre: Bool = ModeloEditorLienzo.dedoRecordado {
        didSet {
            UserDefaults.standard.set(dedoPintaSiempre, forKey: ModeloEditorLienzo.claveDedo)
            vista?.ajustarArrastre()
        }
    }
    nonisolated static let claveDedo = "pixpin.lienzo.dedoPinta"
    nonisolated static var dedoRecordado: Bool { UserDefaults.standard.bool(forKey: claveDedo) }
    /// El papel es oscuro: la barra va con el tema oscuro de Excalidraw,
    /// como en Windows (`tema_barra`).
    /// Cambia con el ☀/☾ de la barra de arriba (Windows 36e192f9).
    @Published public private(set) var papelOscuro: Bool
    /// **El modo de solo hojas** (Windows 7e14a5c6): la hoja que se mira
    /// en un cuaderno (`nil` en un lienzo de siempre).
    @Published public internal(set) var hojaDelCuaderno: HojaALaVista?
    /// **Se ve de noche** (la barra va con el tema oscuro): su papel o, si se
    /// toco el ☀/☾, lo elegido.
    @Published public private(set) var verOscuro: Bool
    /// Encima de algo que es oscuro de dia y de noche (una nube de puntos).
    var sobreOscuro = false { didSet { if sobreOscuro { verOscuro = true } } }
    /// El fondo fijo (una foto, una pagina de PDF), si lo hay.
    public let fondo: FondoLienzo?
    /// El chat del lienzo, si es de un chat (el `.pixpin` de compartir).
    public let chat: String?
    /// El nucleo, para la biblioteca de figuras (`nil` en un lienzo suelto
    /// de las pruebas).
    public let nucleo: Nucleo?
    /// El nombre del lienzo, para los ficheros que se comparten.
    public let titulo: String
    /// Lo que ensenan dentro los mosaicos y las lupas (`TapadoLienzo.swift`).
    private(set) lazy var tapados: PintorDeTapados = {
        let t = PintorDeTapados(editor: editor) { [weak self] id in self?.foto(id) }
        t.fondo = fondo
        return t
    }()

    /// La vista que pinta (la pone ella al nacer).
    weak var vista: VistaEditorLienzoIPad?
    /// Lo que hace el boton de cerrar de la barra del lienzo. Sin el,
    /// cierra el visor.
    public var alCerrar: (() -> Void)?
    /// Lo que hace tocar el icono de una zona vinculada: abrir el mensaje de
    /// su sublienzo (lo pone `EditorLienzoIPad` con su navegacion).
    public var alSeguirEnlace: ((MensajeChat) -> Void)?
    /// **Los marcadores del lienzo** (`MarcasLienzo.swift`), en el orden del
    /// riel.
    @Published public internal(set) var marcas: [MarcaDelLienzo] = []
    /// Las marcas y sus vistas en Rust (`MarcasDelLienzo`, las mismas
    /// cuentas y ficheros que Windows y el Mac).
    var marcasDelLienzo: MarcasDelLienzo?
    /// La herramienta de antes de coger el marco con el boton del riel.
    var antesDelMarco: String?
    /// El emoticono que se va a plantar con el siguiente toque, si se esta
    /// poniendo un marcador.
    @Published public var poniendoMarca: String?

    /// Guardar, uno detras de otro y fuera del hilo principal.
    private let colaGuardar = DispatchQueue(label: "pixpin.lienzo.guardar", qos: .utility)
    private var guardadoPendiente: DispatchWorkItem?
    private var cambiosVistos: UInt64
    /// La herramienta de antes de la goma (el doble toque del Pencil vuelve).
    private var anterior: String?

    public init(editor: EditorLienzo, referencia: String? = nil, fotos: [UInt64: URL] = [:],
                nucleo: Nucleo? = nil, titulo: String = "Lienzo", fondo: FondoLienzo? = nil,
                chat: String? = nil, nocheDeLaApp: Bool = false) {
        self.editor = editor
        self.nocheDeLaApp = nocheDeLaApp
        self.referencia = referencia
        self.fotos = fotos
        self.nucleo = nucleo
        self.titulo = titulo
        self.fondo = fondo
        self.chat = chat
        // El papel del motor mide lo que el fondo: entra en lo exportado.
        if let fondo { editor.ponerPapel(ancho: Float(fondo.tamano.width), alto: Float(fondo.tamano.height), png: nil) }
        herramienta = editor.herramientaActual()
        cambiosVistos = editor.cambios()
        puedeDeshacer = editor.puedeDeshacer()
        // El ultimo «trazo a mano» elegido, para lo proximo (Windows 08c54f26).
        if let r = nucleo?.lienzoRugosidad() {
            _ = editor.cambiarEstilo(cambio: .rugosidad(valor: Float(r)))
        }
        estilo = editor.estilo()
        forma = editor.forma()
        mandos = editor.mandosDelEstilo()
        let papel = (try? leerLienzo(editor.planoDeVista(x: 0, y: 0, zoom: 1, anchoPx: 1, altoPx: 1)))?.fondo
        // Sin fondo fijo, la regla unica del motor (`es_papel_de_noche`).
        let oscuro: Bool
        if fondo == nil {
            oscuro = editor.papelDeNoche()
        } else if let p = papel {
            let luz: CGFloat = 0.299 * p.r + 0.587 * p.g + 0.114 * p.b
            oscuro = luz < 0.5
        } else {
            oscuro = false
        }
        papelOscuro = oscuro
        // Como se dejo la ultima vez; si no se toco, con sus colores.
        let dejada = fondo == nil ? referencia.flatMap { Self.vistasDejadas["\(chat ?? "")/\($0)"] } : nil
        vistaElegida = dejada
        verOscuro = dejada ?? (oscuro || nocheDeLaApp && ModoNoche.compartido.activo)
        // El negro puro cambia el tono del papel de noche.
        noche = ModoNoche.compartido.$negro.dropFirst().receive(on: DispatchQueue.main).sink { [weak self] _ in
            self?.vista?.cambioDeNoche()
        }
        // La barra encima de un documento o de un plano va como el.
        if nocheDeLaApp {
            nocheDelVisor = ModoNoche.compartido.$activo.dropFirst().sink { [weak self] activo in
                guard let self else { return }
                self.verOscuro = self.papelOscuro || self.sobreOscuro || activo
            }
        }
        vigilarAjustes()
        cargarMarcas()
    }

    /// Lo que mira el negro puro.
    private var noche: AnyCancellable?
    private var nocheDelVisor: AnyCancellable?
    /// La barra encima de un documento o de un plano: sigue la noche de ellos.
    private let nocheDeLaApp: Bool

    // MARK: Ajustes → Lienzo

    /// **Las herramientas apagadas** en Ajustes → Lienzo para este sitio
    /// (`[herramientas]`), por su id de la barra: no salen en la barra ni en
    /// sus desplegables, ni se eligen con su letra.
    @Published public private(set) var ocultas: Set<String> = []
    /// **Que barra es** para Ajustes → Lienzo → «Herramientas en»: `lienzo`
    /// (de fabrica), `lector` (la tinta de un documento), `pin` o
    /// `pantalla` (la captura). Lo pone quien hospeda la barra.
    public var sitioHerramientas = "lienzo" {
        didSet { aplicarAjustes() }
    }
    /// Los mandos del suavizado «Natural» del trazo; `nil` es «Excalidraw»
    /// (solo el `streamline` del motor).
    public private(set) var suavizado: FiltroUnEuro.Mandos?
    /// Lo que mira los cambios de Ajustes.
    private var ajustesVigilados: AnyCancellable?

    /// **Lee Ajustes → Lienzo** (el iman, el suavizado y las herramientas) y
    /// se queda mirando sus cambios. Si nadie los ha leido aun, se leen
    /// fuera del hilo principal.
    func vigilarAjustes() {
        ajustesVigilados = NotificationCenter.default.publisher(for: .pixpinCambiaronAjustesOrganizar)
            .receive(on: DispatchQueue.main)
            .sink { [weak self] _ in self?.aplicarAjustes() }
        if AjustesOrganizarIPad.vigentes != nil {
            aplicarAjustes()
        } else if let nucleo {
            // Al leerse avisa, y el aviso los aplica.
            _ = Task.detached(priority: .utility) { AjustesOrganizarIPad.cargar(nucleo: nucleo) }
        }
    }

    /// Pone en el editor y en la barra lo de Ajustes → Lienzo.
    func aplicarAjustes() {
        // Una captura y un pin salen como foto: un vinculo no llevaria a nada.
        let noSirven = ["pin", "pantalla"].contains(sitioHerramientas) ? noSirven.union(["vinculo"]) : noSirven
        guard let a = AjustesOrganizarIPad.vigentes else { return ponerOcultas(noSirven) }
        editor.ponerIman(activo: a.imanActivo, esquinas: a.imanEsquinas, medios: a.imanMedios,
                         centros: a.imanCentros, radioPx: Float(a.imanRadioPx))
        suavizado = a.suavizado == "natural"
            ? FiltroUnEuro.Mandos(corteMinimo: a.tintaCorteMinimo ?? 1.0, beta: a.tintaBeta ?? 0.007)
            : nil
        let sitio = sitioHerramientas
        var nuevas = Set(HerramientaLienzo.todas.map(\.id).filter { !AjustesOrganizarIPad.sale($0, en: sitio, con: a) })
        if !AjustesOrganizarIPad.sale("figuras", en: sitio, con: a) { nuevas.insert("figuras") }
        ponerOcultas(nuevas.union(noSirven))
    }

    /// Los vinculos entre zonas del dibujo.
    private(set) lazy var vinculos: ModeloVinculos = {
        let v = ModeloVinculos()
        v.todas = { [weak self] in self?.editor.vinculos() ?? [] }
        v.editor = { [weak self] _ in self?.editor }
        v.repintar = { [weak self] in self?.vista?.setNeedsDisplay() }
        v.alCambiar = { [weak self] _ in self?.vista?.trasCambio() }
        v.irA = { [weak self] z in self?.vista?.ir(aZona: z.caja) }
        return v
    }()

    /// Si el lienzo se esta moviendo (entonces, a pantalla completa).
    let quietud = QuietudDelVisor()

    /// **Lo que no sirve donde esta la barra** (encima de un documento, el
    /// mosaico o la lupa): no sale, diga lo que diga Ajustes.
    var noSirven: Set<String> = [] {
        didSet { aplicarAjustes() }
    }

    private func ponerOcultas(_ nuevas: Set<String>) {
        guard nuevas != ocultas else { return }
        ocultas = nuevas
        if let d = desplegado, d.miembros(sin: nuevas).isEmpty { desplegado = nil }
        if nuevas.contains(herramienta) { elegir("seleccion") }
    }

    /// **Un lienzo se abre siempre con sus colores** (el usuario,
    /// 26-dic-2026), este la app de dia o de noche: solo su ☀/☾ lo cambia, y
    /// cada lienzo recuerda en este aparato como se dejo. `nil`, los suyos;
    /// `true`, de noche.
    private(set) var vistaElegida: Bool? {
        didSet {
            guard vistaElegida != oldValue, let clave = claveDeLaVista else { return }
            var v = Self.vistasDejadas
            v[clave] = vistaElegida
            UserDefaults.standard.set(v, forKey: Self.claveVistas)
        }
    }

    private static let claveVistas = "pixpin.lienzo.vistas"
    private static var vistasDejadas: [String: Bool] {
        UserDefaults.standard.dictionary(forKey: claveVistas) as? [String: Bool] ?? [:]
    }
    private var claveDeLaVista: String? { referencia.map { "\(chat ?? "")/\($0)" } }

    /// **El papel que se ensena de noche** (`PAPEL` de `pixpin_render::oscuro`,
    /// el gris de la barra de los pines): el papel se ve de este gris y la
    /// tinta se adapta para leerse, como en los lectores. Solo se ve: lo guardado y lo exportado siguen con su
    /// papel. Con un fondo fijo (una pagina, una foto) no: la tinta adaptada
    /// no se leeria encima de la hoja blanca.
    static var papelDeNoche: ColorLienzo { TonoHojas.papelOscuro }

    /// El papel con el que se pinta ahora la vista, si no es el suyo.
    var papelDeVista: ColorLienzo? {
        guard fondo == nil, let deNoche = vistaElegida else { return nil }
        return deNoche ? Self.papelDeNoche : ColorLienzo(r: 1, g: 1, b: 1, a: 1)
    }

    /// **Para quien usa esta barra con otros editores** (la tinta de un
    /// documento): lo elegido, el estilo y deshacer van tambien a ellos.
    public var alElegir: ((String) -> Void)?
    public var alCambiarEstilo: ((CambioDeEstilo) -> Void)?
    var alCambiarForma: ((CambioDeForma) -> Void)?
    public var alDeshacer: (() -> Void)?
    public var alRehacer: (() -> Void)?
    /// Empieza (`true`) o acaba el arrastre de un mando del estilo.
    var alArrastrarEstilo: ((Bool) -> Void)?
    /// El editor de fuera con algo elegido o escribiendose: la barra ensena
    /// lo suyo.
    var editorFuera: (() -> EditorLienzo?)?
    private var editorDeLaBarra: EditorLienzo { editorFuera?() ?? editor }

    public func elegir(_ nombre: String) {
        // Apagada en Ajustes → Lienzo: no se coge (como `Mano::permitida`).
        guard !ocultas.contains(nombre), !(esCuaderno && nombre == "marco") else { return }
        // Otra herramienta: la zona vuelve a ser la copia en el lienzo.
        zonaAlChat = false
        alElegir?(nombre)
        do {
            let antes = herramienta
            try editor.herramienta(nombre: nombre)
            herramienta = editor.herramientaActual()
            if herramienta != antes, herramienta != "borrador" { anterior = nil }
            estilo = editor.estilo()
            forma = editorDeLaBarra.forma()
            mandos = editorDeLaBarra.mandosDelEstilo()
            hayElegidos = editor.cuantosElegidos() > 0
            escribiendo = editor.escribiendo()
            vista?.trasCambio()
        } catch {
            self.error = "\(error)"
        }
    }

    /// **El doble toque del Apple Pencil** (`switchEraser`): de lo que se
    /// este usando a la goma y de la goma a lo de antes.
    public func alternarGoma() {
        if herramienta == "borrador" {
            elegir(anterior ?? "lapiz")
            anterior = nil
        } else {
            let antes = herramienta
            elegir("borrador")
            anterior = antes
        }
    }

    /// El doble toque con «la herramienta anterior» (`switchPrevious`).
    private var ultimaDistinta: String?
    public func alternarAnterior() {
        let ahora = herramienta
        elegir(ultimaDistinta ?? (ahora == "lapiz" ? "borrador" : "lapiz"))
        ultimaDistinta = ahora
    }

    /// Un mando de la barra de estilo: queda para lo proximo y, si hay algo
    /// elegido, se le aplica (un paso de deshacer).
    public func cambiarEstilo(_ cambio: CambioDeEstilo) {
        alCambiarEstilo?(cambio)
        _ = editor.cambiarEstilo(cambio: cambio)
        estilo = editorDeLaBarra.estilo()
        vista?.trasCambio()
        // El ultimo «trazo a mano» se recuerda (Windows 08c54f26).
        if case let .rugosidad(valor) = cambio { nucleo?.recordarLienzoRugosidad(valor: valor) }
    }

    /// Lo mismo con la letra, la flecha o el numero.
    func cambiarForma(_ cambio: CambioDeForma) {
        alCambiarForma?(cambio)
        _ = editor.cambiarForma(cambio: cambio)
        vista?.trasCambio()
        refrescarBarra()
    }

    /// **Arrastrando un mando del estilo** (el cuadro del color, sus tiras):
    /// todo el arrastre es un solo paso de deshacer (Windows 8b11e547).
    func empezarArrastreDeEstilo() {
        alArrastrarEstilo?(true)
        editor.empezarArrastreDeEstilo()
    }

    /// Un movimiento del arrastre: para lo proximo y para lo elegido.
    func arrastrarEstilo(_ cambio: CambioDeEstilo) {
        alCambiarEstilo?(cambio)
        _ = editor.arrastrarEstilo(cambio: cambio)
        estilo = editorDeLaBarra.estilo()
        vista?.trasCambio()
    }

    /// Al soltar: se cierra el paso.
    func terminarArrastreDeEstilo() {
        alArrastrarEstilo?(false)
        _ = editor.terminarArrastreDeEstilo()
        estilo = editorDeLaBarra.estilo()
        puedeDeshacer = editor.puedeDeshacer()
        vista?.trasCambio()
    }

    /// Tras algo que pudo cambiar lo elegido o la herramienta desde dentro
    /// (soltar, pegar): la barra vuelve a mirar al editor.
    func refrescarBarra() {
        let suyo = editorDeLaBarra
        let e = suyo.estilo()
        if e != estilo { estilo = e }
        let elegidos = suyo.cuantosElegidos() > 0
        if elegidos != hayElegidos { hayElegidos = elegidos }
        let h = editor.herramientaActual()
        if h != herramienta { herramienta = h }
        let t = suyo.escribiendo()
        if t != escribiendo { escribiendo = t }
        let f = suyo.forma()
        if f != forma { forma = f }
        let m = suyo.mandosDelEstilo()
        if m != mandos { mandos = m }
        mirarPapel()
    }

    /// El papel pudo cambiar (☀/☾, deshacer): la barra y la noche lo siguen.
    private func mirarPapel() {
        guard fondo == nil else { return }
        let n = editor.papelDeNoche()
        guard n != papelOscuro else { return }
        papelOscuro = n
        let ver = vistaElegida ?? (n || sobreOscuro || nocheDeLaApp && ModoNoche.compartido.activo)
        if ver != verOscuro { verOscuro = ver }
    }

    /// **De dia o de noche**: solo como se ve. Volver a como es su papel
    /// devuelve los colores originales. No sobre un fondo fijo (una pagina de
    /// PDF o una foto, que llevan su papel). Lo guardado y lo exportado, igual.
    public func alternarDiaNoche() {
        guard fondo == nil else { return }
        let ver = !verOscuro
        vistaElegida = ver == papelOscuro ? nil : ver
        verOscuro = ver
        vista?.cambioDeNoche()
    }

    /// Apunta la foto de una imagen recien pegada.
    func anadirFoto(_ id: UInt64, _ url: URL) {
        fotos[id] = url
    }

    /// Las fotos ya leidas de este lienzo, suyas: la cache compartida la
    /// vacia el sistema cuando quiere.
    private var fotosLeidas: [UInt64: CGImage] = [:]
    private var leyendo: Set<UInt64> = []
    private var fotosReleidas = false

    /// El bitmap de una foto del lienzo; si aun no esta, se lee y se repinta.
    func foto(_ id: UInt64) -> CGImage? {
        if let img = fotosLeidas[id] { return img }
        if fotos[id] == nil, !fotosReleidas {
            // Una imagen que no se apunto al abrir (llegada al sincronizar):
            // se vuelven a pedir sus rutas.
            fotosReleidas = true
            for f in editor.imagenes() where fotos[f.idObjeto] == nil { fotos[f.idObjeto] = URL(fileURLWithPath: f.ruta) }
        }
        guard let url = fotos[id] else { return nil }
        if let img = Miniaturas.compartidas.enCache(url, lado: 2048) {
            fotosLeidas[id] = img
            return img
        }
        if !leyendo.contains(id) {
            leyendo.insert(id)
            Task { [weak self] in
                let img = await Miniaturas.compartidas.cargar(url, lado: 2048)
                guard let self else { return }
                self.leyendo.remove(id)
                if let img {
                    self.fotosLeidas[id] = img
                    self.vista?.repintarFotos()
                }
            }
        }
        return nil
    }

    /// Las imagenes del pintor: las fotos y lo de dentro de los mosaicos y
    /// las lupas, a `escala` pixeles por unidad.
    func imagenes(escala: CGFloat) -> (UInt64) -> CGImage? {
        let version = editor.version()
        return { [weak self] id in
            guard let self else { return nil }
            // Primero las fotos: el id de una foto puede tener los bits altos
            // puestos, como un mosaico o una lupa.
            if self.fotos[id] != nil { return self.foto(id) }
            if PintorDeTapados.esTapado(id) {
                return self.tapados.imagen(id, version: version, escala: escala)
            }
            return self.foto(id)
        }
    }

    public func deshacer() {
        if let alDeshacer { return alDeshacer() }
        _ = editor.deshacer()
        vista?.trasCambio()
    }

    public func rehacer() {
        if let alRehacer { return alRehacer() }
        _ = editor.rehacer()
        vista?.trasCambio()
    }

    public func borrarSeleccion() {
        if editor.borrarSeleccion() { vista?.trasCambio() }
    }

    public func seleccionarTodo() {
        editor.seleccionarTodo()
        vista?.trasCambio()
    }

    /// Lo llama la vista tras cada cosa que puede cambiar el documento: si
    /// cambio, se programa el guardado (1 s despues del ULTIMO cambio).
    func revisarCambios() {
        let cambios = editor.cambios()
        let puede = editor.puedeDeshacer()
        if puede != puedeDeshacer { puedeDeshacer = puede }
        guard cambios != cambiosVistos else { return }
        cambiosVistos = cambios
        programarGuardado(dentroDe: DibujarJuntos.espera(1.0))
    }

    private func programarGuardado(dentroDe segundos: Double) {
        guardadoPendiente?.cancel()
        let tarea = DispatchWorkItem { [editor, referencia] in
            ModeloEditorLienzo.guardarYa(editor, referencia: referencia)
        }
        guardadoPendiente = tarea
        colaGuardar.asyncAfter(deadline: .now() + segundos, execute: tarea)
    }

    /// Guarda ahora (al cerrar el visor o al irse la app al fondo): termina
    /// el texto que se estaba escribiendo y escribe en la cola de fondo, con
    /// un rato pedido a iOS por si la app se suspende a medias. El editor
    /// vive lo que dure la tarea aunque el visor ya no este.
    public func guardarAhora(terminarTexto: Bool = true) {
        guardadoPendiente?.cancel()
        guardadoPendiente = nil
        if terminarTexto, editor.escribiendo() {
            _ = editor.terminarTexto()
            refrescarBarra()
        }
        let editor = self.editor
        let referencia = self.referencia
        let rato = UIApplication.shared.beginBackgroundTask(withName: "PixPin: guardar el lienzo")
        colaGuardar.async {
            ModeloEditorLienzo.guardarYa(editor, referencia: referencia)
            DispatchQueue.main.async {
                if rato != .invalid { UIApplication.shared.endBackgroundTask(rato) }
            }
        }
    }

    /// Se cierra el visor: el asistente ya no dibuja aqui y se guarda.
    public func cerrar() {
        editor.cerrado()
        guardarAhora()
    }

    /// Como estaba el fichero la ultima vez que se miro (solo en la cola).
    private nonisolated(unsafe) var visto: AlDiaLector.Sello?

    /// **Ensena lo que otro dejo en el fichero con el lienzo abierto** (la
    /// sincronizacion, quien dibuja a la vez). Barato: mira la fecha y solo
    /// lee si cambio. Con algo a medias aqui, se vuelve a mirar despues.
    func traerDelDisco() {
        let editor = self.editor
        colaGuardar.async { [weak self] in
            guard let self else { return }
            let sello = AlDiaLector.sello(editor.ruta())
            guard sello != self.visto else { return }
            guard !editor.sinGuardar() else { return }
            let trajo = (try? editor.traerDelDisco()) ?? false
            // Con algo elegido o el dedo puesto dice que no: se mira otra vez.
            if trajo || !editor.porTraer() { self.visto = sello }
            guard trajo else { return }
            DispatchQueue.main.async {
                self.fotosReleidas = false
                self.refrescarBarra()
                self.vista?.setNeedsDisplay()
            }
        }
    }

    /// En la cola de fondo: escribe y, si escribio, avisa en el principal.
    nonisolated static func guardarYa(_ editor: EditorLienzo, referencia: String?) {
        let escrito: Bool
        do {
            escrito = try editor.guardar()
        } catch {
            NSLog("PixPin: no se pudo guardar el lienzo: %@", "\(error)")
            return
        }
        guard escrito else { return }
        DispatchQueue.main.async {
            NotificationCenter.default.post(name: .pixpinLienzoGuardado, object: referencia)
            // La sincronizacion sola cuenta sus 30 s de calma desde aqui.
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
        }
    }

    /// El boton de cerrar de la isla: lo que diga quien lo hospeda o cerrar
    /// el visor (se guarda al desaparecer).
    func cerrarVisor() {
        if let alCerrar { return alCerrar() }
        Navegacion.compartida.cerrarVisor()
    }
}
