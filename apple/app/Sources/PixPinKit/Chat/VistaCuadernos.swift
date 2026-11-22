// **«Cuadernos»** (Windows cef497e9, Mac 4b9e783): todos los cuadernos de
// todos los chats, del chat tocado hace menos primero; uno se abre en su
// pantalla de siempre. Se busca por su nombre o el de su chat. En el iPad,
// en una hoja.

import PixPinCore
import SwiftUI

struct VistaCuadernos: View {
    let almacen: Almacen
    let cerrar: () -> Void
    @State private var cuadernos: [CuadernoDeLaApp] = []
    @State private var buscar = ""
    @State private var leido = false

    /// Abre la hoja.
    @MainActor
    static func abrir(almacen: Almacen) {
        _ = ArribaUIKit.presentar(estilo: .formSheet, tamano: CGSize(width: 520, height: 640)) { cerrar in
            VistaCuadernos(almacen: almacen, cerrar: cerrar)
        }
    }

    private var vistos: [CuadernoDeLaApp] {
        let q = buscar.trimmingCharacters(in: .whitespaces).folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil)
        guard !q.isEmpty else { return cuadernos }
        return cuadernos.filter {
            ($0.nombre + " " + $0.nombreDelChat).folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil).contains(q)
        }
    }

    var body: some View {
        NavigationStack {
            List(vistos, id: \.id) { c in
                Button {
                    cerrar()
                    let (chat, id) = (c.chat, c.id)
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) {
                        MainActor.assumeIsolated { VistaCarpeta.abrir(chat: chat, carpeta: id, almacen: almacen) }
                    }
                } label: {
                    HStack {
                        // El sello cuadrado: rojo una grabacion (Windows 2ea3c5ef, como Android).
                        Image(systemName: c.grabacion ? "mic.fill" : "book.closed.fill")
                            .foregroundStyle(.white)
                            .frame(width: 26, height: 26)
                            .background(Color(hex: c.grabacion ? 0xE5484D : 0x7A5900), in: RoundedRectangle(cornerRadius: 6))
                        VStack(alignment: .leading, spacing: 1) {
                            Text(c.nombre).lineLimit(1)
                            Text(c.nombreDelChat).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                        }
                        Spacer()
                        // Los logos de sus primeras piezas (Windows 2ea3c5ef).
                        HStack(spacing: 2) {
                            ForEach(Array(c.logos.filter { !$0.isEmpty }.prefix(4).enumerated()), id: \.offset) { _, n in
                                CuadroExtensionChat(ext: (n as NSString).pathExtension, lado: 18)
                            }
                        }
                        Text("\(c.piezas)").font(.caption.monospacedDigit()).foregroundStyle(.secondary)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
            .overlay {
                if leido && cuadernos.isEmpty {
                    Text(Lengua.t("funciones-cuadernos-detalle")).font(.callout).foregroundStyle(.secondary)
                        .multilineTextAlignment(.center).padding(30)
                }
            }
            .searchable(text: $buscar, prompt: Lengua.t("chat-buscar"))
            .navigationTitle(Lengua.t("funciones-cuadernos"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(Lengua.t("pin-cerrar"), action: cerrar) }
            }
            .task {
                let n = almacen.nucleo
                cuadernos = await Task.detached(priority: .userInitiated) { n.todosLosCuadernos() }.value
                leido = true
            }
        }
    }
}
