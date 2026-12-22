// **Los comentarios de un bloque** de la fila (Windows 26689aeb, Mac
// 2c72dace): los hilos con sus respuestas, «Responder», «Resolver»/«Reabrir»
// y, abajo, lo que se escribe: un hilo nuevo o la respuesta al elegido. Se
// guardan junto a los de las notas y viajan con el mensaje de la fila.

import PixPinCore
import SwiftUI

struct BloqueComentado: Identifiable {
    let id: String
    let texto: String
}

struct HojaDeComentariosDeBloque: View {
    let coleccion: String
    let fila: String
    let bloque: BloqueComentado
    let mesa: MesaMac
    @State private var leidos = ComentariosDeBloqueMac(hilos: [], ilegible: false)
    @State private var texto = ""
    /// El hilo al que se responde; nada: uno nuevo.
    @State private var responder: HiloMac?
    @FocusState private var escribiendo: Bool
    @Environment(\.dismiss) private var cerrar

    private var limpio: String { texto.trimmingCharacters(in: .whitespacesAndNewlines) }

    var body: some View {
        NavigationStack {
            List {
                Section {
                    ForEach(leidos.hilos, id: \.id) { h in hilo(h) }
                } header: {
                    if !bloque.texto.isEmpty {
                        Text("«\(bloque.texto)»").lineLimit(2).textCase(nil)
                    }
                }
            }
            .overlay {
                if leidos.hilos.isEmpty {
                    Text(Lengua.t("col-com-vacio"))
                        .foregroundStyle(Paleta.v2.gris)
                        .multilineTextAlignment(.center)
                        .padding(32)
                }
            }
            .safeAreaInset(edge: .bottom, spacing: 0) { if !leidos.ilegible { caja } }
            .navigationTitle(Lengua.t("col-com-del-bloque"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button(Lengua.t("col-win-listo")) { cerrar() } }
            }
        }
        .onAppear(perform: leer)
        .presentationDetents([.medium, .large])
    }

    private func hilo(_ h: HiloMac) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            uno(h.autor, h.cuando, h.texto)
            ForEach(Array(h.respuestas.enumerated()), id: \.offset) { _, r in
                uno(r.autor, r.cuando, r.texto).padding(.leading, 16)
            }
            if !leidos.ilegible {
                HStack(spacing: 20) {
                    Button(Lengua.t("col-com-responder")) { responder = h; escribiendo = true }
                    Button(Lengua.t(h.resuelto ? "col-com-reabrir" : "col-com-resolver")) {
                        avisarSiFalla(mesa.resolverComentario(id: coleccion, fila: fila, hilo: h.id, si: !h.resuelto))
                        leer()
                    }
                }
                .font(.subheadline)
                .buttonStyle(.borderless)
            }
        }
        .padding(.vertical, 2)
        .opacity(h.resuelto ? 0.55 : 1)
    }

    private func uno(_ autor: String, _ cuando: Int64, _ texto: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: 6) {
                Text(autor).fontWeight(.semibold).foregroundStyle(Paleta.v2.texto).lineLimit(1)
                Text(Date(timeIntervalSince1970: TimeInterval(cuando) / 1000)
                    .formatted(.relative(presentation: .named)))
                    .foregroundStyle(Paleta.v2.gris)
            }
            .font(.caption)
            Text(texto).foregroundStyle(Paleta.v2.texto).textSelection(.enabled)
        }
    }

    private var caja: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let r = responder {
                HStack {
                    Text("\(Lengua.t("col-com-responder")): \(r.texto)").lineLimit(1)
                    Spacer()
                    Button { responder = nil } label: { Image(systemName: "xmark.circle.fill") }
                        .accessibilityLabel(Lengua.t("col-win-cancelar"))
                }
                .font(.caption)
                .foregroundStyle(Paleta.v2.gris)
            }
            HStack(alignment: .bottom, spacing: 10) {
                TextField(Lengua.t("col-com-escribir"), text: $texto, axis: .vertical)
                    .lineLimit(1...5)
                    .focused($escribiendo)
                    .frame(minHeight: 34)
                Button(action: enviar) { Image(systemName: "arrow.up.circle.fill").font(.system(size: 30)) }
                    .disabled(limpio.isEmpty)
                    .accessibilityLabel(Lengua.t("col-com-enviar"))
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 8)
        .background(.bar)
    }

    private func leer() {
        leidos = mesa.comentariosDeBloque(id: coleccion, fila: fila, bloque: bloque.id)
    }

    private func enviar() {
        let va = mesa.comentar(id: coleccion, fila: fila, bloque: bloque.id, texto: limpio, responder: responder?.id)
        avisarSiFalla(va)
        guard va else { return }
        texto = ""
        responder = nil
        leer()
    }

    private func avisarSiFalla(_ va: Bool) {
        if !va { UINotificationFeedbackGenerator().notificationOccurred(.error) }
    }
}
