// **Elegir filas de la otra base** en una celda de relacion (Windows
// 5f723fa8, Mac dc04ccac): sus filas con buscador; una o varias, segun la
// relacion. Desde la tabla y desde el documento de la fila.

import PixPinCore
import SwiftUI

/// La celda de relacion cuyas filas se eligen.
struct CeldaDeRelacion: Identifiable {
    let base: String
    let fila: String
    let prop: String
    var id: String { fila + "#" + prop }
}

struct HojaElegirFilas: View {
    @ObservedObject var m: ModeloMesa
    let celda: CeldaDeRelacion
    let hecho: () -> Void
    @State private var busqueda = ""
    @State private var filas: [FilaEnlazadaMac] = []
    @State private var elegidas = Set<String>()
    @State private var varias = true
    @Environment(\.dismiss) private var cerrar

    private var vistas: [FilaEnlazadaMac] {
        let q = busqueda.trimmingCharacters(in: .whitespaces)
        return q.isEmpty ? filas : filas.filter { $0.titulo.localizedStandardContains(q) }
    }

    var body: some View {
        NavigationStack {
            List(vistas, id: \.id) { f in
                let puesta = elegidas.contains(f.id)
                Button { tocar(f.id) } label: {
                    HStack(spacing: 12) {
                        Image(systemName: puesta ? "checkmark.circle.fill" : "circle")
                            .foregroundStyle(puesta ? Paleta.v2.acento : Paleta.v2.gris)
                        Text(f.titulo.isEmpty ? Lengua.t("col-fmt-sin-titulo") : f.titulo)
                        Spacer(minLength: 0)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(puesta ? .isSelected : [])
            }
            .listStyle(.plain)
            .searchable(text: $busqueda, placement: .navigationBarDrawer(displayMode: .always), prompt: Lengua.t("col-buscar"))
            .navigationTitle(Lengua.t("col-tipo-relacion"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(Lengua.t("col-win-cancelar")) { cerrar() } }
                ToolbarItem(placement: .confirmationAction) { Button(Lengua.t("col-win-guardar"), action: guardar) }
            }
        }
        .presentationDetents([.medium, .large])
        .onAppear {
            guard let r = m.mesa.relacionDeCelda(id: celda.base, fila: celda.fila, prop: celda.prop) else { return }
            varias = r.varias
            elegidas = Set(r.puestas)
            filas = m.mesa.filasParaAnadir(base: r.destino)
        }
    }

    private func tocar(_ id: String) {
        if elegidas.contains(id) {
            elegidas.remove(id)
        } else {
            if !varias { elegidas = [] }
            elegidas.insert(id)
        }
    }

    private func guardar() {
        // En el orden de la otra base.
        let puestas = filas.map(\.id).filter { elegidas.contains($0) }
        if !m.mesa.ponerRelacion(id: celda.base, fila: celda.fila, prop: celda.prop, filas: puestas) {
            UINotificationFeedbackGenerator().notificationOccurred(.error)
        }
        hecho()
        cerrar()
    }
}
