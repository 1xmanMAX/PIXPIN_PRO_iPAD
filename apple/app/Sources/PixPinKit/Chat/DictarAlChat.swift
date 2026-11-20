// **Dictar al chat** (Windows `ventana_chat/dictado_a_chat.rs`, la idea de
// Jev): mantener el microfono de la caja (en el Mac, clic derecho) y se
// dicta en ella. Al
// acabar, si se dijo «anota en el chat de la obra que faltan tornillos»,
// Jev **propone** anotarlo alli: la chapa «Anotar en «Obra»: faltan
// tornillos» sale encima de la caja. Aceptarla lo escribe en ese chat y lo
// quita de la caja; ✕ la quita. Sin clave de TypeSafe o con `[jev] dictado`
// apagado, el dictado es el de siempre.

import PixPinCore
import SwiftUI

@MainActor
final class DictarAlChat: ObservableObject {
    let dictado = DictadoAsistente()
    @Published private(set) var propuesta: (nota: NotaDictada, dicho: String)?
    @Published private(set) var mirando = false

    /// Empieza (o acaba) de dictar en la caja.
    func alternar(borrador: Binding<String>, chat: String, almacen: Almacen) {
        if dictado.escuchando { return dictado.parar() }
        propuesta = nil
        let antes = borrador.wrappedValue
        Task {
            await dictado.empezar(caja: antes, alTexto: { t in borrador.wrappedValue = t },
                                  alAcabar: { [weak self] t in
                                      borrador.wrappedValue = t
                                      let dicho = String(t.dropFirst(antes.count)).trimmingCharacters(in: .whitespaces)
                                      self?.mirar(dicho, antes: antes, chat: chat, almacen: almacen)
                                  })
        }
    }

    private func mirar(_ dicho: String, antes: String, chat: String, almacen: Almacen) {
        guard dicho.split(separator: " ").count >= 3 else { return }
        let nombres = almacen.chats.filter { $0.id != chat && !$0.esAsistente }.prefix(30).map(\.nombre)
        guard !nombres.isEmpty else { return }
        mirando = true
        let nucleo = almacen.nucleo
        let lista = Array(nombres)
        Task {
            let n = await Task.detached(priority: .userInitiated) {
                nucleo.jevDictadoAChat(frase: dicho, antes: antes.isEmpty ? [] : [antes], chats: lista)
            }.value
            mirando = false
            if let n { propuesta = (n, dicho) }
        }
    }

    /// Anota en el chat dicho (o en `otro`, si no se dijo) y quita de la caja
    /// lo dictado para pedirlo.
    func anotar(en otro: FichaChat? = nil, borrador: Binding<String>, almacen: Almacen) {
        guard let p = propuesta else { return }
        let destino = otro ?? almacen.chats.first { $0.nombre == p.nota.chat }
        guard let destino else { return }
        propuesta = nil
        if let r = borrador.wrappedValue.range(of: p.dicho, options: .backwards) {
            borrador.wrappedValue.removeSubrange(r)
            borrador.wrappedValue = borrador.wrappedValue.trimmingCharacters(in: .whitespacesAndNewlines)
        }
        Task { _ = await almacen.escribir(nota: p.nota.texto, en: destino.id) }
    }

    func descartar() { propuesta = nil }
}

/// La chapa encima de la caja.
struct ChapaDictado: View {
    @ObservedObject var d: DictarAlChat
    @Binding var borrador: String
    let chat: String
    let almacen: Almacen

    var body: some View {
        if let p = d.propuesta {
            HStack(spacing: 8) {
                Image(systemName: "sparkles").foregroundStyle(.tint)
                if let nombre = p.nota.chat {
                    Text("Anotar en «\(nombre)»: \(p.nota.texto)").lineLimit(1)
                    Spacer()
                    Button("Anotar") { d.anotar(borrador: $borrador, almacen: almacen) }
                        .keyboardShortcut(.defaultAction)
                } else {
                    Text("¿En qué chat anoto «\(p.nota.texto)»?").lineLimit(1)
                    Spacer()
                    Menu("Elegir chat") {
                        ForEach(almacen.chats.filter { $0.id != chat && !$0.esAsistente }, id: \.id) { c in
                            Button(c.nombre) { d.anotar(en: c, borrador: $borrador, almacen: almacen) }
                        }
                    }
                    .fixedSize()
                }
                Button { d.descartar() } label: { Image(systemName: "xmark") }.buttonStyle(.plain)
            }
            .font(.system(size: 12))
            .padding(.horizontal, 12).padding(.vertical, 6)
            .background(.regularMaterial, in: Capsule())
            .padding(.horizontal, 12)
        } else if d.dictado.escuchando || d.mirando {
            HStack(spacing: 6) {
                Image(systemName: d.dictado.escuchando ? "mic.fill" : "sparkles").foregroundStyle(.red)
                Text(d.dictado.escuchando ? Lengua.t("agente-escucho") : Lengua.t("agente-pensando"))
            }
            .font(.system(size: 12)).foregroundStyle(.secondary)
            .padding(.horizontal, 12).padding(.vertical, 4)
        }
    }
}
