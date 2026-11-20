// **Repasar en voz alta** (Windows `ventana_chat/repaso_oral.rs`): desde
// «Estudiar la clase», se explica la clase de viva voz y Jev marca, punto
// clave a punto clave, cual se cubre ✓, cual se dice mal ✗, cual falta · y
// cual no se entiende ?. Un clic en un punto vuelve a la clase en su
// minuto. Se habla con el microfono (espacio o el boton); cada trozo dicho
// va a Jev con todo lo explicado (`RepasoJev.oir`, del nucleo).
//
// En el iPad (Mac e4dc4a3) sale en una hoja encima de la clase; tocar un
// punto la cierra y va a su minuto.

import PixPinCore
import SwiftUI

@MainActor
final class RepasoOral: ObservableObject {
    @Published private(set) var puntos: [PuntoRepaso] = []
    @Published private(set) var mirando = false
    @Published private(set) var aviso: String?
    let dictado = DictadoAsistente()
    private let repaso: RepasoJev
    private let irA: (Int64) -> Void
    /// Cierra la hoja (al ir a un minuto).
    private var cerrar: (() -> Void)?

    private init(repaso: RepasoJev, irA: @escaping (Int64) -> Void) {
        self.repaso = repaso
        self.irA = irA
        puntos = repaso.puntos()
    }

    /// Si esta clase se puede repasar (con clave, `[jev] repaso` y puntos).
    static func disponible(nucleo: Nucleo, chat: String, voz: String) async -> RepasoJev? {
        await Task.detached(priority: .utility) { nucleo.repasoJev(chat: chat, voz: voz) }.value
    }

    static func abrir(_ r: RepasoJev, titulo: String, irA: @escaping (Int64) -> Void) {
        let m = RepasoOral(repaso: r, irA: irA)
        _ = ArribaUIKit.presentar(estilo: .formSheet, tamano: CGSize(width: 460, height: 560)) { cerrar in
            NavigationStack {
                VistaRepasoOral(m: m)
                    .navigationTitle(Lengua.t("ajustes2-jev-repaso") + " · " + titulo)
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button(Lengua.t("pin-cerrar")) { m.dictado.parar(); cerrar() }
                        }
                    }
            }
            .onAppear { m.cerrar = cerrar }
        }
    }

    func hablar() {
        if dictado.escuchando { return dictado.parar() }
        Task {
            await dictado.empezar(caja: "", alTexto: { _ in }, alAcabar: { [weak self] t in self?.oir(t) })
            if let a = dictado.aviso { aviso = a }
        }
    }

    private func oir(_ t: String) {
        let texto = t.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !texto.isEmpty else { return }
        mirando = true
        aviso = nil
        let r = repaso
        Task {
            let nuevos = await Task.detached(priority: .userInitiated) { try? r.oir(texto: texto) }.value
            mirando = false
            if let nuevos { puntos = nuevos } else { aviso = Lengua.t("clase-vivo-falla") }
        }
    }

    func ir(_ p: PuntoRepaso) {
        guard let ms = p.ms else { return }
        if dictado.escuchando { dictado.parar() }
        cerrar?()
        irA(ms)
    }
}

struct VistaRepasoOral: View {
    @ObservedObject var m: RepasoOral
    @ObservedObject private var dictado: DictadoAsistente

    init(m: RepasoOral) {
        self.m = m
        _dictado = ObservedObject(wrappedValue: m.dictado)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(Lengua.t("ajustes2-ayuda-jev-repaso")).font(.callout).foregroundStyle(.secondary)
            List(Array(m.puntos.enumerated()), id: \.offset) { _, p in
                Button { m.ir(p) } label: {
                    HStack(alignment: .top, spacing: 8) {
                        Text(marca(p.estado)).font(.system(size: 15, weight: .bold)).foregroundStyle(color(p.estado))
                            .frame(width: 18)
                        Text(p.texto).font(.callout).frame(maxWidth: .infinity, alignment: .leading)
                        if let ms = p.ms { Text(FormatoVoz.marca(ms: ms)).font(.caption).foregroundStyle(.secondary) }
                    }
                }
                .buttonStyle(.plain)
            }
            HStack {
                Button { m.hablar() } label: {
                    Label(dictado.escuchando ? Lengua.t("agente-escucho") : Lengua.t("ajustes2-jev-repaso"),
                          systemImage: dictado.escuchando ? "mic.fill" : "mic")
                }
                .keyboardShortcut(.space, modifiers: [])
                if m.mirando { ProgressView().controlSize(.small) }
                Spacer()
                let hechos = m.puntos.filter { $0.estado == "cubierto" }.count
                Text("\(hechos) / \(m.puntos.count) ✓").font(.caption).foregroundStyle(.secondary)
            }
            if let a = m.aviso { Text(a).font(.caption).foregroundStyle(.orange) }
        }
        .padding(16)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private func marca(_ e: String) -> String {
        switch e {
        case "cubierto": "✓"
        case "mal": "✗"
        case "dudoso": "?"
        default: "·"
        }
    }

    private func color(_ e: String) -> Color {
        switch e {
        case "cubierto": .green
        case "mal": .red
        case "dudoso": .orange
        default: .secondary
        }
    }
}
