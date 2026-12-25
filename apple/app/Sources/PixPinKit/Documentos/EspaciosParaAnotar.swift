// **El espacio para anotar a los lados** de un PDF, un Word, un libro, un
// Markdown o un PowerPoint: el mismo mando en todos. Antes en el PDF era un
// interruptor de tres cuartos de hoja (o nada), en el Word unos «+» y «−» a
// pasos que en el telefono abrian el hueco fuera de la pantalla, y al anotar
// el PDF lo repetia en su barra. Ahora hay **un tirador en cada canto**: se
// arrastra y el espacio se abre bajo el dedo, tanto como se quiera; un toque
// lo pone o lo quita. La hoja se encoge lo justo para que se vea todo.

import SwiftUI
import UIKit

/// Las cuentas (puras: se prueban solas). Un espacio va en partes del ancho
/// de la hoja.
enum CuentasDeEspacio {
    /// Lo mas que se abre en un PDF (`MARGEN_DEL_PDF`: lo que ven tambien el
    /// movil y el PC) y en lo que se lee seguido (`espacio_maximo`).
    static let topeDelPDF: CGFloat = 0.75
    static let topeDeLectura: CGFloat = 2.0 / 3.0
    /// Lo que se abre con un toque.
    static let deUnToque: CGFloat = 0.5

    /// Lo que mide en pantalla el espacio `f`: con la hoja encajada (todo a
    /// la vista en `vista` puntos, con el `otro` lado) o a su aumento.
    static func enPantalla(_ f: CGFloat, otro: CGFloat, vista: CGFloat, hoja: CGFloat?) -> CGFloat {
        if let hoja { return f * hoja }
        return vista * f / (1 + f + otro)
    }

    /// **El espacio que deja el borde de la hoja bajo el dedo**, a `tirado`
    /// puntos del canto: a saltos del 5 %, y casi cerrado es cerrado.
    static func tirando(_ tirado: CGFloat, otro: CGFloat, vista: CGFloat, hoja: CGFloat?, tope: CGFloat) -> CGFloat {
        let f: CGFloat
        if let hoja {
            f = tirado / max(hoja, 1)
        } else {
            let t = min(max(tirado, 0), vista * 0.9)
            f = t * (1 + otro) / max(vista - t, 1)
        }
        let v = min(max(f, 0), tope)
        if v < 0.07 { return 0 }
        if tope - v < 0.03 { return tope }
        return (v * 20).rounded() / 20
    }
}

/// **Los dos tiradores**, uno en cada canto. Quien los monta pone lo que se
/// ve (`izquierda`, `derecha`) y hace el cambio (`poner`).
struct TiradoresDeEspacio: View {
    let izquierda: CGFloat
    let derecha: CGFloat
    let tope: CGFloat
    /// Lo que se deja debajo (las barras de abajo).
    let abajo: CGFloat
    /// El ancho de la hoja en pantalla si esta ampliada a mano; `nil`, encajada.
    let hoja: () -> CGFloat?
    /// `fin`: se solto (se guarda).
    let poner: (_ izquierda: Bool, _ f: CGFloat, _ fin: Bool) -> Void
    /// Mientras se arrastra, los mandos no se van aunque la hoja se mueva.
    @Binding var tirando: Bool

    /// Con cuanto espacio se empezo a tirar y a que aumento.
    @State private var inicio: (enPantalla: CGFloat, hoja: CGFloat?)?
    @State private var cual: Bool?
    /// Lo ultimo que tuvo cada lado, para volver a ponerlo de un toque.
    @State private var antes: [Bool: CGFloat] = [:]

    var body: some View {
        GeometryReader { geo in
            HStack {
                tirador(true, vista: geo.size.width)
                Spacer(minLength: 0)
                tirador(false, vista: geo.size.width)
            }
            .frame(maxHeight: .infinity, alignment: .bottom)
            .padding(.bottom, abajo)
        }
        .sensoryFeedback(.selection, trigger: izquierda) { _, _ in tirando }
        .sensoryFeedback(.selection, trigger: derecha) { _, _ in tirando }
    }

    private func valor(_ izq: Bool) -> CGFloat { izq ? izquierda : derecha }

    private func tirador(_ izq: Bool, vista: CGFloat) -> some View {
        let f = valor(izq), puesto = f > 0, enMano = tirando && cual == izq
        return HStack(spacing: 6) {
            if !izq { cuanto(f, enMano) }
            ZStack {
                // La hoja y, a su lado, el espacio que hay.
                Image(systemName: izq ? "rectangle.leadinghalf.inset.filled.arrow.leading" : "rectangle.trailinghalf.inset.filled.arrow.trailing")
                    .font(.system(size: 15, weight: .medium))
                    .foregroundStyle(puesto ? Color.white : Color.primary)
            }
            .frame(width: 38, height: 46)
            .background(Capsule().fill(puesto || enMano ? Paleta.v2.azulLleno : Color.clear))
            .cristal(Capsule())
            .scaleEffect(enMano ? 1.12 : 1)
            // Mas facil de coger que lo que se ve.
            .padding(8)
            .contentShape(Rectangle())
            .gesture(gesto(izq, vista: vista))
            .accessibilityElement()
            .accessibilityLabel("Espacio para anotar a la \(izq ? "izquierda" : "derecha")")
            .accessibilityValue(puesto ? "\(Int((f * 100).rounded())) %" : "Sin espacio")
            .accessibilityAddTraits(.isButton)
            .accessibilityAction { alternar(izq) }
            .accessibilityAdjustableAction { d in
                let paso: CGFloat = d == .increment ? 0.25 : -0.25
                poner(izq, min(max(f + paso, 0), tope), true)
            }
            if izq { cuanto(f, enMano) }
        }
        .animation(.spring(duration: 0.25), value: enMano)
        .animation(.easeOut(duration: 0.15), value: puesto)
    }

    /// Cuanto va abierto, mientras se tira.
    @ViewBuilder private func cuanto(_ f: CGFloat, _ enMano: Bool) -> some View {
        if enMano {
            Text(f > 0 ? "\(Int((f * 100).rounded())) %" : "Sin espacio")
                .font(.system(size: 14, weight: .semibold).monospacedDigit())
                .padding(.horizontal, 12).frame(height: 32)
                .cristal(Capsule())
                .transition(.opacity)
        }
    }

    private func gesto(_ izq: Bool, vista: CGFloat) -> some Gesture {
        DragGesture(minimumDistance: 0, coordinateSpace: .global)
            .onChanged { g in
                // Quieto aun: puede ser un toque.
                guard tirando || abs(g.translation.width) > 6 else { return }
                if inicio == nil {
                    let h = hoja()
                    inicio = (CuentasDeEspacio.enPantalla(valor(izq), otro: valor(!izq), vista: vista, hoja: h), h)
                    cual = izq
                    tirando = true
                }
                guard let inicio, cual == izq else { return }
                let dx = izq ? g.translation.width : -g.translation.width
                let f = CuentasDeEspacio.tirando(inicio.enPantalla + dx, otro: valor(!izq), vista: vista,
                                                 hoja: inicio.hoja, tope: tope)
                if abs(f - valor(izq)) > 0.001 { poner(izq, f, false) }
            }
            .onEnded { _ in
                guard inicio != nil else { return alternar(izq) }
                inicio = nil
                cual = nil
                tirando = false
                if valor(izq) > 0 { antes[izq] = valor(izq) }
                poner(izq, valor(izq), true)
            }
    }

    private func alternar(_ izq: Bool) {
        let f = valor(izq)
        if f > 0 { antes[izq] = f }
        poner(izq, f > 0 ? 0 : min(antes[izq] ?? CuentasDeEspacio.deUnToque, tope), true)
    }
}

/// **Cuanto espacio se abrio en cada PDF**, en este aparato: a los demas
/// viaja solo si lo hay (los dos bits de siempre, `.espacios`).
enum AnchosDeEspacio {
    private static let clave = "pixpin.anchosDeEspacio"

    /// La carpeta de la app cambia de sitio al actualizar: valen los dos
    /// ultimos trozos de la ruta.
    static func de(_ ruta: String) -> String { (ruta as NSString).pathComponents.suffix(2).joined(separator: "/") }

    /// `[izquierda, derecha]`; lo puesto en otro aparato, los tres cuartos.
    static func leer(_ ruta: String, en d: UserDefaults = .standard) -> (izq: CGFloat, der: CGFloat) {
        let v = (d.dictionary(forKey: clave)?[de(ruta)] as? [Double])?.map { CGFloat($0) } ?? []
        guard v.count == 2 else { return (CuentasDeEspacio.topeDelPDF, CuentasDeEspacio.topeDelPDF) }
        return (v[0], v[1])
    }

    static func guardar(_ ruta: String, izq: CGFloat, der: CGFloat, en d: UserDefaults = .standard) {
        var t = d.dictionary(forKey: clave) ?? [:]
        if t.count > 300 { t.removeAll() }
        t[de(ruta)] = [Double(izq), Double(der)]
        d.set(t, forKey: clave)
    }
}

/// El papel de los lados: de otro tono, con puntitos para escribir derecho y
/// una raya donde acaba la hoja (blanco sobre blanco no se sabia donde
/// empezaba).
enum PapelDeLosLados {
    /// `r`: el espacio. `hoja`: la x donde acaba la hoja. `paso`: entre
    /// puntos. `tinta`: el color de los puntos y la raya. `u`: un punto de
    /// pantalla.
    static func pintar(_ r: CGRect, hoja x: CGFloat, paso: CGFloat, tinta: CGColor, fondo: CGColor?, u: CGFloat,
                       en ctx: CGContext, sucio: CGRect) {
        let v = r.intersection(sucio)
        guard !v.isNull, v.width > 0, v.height > 0, paso > 0 else { return }
        ctx.saveGState()
        if let fondo {
            ctx.setFillColor(fondo)
            ctx.fill(v)
        }
        ctx.setAlpha(0.22)
        ctx.setFillColor(tinta)
        // Muy lejos no se ven (y serian miles).
        if paso / max(u, 0.0001) > 7 {
            // Del tamano de la hoja, no de la pantalla: iguales en todas, y al
            // acercar crecen con ella.
            let d = min(paso * 0.075, 2.6 * u)
            var y = r.minY + (((v.minY - r.minY) / paso).rounded(.down) + 0.5) * paso
            while y < v.maxY {
                var px = r.minX + (((v.minX - r.minX) / paso).rounded(.down) + 0.5) * paso
                while px < v.maxX {
                    ctx.addEllipse(in: CGRect(x: px - d / 2, y: y - d / 2, width: d, height: d))
                    px += paso
                }
                y += paso
            }
            ctx.fillPath()
        }
        ctx.fill(CGRect(x: x - u / 2, y: v.minY, width: u, height: v.height))
        ctx.restoreGState()
    }
}
