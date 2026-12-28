// **Los visores, a pantalla completa mientras se mueven** (peticion del
// usuario, 22-dic): al desplazar, acercar o girar se va todo lo de encima
// (la barra, el riel, las tintas, los mandos) y solo queda el contenido; en
// cuanto se queda quieto, vuelve. La misma cuenta para todos los visores,
// en el iPhone y en el iPad.

import SwiftUI
import UIKit

/// **Si el visor se esta moviendo.** Cada movimiento (del dedo, no los
/// saltos que da el visor solo) llama a `movido()`; pasado un momento sin
/// ninguno, vuelve a estar quieto.
@MainActor
final class QuietudDelVisor: ObservableObject {
    /// Lo que tarda en volver lo de encima al quedarse quieto.
    nonisolated static let espera: TimeInterval = 0.4
    /// Lo que se deja ver al tocar la pantalla con la hoja subiendo sola.
    nonisolated static let alTocar: TimeInterval = 4

    /// Si lo de encima no se ve: se esta moviendo, o se dejo limpio.
    @Published private(set) var moviendo = false
    /// Se mueve ahora mismo.
    @Published private(set) var seMueve = false
    /// **Limpio**: al acercar se va todo y no vuelve hasta que se pide
    /// (`BotonDeLimpio`).
    @Published private(set) var limpio = false
    /// Si ya salio su boton (desde el primer acercamiento).
    @Published private(set) var conBoton = false
    private var sePuedeLimpiar = false
    /// Buscando, la barra se queda aunque se mueva (de un resultado a otro).
    var buscando = false {
        didSet { if buscando != oldValue { refrescar() } }
    }
    /// Al empezar a moverse (`true`) y al quedarse quieto (`false`).
    var alCambiar: ((Bool) -> Void)?

    private var turno = 0
    private var hasta: TimeInterval = 0
    private var solaAntes = false
    private var ojos: [NSKeyValueObservation] = []
    private var vistos: [Mirado] = []

    private struct Mirado {
        weak var vista: UIScrollView?
        /// Con las barras de vuelta, la primera fila queda debajo de ellas.
        var bajarAlParar = false
    }
    /// El gesto que mueve ahora (un plano, un modelo): con el dedo puesto y
    /// parado, aun no esta quieto.
    private weak var gesto: UIGestureRecognizer?

    /// Un gesto que mueve o acerca lo que se ve.
    func mueve(_ g: UIGestureRecognizer) {
        gesto = g.state == .began || g.state == .changed ? g : nil
        if g is UIPinchGestureRecognizer, g.state == .changed, g.numberOfTouches >= 2 { acercado() }
        movido()
    }

    /// Se ha movido ahora mismo.
    func movido() {
        poner(true)
        turno += 1
        let este = turno
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.espera) { [weak self] in
            MainActor.assumeIsolated {
                guard let self, self.turno == este else { return }
                // El dedo puesto a medio desplazar aun es moverse.
                let puesto = self.gesto.map { $0.state == .began || $0.state == .changed } ?? false
                if puesto || self.vistos.contains(where: { $0.vista.map(Self.loMueveElDedo) ?? false }) {
                    self.movido()
                } else {
                    self.poner(false)
                }
            }
        }
    }

    /// Quieto ya, sin esperar.
    func quieto() {
        turno += 1
        poner(false)
    }

    /// Un toque en la hoja: lo de encima se ve, aunque suba sola.
    func tocado() {
        hasta = CACurrentMediaTime() + Self.alTocar
        quieto()
    }

    /// Acercando con los dedos: fuera todo, si se esta viendo.
    func acercado() {
        guard sePuedeLimpiar, !limpio else { return }
        limpiar()
    }

    /// Fuera todo menos el boton.
    func limpiar() {
        conBoton = true
        limpio = true
        refrescar()
    }

    /// Otra vez con lo de encima.
    func mostrar() {
        guard limpio else { return }
        limpio = false
        refrescar()
    }

    func alternarLimpio() { if limpio { mostrar() } else { limpiar() } }

    /// Lo dice el visor: editando hacen falta los mandos.
    func permitir(_ si: Bool) {
        sePuedeLimpiar = si
        if !si { mostrar() }
    }

    private func poner(_ v: Bool) {
        if seMueve != v { seMueve = v }
        refrescar()
    }

    private func refrescar() {
        let v = (seMueve || limpio) && !buscando
        guard moviendo != v else { return }
        moviendo = v
        alCambiar?(v)
        if !v, vistos.contains(where: \.bajarAlParar) {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { [weak self] in
                MainActor.assumeIsolated { self?.bajarDeLasBarras() }
            }
        }
    }

    /// Si se estaba arriba del todo al volver las barras, la primera fila
    /// queda debajo de ellas, no detras.
    private func bajarDeLasBarras() {
        guard !moviendo else { return }
        for m in vistos where m.bajarAlParar {
            guard let s = m.vista, !Self.loMueveElDedo(s) else { continue }
            let arriba = -s.adjustedContentInset.top
            if s.contentOffset.y > arriba + 0.5, s.contentOffset.y <= 1 {
                s.setContentOffset(CGPoint(x: s.contentOffset.x, y: arriba), animated: true)
            }
        }
    }

    /// Mira lo que se desplaza en `s`. `sola`: si ahora la hoja sube sola
    /// (eso tambien es moverse; el resto de los saltos del visor, no).
    func vigilar(_ s: UIScrollView, bajarAlParar: Bool = false, sola: @escaping @MainActor () -> Bool = { false }) {
        vistos.removeAll { $0.vista == nil }
        guard !vistos.contains(where: { $0.vista === s }) else { return }
        vistos.append(Mirado(vista: s, bajarAlParar: bajarAlParar))
        let ojo = s.observe(\.contentOffset, options: [.new]) { [weak self, weak s] _, _ in
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    guard let self, let s else { return }
                    self.mirar(s, sola: sola())
                }
            }
        }
        ojos.append(ojo)
    }

    private func mirar(_ s: UIScrollView, sola: Bool) {
        if s.isZooming { acercado() }
        if Self.loMueveElDedo(s) { return movido() }
        // Al echar a andar se deja ver un momento con que se para.
        if sola, !solaAntes { hasta = CACurrentMediaTime() + Self.alTocar / 2 }
        solaAntes = sola
        if sola, CACurrentMediaTime() > hasta { movido() }
    }

    private static func loMueveElDedo(_ s: UIScrollView) -> Bool {
        s.isDragging || s.isDecelerating || s.isZooming || s.isZoomBouncing
    }
}

/// **Los dedos sobre una vista que no dice cuando se desplaza** (la nota web,
/// que se desplaza por dentro; Vista Rapida): al arrastrar se buscan sus
/// desplazadores y se vigilan; si no se ven (Vista Rapida corre en otro
/// proceso), manda el propio dedo.
@MainActor
final class DedosQueMueven: NSObject, UIGestureRecognizerDelegate {
    private weak var quietud: QuietudDelVisor?
    private weak var vista: UIView?
    /// Si lo de dentro se mueve solo (una pagina a pantalla entera), sin que lo
    /// diga ningun desplazador.
    var seMueveSolo: (() -> Bool)?

    func poner(en vista: UIView, _ quietud: QuietudDelVisor) {
        self.quietud = quietud
        self.vista = vista
        let mover = UIPanGestureRecognizer(target: self, action: #selector(seMueve(_:)))
        let pellizco = UIPinchGestureRecognizer(target: self, action: #selector(seMueve(_:)))
        for g in [mover, pellizco] as [UIGestureRecognizer] {
            g.cancelsTouchesInView = false
            g.delegate = self
            vista.addGestureRecognizer(g)
        }
    }

    @objc private func seMueve(_ g: UIGestureRecognizer) {
        guard let vista, let quietud else { return }
        if seMueveSolo?() == true { return quietud.mueve(g) }
        var hay = false
        var porMirar: [UIView] = [vista]
        while let v = porMirar.popLast() {
            if let s = v as? UIScrollView {
                hay = true
                quietud.vigilar(s)
            }
            porMirar.append(contentsOf: v.subviews)
        }
        if !hay { quietud.mueve(g) }
    }

    nonisolated func gestureRecognizer(_ g: UIGestureRecognizer,
                                       shouldRecognizeSimultaneouslyWith otro: UIGestureRecognizer) -> Bool { true }
}

/// Lo que se quita de en medio mientras el visor se mueve.
struct SeVaAlMoverse: ViewModifier {
    let moviendo: Bool

    func body(content: Content) -> some View {
        content
            .opacity(moviendo ? 0 : 1)
            .allowsHitTesting(!moviendo)
            .animation(.easeInOut(duration: moviendo ? 0.12 : 0.22), value: moviendo)
            // Con la barra se va la ✕ de abajo.
            .transformPreference(ClaveDelCierre.self) { [moviendo] c in
                if moviendo { c.oculto = true }
            }
    }
}

/// Lo mismo, mirando la quietud de quien lo mueve.
struct SeVaCon: ViewModifier {
    @ObservedObject var quietud: QuietudDelVisor
    /// Tambien la hora y la barra de casa (una vez por visor).
    var conElReloj = false

    func body(content: Content) -> some View {
        if conElReloj {
            content.modifier(SeVaAlMoverse(moviendo: quietud.moviendo)).sinReloj(quietud.moviendo)
        } else {
            content.modifier(SeVaAlMoverse(moviendo: quietud.moviendo))
        }
    }
}

extension View {
    /// Se ve solo con el visor quieto.
    func seVaAlMoverse(_ moviendo: Bool) -> some View { modifier(SeVaAlMoverse(moviendo: moviendo)) }
}

/// **Las barras de un visor de filas** (la hoja de calculo, una tabla, una
/// carpeta): su hueco arriba se cierra mientras se mueve, y las letras de
/// las columnas suben con el. Siguen vivas (lo que se escribia no se pierde).
struct BarrasDeFilas<Barras: View>: ViewModifier {
    @ObservedObject var quietud: QuietudDelVisor
    /// Lo de detras de las barras, hasta el borde de la pantalla. Se queda al
    /// moverse: sin el, las celdas pasaban por encima de sus letras.
    var fondo: UIColor = TonoDelVisor.papel
    @ViewBuilder let barras: () -> Barras

    func body(content: Content) -> some View {
        content
            .safeAreaInset(edge: .top, spacing: 0) {
                VStack(spacing: 0) { barras() }
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(height: quietud.moviendo ? 0 : nil, alignment: .bottom)
                    .clipped()
                    .seVaAlMoverse(quietud.moviendo)
                    .background(Color(uiColor: fondo), ignoresSafeAreaEdges: .top)
            }
            // Moviendose, las letras de las columnas suben hasta el borde de la
            // pantalla; al parar bajan debajo de la camara (el usuario, 24-dic).
            .ignoresSafeArea(.container, edges: quietud.moviendo ? .top : [])
            .animation(.easeInOut(duration: 0.22), value: quietud.moviendo)
            .pantallaCompleta(quietud.moviendo)
    }
}

/// Busca el desplazador que hay debajo de una vista de SwiftUI (una `List`,
/// un `ScrollView`) y lo pone a vigilar. Va de fondo del contenido.
struct VigilaElDesplazador: UIViewRepresentable {
    let quietud: QuietudDelVisor

    final class Marca: UIView {
        var quietud: QuietudDelVisor?

        override func didMoveToWindow() {
            super.didMoveToWindow()
            guard window != nil else { return }
            var v: UIView? = superview
            while let x = v, !(x is UIScrollView) { v = x.superview }
            if let s = v as? UIScrollView { quietud?.vigilar(s, bajarAlParar: true) }
        }
    }

    func makeUIView(context: Context) -> Marca {
        let m = Marca()
        m.isUserInteractionEnabled = false
        m.quietud = quietud
        return m
    }

    func updateUIView(_ v: Marca, context: Context) {}
}

extension View {
    /// **Un visor va siempre sin la hora ni la bateria** (el usuario, 23-dic:
    /// «que todo sea en pantalla completa»); asi, ademas, el margen de arriba
    /// no cambia al mover. La barra de casa se va solo mientras se mueve.
    func pantallaCompleta(_ si: Bool) -> some View {
        // Sujeto por arriba: si con el teclado no cabe algo (un riel), lo que
        // sobra sale por abajo. Centrado, la barra se metia bajo la camara.
        frame(minHeight: 0, maxHeight: .infinity, alignment: .top)
            .sinReloj(si)
    }

    /// Solo eso, sin tocar lo que ocupa (va en una barra).
    func sinReloj(_ si: Bool) -> some View {
        statusBarHidden(true).persistentSystemOverlays(si ? .hidden : .automatic)
    }
}

/// **El margen de arriba del reloj, sin bailes**: en el iPad, al irse la hora
/// el margen baja a cero, y lo que se esta leyendo daria un salto. Se queda
/// el mayor que se haya visto con ese ancho de ventana.
@MainActor
enum MargenDelReloj {
    private static var vistos: [Int: CGFloat] = [:]

    static func arriba(_ ahora: CGFloat, ancho: CGFloat) -> CGFloat {
        let k = Int(ancho.rounded())
        let v = max(vistos[k] ?? 0, ahora)
        vistos[k] = v
        return v
    }

    static func arriba(de vista: UIView) -> CGFloat {
        guard let w = vista.window else { return 0 }
        return arriba(w.safeAreaInsets.top, ancho: w.bounds.width)
    }
}

extension UIScrollView {
    /// El hueco de la barra: el contenido va de borde a borde y empieza por
    /// debajo de ella. Si se estaba arriba del todo, se sigue estando.
    func ponerHueco(arriba: CGFloat, abajo: CGFloat) {
        if contentInsetAdjustmentBehavior != .never { contentInsetAdjustmentBehavior = .never }
        guard abs(contentInset.top - arriba) > 0.5 || abs(contentInset.bottom - abajo) > 0.5 else { return }
        let alPrincipio = contentOffset.y <= 1 - contentInset.top
        contentInset.top = arriba
        contentInset.bottom = abajo
        verticalScrollIndicatorInsets.top = arriba
        verticalScrollIndicatorInsets.bottom = abajo
        if alPrincipio { contentOffset.y = -arriba }
    }
}
