// **Lo que viene**, al tocar la isla del iPhone (el usuario, 26-dic-2026): cada
// recordatorio y cada llamada con su nombre y su hora, del mas proximo al mas
// lejano, naranja o verde.

import SwiftUI

struct ProximosAvisos: View {
    @State private var todos = Recordatorios.compartido.proximos()
    @State private var leido = false
    @Environment(\.dismiss) private var cerrar

    var body: some View {
        NavigationStack {
            TimelineView(.everyMinute) { t in
                List {
                    ForEach(todos.filter { $0.cuando > t.date }, id: \.clave) { r in
                        Button {
                            cerrar()
                            if let nucleo = HacerPedidos.compartidos.almacenDeLaApp?.nucleo {
                                Navegacion.compartida.esconderVisor()
                                Recordatorios.abrir(chat: r.chat, mensaje: r.tarea?.lista ?? r.id, nucleo: nucleo)
                            }
                        } label: { fila(r, ahora: t.date) }
                            .buttonStyle(.plain)
                            .swipeActions {
                                Button(role: .destructive) {
                                    Recordatorios.compartido.quitar(r)
                                    AvisosDelChat.olvidar(r.id)
                                    todos.removeAll { $0.clave == r.clave }
                                } label: { Label("Quitar", systemImage: "bell.slash") }
                            }
                            .listRowSeparator(.hidden)
                            .listRowInsets(EdgeInsets(top: 4, leading: 14, bottom: 4, trailing: 14))
                    }
                }
                .listStyle(.plain)
                .overlay {
                    if leido, todos.isEmpty {
                        ContentUnavailableView("No hay nada puesto", systemImage: "bell",
                                               description: Text("En un chat, mantén pulsado enviar para ponerle hora a lo que escribes."))
                    }
                }
            }
            .navigationTitle("Próximos avisos")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cerrar") { cerrar() } } }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
        .task {
            // Recien abierta, la agenda aun se esta leyendo.
            for _ in 0 ..< 12 where todos.isEmpty {
                try? await Task.sleep(for: .milliseconds(300))
                todos = Recordatorios.compartido.proximos()
            }
            leido = true
            // Y lo que cambie mientras se mira (uno puesto en otro aparato).
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(1))
                let ahora = Recordatorios.compartido.proximos()
                if ahora != todos { todos = ahora }
            }
        }
    }

    private func fila(_ r: RecordatorioPuesto, ahora: Date) -> some View {
        let h = HoraDelMensaje(cuando: r.cuando, llamada: r.llamada)
        return HStack(spacing: 12) {
            Image(systemName: h.icono).font(.system(size: 16, weight: .bold)).frame(width: 36, height: 36)
                .background(.white.opacity(0.22), in: Circle())
            VStack(alignment: .leading, spacing: 1) {
                Text(r.texto.isEmpty ? h.nombre : r.texto).font(.system(size: 16, weight: .semibold)).lineLimit(2)
                Text(h.falta(ahora: ahora)).font(.system(size: 13, weight: .medium)).opacity(0.85)
            }
            Spacer(minLength: 6)
            VStack(alignment: .trailing, spacing: 0) {
                Text(r.cuando, format: .dateTime.hour().minute()).font(.system(size: 22, weight: .bold, design: .rounded))
                Text(h.dia(ahora: ahora)).font(.system(size: 12, weight: .medium)).opacity(0.85)
            }
            .lineLimit(1).fixedSize()
        }
        .foregroundStyle(.white)
        .padding(.horizontal, 12).padding(.vertical, 11)
        .background(LinearGradient(colors: h.color, startPoint: .leading, endPoint: .trailing),
                    in: RoundedRectangle(cornerRadius: 18, style: .continuous))
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }

    static func abrir() {
        let h = ArribaUIKit.presentar(estilo: .formSheet) { _ in ProximosAvisos() }
        // A media pantalla, al alcance del dedo.
        h?.sheetPresentationController?.detents = [.medium(), .large()]
    }
}
