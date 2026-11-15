// **El riel del lector** a la derecha, como el pin del lector de Windows
// (`lector_pin.rs`, la isla con el marcador y el lapiz): arriba la isla
// (marcador y lapiz), debajo los marcadores puestos (un toque va, mantener
// quita), el de los marcos numerados para imprimir y, al anotar, las herramientas de la tinta: lapiz, resaltador,
// goma, los cinco colores, deshacer y rehacer, «Dibujar con el dedo» y los
// espacios para anotar a cada lado.

import PixPinCore
import SwiftUI
import UIKit

/// **En el iPhone el riel no cabe de alto** (anotando son mas de quince
/// botones): se desliza arriba y abajo. En el iPad, tal cual.
struct RielDeslizable: ViewModifier {
    @Environment(\.horizontalSizeClass) private var clase

    func body(content: Content) -> some View {
        if clase == .compact {
            ScrollView(.vertical, showsIndicators: false) {
                content.padding(.vertical, 4).padding(.bottom, 60)
            }
            .scrollBounceBehavior(.basedOnSize, axes: .vertical)
            .fixedSize(horizontal: true, vertical: false)
        } else {
            content
        }
    }
}

struct RielLectorIPad: View {
    let c: ControladorLectorIPad
    @ObservedObject var modelo: ModeloLectorIPad
    @ObservedObject var marcos: MarcosDoc
    /// En el iPhone las herramientas de la tinta van abajo (`BarraTintaAbajo`),
    /// como el editor de los visores de Android.
    @Environment(\.horizontalSizeClass) private var clase

    var body: some View {
        VStack(spacing: 10) {
            // Sin ningun boton que ensenar, ni la pastilla (Android).
            if [Disponible.rielMarcador, Disponible.rielLapiz, Disponible.rielMarco, Disponible.comentarios].contains(where: Disponible.ve) {
                isla
            }
            if modelo.anotando, clase != .compact { herramientas }
            if !modelo.marcas.isEmpty { marcadores }
        }
        .fixedSize()
        .modifier(RielDeslizable())
    }

    private var isla: some View {
        // **Cada boton, segun el catalogo** (la edicion restringida, como
        // Android): oculto, no esta; de Pro sin Pro, esta y ofrece Pro.
        VStack(spacing: 2) {
            if Disponible.ve(Disponible.rielMarcador) {
            BotonRielIPad(simbolo: "bookmark", ayuda: "Poner un marcador", encendido: modelo.poniendoMarca) {
                Disponible.siSePuede(Disponible.rielMarcador) { modelo.poniendoMarca.toggle() }
            }
            // Mantener: quitar los marcadores (Android).
            .contextMenu {
                if !modelo.marcas.isEmpty {
                    Button(role: .destructive) { c.quitarMarcas() } label: {
                        Label("Quitar los marcadores", systemImage: "bookmark.slash")
                    }
                }
            }
            }
            if Disponible.ve(Disponible.rielLapiz) {
                BotonRielIPad(simbolo: "pencil.tip", ayuda: modelo.anotando ? "Dejar de anotar" : "Anotar",
                              encendido: modelo.anotando) {
                    Disponible.siSePuede(Disponible.rielLapiz) { c.alternarAnotar() }
                }
            }
            // El comentario avanzado (pegatinas, Mac c134e44): el tipo y,
            // con el siguiente toque leyendo, se pega.
            if Disponible.ve(Disponible.comentarios), !modelo.anotando {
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
                    BotonRielIPad(simbolo: "text.bubble", ayuda: Lengua.t("comentario-lista-titulo"),
                                  encendido: modelo.pegatinaPorPoner != nil) {}
                        .allowsHitTesting(false)
                }
            }
            if Disponible.ve(Disponible.rielMarco) {
            BotonRielIPad(simbolo: "rectangle.dashed", ayuda: marcos.activo ? "Dejar de poner marcos" : "Marcos para imprimir",
                          encendido: marcos.activo) {
                Disponible.siSePuede(Disponible.rielMarco) { c.alternarMarcos() }
            }
            // Mantener: imprimir (los marcos, si hay; si no, todo), como Android.
            .contextMenu {
                Button { c.imprimir() } label: {
                    Label(marcos.lista.isEmpty ? "Imprimir todo" : "Imprimir los marcos", systemImage: "printer")
                }
                if !marcos.lista.isEmpty {
                    Button(role: .destructive) { marcos.borrar() } label: {
                        Label("Quitar todos los marcos", systemImage: "trash")
                    }
                }
            }
            }
        }
        .padding(3)
        .cristal(Capsule())
    }

    private var herramientas: some View {
        VStack(spacing: 2) {
            BotonRielIPad(simbolo: "pencil", ayuda: "Lápiz", encendido: modelo.herramienta == "lapiz") {
                c.elegir("lapiz")
            }
            BotonRielIPad(simbolo: "highlighter", ayuda: "Resaltador", encendido: modelo.herramienta == "resaltador") {
                c.elegir("resaltador")
            }
            BotonRielIPad(simbolo: "eraser", ayuda: "Goma", encendido: modelo.herramienta == "borrador") {
                c.elegir("borrador")
            }
            Divider().frame(width: 28)
            ForEach(ColorTinta.todos) { col in
                Button { c.ponerColor(col) } label: {
                    Circle().fill(col.color)
                        .frame(width: 22, height: 22)
                        .overlay(Circle().strokeBorder(Color.primary.opacity(0.25), lineWidth: 1))
                        .overlay(Circle().strokeBorder(Paleta.v2.acento, lineWidth: modelo.color == col ? 3 : 0)
                            .padding(-3))
                        .frame(width: 36, height: 32)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(col.id.capitalized)
            }
            Divider().frame(width: 28)
            BotonRielIPad(simbolo: "arrow.uturn.backward", ayuda: "Deshacer (⌘Z)") { c.deshacer() }
                .keyboardShortcut("z", modifiers: .command)
            BotonRielIPad(simbolo: "arrow.uturn.forward", ayuda: "Rehacer (⇧⌘Z)") { c.rehacer() }
                .keyboardShortcut("z", modifiers: [.command, .shift])
            Divider().frame(width: 28)
            BotonRielIPad(simbolo: "hand.point.up.left", ayuda: "Dibujar con el dedo", encendido: modelo.conDedo) {
                c.alternarDedo()
            }
            BotonRielIPad(simbolo: "rectangle.lefthalf.inset.filled", ayuda: "Espacio para anotar a la izquierda",
                          encendido: modelo.espacios & 1 != 0) {
                c.alternarEspacio(1)
            }
            BotonRielIPad(simbolo: "rectangle.righthalf.inset.filled", ayuda: "Espacio para anotar a la derecha",
                          encendido: modelo.espacios & 2 != 0) {
                c.alternarEspacio(2)
            }
        }
        .padding(3)
        .cristal(RoundedRectangle(cornerRadius: 21))
    }

    /// Los marcadores, en orden de lectura: un toque va; mantener, quitar.
    private var marcadores: some View {
        ScrollView(.vertical, showsIndicators: false) {
            VStack(spacing: 2) {
                ForEach(modelo.marcas, id: \.id) { m in
                    Button { c.ir(a: m) } label: {
                        VStack(spacing: 0) {
                            Text(m.emoji).font(.system(size: 18))
                            Text("\(Int(m.y.rounded(.down)) + 1)").font(.system(size: 9).monospacedDigit())
                                .foregroundStyle(.secondary)
                        }
                        .frame(width: 36, height: 38)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .contextMenu {
                        Button("Ir") { c.ir(a: m) }
                        Button("Quitar este marcador", role: .destructive) { c.quitarMarca(m) }
                        Button("Quitar todos", role: .destructive) { c.quitarMarcas() }
                    }
                }
            }
            .padding(3)
        }
        .frame(maxHeight: 260)
        .cristal(RoundedRectangle(cornerRadius: 21))
    }
}

/// Un boton del riel: redondo, 40 x 40 (los de 42 dp de Android), pulsado
/// en el azul de Windows y Android con el icono blanco.
struct BotonRielIPad: View {
    let simbolo: String
    let ayuda: String
    var encendido = false
    let accion: () -> Void

    var body: some View {
        Button(action: accion) {
            Image(systemName: simbolo)
                .font(.system(size: 16, weight: .medium))
                .foregroundStyle(encendido ? Color.white : Color.primary)
                .frame(width: 40, height: 40)
                .background(Circle().fill(encendido ? Paleta.v2.azulLleno : Color.clear))
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .help(ayuda)
        .accessibilityLabel(ayuda)
    }
}

// MARK: - Lo de abajo en el iPhone (como Android)

/// **Las herramientas de la tinta, abajo** (en el iPhone): el editor de los
/// visores de Android (`EditorAvanzadoDeVisor`): la barra de cristal abajo
/// con las herramientas y los colores, y encima, a un lado, deshacer,
/// rehacer y «Dibujar con el dedo». «Listo» deja de anotar.
struct BarraTintaAbajo: View {
    let herramienta: String
    let color: ColorTinta
    let conDedo: Bool
    let elegir: (String) -> Void
    let ponerColor: (ColorTinta) -> Void
    let deshacer: () -> Void
    let rehacer: () -> Void
    let alternarDedo: () -> Void
    let listo: () -> Void
    /// Los espacios para anotar a cada lado (el PDF: 1 izquierda, 2
    /// derecha); nil, el visor no los tiene aqui.
    var espacios: UInt8?
    var alternarEspacio: ((UInt8) -> Void)?

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 2) {
                BotonRielIPad(simbolo: "arrow.uturn.backward", ayuda: "Deshacer", accion: deshacer)
                BotonRielIPad(simbolo: "arrow.uturn.forward", ayuda: "Rehacer", accion: rehacer)
                BotonRielIPad(simbolo: "hand.point.up.left", ayuda: "Dibujar con el dedo", encendido: conDedo,
                              accion: alternarDedo)
                if let espacios, let alternarEspacio {
                    BotonRielIPad(simbolo: "rectangle.lefthalf.inset.filled", ayuda: "Espacio para anotar a la izquierda",
                                  encendido: espacios & 1 != 0) { alternarEspacio(1) }
                    BotonRielIPad(simbolo: "rectangle.righthalf.inset.filled", ayuda: "Espacio para anotar a la derecha",
                                  encendido: espacios & 2 != 0) { alternarEspacio(2) }
                }
            }
            .padding(3)
            .cristal(Capsule())
            ViewThatFits(in: .horizontal) {
                fila
                ScrollView(.horizontal, showsIndicators: false) { fila }
            }
            .cristal(RoundedRectangle(cornerRadius: 26))
        }
        .padding(.horizontal, 12)
    }

    private var fila: some View {
        HStack(spacing: 2) {
            BotonRielIPad(simbolo: "pencil", ayuda: "Lápiz", encendido: herramienta == "lapiz") { elegir("lapiz") }
            BotonRielIPad(simbolo: "highlighter", ayuda: "Resaltador", encendido: herramienta == "resaltador") {
                elegir("resaltador")
            }
            BotonRielIPad(simbolo: "eraser", ayuda: "Goma", encendido: herramienta == "borrador") { elegir("borrador") }
            Divider().frame(height: 24).padding(.horizontal, 2)
            ForEach(ColorTinta.todos) { col in
                Button { ponerColor(col) } label: {
                    Circle().fill(col.color)
                        .frame(width: 22, height: 22)
                        .overlay(Circle().strokeBorder(Color.primary.opacity(0.25), lineWidth: 1))
                        .overlay(Circle().strokeBorder(Paleta.v2.acento, lineWidth: color == col ? 3 : 0).padding(-3))
                        .frame(width: 32, height: 40)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(col.id.capitalized)
            }
            Divider().frame(height: 24).padding(.horizontal, 2)
            Button(action: listo) {
                Image(systemName: "checkmark")
                    .font(.system(size: 16, weight: .bold))
                    .foregroundStyle(.white)
                    .frame(width: 40, height: 40)
                    .background(Circle().fill(Paleta.v2.azulLleno))
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Listo")
        }
        .padding(4)
    }
}

/// **Los mandos de los lados** (los de los lectores de Android,
/// `MandosDeLosLadosDeLector`), abajo y pequeños: a la izquierda el espacio
/// de la izquierda (−, ⟵, +); en medio, el candado del desplazamiento de
/// lado; a la derecha, el espacio de la derecha. `tope` 1: un espacio que se
/// pone o se quita (el PDF); nil, pasos sin tope conocido (el Word).
struct MandosDeLados: View {
    let pasosIzq: Int
    let pasosDer: Int
    var tope: Int?
    /// Nil: sin candado.
    var sinLado: Bool?
    let cambiar: (_ izquierda: Bool, _ mas: Bool) -> Void
    var alCandado: (() -> Void)?

    var body: some View {
        HStack {
            lado(izquierda: true, pasos: pasosIzq)
            Spacer(minLength: 8)
            if let sinLado, let alCandado {
                Button(action: alCandado) {
                    HStack(spacing: 4) {
                        Image(systemName: sinLado ? "lock.fill" : "lock.open")
                            .foregroundStyle(sinLado ? Paleta.v2.naranja : Color.primary)
                        Text("⟷")
                    }
                    .font(.system(size: 15))
                    .padding(.horizontal, 12)
                    .frame(height: 36)
                    .contentShape(Capsule())
                }
                .buttonStyle(.plain)
                .cristal(Capsule(), interactivo: true)
                .accessibilityLabel(sinLado ? "Desbloquear el desplazamiento de lado" : "Bloquear el desplazamiento de lado")
                Spacer(minLength: 8)
            }
            lado(izquierda: false, pasos: pasosDer)
        }
        .foregroundStyle(Color.primary)
        .padding(.horizontal, 14)
    }

    private func lado(izquierda: Bool, pasos: Int) -> some View {
        let nombre = izquierda ? "izquierda" : "derecha"
        let lleno = tope.map { pasos >= $0 } ?? false
        return HStack(spacing: 0) {
            if pasos > 0 || tope == nil {
                Button { cambiar(izquierda, false) } label: {
                    Image(systemName: "minus").font(.system(size: 13, weight: .semibold))
                        .frame(width: 36, height: 36).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Menos espacio a la \(nombre)")
            }
            Text(izquierda ? "⟵" : "⟶")
                .foregroundStyle(.secondary)
                .padding(.horizontal, pasos > 0 || tope == nil ? 0 : 10)
                .accessibilityHidden(true)
            Button { cambiar(izquierda, true) } label: {
                Image(systemName: "plus").font(.system(size: 13, weight: .semibold))
                    .frame(width: 36, height: 36).contentShape(Rectangle())
                    .opacity(lleno ? 0.3 : 1)
            }
            .buttonStyle(.plain)
            .disabled(lleno)
            .accessibilityLabel("Más espacio a la \(nombre)")
        }
        .frame(height: 36)
        .cristal(Capsule())
    }
}

/// **El riel de lectura** (el de Android, `RielDeLecturaDeLector`): una
/// linea fina en el lateral izquierdo con una flechita que baja a medida que
/// se lee; con la voz, lo leido en ambar.
struct RielDeLectura: View {
    /// De 0 (el principio) a 1 (el final).
    let progreso: Double
    var suena = false

    var body: some View {
        GeometryReader { g in
            let alto = g.size.height
            let y = CGFloat(min(max(progreso, 0), 1)) * alto
            let x: CGFloat = 3
            let marcado = suena ? Paleta.v2.naranja : Color.primary.opacity(0.5)
            ZStack(alignment: .topLeading) {
                Capsule().fill(Color.primary.opacity(0.22))
                    .frame(width: 2, height: alto)
                    .offset(x: x - 1)
                Capsule().fill(marcado)
                    .frame(width: 2, height: max(y, 0))
                    .offset(x: x - 1)
                Path { p in
                    p.move(to: CGPoint(x: x - 2, y: y - 4.5))
                    p.addLine(to: CGPoint(x: x + 7, y: y))
                    p.addLine(to: CGPoint(x: x - 2, y: y + 4.5))
                    p.closeSubpath()
                }
                .fill(suena ? Paleta.v2.naranja : Color.primary.opacity(0.75))
            }
        }
        .frame(width: 14)
        .animation(.easeOut(duration: 0.2), value: progreso)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// **Un toque en el documento ensena la pastilla** (Android: «sale al tocar
/// y se va al mover la pagina»). Reconoce a la vez que los gestos del visor
/// y no se queda con el toque.
@MainActor
final class ToqueQueEnsena: NSObject, UIGestureRecognizerDelegate {
    private let toque = UITapGestureRecognizer()
    var alTocar: (() -> Void)?

    override init() {
        super.init()
        toque.addTarget(self, action: #selector(tocado))
        toque.cancelsTouchesInView = false
        toque.delaysTouchesBegan = false
        toque.delegate = self
    }

    func poner(en vista: UIView) {
        vista.addGestureRecognizer(toque)
    }

    @objc private func tocado() {
        alTocar?()
    }

    func gestureRecognizer(_ g: UIGestureRecognizer,
                           shouldRecognizeSimultaneouslyWith otro: UIGestureRecognizer) -> Bool {
        true
    }
}

/// Si la pastilla y el riel se ven: en el iPad siempre; en el iPhone se van
/// al mover el documento y vuelven con un toque (Android), salvo anotando,
/// poniendo un marcador o con los marcos.
enum BarrasDelLector {
    static func visibles(compacto: Bool, aLaVista: Bool, ocupado: Bool) -> Bool {
        !compacto || aLaVista || ocupado
    }
}
