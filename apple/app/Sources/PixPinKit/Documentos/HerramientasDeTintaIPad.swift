// **Las herramientas del lienzo, encima de un documento** (el Mac:
// `HerramientasDeTinta.swift`; Windows: `BotonCaja::EditorAvanzado`): «la
// tinta del visor es la misma del editor avanzado, con las mismas
// herramientas». Al pulsar el lapiz del riel sale la barra del lienzo
// —lapiz, grafito, resaltador, formas, flechas, texto, cotas, goma...— con su
// panel de estilo (en el iPhone, en su hoja), y mandan sobre la tinta de
// todas las hojas abiertas del visor (un `EditorLienzo` por hoja en el PDF,
// uno solo en el libro, la hoja de calculo y la pagina web). Sin lo que no
// tiene sentido sobre un documento (`Anfitrion::Lector`).

import PixPinCore
import SwiftUI
import UIKit

@MainActor
final class HerramientasDeTinta {
    /// Las tintas abiertas ahora.
    var editores: () -> [EditorLienzo] = { [] }
    /// Si el visor esta anotando (si no, la barra no manda).
    var anotando: () -> Bool = { false }
    /// Elegir una herramienta en el visor (lo hace el visor: abre la tinta,
    /// fija la columna...).
    var elegir: (String) -> Void = { _ in }
    var deshacer: () -> Void = {}
    var rehacer: () -> Void = {}
    /// Cambio lo que se ve de la tinta.
    var repintar: () -> Void = {}
    /// Cambio el dibujo desde fuera de un trazo (el estilo de lo elegido,
    /// una letra, una cota dictada): hay que guardarlo.
    var alCambiar: () -> Void = {}
    /// Lo que se desplaza en el visor (para que el teclado no tape lo que se
    /// escribe).
    var desplazador: () -> UIScrollView? = { nil }

    /// Los cambios de estilo hechos al editar, para las tintas que se abran
    /// despues: el ultimo de cada clase.
    private(set) var estilos: [(clase: String, cambio: CambioDeEstilo)] = []
    private var formas: [(clase: String, cambio: CambioDeForma)] = []
    private let nucleo: Nucleo?
    private let noSirven: Set<String>
    private var arrastrando = false
    private let teclado = TecladoDeTinta()

    /// Lo que encima de un documento no haria nada: tapar o ampliar una
    /// imagen que no esta en la tinta, recortar una zona, el laser y meter
    /// fotos.
    nonisolated static let queNoSirven: Set<String> = ["mosaico", "lupa", "laser", "zona", "zona_chat", "imagen", "piezas"]
    /// La barra, sin las figuras, las piezas, la imagen ni salir.
    nonisolated static let barra: [BotonBarraLienzo] = BotonBarraLienzo.barraDelLector.filter {
        $0 != .piezas && $0 != .herramienta("imagen")
    }

    /// `ademas`: lo que tampoco sirve en este visor.
    init(nucleo: Nucleo?, ademas: Set<String> = []) {
        self.nucleo = nucleo
        noSirven = Self.queNoSirven.union(ademas)
        teclado.tinta = self
    }

    /// La barra y el panel: un editor de mentira que no se guarda; lo que se
    /// pulsa en el va a las tintas de verdad.
    private(set) lazy var modelo: ModeloEditorLienzo? = {
        let ruta = FileManager.default.temporaryDirectory
            .appendingPathComponent("pixpin-herramientas-\(UUID().uuidString).excalidraw").path
        guard let ed = try? EditorLienzo.deFichero(ruta: ruta, crear: true) else { return nil }
        let m = ModeloEditorLienzo(editor: ed, nucleo: nucleo, titulo: "")
        m.sitioHerramientas = "lector"
        m.noSirven = noSirven
        m.editorFuera = { [weak self] in self?.elegidoEn }
        m.alElegir = { [weak self] h in
            guard let self, self.anotando() else { return }
            self.elegir(h)
        }
        m.alCambiarEstilo = { [weak self] c in self?.cambiarEstilo(c) }
        m.alCambiarForma = { [weak self] c in self?.cambiarForma(c) }
        m.alArrastrarEstilo = { [weak self] empieza in self?.arrastrarEstilo(empieza) }
        m.alDeshacer = { [weak self] in self?.deshacer() }
        m.alRehacer = { [weak self] in self?.rehacer() }
        return m
    }()

    /// La tinta con algo elegido o escribiendose, si hay una.
    private var elegidoEn: EditorLienzo? {
        editores().first { $0.cuantosElegidos() > 0 || $0.escribiendo() }
    }

    // MARK: El estilo

    /// La clase de un cambio de estilo: «grosor», «trazo»...
    nonisolated static func clase(_ c: CambioDeEstilo) -> String {
        switch c {
        case .trazo: "trazo"
        case .fondo: "fondo"
        case .relleno: "relleno"
        case .grosor, .grosorLibre: "grosor"
        case .linea: "linea"
        case .rugosidad: "rugosidad"
        case .opacidad: "opacidad"
        }
    }

    private func cambiarEstilo(_ c: CambioDeEstilo) {
        let k = Self.clase(c)
        estilos.removeAll { $0.clase == k }
        estilos.append((clase: k, cambio: c))
        var tocado = false
        for ed in editores() {
            let hecho = arrastrando ? ed.arrastrarEstilo(cambio: c) : ed.cambiarEstilo(cambio: c)
            if hecho { tocado = true }
        }
        repintar()
        if tocado { alCambiar() }
    }

    nonisolated static func clase(_ c: CambioDeForma) -> String {
        switch c {
        case .familia: "familia"
        case .tamano: "tamano"
        case .negrita: "negrita"
        case .cursiva: "cursiva"
        case .tachado: "tachado"
        case .alineacion: "alineacion"
        case .redondo: "redondo"
        case .tipoFlecha: "flecha"
        case .formaSerie: "serie"
        }
    }

    private func cambiarForma(_ c: CambioDeForma) {
        let k = Self.clase(c)
        formas.removeAll { $0.clase == k }
        formas.append((clase: k, cambio: c))
        var tocado = false
        for ed in editores() where ed.cambiarForma(cambio: c) { tocado = true }
        repintar()
        if tocado { alCambiar() }
    }

    /// Arrastrar el cuadro del color es un solo paso de deshacer.
    private func arrastrarEstilo(_ empieza: Bool) {
        arrastrando = empieza
        var tocado = false
        for ed in editores() {
            if empieza {
                ed.empezarArrastreDeEstilo()
            } else if ed.terminarArrastreDeEstilo() {
                tocado = true
            }
        }
        if tocado { alCambiar() }
    }

    // MARK: La herramienta

    /// Pone en `ed` la herramienta y el estilo de ahora (`color`: el de cada
    /// herramienta mientras no se haya tocado el panel).
    func aplicar(a ed: EditorLienzo, herramienta h: String, color: ColorTinta) {
        try? ed.herramienta(nombre: h)
        if !estilos.contains(where: { $0.clase == "trazo" }) {
            ed.tintaColor(r: color.r, g: color.g, b: color.b, a: 1)
        }
        for e in estilos { _ = ed.cambiarEstilo(cambio: e.cambio) }
        for f in formas { _ = ed.cambiarForma(cambio: f.cambio) }
    }

    /// El color con que se empieza `h`: el resaltador, amarillo; lo demas,
    /// negro (hasta que se elija otro en el panel).
    nonisolated static func color(de h: String) -> ColorTinta {
        h == "resaltador" ? ColorTinta.todos[4] : ColorTinta.todos[0]
    }

    /// Si `h` dibuja (con ella se vuelve a empezar al pulsar el lapiz).
    nonisolated static func dibuja(_ h: String) -> Bool {
        !["leer", "borrador"].contains(h) && !HerramientaLienzo.sinEstilo.contains(h)
    }

    /// La barra ensena la herramienta elegida en el visor.
    func ensenar(_ h: String) {
        guard h != "leer", let m = modelo else { return }
        aplicar(a: m.editor, herramienta: h, color: Self.color(de: h))
        m.refrescarBarra()
    }

    /// **Al dejar de anotar**: se cierra lo que se escribia y se suelta lo
    /// elegido.
    func terminar() {
        for ed in editores() {
            _ = ed.terminarTexto()
            if ed.cuantosElegidos() > 0 { try? ed.herramienta(nombre: "lapiz") }
        }
        modelo?.desplegado = nil
        modelo?.refrescarBarra()
        ajustarTeclado()
    }

    /// Las que ensenan lo elegido, los tiradores, la marquesina o el cursor
    /// del texto: con ellas se pinta tambien lo de encima.
    nonisolated static func conTiradores(_ h: String) -> Bool {
        h != "leer" && h != "borrador" && !HerramientaLienzo.aMano.contains(h)
    }

    /// Lo que se ve de `ed`: con los tiradores, a `zoom` puntos por unidad y
    /// alrededor de `caja`; si no, el dibujo tal cual.
    static func leer(_ ed: EditorLienzo, tiradores: Bool, zoom: CGFloat, caja: CGRect) -> LienzoLeido? {
        guard tiradores else { return try? leerLienzo(ed.plano()) }
        let z = min(max(zoom, 0.01), 100)
        let plano = ed.planoDeVista(x: Float(caja.minX), y: Float(caja.minY), zoom: Float(z),
                                    anchoPx: Float(caja.width * z), altoPx: Float(caja.height * z))
        return try? leerLienzo(plano)
    }

    // MARK: Los trazos

    /// Al apoyar en `ed`: el desplegable se cierra y lo elegido o escrito en
    /// las otras hojas se suelta. Devuelve si alguna cambio.
    @discardableResult
    func alApoyar(en ed: EditorLienzo, herramienta h: String) -> Bool {
        if modelo?.desplegado != nil { modelo?.desplegado = nil }
        var cambio = false
        for otro in editores() where otro !== ed && (otro.cuantosElegidos() > 0 || otro.escribiendo()) {
            try? otro.herramienta(nombre: h)
            cambio = true
        }
        return cambio
    }

    /// Al levantar: el teclado si se escribe, el cajetin que pida la
    /// herramienta y la barra al dia. Devuelve la herramienta que quedo
    /// puesta (una forma recien hecha vuelve a la flecha).
    func alLevantar(de ed: EditorLienzo, en punto: CGPoint?, vista: UIView) -> String {
        teclado.punto = punto.map { vista.convert($0, to: nil) }
        ajustarTeclado(en: vista)
        atender(ed, desde: vista)
        let h = ed.herramientaActual()
        if let m = modelo, m.herramienta != h, !h.isEmpty { try? m.editor.herramienta(nombre: h) }
        modelo?.refrescarBarra()
        return h
    }

    /// Lo que pregunta la herramienta de medir recien usada.
    private func atender(_ ed: EditorLienzo, desde vista: UIView) {
        guard let peticion = ed.tomarPeticion() else { return }
        switch peticion {
        case .zona:
            break
        case let .calibrar(largoPx):
            CajetinesLienzo.calibrar(unidades: ed.unidadesDeMedida(), desde: vista) { [weak self] valor, unidad in
                if ed.calibrar(largoPx: largoPx, valor: valor, unidad: unidad) { self?.cambiado() }
            }
        case let .dictarCota(id, largo, grados, unidad):
            CajetinesLienzo.dictarCota(largo: largo, grados: grados, unidad: unidad, desde: vista) { [weak self] l, g in
                if ed.dictarCota(id: id, largo: l, grados: g) { self?.cambiado() }
            }
        }
    }

    /// Quita lo elegido (la papelera de la barra).
    func borrarElegido() {
        var tocado = false
        for ed in editores() where ed.borrarSeleccion() { tocado = true }
        if tocado { cambiado() }
    }

    private func cambiado() {
        repintar()
        alCambiar()
        modelo?.refrescarBarra()
    }

    // MARK: Escribir un texto de la tinta

    fileprivate var escribiendo: EditorLienzo? { editores().first { $0.escribiendo() } }

    fileprivate func teclear(_ texto: String) {
        guard let ed = escribiendo else { return ajustarTeclado() }
        if texto == "\n" ? ed.tecla(nombre: "entrar") : ed.teclear(texto: texto) { cambiado() }
        ajustarTeclado()
    }

    fileprivate func tecla(_ nombre: String) {
        guard let ed = escribiendo else { return ajustarTeclado() }
        if ed.tecla(nombre: nombre) { cambiado() }
        ajustarTeclado()
    }

    /// El teclado sale mientras se escribe un texto y se va al terminar.
    func ajustarTeclado(en vista: UIView? = nil) {
        if escribiendo != nil {
            if let vista, teclado.window == nil { vista.addSubview(teclado) }
            if teclado.window != nil, !teclado.isFirstResponder { teclado.becomeFirstResponder() }
        } else if teclado.isFirstResponder {
            teclado.resignFirstResponder()
        }
    }
}

/// **El teclado de la tinta**: una vista que no se ve y se queda con las
/// teclas mientras se escribe un texto sobre el documento.
final class TecladoDeTinta: UIView, UIKeyInput {
    weak var tinta: HerramientasDeTinta?
    /// Donde se toco para escribir, en la ventana.
    var punto: CGPoint?

    init() {
        super.init(frame: CGRect(x: 0, y: 0, width: 1, height: 1))
        isUserInteractionEnabled = false
        backgroundColor = .clear
        NotificationCenter.default.addObserver(self, selector: #selector(saleElTeclado(_:)),
                                               name: UIResponder.keyboardWillShowNotification, object: nil)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) no se usa") }

    override var canBecomeFirstResponder: Bool { tinta?.escribiendo != nil }

    var hasText: Bool { true }
    func insertText(_ text: String) { tinta?.teclear(text) }
    func deleteBackward() { tinta?.tecla("retroceso") }

    var autocorrectionType: UITextAutocorrectionType = .no
    var spellCheckingType: UITextSpellCheckingType = .no
    var smartQuotesType: UITextSmartQuotesType = .no
    var smartDashesType: UITextSmartDashesType = .no

    /// Lo que se escribe no se queda debajo del teclado (ni de la barra, que
    /// en el iPhone sube con el).
    @objc private func saleElTeclado(_ n: Notification) {
        guard isFirstResponder, let p = punto, let s = tinta?.desplazador(),
              let marco = n.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect else { return }
        let sobra = p.y - (marco.minY - 150)
        guard sobra > 0 else { return }
        punto = nil
        s.setContentOffset(CGPoint(x: s.contentOffset.x, y: s.contentOffset.y + sobra), animated: true)
    }

    override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        var usadas = false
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
                tinta?.tecla(nombre)
            }
        }
        if !usadas { super.pressesBegan(presses, with: event) }
    }
}

// MARK: - Las barras, en SwiftUI

/// **La barra del lienzo sobre un documento**: arriba en el iPad (con el
/// panel de estilo a la izquierda) y abajo en el iPhone, con lo suyo del
/// visor (dibujar con el dedo, los espacios de los lados) y la papelera de
/// lo elegido.
struct BarrasDeTinta: View {
    let tinta: HerramientasDeTinta
    var arriba: CGFloat = 58
    let conDedo: Bool
    let alternarDedo: () -> Void
    /// Los espacios para anotar a cada lado (el PDF: 1 izquierda, 2 derecha).
    var espacios: UInt8?
    var alternarEspacio: ((UInt8) -> Void)?

    var body: some View {
        if let m = tinta.modelo {
            BarraConExtras(modelo: m, arriba: arriba, siempre: espacios != nil || !DedoSinLapiz.esTelefono,
                           extras: AnyView(ExtrasDeTinta(modelo: m, conDedo: conDedo, espacios: espacios,
                                                         alternarDedo: alternarDedo,
                                                         alternarEspacio: alternarEspacio,
                                                         borrar: { tinta.borrarElegido() })))
        }
    }

    /// Los extras, solo si hay alguno (sin ellos quedaba la isla vacia).
    private struct BarraConExtras: View {
        @ObservedObject var modelo: ModeloEditorLienzo
        let arriba: CGFloat
        let siempre: Bool
        let extras: AnyView

        var body: some View {
            BarrasLienzoEncima(modelo: modelo, arriba: arriba, botones: HerramientasDeTinta.barra,
                               extras: siempre || modelo.hayElegidos ? extras : nil)
        }
    }

    /// Lo que ocupa la barra abajo en el iPhone: lo demas de abajo va encima.
    static func abajo(compacto: Bool, anotando: Bool) -> CGFloat { compacto && anotando ? 116 : 12 }
}

private struct ExtrasDeTinta: View {
    @ObservedObject var modelo: ModeloEditorLienzo
    let conDedo: Bool
    let espacios: UInt8?
    let alternarDedo: () -> Void
    let alternarEspacio: ((UInt8) -> Void)?
    let borrar: () -> Void

    var body: some View {
        HStack(spacing: MedidasBarraLienzo.hueco) {
            // En el iPhone no hay que elegir: un dedo pinta y dos mueven.
            if !DedoSinLapiz.esTelefono {
                boton(conDedo ? "hand.draw.fill" : "hand.draw", "Dibujar con el dedo", conDedo, alternarDedo)
            }
            if let espacios, let alternarEspacio {
                boton("rectangle.lefthalf.inset.filled", "Espacio para anotar a la izquierda", espacios & 1 != 0) {
                    alternarEspacio(1)
                }
                boton("rectangle.righthalf.inset.filled", "Espacio para anotar a la derecha", espacios & 2 != 0) {
                    alternarEspacio(2)
                }
            }
            if modelo.hayElegidos { boton("trash", "Borrar lo elegido", false, borrar) }
        }
    }

    private func boton(_ simbolo: String, _ ayuda: String, _ puesto: Bool, _ accion: @escaping () -> Void) -> some View {
        let tema = TemaBarraLienzo.de(modelo)
        return Button(action: accion) {
            Image(systemName: simbolo)
                .font(.system(size: 16))
                .foregroundStyle(puesto ? tema.activoIcono : tema.icono)
                .frame(width: MedidasBarraLienzo.lado, height: MedidasBarraLienzo.lado)
                .background(RoundedRectangle(cornerRadius: MedidasBarraLienzo.radio)
                    .fill(puesto ? tema.activoFondo : Color.clear))
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(ayuda)
        .accessibilityLabel(ayuda)
    }
}
