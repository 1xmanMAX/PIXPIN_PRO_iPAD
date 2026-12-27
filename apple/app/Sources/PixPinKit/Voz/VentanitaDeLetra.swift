// **La letra en una ventanita que baja de la isla** (el usuario, 27-dic-2026):
// encima de lo que se este viendo, sin cambiar de pantalla. Fuera de PinDesk es
// la isla del iPhone quien la despliega (manteniendola pulsada, o sola al salir
// de la app); iOS no deja que un toque en la isla haga otra cosa que abrir la
// app, asi que al entrar por ahi lo que sale es esta y no el karaoke.

import Combine
import SwiftUI
import UIKit

@MainActor
final class VentanitaDeLetra: ObservableObject {
    static let compartida = VentanitaDeLetra()

    /// Desplegada (la vista crece y encoge con ella).
    @Published fileprivate(set) var puesta = false
    /// Se entro tocando la isla: se dice como verla sin entrar.
    @Published private(set) var desdeLaIsla = false
    private var ventana: UIWindow?
    private var vigia: AnyCancellable?

    func alternar() { if puesta { cerrar() } else { abrir() } }

    func abrir(desdeLaIsla: Bool = false) {
        let letra = LetraEnVivo.compartida
        guard letra.hay else { return }
        // Sin minutos no se sabe por donde va: entera.
        guard !letra.lineas.isEmpty else { return letra.abrir() }
        guard !letra.abierta, ventana == nil, let escena = ArribaUIKit.escena() else { return }
        self.desdeLaIsla = desdeLaIsla
        let v = VentanaQueDejaPasar(windowScene: escena)
        v.windowLevel = UIWindow.Level(rawValue: UIWindow.Level.alert.rawValue + 2)
        v.poner(VistaVentanitaDeLetra(v: self))
        v.isHidden = false
        ventana = v
        // Se quito la musica, o cambio a una sin letra.
        vigia = letra.$escrita.dropFirst().debounce(for: .seconds(1.5), scheduler: DispatchQueue.main)
            .sink { [weak self] t in if t.isEmpty { self?.cerrar() } }
        // Ya pintada recogida: si no, saldria de golpe.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.04) { [weak self] in
            withAnimation(.spring(duration: 0.42, bounce: 0.24)) { self?.puesta = true }
        }
    }

    func cerrar(_ luego: (() -> Void)? = nil) {
        guard puesta else { return }
        vigia = nil
        let v = ventana
        withAnimation(.spring(duration: 0.3, bounce: 0.05)) { puesta = false }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.28) { [weak self] in
            v?.isHidden = true
            if self?.ventana === v { self?.ventana = nil }
            luego?()
        }
    }
}

private struct VistaVentanitaDeLetra: View {
    @ObservedObject var v: VentanitaDeLetra
    @ObservedObject private var letra = LetraEnVivo.compartida
    @ObservedObject private var r = ReproductorVoz.compartido
    @State private var arrastre: CGFloat = 0

    var body: some View {
        GeometryReader { g in
            // Con isla (o muesca), el negro sale de ella; sin nada, del borde.
            let arriba = g.safeAreaInsets.top, conIsla = arriba > 50
            let ancho = min(g.size.width - 20, 420)
            contenido
                .padding(.top, conIsla ? arriba - 8 : 18)
                .frame(width: ancho)
                .background(.black, in: RoundedRectangle(cornerRadius: 40, style: .continuous))
                .clipShape(RoundedRectangle(cornerRadius: 40, style: .continuous))
                .overlay { RoundedRectangle(cornerRadius: 40, style: .continuous).stroke(.white.opacity(0.12), lineWidth: 0.5) }
                .shadow(color: .black.opacity(v.puesta ? 0.35 : 0), radius: 18, y: 8)
                .seQuedaLosToques()
                // Recogida, mide lo que la isla (o nada, si no la hay).
                .scaleEffect(x: v.puesta ? 1 : 126 / ancho, y: v.puesta ? 1 : 0.12, anchor: .top)
                .opacity(v.puesta ? 1 : 0)
                .offset(y: (conIsla ? 11 : arriba + 6) + min(arrastre, 0))
                .gesture(DragGesture(minimumDistance: 10)
                    .onChanged { arrastre = $0.translation.height }
                    .onEnded { d in
                        if d.translation.height < -30 { v.cerrar() }
                        withAnimation(.spring(duration: 0.3)) { arrastre = 0 }
                    })
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                .ignoresSafeArea()
        }
        .environment(\.colorScheme, .dark)
        .accessibilityAction(.escape) { v.cerrar() }
    }

    private var contenido: some View {
        VStack(spacing: 12) {
            HStack(spacing: 6) {
                Image(systemName: "music.note").foregroundStyle(.pink)
                Text(r.titulo).font(.system(size: 14, weight: .semibold)).lineLimit(1).opacity(0.75)
                Spacer(minLength: 4)
                boton(r.sonando ? "pause.fill" : "play.fill", r.sonando ? "Pausa" : "Escuchar") {
                    if r.sonando { r.pausar() } else { r.seguir() }
                }
                boton("arrow.up.left.and.arrow.down.right", "Ver toda la letra") { v.cerrar { letra.abrir() } }
            }
            TimelineView(.animation(minimumInterval: 0.1, paused: !r.sonando)) { _ in lineas }
            if v.desdeLaIsla {
                Text("Mantén pulsada la isla para verla sin salir de donde estés")
                    .font(.system(size: 12)).foregroundStyle(.secondary).multilineTextAlignment(.center)
            }
            Capsule().fill(.white.opacity(0.3)).frame(width: 36, height: 4).accessibilityHidden(true)
        }
        .foregroundStyle(.white)
        .padding(.horizontal, 20)
        .padding(.bottom, 10)
    }

    private var lineas: some View {
        let ms = r.posicionMs, m = LetraEnVivo.momento(letra.lineas, ms: ms, dura: r.duracionMs)
        let va = m.hasta > m.desde ? min(max(Double(ms - m.desde) / Double(m.hasta - m.desde), 0), 1) : 0
        return VStack(spacing: 7) {
            Text(m.antes.isEmpty ? " " : m.antes).font(.system(size: 15)).opacity(0.45).lineLimit(1)
            Text(m.ahora).font(.system(size: 21, weight: .bold)).lineLimit(2).minimumScaleFactor(0.7)
                .frame(minHeight: 52)
                .contentTransition(.opacity).animation(.easeOut(duration: 0.2), value: m.ahora)
            GeometryReader { g in
                Capsule().fill(.white.opacity(0.18))
                    .overlay(alignment: .leading) { Capsule().fill(.pink).frame(width: g.size.width * va) }
            }
            .frame(height: 3).padding(.horizontal, 24)
            Text(m.luego.isEmpty ? " " : m.luego).font(.system(size: 15)).opacity(0.6).lineLimit(1)
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: .infinity)
    }

    private func boton(_ s: String, _ nombre: String, _ hacer: @escaping () -> Void) -> some View {
        Button(action: hacer) {
            Image(systemName: s).font(.system(size: 16, weight: .semibold)).frame(width: 40, height: 36).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(nombre)
    }
}
