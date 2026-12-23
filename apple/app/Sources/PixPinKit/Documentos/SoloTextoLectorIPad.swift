// **Solo el texto, como un libro** (Windows 4cfbc29a, el Mac 18f45a88): un
// modo del propio lector de PDF. El texto refluido en una columna que se
// adapta a la pantalla (unas 70 letras por renglon como mucho), con letra de
// leer (la serif del sistema) y los colores dia/noche del lector. Se entra
// por la hoja que se miraba y se sale a la hoja del parrafo que se leia. Los
// parrafos los saca el nucleo (`pdfSoloTexto`) la primera vez, en un hilo, y
// se guardan mientras el lector siga abierto. Pellizcar cambia la letra.

import PixPinCore
import SwiftUI
import UIKit

/// La vista del modo: un texto de solo leer (se puede elegir y copiar).
@MainActor
final class SoloTextoLectorIPad: UIView {
    /// La columna mas ancha y el aire minimo a los lados y arriba.
    static let columna: CGFloat = 680
    static let margen: CGFloat = 20
    static let arriba: CGFloat = 28
    static let tamDeFabrica: CGFloat = 19

    /// TextKit 1: para saber que parrafo se ve arriba.
    private let texto = UITextView(usingTextLayoutManager: false)
    private(set) var parrafos: [ParrafoDelPdf] = []
    /// Donde empieza cada parrafo en el texto (para ir y volver de la hoja).
    private var inicios: [Int] = []
    private var tam = SoloTextoLectorIPad.tamDeFabrica
    private var tamAlEmpezar = SoloTextoLectorIPad.tamDeFabrica
    private var oscuro = false
    private var enNegro = NegroPuro.activo
    var cargado: Bool { !parrafos.isEmpty }

    override init(frame: CGRect) {
        super.init(frame: frame)
        texto.isEditable = false
        texto.isSelectable = true
        texto.alwaysBounceVertical = true
        texto.textContainer.lineFragmentPadding = 0
        texto.translatesAutoresizingMaskIntoConstraints = false
        addSubview(texto)
        NSLayoutConstraint.activate([
            texto.leadingAnchor.constraint(equalTo: leadingAnchor),
            texto.trailingAnchor.constraint(equalTo: trailingAnchor),
            texto.topAnchor.constraint(equalTo: topAnchor),
            texto.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
        addGestureRecognizer(UIPinchGestureRecognizer(target: self, action: #selector(pellizco(_:))))
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    /// Lo que ocupa arriba la pastilla: el texto pasa por debajo de ella.
    var pastilla: CGFloat = 0 {
        didSet { if pastilla != oldValue { setNeedsLayout() } }
    }

    func vigilar(con quietud: QuietudDelVisor) { quietud.vigilar(texto) }

    /// La columna centrada: el aire de los lados sale del ancho.
    override func layoutSubviews() {
        super.layoutSubviews()
        let lado = max(Self.margen, (bounds.width - Self.columna) / 2)
        let nuevo = UIEdgeInsets(top: Self.arriba, left: lado, bottom: Self.arriba * 2, right: lado)
        if texto.textContainerInset != nuevo { texto.textContainerInset = nuevo }
        texto.ponerHueco(arriba: pastilla + MargenDelReloj.arriba(de: self), abajo: window?.safeAreaInsets.bottom ?? 0)
    }

    func poner(_ parrafos: [ParrafoDelPdf], oscuro: Bool) {
        self.parrafos = parrafos
        self.oscuro = oscuro
        componer()
    }

    func pintar(oscuro: Bool) {
        guard oscuro != self.oscuro || (oscuro && enNegro != NegroPuro.activo) else { return }
        self.oscuro = oscuro
        enNegro = NegroPuro.activo
        let ancla = parrafoArriba()
        componer()
        ir(aParrafo: ancla)
    }

    /// La letra, con topes (como Windows: 13 a 34).
    func cambiarTam(_ nuevo: CGFloat) {
        let t = min(34, max(13, nuevo.rounded()))
        guard t != tam else { return }
        let ancla = parrafoArriba()
        tam = t
        componer()
        ir(aParrafo: ancla)
    }

    @objc private func pellizco(_ g: UIPinchGestureRecognizer) {
        switch g.state {
        case .began: tamAlEmpezar = tam
        case .changed, .ended: cambiarTam(tamAlEmpezar * g.scale)
        default: break
        }
    }

    private var colorTexto: UIColor {
        oscuro ? UIColor(red: 0.90, green: 0.90, blue: 0.88, alpha: 1) : UIColor(red: 0.13, green: 0.13, blue: 0.13, alpha: 1)
    }

    private var colorFondo: UIColor {
        oscuro && NegroPuro.activo ? .black
            : oscuro ? UIColor(red: 0.075, green: 0.075, blue: 0.082, alpha: 1) : UIColor(red: 0.98, green: 0.973, blue: 0.953, alpha: 1)
    }

    private func letra(_ t: CGFloat, negrita: Bool) -> UIFont {
        let base = UIFont.systemFont(ofSize: t, weight: negrita ? .semibold : .regular)
        if let d = base.fontDescriptor.withDesign(.serif) { return UIFont(descriptor: d, size: t) }
        return base
    }

    private func componer() {
        let todo = NSMutableAttributedString()
        inicios = []
        for p in parrafos {
            inicios.append(todo.length)
            let escala: CGFloat = switch p.nivel { case 1: 1.5; case 2: 1.3; case 3: 1.15; default: 1 }
            let estilo = NSMutableParagraphStyle()
            estilo.lineHeightMultiple = p.nivel == 0 ? 1.6 : 1.25
            estilo.paragraphSpacing = p.nivel == 0 ? tam * 0.8 : tam * 0.5
            estilo.paragraphSpacingBefore = p.nivel == 0 ? 0 : tam * 0.9
            todo.append(NSAttributedString(string: p.texto + "\n", attributes: [
                .font: letra(tam * escala, negrita: p.nivel > 0),
                .foregroundColor: colorTexto,
                .paragraphStyle: estilo,
            ]))
        }
        texto.attributedText = todo
        texto.backgroundColor = colorFondo
        backgroundColor = colorFondo
        texto.indicatorStyle = oscuro ? .white : .black
    }

    /// El parrafo que se ve arriba.
    func parrafoArriba() -> Int {
        guard !inicios.isEmpty else { return 0 }
        let lm = texto.layoutManager, tc = texto.textContainer
        let punto = CGPoint(x: 4, y: max(0, texto.contentOffset.y + texto.adjustedContentInset.top
                                            - texto.textContainerInset.top) + 8)
        let glifo = lm.glyphIndex(for: punto, in: tc)
        let caracter = lm.characterIndexForGlyph(at: glifo)
        var i = 0
        for (n, inicio) in inicios.enumerated() where inicio <= caracter { i = n }
        return i
    }

    /// La hoja (desde 0) de lo que se lee.
    func paginaArriba() -> Int {
        guard !parrafos.isEmpty else { return 0 }
        return Int(parrafos[min(parrafoArriba(), parrafos.count - 1)].pagina)
    }

    /// Al primer parrafo de la hoja `pagina` (o el siguiente que haya).
    func ir(aPagina pagina: Int) {
        let i = parrafos.firstIndex { Int($0.pagina) >= pagina } ?? max(0, parrafos.count - 1)
        ir(aParrafo: i)
    }

    func ir(aParrafo i: Int) {
        guard i >= 0, i < inicios.count else { return }
        let lm = texto.layoutManager, tc = texto.textContainer
        lm.ensureLayout(for: tc)
        let glifos = lm.glyphRange(forCharacterRange: NSRange(location: inicios[i], length: 1), actualCharacterRange: nil)
        let caja = lm.boundingRect(forGlyphRange: glifos, in: tc)
        let arriba = -texto.adjustedContentInset.top
        let y = i == 0 ? arriba : caja.minY + texto.textContainerInset.top - 16 + arriba
        let tope = max(arriba, texto.contentSize.height - texto.bounds.height + texto.adjustedContentInset.bottom)
        texto.setContentOffset(CGPoint(x: 0, y: min(max(arriba, y), tope)), animated: false)
    }
}

/// La vista del modo dentro del lector (SwiftUI).
struct VistaSoloTextoIPad: UIViewRepresentable {
    let vista: SoloTextoLectorIPad

    func makeUIView(context: Context) -> SoloTextoLectorIPad { vista }
    func updateUIView(_ v: SoloTextoLectorIPad, context: Context) {}
}
