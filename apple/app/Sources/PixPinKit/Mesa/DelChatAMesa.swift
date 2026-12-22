// **Del chat a las colecciones** (Windows d1c7b433, Mac 9217ee12): una lista
// de tareas o una tabla se convierte en coleccion (una copia: el mensaje se
// queda como esta) y se abre; cualquier otro mensaje se anade como fila a la
// coleccion que se elija en una hoja, con su plantilla si tiene. Un archivo
// se copia al chat de la coleccion y la fila cita la copia (del nucleo).

import PixPinCore
import SwiftUI
import UIKit

/// La entrada del menu de un mensaje, en «Más».
struct EntradaDeColeccion: View {
    let m: MensajeChat
    let c: ChatAbierto

    /// Como `desde_chat::se_convierte`, sin abrir la Mesa por pintar un menu.
    private var seConvierte: Bool { m.clase == "MINIAPP" && (m.miniapp == "tareas" || m.miniapp == "tabla") }

    var body: some View {
        if seConvierte {
            Button { DelChatAMesa.convertir(m, c) } label: { Label(Lengua.t("col-convertir"), systemImage: "tablecells") }
        } else {
            Button { DelChatAMesa.elegir(m, c) } label: { Label(Lengua.t("col-anadir-titulo") + "…", systemImage: "tablecells") }
        }
    }
}

@MainActor
enum DelChatAMesa {
    static func convertir(_ m: MensajeChat, _ c: ChatAbierto) {
        let locale = Lengua.catalogo.etiqueta()
        guard let id = c.almacen.nucleo.mesa(locale: locale).convertirMensaje(chat: c.chat, mensaje: m.id, locale: locale) else {
            c.avisar(Lengua.t("col-anadir-error"))
            return
        }
        ModeloMesa.alAbrir = id
        Navegacion.compartida.abrirFuncion(.mesa)
    }

    static func elegir(_ m: MensajeChat, _ c: ChatAbierto) {
        let mesa = c.almacen.nucleo.mesa(locale: Lengua.catalogo.etiqueta())
        let destinos = mesa.destinosDeMensaje()
        guard !destinos.isEmpty else {
            c.avisar(Lengua.t("col-anadir-ninguna"))
            return
        }
        let hoja = UIHostingController(rootView: HojaDeDestinos(destinos: destinos) { base, plantilla in
            let ok = mesa.anadirMensaje(chat: c.chat, mensaje: m.id, base: base.id, plantilla: plantilla)
            c.avisar(ok ? Lengua.t("col-anadir-hecho", ["d1": base.nombreVisible]) : Lengua.t("col-anadir-error"))
        })
        hoja.modalPresentationStyle = .formSheet
        hoja.sheetPresentationController?.detents = [.medium(), .large()]
        CuadrosIPad.arriba()?.present(hoja, animated: true)
    }
}

private extension DestinoDeMensajeMac {
    var nombreVisible: String { nombre.isEmpty ? Lengua.t("col-sin-nombre") : nombre }
}

private struct HojaDeDestinos: View {
    let destinos: [DestinoDeMensajeMac]
    let anadir: (_ base: DestinoDeMensajeMac, _ plantilla: String?) -> Void
    @Environment(\.dismiss) private var cerrar

    var body: some View {
        NavigationStack {
            List(destinos, id: \.id) { b in
                if b.plantillas.isEmpty {
                    Button { poner(b, nil) } label: { fila(b) }
                } else {
                    Menu {
                        Button(Lengua.t("col-anadir-sin-plantilla")) { poner(b, nil) }
                        Divider()
                        ForEach(b.plantillas, id: \.id) { p in
                            Button(Lengua.t("col-anadir-plantilla", ["d1": p.nombre])) { poner(b, p.id) }
                        }
                    } label: { fila(b) }
                }
            }
            .buttonStyle(.plain)
            .navigationTitle(Lengua.t("col-anadir-titulo"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(Lengua.t("col-win-cancelar")) { cerrar() } }
            }
        }
    }

    private func poner(_ b: DestinoDeMensajeMac, _ plantilla: String?) {
        anadir(b, plantilla)
        cerrar()
    }

    private func fila(_ b: DestinoDeMensajeMac) -> some View {
        HStack(spacing: 10) {
            IconoDeColeccion(icono: b.icono)
            Text(b.nombreVisible).foregroundStyle(Paleta.v2.texto).lineLimit(1)
            Spacer(minLength: 0)
        }
        .frame(minHeight: 36)
        .contentShape(Rectangle())
    }
}
