// **El riel del lector** a la derecha, como el pin del lector de Windows
// (`lector_pin.rs`, la isla con el marcador y el lapiz): arriba la isla
// (marcador, lapiz y marco); los marcadores puestos van en su lista, abajo
// (`PanelDeMarcadores`), y al anotar sale la barra del lienzo entera
// (`BarrasDeTinta`).

import PixPinCore
import SwiftUI
import UIKit

struct RielLectorIPad: View {
    let c: ControladorLectorIPad
    @ObservedObject var modelo: ModeloLectorIPad
    @ObservedObject var marcos: MarcosDoc

    var body: some View {
        isla.fixedSize()
    }

    private var isla: some View {
        IslaDelRiel(tres: TresDelRiel(
            marcando: modelo.poniendoMarca, anotando: modelo.anotando, enmarcando: marcos.activo,
            marcar: { modelo.poniendoMarca.toggle() },
            anotar: { c.alternarAnotar() },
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
                if !marcos.lista.isEmpty {
                    Button(role: .destructive) { marcos.borrar() } label: {
                        Label("Quitar todos los marcos", systemImage: "trash")
                    }
                }
            }))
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
