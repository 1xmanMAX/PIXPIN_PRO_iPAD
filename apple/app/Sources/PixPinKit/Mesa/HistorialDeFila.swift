// **El historial de una fila** (Windows 8a8834e0, Mac 537b1e48): sus cambios
// por dia, del mas nuevo al mas viejo, con «Recuperar este valor» (una
// edicion nueva, que tambien se apunta y se deshace). Se abre desde las
// acciones de la fila: al deslizarla (Tabla y Lista) o al mantenerla pulsada
// (Galeria y Tablero).

import PixPinCore
import SwiftUI

/// La fila cuyo historial se ve.
struct FilaConHistorial: Identifiable {
    let id: String
    let titulo: String
}

/// La entrada «Historial» de las acciones de una fila.
struct BotonHistorial: View {
    let fila: String
    let titulo: String
    let m: ModeloMesa

    var body: some View {
        Button { m.historialDe = FilaConHistorial(id: fila, titulo: titulo) } label: {
            Label(Lengua.t("col-fila-historial"), systemImage: "clock.arrow.circlepath")
        }
    }
}

struct HojaDeHistorial: View {
    let fila: FilaConHistorial
    let m: ModeloMesa
    @State private var dias: [DiaDeHistorialMac] = []
    @Environment(\.dismiss) private var cerrar

    var body: some View {
        NavigationStack {
            List {
                ForEach(dias, id: \.dia) { d in
                    Section(d.titulo ?? Self.fecha(d.dia)) {
                        ForEach(d.entradas, id: \.indice) { e in entrada(e) }
                    }
                }
            }
            .overlay {
                if dias.isEmpty {
                    Text(Lengua.t("col-hist-vacio"))
                        .foregroundStyle(Paleta.v2.gris)
                        .multilineTextAlignment(.center)
                        .padding(32)
                }
            }
            .navigationTitle(fila.titulo.isEmpty ? Lengua.t("col-fmt-sin-titulo") : fila.titulo)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button("Listo") { cerrar() } }
            }
        }
        .onAppear { dias = m.historial(fila.id) }
        .presentationDetents([.medium, .large])
    }

    private func entrada(_ e: EntradaDeHistorialMac) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(e.texto).foregroundStyle(Paleta.v2.texto).lineLimit(3)
            Text(e.pie).font(.caption).foregroundStyle(e.choque ? Color.red : Paleta.v2.gris)
            if e.recuperable {
                Button(Lengua.t("col-hist-recuperar")) {
                    m.recuperar(fila.id, e.indice)
                    // Lo recuperado tambien es un cambio.
                    dias = m.historial(fila.id)
                }
                .font(.subheadline)
                .buttonStyle(.borderless)
                .padding(.top, 2)
            }
        }
        .padding(.vertical, 2)
    }

    /// El ordinal es un dia civil: se escribe en UTC para que no se corra.
    private static func fecha(_ ordinal: Int64) -> String {
        var f = Date.FormatStyle(date: .complete, time: .omitted)
        f.timeZone = .gmt
        return Date(timeIntervalSince1970: TimeInterval(ordinal) * 86_400).formatted(f)
    }
}

extension ModeloMesa {
    func historial(_ fila: String) -> [DiaDeHistorialMac] {
        guard let id = elegida else { return [] }
        return mesa.historial(id: id, fila: fila, locale: Lengua.catalogo.etiqueta(), desfaseMin: Self.desfase)
    }

    func recuperar(_ fila: String, _ indice: UInt32) {
        cambiar { mesa.recuperarDelHistorial(id: $0, fila: fila, indice: indice) }
    }
}
