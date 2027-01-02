// El lienzo EDITABLE del iPad: una `UIView` (Y hacia abajo, como el mundo
// del lienzo) que manda el Apple Pencil, el dedo y el teclado al
// `EditorLienzo` de Rust y pinta lo que le devuelve con el lector y el
// pintor de siempre (`LectorLienzo.swift`, `PintorLienzo.swift`).
//
// Port de `VistaEditorLienzoNS` del Mac, con el tacto:
// - **Apple Pencil**: pinta siempre, con su presion (`force`) y todas sus
//   muestras (`coalescedTouches`); lo que iOS predice (`predictedTouches`)
//   se dibuja encima un fotograma, sin mandarlo al motor, para que la tinta
//   no vaya detras de la punta. La inclinacion (`altitudeAngle`) aclara el
//   grafito tumbado (el motor no tiene inclinacion: va en la presion).
// - **La palma y el dedo no pintan cuando hay Pencil** (desde que se usa el
//   Pencil, o si el sistema lo pide con «Solo dibujar con el Apple
//   Pencil»): el dedo mueve la vista y dos dedos la acercan. Sin Pencil, el
//   dedo pinta y se mueve con dos dedos.
// - Doble toque del Pencil (`UIPencilInteraction`): goma ⇄ lapiz (o lo que
//   el usuario tenga puesto en Ajustes); apretarlo esconde el panel.
// - Pasar el Pencil por encima (iPad con hover) o el puntero del trackpad:
//   un puntito donde caeria la tinta (el circulo de la goma).
// - «Dibujar con el dedo» (el boton de la mano de la barra del visor, como
//   en Notas): el dedo pinta aunque haya Pencil, y la vista se mueve con dos.
// - Deshacer con dos dedos, rehacer con tres (como Procreate y Notas), y los
//   botones de la barra (⌘Z, ⇧⌘Z).
// - Doble toque en un texto con la flecha puesta: se escribe en el (una
//   celda de una tabla dibujada, un rotulo), como en Excalidraw; al
//   terminar se vuelve a la flecha.
// - El texto: el teclado del iPad (`UIKeyInput`) mientras se escribe.
//
// Rendimiento (§4bis del plan): una llamada al puente por muestra; pintar
// pide a Rust SOLO lo que cae en pantalla (`planoDeVista`), una vez por
// fotograma y solo si cambio la version, la camara o el tamano.

import PixPinCore
import UIKit
import UniformTypeIdentifiers

/// La vista que edita. Camara: `origen` es el punto del mundo en la esquina
/// de arriba a la izquierda y `zoom` los puntos de pantalla por unidad.
@MainActor
public final class VistaEditorLienzoIPad: UIView, UIKeyInput, EscribeSinCampo, UIPencilInteractionDelegate,
    UIGestureRecognizerDelegate, UIDropInteractionDelegate {
    let modelo: ModeloEditorLienzo
    private var editor: EditorLienzo { modelo.editor }

    public private(set) var origen = CGPoint.zero { didSet { moverPegatinas(); mirarHoja() } }
    public private(set) var zoom: CGFloat = 1 { didSet { moverPegatinas(); mirarHoja() } }
    /// **Cuaderno** (Windows 7e14a5c6): la mesa (0xRRGGBB) alrededor del
    /// papel; `nil` en un lienzo de siempre.
    private(set) var mesaDelCuaderno: UInt32? {
        didSet {
            let si = mesaDelCuaderno != nil
            guard si != modelo.esCuaderno else { return }
            // Fuera del `layoutSubviews` en que se sabe.
            DispatchQueue.main.async { [weak self] in
                MainActor.assumeIsolated {
                    guard let self else { return }
                    self.modelo.esCuaderno = si
                    if si, self.modelo.herramienta == "marco" { self.modelo.elegir("seleccion") }
                }
            }
        }
    }
    /// **Las pegatinas de comentario del lienzo** (Windows
    /// `comentarios/lienzo.rs`, Mac 8a26e9d): en la escena, con 💬 en la barra.
    private(set) var capaPegatinas: CapaPegatinasIPad?
    /// Los topes del aumento; el vuelo a una marca encaja su vista con los
    /// mismos (`ZOOM_MINIMO_DEL_EDITOR` en `marcas_lienzo.rs`, Windows 64af3c3).
    static let zoomMinimo: CGFloat = 0.05
    static let zoomMaximo: CGFloat = 30

    /// Lo ultimo pedido a Rust y con que se pidio: si nada cambio, se pinta
    /// esto sin cruzar el puente.
    private var leido: LienzoLeido?
    private var clave: (version: UInt64, x: CGFloat, y: CGFloat, zoom: CGFloat, w: CGFloat, h: CGFloat)?
    private var versionVista: UInt64 = 0
    /// Los colores ya adaptados al papel oscuro, y a cual.
    private var coloresOscuros: [ColorLienzo: ColorLienzo] = [:]
    private var papelDeLaCache: ColorLienzo?
    private var encajada = false

    // Mover sin volver a pintar (`DibujoEnMovimiento.swift`).
    private let hoja = HojaPintada(frame: .zero)
    private let lejana = CALayer()
    private var copia: CopiaAncha?
    private var pintandoCopia = false
    /// Con que camara se pinto la hoja; `nil`, aun no.
    private var pintadoEn: (origen: CGPoint, zoom: CGFloat)?
    private var porPintar = true
    private var alAsentar: DispatchWorkItem?

    // El toque que pinta y como.
    private var toque: UITouch?
    private var toqueEsPencil = false
    /// El toque que, mirando, puede ir a un marcador o a un enlace.
    private var toqueDeMirar: UITouch?
    /// Ya se uso el Pencil: desde ahora el dedo no pinta (la palma tampoco).
    private(set) var pencilVisto = false
    /// Lo que iOS cree que viene (en la vista), para pintarlo un fotograma.
    private var prediccion: [CGPoint] = []
    private var ultimoEnVista: CGPoint?
    /// Donde esta el Pencil (o el puntero) sin apoyar, en la vista.
    private var flotando: CGPoint?

    /// El gesto de pararse: una sola espera de una vez.
    let reloj = RelojFormaRapida(temblorPx: CGFloat(formaRapidaTemblorPx()))
    /// La raya de calibrar mientras se arrastra, en el mundo.
    private var rayaDeCalibrar: (desde: CGPoint, hasta: CGPoint)?
    /// Se esta soltando una imagen encima.
    private var soltandoImagen = false

    private let pellizco = UIPinchGestureRecognizer()
    private let arrastre = UIPanGestureRecognizer()
    private let dosDedos = UITapGestureRecognizer()
    private let tresDedos = UITapGestureRecognizer()
    private let dobleToque = UITapGestureRecognizer()
    private let encima = UIHoverGestureRecognizer()
    /// Se esta escribiendo un texto abierto con el doble toque: al
    /// terminarlo se vuelve a la flecha.
    private var volverALaFlecha = false

    // El metodo de entrada (`MetodoDeEntradaLienzo.swift`).
    /// Lo que se esta componiendo (japones, chino, el acento mantenido, el
    /// dictado) y aun no ha entrado en el texto.
    var marcado = ""
    public weak var inputDelegate: UITextInputDelegate?
    public var markedTextStyle: [NSAttributedString.Key: Any]?
    lazy var tokenizadorDeEntrada: UITextInputTokenizer = UITextInputStringTokenizer(textInput: self)

    /// El dedo pinta: «Dibujar con el dedo» puesto, o no hay Pencil a la
    /// vista y el sistema no pide solo Pencil.
    var dedoPinta: Bool {
        // En el iPhone no hay Pencil: el dedo pinta siempre (y se mueve con dos).
        modelo.dedoPintaSiempre || DedoSinLapiz.esTelefono
            || !(pencilVisto || UIPencilInteraction.prefersPencilOnlyDrawing)
    }

    public init(modelo: ModeloEditorLienzo) {
        self.modelo = modelo
        super.init(frame: CGRect(x: 0, y: 0, width: 800, height: 600))
        modelo.vista = self
        isMultipleTouchEnabled = true
        isOpaque = true
        contentMode = .redraw
        clipsToBounds = true
        backgroundColor = modelo.papelDeVista.map { UIColor(cgColor: $0.cg) } ?? .white
        hoja.pintar = { [weak self] ctx, rect in self?.pintarTodo(en: ctx, rect) }
        addSubview(hoja)
        layer.insertSublayer(lejana, at: 0)
        lejana.isHidden = true
        reloj.alPararse = { [weak self] in
            // Vence en la cola principal (`RelojFormaRapida.conDispatch`).
            MainActor.assumeIsolated { self?.alPararse() }
        }
        montarGestos()
        ponerPegatinas()
        let lapiz = UIPencilInteraction()
        lapiz.delegate = self
        addInteraction(lapiz)
        addInteraction(UIDropInteraction(delegate: self))
        // Las fotos del lienzo: se cargan reducidas y se repinta una vez.
        let fotos = modelo.fotos
        if !fotos.isEmpty {
            Task { [weak self] in
                var alguna = false
                for url in Set(fotos.values) {
                    if await Miniaturas.compartidas.cargar(url, lado: 2048) != nil { alguna = true }
                }
                if alguna { self?.repintarFotos() }
            }
        }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) no se usa") }

    /// La capa de las pegatinas, si es un lienzo de verdad (no la tinta
    /// encima de un PDF o un plano, que tienen las suyas).
    private func ponerPegatinas() {
        let ruta = modelo.editor.ruta()
        let ext = (ruta as NSString).pathExtension.lowercased()
        guard let nucleo = modelo.nucleo, ["excalidraw", "pixpin", "pixpin2d"].contains(ext) else { return }
        let c = CapaPegatinasIPad()
        c.frame = bounds
        c.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        c.nucleo = nucleo
        c.ruta = { ruta }
        // En el iPad el lienzo no tiene «solo mirar»: la capa solo se queda
        // los toques de sus pegatinas (o el de pegar una).
        c.leyendo = { true }
        c.ubicar = { [weak self] p in
            guard let self else { return nil }
            return CGPoint(x: (CGFloat(p.x) - self.origen.x) * self.zoom, y: (CGFloat(p.y) - self.origen.y) * self.zoom)
        }
        c.situar = { [weak self] q in
            guard let self else { return nil }
            return (0, Double(self.origen.x + q.x / self.zoom), Double(self.origen.y + q.y / self.zoom))
        }
        addSubview(c)
        capaPegatinas = c
        c.recargar()
    }

    private func montarGestos() {
        let directo = [NSNumber(value: UITouch.TouchType.direct.rawValue)]
        pellizco.addTarget(self, action: #selector(alPellizcar(_:)))
        arrastre.addTarget(self, action: #selector(alArrastrar(_:)))
        dosDedos.addTarget(self, action: #selector(alTocarConDos(_:)))
        tresDedos.addTarget(self, action: #selector(alTocarConTres(_:)))
        encima.addTarget(self, action: #selector(alFlotar(_:)))
        dobleToque.addTarget(self, action: #selector(alTocarDosVeces(_:)))
        dobleToque.numberOfTapsRequired = 2
        dobleToque.allowedTouchTypes = directo + [NSNumber(value: UITouch.TouchType.pencil.rawValue)]
        // Los toques siguen llegando al lienzo (el primero ya elige el texto).
        dobleToque.cancelsTouchesInView = false
        dobleToque.delaysTouchesEnded = false
        dobleToque.delegate = self
        addGestureRecognizer(dobleToque)
        dosDedos.numberOfTouchesRequired = 2
        tresDedos.numberOfTouchesRequired = 3
        arrastre.maximumNumberOfTouches = 2
        // Dos dedos en el trackpad (o la rueda): mover la vista.
        arrastre.allowedScrollTypesMask = .all
        for g in [dosDedos, tresDedos] as [UIGestureRecognizer] {
            g.allowedTouchTypes = directo
        }
        // Mover y acercar tambien con el trackpad (sus dos dedos llegan
        // como desplazamiento y pellizco, no como toques; el clic, que si es
        // un toque, pinta: ver `shouldReceive`).
        let conPuntero = directo + [NSNumber(value: UITouch.TouchType.indirectPointer.rawValue)]
        pellizco.allowedTouchTypes = conPuntero
        arrastre.allowedTouchTypes = conPuntero
        for g in [pellizco, arrastre, dosDedos, tresDedos] as [UIGestureRecognizer] {
            g.delegate = self
            // El dedo que pinta no espera a que los gestos se decidan.
            g.delaysTouchesEnded = false
            addGestureRecognizer(g)
        }
        addGestureRecognizer(encima)
        ajustarArrastre()
    }

    /// Sin Pencil el dedo pinta y se mueve con dos; con Pencil, con uno.
    func ajustarArrastre() {
        // Mirando, un dedo (o el Pencil, o el puntero) mueve la vista.
        let mirando = !modelo.sePinta
        arrastre.minimumNumberOfTouches = mirando || !dedoPinta ? 1 : 2
        var tipos: [UITouch.TouchType] = [.direct, .indirectPointer]
        if mirando { tipos.append(.pencil) }
        arrastre.allowedTouchTypes = tipos.map { NSNumber(value: $0.rawValue) }
        // Dos y tres dedos deshacen y rehacen: solo editando.
        dosDedos.isEnabled = !mirando
        tresDedos.isEnabled = !mirando
        if mirando, flotando != nil {
            flotando = nil
            setNeedsDisplay()
        }
    }

    /// Llego una foto que faltaba: se pinta otra vez.
    func repintarFotos() {
        clave = nil
        copia = nil
        setNeedsDisplay()
    }

    override public func layoutSubviews() {
        super.layoutSubviews()
        hoja.transform = .identity
        hoja.frame = bounds
        if !encajada, bounds.width > 10, bounds.height > 10 {
            encajada = true
            ponerPapelDeVista()
            // Un cuaderno abre en su modo: las hojas en fila y la primera al
            // ancho (Windows `ventana_editor/cuaderno.rs`, el Mac 321c3009).
            if modelo.fondo == nil, let m = editor.modoCuaderno() {
                mesaDelCuaderno = m.mesa
                _ = editor.normalizarCuaderno()
                irAHoja(0, como: "ancho")
            } else {
                encajar()
            }
        }
        // Otro tamano (girar el iPad, Split View): se vuelve a pedir lo que
        // se ve (la clave lleva el tamano).
        setNeedsDisplay()
    }

    /// El centro de lo que se ve, en el mundo (`centro_de_la_vista`): ahi
    /// entran las figuras.
    var centroMundo: CGPoint {
        CGPoint(x: origen.x + bounds.width / zoom / 2, y: origen.y + bounds.height / zoom / 2)
    }

    /// Lo que se ve, en unidades del mundo.
    var visibleMundo: CGSize { CGSize(width: bounds.width / zoom, height: bounds.height / zoom) }

    /// Lo dibujado entero en la vista (o el origen al 100 % si esta vacio).
    /// `margenArriba`: lo que tapan las barras flotantes.
    public func encajar() {
        // Con fondo, se mira el fondo entero (`encuadre_inicial`).
        let conFondo = modelo.fondo.map { f -> CajaLienzo in
            let dibujo = editor.caja().map {
                CGRect(x: CGFloat($0.x0), y: CGFloat($0.y0), width: CGFloat($0.x1 - $0.x0), height: CGFloat($0.y1 - $0.y0))
            }
            let c = f.caja.union(dibujo ?? f.caja).insetBy(dx: -FondoLienzo.margenEncuadre + 40,
                                                         dy: -FondoLienzo.margenEncuadre + 40)
            return CajaLienzo(x0: Float(c.minX), y0: Float(c.minY), x1: Float(c.maxX), y1: Float(c.maxY))
        }
        guard let caja = conFondo ?? editor.caja() else {
            origen = CGPoint(x: 0, y: -VistaEditorLienzoIPad.margenArriba)
            zoom = 1
            setNeedsDisplay()
            return
        }
        let margen: CGFloat = 40
        let arriba = VistaEditorLienzoIPad.margenArriba
        let ancho = CGFloat(caja.x1 - caja.x0), alto = CGFloat(caja.y1 - caja.y0)
        // El riel de la derecha no tapa el dibujo: el hueco es lo de su
        // izquierda (en el iPhone, con menos margen al otro lado).
        let izquierda: CGFloat = bounds.width < 500 ? 16 : margen
        let derecha = VistaEditorLienzoIPad.margenDelRiel
        let z = min((bounds.width - izquierda - derecha) / max(ancho, 1),
                    (bounds.height - margen * 2 - arriba) / max(alto, 1), 1)
        zoom = max(VistaEditorLienzoIPad.zoomMinimo, z)
        origen = CGPoint(x: CGFloat(caja.x0) - ((bounds.width - izquierda - derecha) / zoom - ancho) / 2 - izquierda / zoom,
                         y: CGFloat(caja.y0) - ((bounds.height - arriba) / zoom - alto) / 2 - arriba / zoom)
        setNeedsDisplay()
    }

    /// Lo que tapan arriba la barra del visor y la de herramientas.
    static let margenArriba: CGFloat = 110
    /// Lo que tapa a la derecha el riel, con su aire.
    static let margenDelRiel: CGFloat = 64

    // MARK: Cuaderno (Windows 7e14a5c6, el Mac 321c3009)

    /// La hoja que se mira, a la pastilla «Hoja n de m».
    private func mirarHoja() {
        guard mesaDelCuaderno != nil, bounds.height > 0 else { return }
        let h = editor.hojaALaVista(arriba: Float(origen.y), abajo: Float(origen.y + bounds.height / zoom))
        if h != modelo.hojaDelCuaderno { modelo.hojaDelCuaderno = h }
    }

    /// **A la hoja `i`**: `ancho` (de ancho), `entera` o `aqui` (sin cambiar
    /// el aumento). Lo de arriba que tapan las barras no cuenta.
    func irAHoja(_ i: Int, como: String = "aqui") {
        let arriba = Self.margenArriba
        guard i >= 0, let c = editor.camaraDeHoja(indice: UInt32(i), como: como, anchoVista: Float(bounds.width),
                                                   altoVista: Float(max(1, bounds.height - arriba)),
                                                   actual: CamaraDelCuaderno(x: Float(origen.x), y: Float(origen.y + arriba / zoom),
                                                                             zoom: Float(zoom)))
        else { return }
        zoom = min(Self.zoomMaximo, max(Self.zoomMinimo, CGFloat(c.zoom)))
        origen = CGPoint(x: CGFloat(c.x), y: CGFloat(c.y) - arriba / zoom)
        setNeedsDisplay()
    }

    /// Tras anadir, quitar o mover hojas: la mesa y la pastilla al dia.
    func cuadernoCambio() {
        ponerPapelDeVista()
        if modelo.fondo == nil, let m = editor.modoCuaderno() {
            mesaDelCuaderno = m.mesa
        } else {
            mesaDelCuaderno = nil
            if modelo.hojaDelCuaderno != nil { modelo.hojaDelCuaderno = nil }
        }
        mirarHoja()
        setNeedsDisplay()
    }

    // MARK: Viajar a un marcador

    /// El viaje de la camara en curso: lo lleva Rust (`MarcasDelLienzo`,
    /// el `marcas::Vuelo` de Windows); aqui solo el reloj de pantalla.
    private var relojDelViaje: CADisplayLink?

    /// La camara de ahora, como la entienden las marcas.
    var camaraDeMarcas: CamaraDelLienzo {
        CamaraDelLienzo(x: Float(origen.x), y: Float(origen.y), zoom: Float(zoom))
    }

    /// **Lleva la vista al marcador `id`**: a su vista si la guarda
    /// (encuadre y aumento) y, si no, a dejarlo arriba y centrado por debajo
    /// de las barras con el aumento de ahora.
    func ir(aMarca id: Int64) {
        guard let m = modelo.marcasDelLienzo,
              m.irA(id: id, camara: camaraDeMarcas, anchoPx: Float(bounds.width), altoPx: Float(bounds.height),
                    bajoLaBarra: Float(VistaEditorLienzoIPad.margenArriba)) else { return }
        guard relojDelViaje == nil else { return }
        let enlace = CADisplayLink(target: self, selector: #selector(pasoDelViaje(_:)))
        enlace.add(to: .main, forMode: .common)
        relojDelViaje = enlace
    }

    /// El radio del redondel de un marcador en pantalla (los 36 dp del movil).
    static let radioMarca: CGFloat = 18

    /// Un toque en `p` (vista) para los marcadores: plantar el que se esta
    /// poniendo o, con otra herramienta que la flecha, ir al que se toca.
    /// `true` si era suyo.
    private func tocarMarca(en p: CGPoint) -> Bool {
        if let emoji = modelo.poniendoMarca {
            let m = alMundo(p)
            modelo.plantarMarca(x: Double(m.x), y: Double(m.y), emoji: emoji)
            return true
        }
        guard !modelo.sePinta || modelo.herramienta != "seleccion" else { return false }
        if let id = modelo.marcasDelLienzo?.marcaEn(camara: camaraDeMarcas, px: Float(p.x), py: Float(p.y),
                                                    radio: Float(VistaEditorLienzoIPad.radioMarca)) {
            ir(aMarca: id)
            return true
        }
        return false
    }

    /// **Los marcadores** sobre el dibujo: un redondel oscuro con su
    /// emoticono, del mismo tamano en pantalla a cualquier aumento.
    private func pintarMarcas(_ ctx: CGContext) {
        guard !modelo.marcas.isEmpty else { return }
        let r = VistaEditorLienzoIPad.radioMarca
        let letra: [NSAttributedString.Key: Any] = [.font: UIFont.systemFont(ofSize: r)]
        for m in modelo.marcas {
            let c = CGPoint(x: (CGFloat(m.x) - origen.x) * zoom, y: (CGFloat(m.y) - origen.y) * zoom)
            guard bounds.insetBy(dx: -r, dy: -r).contains(c) else { continue }
            let caja = CGRect(x: c.x - r, y: c.y - r, width: r * 2, height: r * 2)
            ctx.setFillColor(CGColor(srgbRed: 0x14 / 255, green: 0x18 / 255, blue: 0x2B / 255, alpha: 0.92))
            ctx.fillEllipse(in: caja)
            let e = m.emoji as NSString
            let t = e.size(withAttributes: letra)
            e.draw(at: CGPoint(x: c.x - t.width / 2, y: c.y - t.height / 2), withAttributes: letra)
            guard !m.nombre.isEmpty else { continue }
            // Su nombre, al lado.
            let corte = NSMutableParagraphStyle()
            corte.lineBreakMode = .byTruncatingTail
            let a: [NSAttributedString.Key: Any] = [.font: UIFont.systemFont(ofSize: 12, weight: .semibold),
                                                    .foregroundColor: UIColor.white, .paragraphStyle: corte]
            let n = m.nombre as NSString
            let tn = n.size(withAttributes: a), ancho = min(tn.width + 1, 150)
            let fondo = CGRect(x: caja.maxX + 4, y: c.y - 11, width: ancho + 16, height: 22)
            ctx.addPath(CGPath(roundedRect: fondo, cornerWidth: 11, cornerHeight: 11, transform: nil))
            ctx.fillPath()
            n.draw(in: CGRect(x: fondo.minX + 8, y: c.y - tn.height / 2, width: ancho, height: tn.height + 1), withAttributes: a)
        }
    }

    @objc private func pasoDelViaje(_ enlace: CADisplayLink) {
        let dt = Float(max(0, enlace.targetTimestamp - enlace.timestamp))
        guard let m = modelo.marcasDelLienzo, let c = m.avanzar(camara: camaraDeMarcas, dt: dt) else {
            enlace.invalidate()
            relojDelViaje = nil
            return
        }
        origen = CGPoint(x: CGFloat(c.x), y: CGFloat(c.y))
        zoom = CGFloat(c.zoom)
        moverDibujo()
    }

    // MARK: Los vinculos entre zonas

    /// Las zonas y adonde se llego, encima del dibujo.
    private func pintarVinculos(_ ctx: CGContext) {
        let h = modelo.editando ? modelo.herramienta : nil
        ctx.saveGState()
        ctx.scaleBy(x: zoom, y: zoom)
        ctx.translateBy(x: -origen.x, y: -origen.y)
        modelo.vinculos.pintar(h.map { ModeloVinculos.seVen(con: $0) } == true ? editor.vinculos() : [], hoja: 0, herramienta: h, en: ctx, u: 1 / zoom)
        ctx.restoreGState()
    }

    private var viajeAZona: Task<Void, Never>?

    /// **Lleva la vista a una zona**, con ella en el medio: sin acercar mas
    /// de la cuenta ni dejarla como una mota.
    func ir(aZona caja: CGRect) {
        guard bounds.width > 1, bounds.height > 1, caja.width > 0, caja.height > 0 else { return }
        let (z0, o0) = (zoom, origen)
        let z1 = CuentasDeVinculo.zoom(caja: caja, vista: bounds.size, ahora: zoom,
                                       entre: VistaEditorLienzoIPad.zoomMinimo ... VistaEditorLienzoIPad.zoomMaximo)
        let o1 = CGPoint(x: caja.midX - bounds.width / z1 / 2, y: caja.midY - bounds.height / z1 / 2)
        modelo.marcasDelLienzo?.parar()
        viajeAZona?.cancel()
        viajeAZona = Task { @MainActor [weak self] in
            let empezo = CACurrentMediaTime()
            while let self, !Task.isCancelled, self.toque == nil {
                let t = CGFloat(min((CACurrentMediaTime() - empezo) / 0.35, 1))
                let s = t * t * (3 - 2 * t)
                // El aumento, por igual de cerca que de lejos; el sitio, el
                // centro de lo que se ve.
                let z = z0 * pow(z1 / z0, s)
                let c = CGPoint(x: (o0.x + self.bounds.width / z0 / 2) * (1 - s) + caja.midX * s,
                                y: (o0.y + self.bounds.height / z0 / 2) * (1 - s) + caja.midY * s)
                self.zoom = t >= 1 ? z1 : z
                self.origen = t >= 1 ? o1 : CGPoint(x: c.x - self.bounds.width / z / 2, y: c.y - self.bounds.height / z / 2)
                self.moverDibujo()
                if t >= 1 { break }
                try? await Task.sleep(for: .milliseconds(8))
            }
            self?.setNeedsDisplay()
        }
    }

    // MARK: Pintar

    /// Pintar de verdad: la hoja vuelve a su sitio y se rehace.
    override public func setNeedsDisplay() {
        porPintar = true
        alAsentar?.cancel()
        alAsentar = nil
        hoja.transform = .identity
        hoja.setNeedsDisplay()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        lejana.isHidden = true
        CATransaction.commit()
    }

    private func moverPegatinas() {
        guard let c = capaPegatinas, !c.pegatinas.isEmpty else { return }
        c.setNeedsDisplay()
    }

    /// **La camara se movio y el dibujo no**: lo pintado se lleva a su nuevo
    /// sitio y, al parar un momento, se pinta nitido.
    private func moverDibujo() {
        guard let p = pintadoEn, !porPintar, toque == nil, rayaDeCalibrar == nil, reloj60 == nil, bounds.width > 0,
              clave?.version == editor.version() else { return setNeedsDisplay() }
        let k = zoom / p.zoom
        let visible = CGRect(x: origen.x, y: origen.y, width: bounds.width / zoom, height: bounds.height / zoom)
        let deLaHoja = CGRect(x: p.origen.x, y: p.origen.y, width: bounds.width / p.zoom, height: bounds.height / p.zoom)
        let suya = copia.map { CuentasDelMovimiento.enVista($0.mundo, o: origen, z: zoom) }
        if CuentasDelMovimiento.tocaPintar(k: k, hoja: CuentasDelMovimiento.enVista(deLaHoja, o: origen, z: zoom),
                                           lejana: suya, vista: bounds) {
            return setNeedsDisplay()
        }
        hoja.transform = CuentasDelMovimiento.colocar(o0: p.origen, z0: p.zoom, o: origen, z: zoom, t: bounds.size)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        lejana.isHidden = suya == nil
        if let suya { lejana.frame = suya }
        CATransaction.commit()
        // La copia de los bordes, si no hay o se queda corta.
        let holgura = visible.insetBy(dx: -visible.width * 0.2, dy: -visible.height * 0.2)
        if copia.map({ !$0.mundo.contains(holgura) || zoom / $0.zoom > 1.8 }) ?? true { pedirCopia(visible) }
        alAsentar?.cancel()
        let w = DispatchWorkItem { [weak self] in
            MainActor.assumeIsolated { self?.setNeedsDisplay() }
        }
        alAsentar = w
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.12, execute: w)
    }

    /// Pinta aparte lo de alrededor. Con una pagina o una foto de fondo, no
    /// (basta con pintar mas a menudo).
    private func pedirCopia(_ visible: CGRect) {
        guard !pintandoCopia, modelo.fondo == nil else { return }
        pintandoCopia = true
        let m = CopiaAncha.margen, z = zoom
        let mundo = visible.insetBy(dx: -visible.width * m, dy: -visible.height * m)
        let version = editor.version()
        // Como mucho, nueve millones de pixeles (en un iPad grande serian mas).
        let puntos = mundo.width * z * mundo.height * z
        let escala = min(traitCollection.displayScale, 1.5, sqrt(9_000_000 / max(puntos, 1)))
        let deNoche = modelo.papelDeVista, papel = papelDeAhora, editor = self.editor
        Task { [weak self] in
            // Lo que hay, leido fuera del hilo principal.
            let leido = await Task.detached(priority: .userInitiated) { () -> LienzoLeido? in
                let plano = editor.planoDeVista(x: Float(mundo.minX), y: Float(mundo.minY), zoom: Float(z),
                                                anchoPx: Float(mundo.width * z), altoPx: Float(mundo.height * z))
                guard var l = try? leerLienzo(plano) else { return nil }
                if let deNoche { l.fondo = deNoche }
                guard deNoche != nil || Self.esOscuro(l.fondo) else { return l }
                var cache: [ColorLienzo: ColorLienzo] = [:]
                return l.sobrePapel(l.fondo, cache: &cache)
            }.value
            guard let self else { return }
            // Las fotos, las que ya estan.
            var fotos: [UInt64: CGImage] = [:]
            let dame = self.modelo.imagenes(escala: z * escala)
            for case let .imagen(id, _, _, _, _, _) in leido?.figuras ?? [] where fotos[id] == nil { fotos[id] = dame(id) }
            let listas = fotos
            let hecha = await Task.detached(priority: .userInitiated) {
                leido.flatMap { CopiaAncha.pintar($0, mundo: mundo, zoom: z, escala: escala, version: version,
                                                  papel: papel, fotos: listas) }
            }.value
            self.pintandoCopia = false
            guard let hecha, hecha.version == self.editor.version() else { return }
            self.copia = hecha
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            self.lejana.contents = hecha.imagen
            if self.alAsentar != nil {
                self.lejana.frame = CuentasDelMovimiento.enVista(hecha.mundo, o: self.origen, z: self.zoom)
                self.lejana.isHidden = false
            }
            CATransaction.commit()
        }
    }

    nonisolated private static func esOscuro(_ p: ColorLienzo) -> Bool { 0.299 * p.r + 0.587 * p.g + 0.114 * p.b < 0.5 }

    /// El color de detras: la mesa del cuaderno, el papel de noche o el suyo.
    private var papelDeAhora: CGColor {
        let mesa = mesaDelCuaderno.map {
            CGColor(srgbRed: CGFloat(($0 >> 16) & 0xFF) / 255, green: CGFloat(($0 >> 8) & 0xFF) / 255,
                    blue: CGFloat($0 & 0xFF) / 255, alpha: 1)
        }
        return mesa ?? modelo.papelDeVista?.cg ?? leido?.fondo.cg ?? CGColor(gray: 1, alpha: 1)
    }

    /// Todo lo de la vista en `ctx` (con la Y hacia abajo).
    func pintarTodo(en ctx: CGContext, _ rect: CGRect) {
        let version = editor.version()
        porPintar = false
        pintadoEn = (origen, zoom)
        if let c = copia, c.version != version { copia = nil }
        let w = bounds.width, h = bounds.height
        if let c = clave, c.version == version, c.x == origen.x, c.y == origen.y,
           c.zoom == zoom, c.w == w, c.h == h {
            // Nada cambio: lo de antes.
        } else {
            let plano = editor.planoDeVista(x: Float(origen.x), y: Float(origen.y), zoom: Float(zoom),
                                            anchoPx: Float(w), altoPx: Float(h))
            leido = try? leerLienzo(plano)
            clave = (version, origen.x, origen.y, zoom, w, h)
        }
        versionVista = version
        // Con su ☀/☾ tocado, el papel elegido en vez del suyo.
        let deNoche = modelo.papelDeVista
        // En un cuaderno, la mesa gris alrededor de las hojas (cada hoja
        // pinta su papel).
        let papel = papelDeAhora
        layer.backgroundColor = papel
        ctx.setFillColor(papel)
        ctx.fill(rect)
        guard var leido else { return }
        if let deNoche { leido.fondo = deNoche }
        // Papel oscuro: la tinta adaptada para que se lea (el negro de la
        // letra pasa a claro), como `contraste::adaptar` de Windows.
        let p = leido.fondo
        if deNoche != nil || Self.esOscuro(p) {
            if p != papelDeLaCache {
                coloresOscuros = [:]
                papelDeLaCache = p
            }
            leido = leido.sobrePapel(p, cache: &coloresOscuros)
        }
        ctx.saveGState()
        ctx.scaleBy(x: zoom, y: zoom)
        ctx.translateBy(x: -origen.x, y: -origen.y)
        let visible = CGRect(x: origen.x, y: origen.y, width: w / zoom, height: h / zoom)
        // El fondo fijo (la pagina, la foto), debajo de todo.
        if let fondo = modelo.fondo, fondo.caja.intersects(visible) { fondo.pintar(en: ctx) }
        let escala = zoom * traitCollection.displayScale
        var pintor = PintorLienzo(lienzo: leido, imagen: modelo.imagenes(escala: escala))
        pintor.aMedida = true
        pintor.pintar(en: ctx, limites: visible)
        if let raya = rayaDeCalibrar {
            // La raya de calibrar: a trazos, del grosor de un punto de pantalla.
            ctx.setStrokeColor(CGColor(red: 0.20, green: 0.45, blue: 0.90, alpha: 0.95))
            ctx.setLineWidth(1.5 / zoom)
            ctx.setLineDash(phase: 0, lengths: [6 / zoom, 4 / zoom])
            ctx.move(to: raya.desde)
            ctx.addLine(to: raya.hasta)
            ctx.strokePath()
        }
        ctx.restoreGState()
        pintarEnlaces(ctx, visible: visible)
        pintarVinculos(ctx)
        pintarMarcas(ctx)
        pintarMarcado(ctx)
        pintarPrediccion(ctx)
        pintarFlotando(ctx)
        if soltandoImagen {
            ctx.setStrokeColor(tintColor.cgColor)
            ctx.setLineWidth(3)
            ctx.stroke(bounds.insetBy(dx: 1.5, dy: 1.5))
        }
    }

    /// El grosor aproximado de la tinta del lapiz, en el mundo (solo para
    /// la prediccion y el puntito: lo de verdad lo pinta el motor).
    private var grosorDeTinta: CGFloat {
        switch modelo.estilo.grosor {
        case .fino: return 2
        case .medio: return 3.5
        case .grueso: return 6
        }
    }

    private var colorDeTinta: CGColor {
        let c = modelo.estilo.trazo
        return CGColor(srgbRed: CGFloat(c.r), green: CGFloat(c.g), blue: CGFloat(c.b), alpha: CGFloat(c.a))
    }

    /// **Los iconos de enlace** de las zonas vinculadas: un redondel azul con
    /// el eslabon en la esquina de arriba a la derecha de su marca, del mismo
    /// tamano en pantalla a cualquier aumento (`pintarIconoDeEnlace` del
    /// movil).
    private func pintarEnlaces(_ ctx: CGContext, visible: CGRect) {
        let enlaces = editor.enlacesEnLaVista(x0: Float(visible.minX), y0: Float(visible.minY),
                                              x1: Float(visible.maxX), y1: Float(visible.maxY))
        guard !enlaces.isEmpty else { return }
        let r = CGFloat(radioDelIconoDeEnlace())
        let eslabon = UIImage(systemName: "link",
                              withConfiguration: UIImage.SymbolConfiguration(pointSize: r * 0.9, weight: .semibold))?
            .withTintColor(.white, renderingMode: .alwaysOriginal)
        for e in enlaces {
            let c = CGPoint(x: (CGFloat(e.x) - origen.x) * zoom, y: (CGFloat(e.y) - origen.y) * zoom)
            let caja = CGRect(x: c.x - r, y: c.y - r, width: r * 2, height: r * 2)
            ctx.setFillColor(UIColor.white.cgColor)
            ctx.fillEllipse(in: caja.insetBy(dx: -1.5, dy: -1.5))
            ctx.setFillColor(CGColor(srgbRed: 0.20, green: 0.45, blue: 0.90, alpha: 1))
            ctx.fillEllipse(in: caja)
            if let eslabon {
                let t = eslabon.size
                eslabon.draw(in: CGRect(x: c.x - t.width / 2, y: c.y - t.height / 2, width: t.width, height: t.height))
            }
        }
    }

    /// Lo que iOS predice del trazo a mano, de lo ultimo a la punta.
    private func pintarPrediccion(_ ctx: CGContext) {
        guard toque != nil, modelo.herramienta == "lapiz", let desde = ultimoEnVista, !prediccion.isEmpty else { return }
        ctx.saveGState()
        ctx.setStrokeColor(colorDeTinta)
        ctx.setLineWidth(grosorDeTinta * zoom)
        ctx.setLineCap(.round)
        ctx.setLineJoin(.round)
        ctx.move(to: desde)
        for p in prediccion { ctx.addLine(to: p) }
        ctx.strokePath()
        ctx.restoreGState()
    }

    /// El puntito (o el circulo de la goma) donde caeria el Pencil.
    private func pintarFlotando(_ ctx: CGContext) {
        guard toque == nil, let p = flotando else { return }
        ctx.saveGState()
        if modelo.herramienta == "borrador" {
            let r: CGFloat = 10
            let c = CGRect(x: p.x - r, y: p.y - r, width: r * 2, height: r * 2)
            ctx.setStrokeColor(UIColor.white.cgColor)
            ctx.setLineWidth(3)
            ctx.strokeEllipse(in: c)
            ctx.setStrokeColor(UIColor.darkGray.cgColor)
            ctx.setLineWidth(1)
            ctx.strokeEllipse(in: c)
        } else if !HerramientaLienzo.sinEstilo.contains(modelo.herramienta) {
            let r = max(2, grosorDeTinta * zoom / 2)
            let c = CGRect(x: p.x - r, y: p.y - r, width: r * 2, height: r * 2)
            ctx.setFillColor(UIColor.white.withAlphaComponent(0.8).cgColor)
            ctx.fillEllipse(in: c.insetBy(dx: -1.5, dy: -1.5))
            ctx.setFillColor(colorDeTinta)
            ctx.fillEllipse(in: c)
        }
        ctx.restoreGState()
    }

    /// **La estela del laser se apaga sola**: mientras el motor diga que se
    /// anima, se repinta a cada fotograma aunque la version no cambie.
    private var reloj60: CADisplayLink?

    private func seguirAnimando() {
        guard reloj60 == nil, editor.animando() else { return }
        let enlace = CADisplayLink(target: self, selector: #selector(fotograma(_:)))
        enlace.add(to: .main, forMode: .common)
        reloj60 = enlace
    }

    @objc private func fotograma(_ enlace: CADisplayLink) {
        clave = nil
        setNeedsDisplay()
        if !editor.animando() {
            enlace.invalidate()
            reloj60 = nil
        }
    }

    override public func removeFromSuperview() {
        reloj60?.invalidate()
        reloj60 = nil
        relojDelViaje?.invalidate()
        relojDelViaje = nil
        super.removeFromSuperview()
    }

    /// Las hojas de un cuaderno, del papel con que se ensena (de noche,
    /// oscuras): la tinta se adapta a ese, y sobre una blanca no se leia.
    private func ponerPapelDeVista() {
        editor.ponerPapelDeVista(papel: modelo.papelDeVista.map { [Float($0.r), Float($0.g), Float($0.b)] })
    }

    /// Cambio de dia a noche (o al reves): el papel se pinta otra vez.
    func cambioDeNoche() {
        cuadernoCambio()
        clave = nil
        copia = nil
        backgroundColor = modelo.papelDeVista.map { UIColor(cgColor: $0.cg) } ?? .white
        setNeedsDisplay()
    }

    /// Tras algo que pudo cambiar el dibujo: repinta si cambio la version y
    /// avisa al modelo (guardar, la barra).
    func trasCambio(version: UInt64? = nil) {
        // Las pegatinas que llegan de otro aparato (como mucho cada 3 s).
        capaPegatinas?.recargar(sinPrisa: true)
        let v = version ?? editor.version()
        if v != versionVista {
            setNeedsDisplay()
        }
        if volverALaFlecha, !editor.escribiendo() || modelo.herramienta != "texto" {
            // El texto del doble toque se termino: a la flecha otra vez.
            volverALaFlecha = false
            if modelo.herramienta == "texto" { modelo.elegir("seleccion") }
        }
        // Lo elegido o el texto pudieron cambiar: la barra lo ensena.
        modelo.refrescarBarra()
        modelo.revisarCambios()
        ajustarTeclado()
    }

    /// El teclado sale mientras se escribe un texto y se va al terminar.
    private func ajustarTeclado() {
        let escribe = editor.escribiendo()
        if !escribe, !marcado.isEmpty {
            marcado = ""
            setNeedsDisplay()
        }
        if escribe, !isFirstResponder {
            becomeFirstResponder()
        } else if !escribe, isFirstResponder {
            resignFirstResponder()
        }
    }

    /// La espera del gesto de pararse vencio con el Pencil aun apoyado.
    private func alPararse() {
        if editor.formaRapida() { setNeedsDisplay() }
    }

    /// Tras soltar con una herramienta de medir: el cajetin que pida; con
    /// la zona, su foto.
    private func atenderPeticion() {
        guard ["escalar", "cota", "zona", "vinculo"].contains(modelo.herramienta),
              let peticion = editor.tomarPeticion() else { return }
        let editor = self.editor
        switch peticion {
        case let .zona(x0, y0, x1, y1):
            sacarZona(CGRect(x: CGFloat(x0), y: CGFloat(y0), width: CGFloat(x1 - x0), height: CGFloat(y1 - y0)))
        case .vinculo:
            modelo.vinculos.marcar(peticion, en: editor, hoja: 0)
        case let .calibrar(largoPx):
            CajetinesLienzo.calibrar(unidades: editor.unidadesDeMedida(), desde: self) { [weak self] valor, unidad in
                if editor.calibrar(largoPx: largoPx, valor: valor, unidad: unidad) { self?.trasCambio() }
            }
        case let .dictarCota(id, largo, grados, unidad):
            CajetinesLienzo.dictarCota(largo: largo, grados: grados, unidad: unidad, desde: self) { [weak self] l, g in
                if editor.dictarCota(id: id, largo: l, grados: g) { self?.trasCambio() }
            }
        }
    }

    /// **La foto de una zona** (F8): lo que hay dentro de `caja`, a la
    /// escala de la foto de Windows, recortada en redondo y con su filo;
    /// entra encima, corrida y elegida.
    private func sacarZona(_ caja: CGRect) {
        let k = min(4, max(1, 1600 / max(caja.width, caja.height, 1)))
        let plano = editor.planoDeVista(x: Float(caja.minX), y: Float(caja.minY), zoom: Float(k),
                                        anchoPx: Float(caja.width * k), altoPx: Float(caja.height * k))
        guard let img = PintorDeHojas.imagen(plano, caja: caja, escala: k, transparente: false,
                                             tapados: modelo.tapados, version: editor.version(),
                                             fotos: { [weak self] in self?.modelo.foto($0) }) else {
            UINotificationFeedbackGenerator().notificationOccurred(.error)
            return
        }
        if modelo.zonaAlChat {
            // Al chat va tal cual: solo la copia se redondea.
            if let png = PintorDeHojas.png(img) {
                modelo.mandarZonaAlChat(png, caja: caja)
            } else {
                UINotificationFeedbackGenerator().notificationOccurred(.error)
            }
            return
        }
        guard let redonda = PintorDeHojas.enRedondo(img, papelDeNoche: modelo.verOscuro),
              let png = PintorDeHojas.png(redonda) else {
            UINotificationFeedbackGenerator().notificationOccurred(.error)
            return
        }
        guard let foto = try? editor.ponerCopiaDeZona(png: png, x0: Float(caja.minX), y0: Float(caja.minY),
                                                      x1: Float(caja.maxX), y1: Float(caja.maxY), zoom: Float(zoom))
        else {
            UINotificationFeedbackGenerator().notificationOccurred(.error)
            return
        }
        let url = URL(fileURLWithPath: foto.ruta)
        modelo.anadirFoto(foto.idObjeto, url)
        trasCambio()
        Task { [weak self] in
            if await Miniaturas.compartidas.cargar(url, lado: 2048) != nil { self?.repintarFotos() }
        }
    }

    // MARK: Pencil y dedos

    private func alMundo(_ p: CGPoint) -> CGPoint {
        CGPoint(x: origen.x + p.x / zoom, y: origen.y + p.y / zoom)
    }

    /// El centro de lo que se ve, en el mundo del lienzo (el cuaderno).
    func centroEnMundo() -> CGPoint { alMundo(CGPoint(x: bounds.midX, y: bounds.midY)) }

    /// Donde esta el toque en la vista: el Pencil con su precision fina.
    private func enVista(_ t: UITouch) -> CGPoint {
        t.type == .pencil ? t.preciseLocation(in: self) : t.location(in: self)
    }

    private func modificadores(_ evento: UIEvent?) -> UInt32 {
        var m: UInt32 = 0
        guard let f = evento?.modifierFlags else { return 0 }
        if f.contains(.shift) { m |= 1 }
        if f.contains(.alternate) { m |= 2 }
        return m
    }

    /// La presion del Pencil (0...1; 1 de `force` es un toque normal, que
    /// queda en la mitad). El grafito tumbado pinta mas claro. El dedo y el
    /// raton: ninguna (el motor hace la suya).
    private func presion(_ t: UITouch) -> Float? {
        guard t.type == .pencil else { return nil }
        var p = t.force / 2
        if modelo.herramienta == "grafito" {
            p *= 0.55 + 0.45 * sin(t.altitudeAngle)
        }
        return Float(min(1, max(0.02, p)))
    }

    /// El filtro del suavizado «Natural» (Ajustes → Lienzo) del trazo en
    /// curso, si lo hay.
    private var filtro: FiltroUnEuro?

    /// Donde va el toque, en la vista: con el suavizado «Natural» y trazando
    /// a mano, pasado por el filtro de 1 euro (`dibujo::mano::al_motor`).
    private func suavizado(_ fase: FasePuntero, _ t: UITouch) -> CGPoint {
        let p = enVista(t)
        guard let mandos = modelo.suavizado, HerramientaLienzo.aMano.contains(modelo.herramienta) else {
            filtro = nil
            return p
        }
        switch fase {
        case .pulsar:
            filtro = FiltroUnEuro(mandos)
        case .mover:
            if filtro == nil { return p }
        default:
            return p
        }
        guard var f = filtro else { return p }
        let (x, y) = f.filtrar(Float(p.x), Float(p.y), ms: t.timestamp * 1000)
        filtro = f
        return CGPoint(x: CGFloat(x), y: CGFloat(y))
    }

    private func mandar(_ fase: FasePuntero, _ t: UITouch, _ evento: UIEvent?) -> UInt64 {
        let p = alMundo(suavizado(fase, t))
        return editor.puntero(fase: fase, x: Float(p.x), y: Float(p.y), presion: presion(t),
                              modificadores: modificadores(evento), zoom: Float(zoom))
    }

    private func empezar(_ t: UITouch, _ evento: UIEvent?, pencil: Bool) {
        // **Un marcador**: plantar el que se esta poniendo, o ir al que se
        // toca (con cualquier herramienta menos la flecha).
        if !editor.escribiendo(), tocarMarca(en: enVista(t)) { return }
        // **El icono de una zona vinculada** lleva a su sublienzo, con la
        // herramienta que sea (sin esto pintaria un punto encima).
        if !editor.escribiendo() {
            let m = alMundo(enVista(t))
            if let enlace = editor.enlaceEn(x: Float(m.x), y: Float(m.y), zoom: Float(zoom)) {
                modelo.seguirEnlace(enlace)
                return
            }
        }
        toque = t
        toqueEsPencil = pencil
        prediccion = []
        flotando = nil
        if modelo.desplegado != nil { modelo.desplegado = nil }
        if volverALaFlecha, editor.escribiendo() {
            // Un toque fuera del texto del doble toque lo termina y sigue con
            // la flecha (con el texto en la mano naceria otro texto).
            volverALaFlecha = false
            _ = editor.terminarTexto()
            modelo.elegir("seleccion")
        }
        // Un toque fuera del texto lo termina (lo hace el motor al pulsar).
        let v = mandar(.pulsar, t, evento)
        trasCambio(version: v)
        let p = enVista(t)
        ultimoEnVista = p
        // El gesto de pararse, solo trazando a mano (una pregunta por trazo).
        if HerramientaLienzo.aMano.contains(modelo.herramienta) {
            reloj.pulsar(en: p, esperaMs: editor.esperaFormaMs())
        } else {
            reloj.soltar()
        }
        if modelo.herramienta == "escalar" {
            let m = alMundo(p)
            rayaDeCalibrar = (m, m)
        }
        seguirAnimando()
    }

    /// Se deja lo que iba a medias (un segundo dedo, el sistema se llevo el
    /// toque, llego el Pencil mientras pintaba el dedo).
    private func cancelarTrazo() {
        guard toque != nil else { return }
        toque = nil
        prediccion = []
        reloj.soltar()
        rayaDeCalibrar = nil
        let v = editor.puntero(fase: .cancelar, x: 0, y: 0, presion: nil, modificadores: 0, zoom: Float(zoom))
        trasCambio(version: v)
        setNeedsDisplay()
    }

    /// Un toque mirando (sin arrastrar): un marcador o el icono de una zona
    /// vinculada; en otro sitio, suelta lo que quedara elegido.
    private func tocarMirando(en p: CGPoint) {
        if tocarMarca(en: p) { return }
        let m = alMundo(p)
        if let enlace = editor.enlaceEn(x: Float(m.x), y: Float(m.y), zoom: Float(zoom)) {
            modelo.seguirEnlace(enlace)
        } else if let z = editor.vinculoEn(x: Float(m.x), y: Float(m.y)), modelo.vinculos.seguir(z) {
            return
        } else if editor.cuantosElegidos() > 0 {
            modelo.soltarLoElegido()
        }
    }

    override public func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard modelo.sePinta else {
            // Si acaba siendo arrastrar o pellizcar, el gesto lo cancela.
            toqueDeMirar = event?.allTouches?.count == 1 ? touches.first : nil
            return
        }
        for t in touches {
            switch t.type {
            case .pencil:
                if !pencilVisto {
                    pencilVisto = true
                    ajustarArrastre()
                }
                // El Pencil manda: lo que pintara el dedo se deja, y la vista
                // deja de moverse (la palma apoyada antes que la punta).
                if toque != nil, !toqueEsPencil { cancelarTrazo() }
                pararGestosDeDedo()
                if toque == nil { empezar(t, event, pencil: true) }
            case .indirectPointer:
                // El clic del raton o del trackpad pinta como el Pencil.
                if toque == nil { empezar(t, event, pencil: true) }
            default:
                if let actual = toque, !toqueEsPencil, actual !== t {
                    // Un segundo dedo: era mover o acercar, no pintar.
                    cancelarTrazo()
                } else if toque == nil, dedoPinta,
                          (event?.allTouches?.filter { $0.type == .direct && $0.phase != .ended }.count ?? 1) <= 1 {
                    empezar(t, event, pencil: false)
                }
            }
        }
    }

    override public func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard let t = toque, touches.contains(t) else { return }
        let muestras = event?.coalescedTouches(for: t) ?? [t]
        var v = versionVista
        for m in muestras { v = mandar(.mover, m, event) }
        let p = enVista(t)
        ultimoEnVista = p
        prediccion = (event?.predictedTouches(for: t) ?? []).map { enVista($0) }
        reloj.mover(a: p)
        if let raya = rayaDeCalibrar {
            rayaDeCalibrar = (raya.desde, alMundo(p))
        }
        if v != versionVista || !prediccion.isEmpty || rayaDeCalibrar != nil { setNeedsDisplay() }
        seguirAnimando()
    }

    override public func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        if let t = toqueDeMirar, touches.contains(t) {
            toqueDeMirar = nil
            tocarMirando(en: enVista(t))
            return
        }
        guard let t = toque, touches.contains(t) else { return }
        reloj.soltar()
        let v = mandar(.soltar, t, event)
        toque = nil
        prediccion = []
        ultimoEnVista = nil
        if rayaDeCalibrar != nil {
            rayaDeCalibrar = nil
            setNeedsDisplay()
        }
        trasCambio(version: v)
        atenderPeticion()
        seguirAnimando()
    }

    override public func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        toqueDeMirar = nil
        guard let t = toque, touches.contains(t) else { return }
        cancelarTrazo()
    }

    /// Los gestos de dedo que estuvieran moviendo la vista se paran.
    private func pararGestosDeDedo() {
        for g in [arrastre, pellizco] as [UIGestureRecognizer] where g.state == .began || g.state == .changed {
            g.isEnabled = false
            g.isEnabled = true
        }
    }

    // MARK: Mover y acercar la vista

    private func desplazar(dx: CGFloat, dy: CGFloat) {
        viajeAZona?.cancel()
        modelo.quietud.movido()
        modelo.marcasDelLienzo?.parar()
        origen.x -= dx / zoom
        origen.y -= dy / zoom
        moverDibujo()
    }

    /// Acerca `factor` veces dejando quieto el punto de la vista `foco`.
    private func acercar(_ factor: CGFloat, en foco: CGPoint) {
        let nuevo = max(VistaEditorLienzoIPad.zoomMinimo, min(VistaEditorLienzoIPad.zoomMaximo, zoom * factor))
        guard nuevo != zoom, nuevo.isFinite else { return }
        if pellizco.state == .changed { modelo.quietud.acercado() }
        modelo.quietud.movido()
        modelo.marcasDelLienzo?.parar()
        let mundo = alMundo(foco)
        zoom = nuevo
        origen = CGPoint(x: mundo.x - foco.x / zoom, y: mundo.y - foco.y / zoom)
        moverDibujo()
    }

    @objc private func alPellizcar(_ g: UIPinchGestureRecognizer) {
        guard g.state == .began || g.state == .changed else { return }
        if toque != nil, !toqueEsPencil { cancelarTrazo() }
        acercar(g.scale, en: g.location(in: self))
        g.scale = 1
    }

    @objc private func alArrastrar(_ g: UIPanGestureRecognizer) {
        guard g.state == .began || g.state == .changed else { return }
        if toque != nil, !toqueEsPencil { cancelarTrazo() }
        let d = g.translation(in: self)
        desplazar(dx: d.x, dy: d.y)
        g.setTranslation(.zero, in: self)
    }

    @objc private func alTocarConDos(_ g: UITapGestureRecognizer) {
        guard g.state == .ended else { return }
        modelo.deshacer()
    }

    @objc private func alTocarConTres(_ g: UITapGestureRecognizer) {
        guard g.state == .ended else { return }
        modelo.rehacer()
    }

    /// **Doble toque con la flecha**: escribir en el texto de debajo (o en
    /// uno nuevo ahi, como Excalidraw), con la herramienta de texto, que
    /// abre el que haya bajo el punto.
    @objc private func alTocarDosVeces(_ g: UITapGestureRecognizer) {
        guard g.state == .ended, modelo.editando, modelo.herramienta == "seleccion", !editor.escribiendo() else { return }
        if toque != nil { cancelarTrazo() }
        let p = alMundo(g.location(in: self))
        modelo.elegir("texto")
        guard modelo.herramienta == "texto" else { return }
        _ = editor.puntero(fase: .pulsar, x: Float(p.x), y: Float(p.y), presion: nil, modificadores: 0,
                           zoom: Float(zoom))
        let v = editor.puntero(fase: .soltar, x: Float(p.x), y: Float(p.y), presion: nil, modificadores: 0,
                               zoom: Float(zoom))
        volverALaFlecha = editor.escribiendo()
        trasCambio(version: v)
    }

    @objc private func alFlotar(_ g: UIHoverGestureRecognizer) {
        switch g.state {
        case .began where modelo.sePinta, .changed where modelo.sePinta:
            flotando = g.location(in: self)
        default:
            flotando = nil
        }
        setNeedsDisplay()
    }

    override public func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
        // Con el Pencil apoyado, la palma no mueve la vista.
        if g === encima { return true }
        if g === dobleToque { return true }
        return !(toque != nil && toqueEsPencil)
    }

    public func gestureRecognizer(_ g: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
        // El clic del trackpad o del raton pinta; solo mirando mueve la vista.
        touch.type != .indirectPointer || (g === arrastre && !modelo.sePinta)
    }

    public func gestureRecognizer(_ g: UIGestureRecognizer,
                                  shouldRecognizeSimultaneouslyWith otro: UIGestureRecognizer) -> Bool {
        // Pellizcar y mover a la vez, con los mismos dos dedos; el doble
        // toque, con lo que sea.
        g === dobleToque || otro === dobleToque
            || (g === pellizco && otro === arrastre) || (g === arrastre && otro === pellizco)
    }

    // MARK: Doble toque y apretar el Pencil

    public func pencilInteraction(_ interaction: UIPencilInteraction,
                                  didReceiveTap tap: UIPencilInteraction.Tap) {
        guard modelo.editando else { return }
        switch UIPencilInteraction.preferredTapAction {
        case .ignore: return
        case .switchPrevious: modelo.alternarAnterior()
        default: modelo.alternarGoma()
        }
    }

    public func pencilInteraction(_ interaction: UIPencilInteraction,
                                  didReceiveSqueeze squeeze: UIPencilInteraction.Squeeze) {
        guard modelo.editando, squeeze.phase == .ended, UIPencilInteraction.preferredSqueezeAction != .ignore else { return }
        modelo.panelEscondido.toggle()
    }

    // MARK: Teclado (el texto del lienzo)

    override public var canBecomeFirstResponder: Bool { editor.escribiendo() }

    /// Al mover el lienzo se esconde el teclado: termina el texto.
    func dejarDeEscribirAqui() {
        _ = editor.terminarTexto()
        trasCambio()
        setNeedsDisplay()
    }

    public var hasText: Bool { true }

    public func insertText(_ text: String) {
        // Lo que se componia lo sustituye lo que entra.
        if !marcado.isEmpty {
            marcado = ""
            setNeedsDisplay()
        }
        guard editor.escribiendo() else { return }
        if text == "\n" {
            if editor.tecla(nombre: "entrar") { trasCambio() }
        } else if editor.teclear(texto: text) {
            trasCambio()
        }
    }

    public func deleteBackward() {
        if editor.tecla(nombre: "retroceso") { trasCambio() }
    }

    public var autocorrectionType: UITextAutocorrectionType = .no
    public var spellCheckingType: UITextSpellCheckingType = .no
    public var smartQuotesType: UITextSmartQuotesType = .no
    public var smartDashesType: UITextSmartDashesType = .no

    /// Las flechas, Inicio, Fin, Suprimir y Esc del teclado fisico.
    override public func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        var usadas = false
        if editor.escribiendo() {
            for p in presses {
                guard let k = p.key else { continue }
                let nombre: String?
                switch k.keyCode {
                case .keyboardLeftArrow: nombre = "izquierda"
                case .keyboardRightArrow: nombre = "derecha"
                case .keyboardHome: nombre = "inicio"
                case .keyboardEnd: nombre = "fin"
                case .keyboardDeleteForward: nombre = "suprimir"
                case .keyboardEscape: nombre = "escape"
                default: nombre = nil
                }
                if let nombre {
                    usadas = true
                    if editor.tecla(nombre: nombre) { trasCambio() }
                }
            }
        }
        // La letra griega de la marca recien puesta (Windows, 17-oct): con
        // el angulo en la mano, ↑ la siguiente libre y ↓ la anterior.
        if !usadas, !editor.escribiendo(), modelo.herramienta == "angulo" {
            for p in presses {
                guard let k = p.key, k.modifierFlags.intersection([.command, .alternate, .control]).isEmpty else { continue }
                switch k.keyCode {
                case .keyboardUpArrow: usadas = true; cambiarLetraDeAngulo(1)
                case .keyboardDownArrow: usadas = true; cambiarLetraDeAngulo(-1)
                default: break
                }
            }
        }
        // Cuaderno: Re Pag / Av Pag, Inicio / Fin y ⌘↑ / ⌘↓, de hoja en hoja.
        if !usadas, !editor.escribiendo(), mesaDelCuaderno != nil, let h = modelo.hojaDelCuaderno {
            let i = Int(h.indice), ultima = Int(h.total) - 1
            for p in presses {
                guard let k = p.key else { continue }
                let m = k.modifierFlags.intersection([.command, .alternate, .control, .shift])
                switch (k.keyCode, m) {
                case (.keyboardPageUp, []): usadas = true; irAHoja(max(0, i - 1))
                case (.keyboardPageDown, []): usadas = true; irAHoja(min(ultima, i + 1))
                case (.keyboardHome, []), (.keyboardUpArrow, [.command]): usadas = true; irAHoja(0)
                case (.keyboardEnd, []), (.keyboardDownArrow, [.command]): usadas = true; irAHoja(ultima)
                default: break
                }
            }
        }
        if !usadas { super.pressesBegan(presses, with: event) }
    }

    /// Cambia la letra de la ultima marca de angulo (`paso` 1 o -1).
    func cambiarLetraDeAngulo(_ paso: Int32) {
        if editor.cambiarLetraDeAngulo(paso: paso) { trasCambio() }
    }

    /// Termina el texto que se estaba escribiendo (otra herramienta, cerrar).
    func terminarTexto() {
        if editor.terminarTexto() { trasCambio() }
        ajustarTeclado()
    }

    // MARK: Pegar y soltar imagenes

    /// ⌘V: una imagen del portapapeles, en el centro de lo que se ve.
    func pegarDelPortapapeles() {
        guard !editor.escribiendo() else { return }
        let tablero = UIPasteboard.general
        if let datos = tablero.data(forPasteboardType: UTType.png.identifier) {
            pegar(.datos(datos), en: centroMundo)
        } else if let img = tablero.image, let datos = img.pngData() {
            pegar(.datos(datos), en: centroMundo)
        } else if let url = tablero.url, url.isFileURL {
            pegar(.fichero(url), en: centroMundo)
        } else {
            UINotificationFeedbackGenerator().notificationOccurred(.error)
        }
    }

    /// El boton de imagen de la barra (una foto de Fotos), en el centro.
    func meterImagen(_ datos: Data) {
        pegar(.datos(datos), en: centroMundo)
    }

    /// Una imagen de un fichero (una figura de «Mías»), en el centro.
    func meterImagen(desde url: URL) {
        pegar(.fichero(url), en: centroMundo)
    }

    /// Convierte a PNG fuera del hilo principal y lo pega centrado en
    /// `centro` (mundo); despues lee su miniatura y repinta.
    private func pegar(_ fuente: ImagenPegadaLienzo.Origen, en centro: CGPoint) {
        let editor = self.editor
        let ancho = Float(bounds.width / zoom), alto = Float(bounds.height / zoom)
        Task { [weak self] in
            let hecho = await Task.detached(priority: .userInitiated) { () -> ImagenDelLienzo? in
                guard let png = ImagenPegadaLienzo.png(de: fuente) else { return nil }
                return try? editor.pegarImagen(png: png, centroX: Float(centro.x), centroY: Float(centro.y),
                                               anchoVista: ancho, altoVista: alto)
            }.value
            guard let self else { return }
            guard let foto = hecho else {
                UINotificationFeedbackGenerator().notificationOccurred(.error)
                return
            }
            let url = URL(fileURLWithPath: foto.ruta)
            self.modelo.anadirFoto(foto.idObjeto, url)
            self.trasCambio()
            if await Miniaturas.compartidas.cargar(url, lado: 2048) != nil { self.repintarFotos() }
        }
    }

    public func dropInteraction(_ interaction: UIDropInteraction, canHandle session: UIDropSession) -> Bool {
        session.hasItemsConforming(toTypeIdentifiers: [UTType.image.identifier])
    }

    public func dropInteraction(_ interaction: UIDropInteraction,
                                sessionDidUpdate session: UIDropSession) -> UIDropProposal {
        if !soltandoImagen {
            soltandoImagen = true
            setNeedsDisplay()
        }
        return UIDropProposal(operation: .copy)
    }

    public func dropInteraction(_ interaction: UIDropInteraction, sessionDidExit session: UIDropSession) {
        soltandoImagen = false
        setNeedsDisplay()
    }

    public func dropInteraction(_ interaction: UIDropInteraction, sessionDidEnd session: UIDropSession) {
        soltandoImagen = false
        setNeedsDisplay()
    }

    public func dropInteraction(_ interaction: UIDropInteraction, performDrop session: UIDropSession) {
        soltandoImagen = false
        setNeedsDisplay()
        var centro = alMundo(session.location(in: self))
        for item in session.items {
            let proveedor = item.itemProvider
            guard proveedor.hasItemConformingToTypeIdentifier(UTType.image.identifier) else { continue }
            let aqui = centro
            _ = proveedor.loadDataRepresentation(forTypeIdentifier: UTType.image.identifier) { datos, _ in
                guard let datos else { return }
                Task { @MainActor [weak self] in self?.pegar(.datos(datos), en: aqui) }
            }
            // Varias a la vez: una un poco corrida de la otra.
            centro.x += 24 / zoom
            centro.y += 24 / zoom
        }
    }
}

extension VistaEditorLienzoIPad: SujetaMarcas {
    func clavador() -> @MainActor ([CGPoint]) -> [Punto3d] {
        let (o, z) = (origen, zoom)
        return { v in v.map { Punto3d(x: Double(o.x + $0.x / z), y: Double(o.y + $0.y / z), z: 0) } }
    }

    func enVista(_ p: Punto3d) -> CGPoint? { CGPoint(x: (CGFloat(p.x) - origen.x) * zoom, y: (CGFloat(p.y) - origen.y) * zoom) }

    func correr(_ d: CGVector) -> Bool {
        let (o0, z) = (origen, zoom)
        Task { @MainActor [weak self] in
            for i in 1 ... 18 {
                guard let self, self.toque == nil, self.zoom == z else { return }
                let t = CGFloat(i) / 18, s = t * t * (3 - 2 * t)
                self.origen = CGPoint(x: o0.x - d.dx / z * s, y: o0.y - d.dy / z * s)
                self.moverDibujo()
                try? await Task.sleep(for: .milliseconds(16))
            }
            self?.setNeedsDisplay()
        }
        return true
    }
}
