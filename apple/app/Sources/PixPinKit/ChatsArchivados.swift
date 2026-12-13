// Chats archivados (Windows 0.25.21, `ventana_chat/archivados.rs`; Android
// 0.286): la fila «Archivados · N» al pie de la lista y su hoja. Cada chat
// con sus mensajes, su tamano y cuando se archivo; las casillas eligen
// varios y «Desarchivar (N)» los devuelve tal cual. Pulsar uno lo ensena en
// solo lectura. El trabajo lo hace el nucleo
// (`pindesk_proyecto::chats_archivados`).

import Foundation
import PixPinCore
import SwiftUI

/// «Archivados · N», discreta, como en Telegram y en el movil.
struct FilaArchivados: View {
    let n: Int
    let abrir: () -> Void
    @State private var encima = false

    var body: some View {
        Button(action: abrir) {
            HStack(spacing: 10) {
                Image(systemName: "archivebox")
                    .frame(width: 20)
                Text(Lengua.t("arc-archivados-n", ["n": n]))
                Spacer(minLength: 0)
            }
            .font(.callout)
            .foregroundStyle(.secondary)
            .padding(.horizontal, 18)
            .padding(.vertical, 10)
            .background(encima ? Color.primary.opacity(0.06) : Color.clear)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { encima = $0 }
    }
}

/// La hoja «Chats archivados».
struct HojaArchivados: View {
    let almacen: Almacen
    /// El aviso que dejar en la lista al acabar.
    let avisar: (String) -> Void
    @Environment(\.dismiss) private var cerrar
    @State private var chats: [ChatArchivadoMac] = []
    @State private var elegidos: Set<String> = []
    @State private var viendo: ChatArchivadoMac?
    @State private var trabajando = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                if viendo != nil {
                    Button { viendo = nil } label: { Image(systemName: "chevron.left") }
                        .buttonStyle(.borderless)
                }
                Text(viendo?.nombre ?? Lengua.t("arc-titulo")).font(.headline)
                Spacer()
                Button(Lengua.t("pin-cerrar")) { cerrar() }
                    .keyboardShortcut(.cancelAction)
            }
            .padding(14)
            Divider()
            if let c = viendo {
                SoloLectura(almacen: almacen, chat: c)
                Divider()
                HStack {
                    Spacer()
                    Button(Lengua.t("arc-desarchivar")) { desarchivar([c.id]) }
                        .disabled(trabajando)
                }
                .padding(12)
            } else {
                lista
            }
        }
        // En el iPhone ocupa la pantalla; en el iPad, la hoja de siempre.
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .presentationDetents([.large])
        .onAppear { chats = almacen.nucleo.chatsArchivados() }
    }

    @ViewBuilder private var lista: some View {
        Text(Lengua.t("arc-explicacion"))
            .font(.caption).foregroundStyle(.secondary)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, 14).padding(.vertical, 8)
        if chats.isEmpty {
            Spacer()
            Text(Lengua.t("arc-vacio")).foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
                .frame(maxWidth: .infinity)
                .padding()
            Spacer()
        } else {
            List(chats, id: \.id) { c in
                HStack(spacing: 10) {
                    // La casilla (`.checkbox` es solo del Mac).
                    Button {
                        if elegidos.contains(c.id) { elegidos.remove(c.id) } else { elegidos.insert(c.id) }
                    } label: {
                        Image(systemName: elegidos.contains(c.id) ? "checkmark.square.fill" : "square")
                            .font(.title3)
                            .foregroundStyle(elegidos.contains(c.id) ? Color.accentColor : Color.secondary)
                            .frame(minWidth: 32, minHeight: 32)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(Lengua.t("arc-seleccionar-chat", ["nombre": c.nombre]))
                    VStack(alignment: .leading, spacing: 2) {
                        Text(c.nombre).lineLimit(1)
                        Text(HojaArchivados.detalle(c)).font(.caption).foregroundStyle(.secondary)
                    }
                    Spacer(minLength: 0)
                }
                .contentShape(Rectangle())
                .onTapGesture { viendo = c }
            }
            Divider()
            HStack {
                Text(Lengua.t("arc-tamano-total", [
                    "n": chats.count,
                    "tamano": HojaArchivados.tamano(chats.reduce(0) { $0 + $1.bytes }),
                ]))
                .font(.caption).foregroundStyle(.secondary)
                Spacer()
                Button(Lengua.t("arc-desarchivar-n", ["n": elegidos.count])) { desarchivar(Array(elegidos)) }
                    .disabled(elegidos.isEmpty || trabajando)
            }
            .padding(12)
        }
    }

    private func desarchivar(_ ids: [String]) {
        trabajando = true
        Task {
            let aviso = await almacen.desarchivar(ids)
            trabajando = false
            avisar(aviso)
            cerrar()
        }
    }

    static func tamano(_ bytes: Int64) -> String {
        ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file)
    }

    /// «Mensajes: 12 · 3 MB · archivado el 12 dic 2026».
    static func detalle(_ c: ChatArchivadoMac) -> String {
        let fecha = Date(timeIntervalSince1970: Double(c.archivadoMs) / 1000)
            .formatted(date: .abbreviated, time: .omitted)
        if c.bytes > 0 {
            return Lengua.t("arc-detalle", ["n": Int(c.mensajes), "tamano": tamano(c.bytes), "fecha": fecha])
        }
        return Lengua.t("arc-detalle-sin-archivos", ["n": Int(c.mensajes), "fecha": fecha])
    }
}

/// Un chat archivado en solo lectura: su texto y el nombre de sus adjuntos.
private struct SoloLectura: View {
    let almacen: Almacen
    let chat: ChatArchivadoMac
    @State private var lineas: [LineaArchivada] = []

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(Lengua.t("arc-solo-lectura"))
                .font(.caption).foregroundStyle(.secondary)
                .padding(.horizontal, 14).padding(.vertical, 6)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 8) {
                    ForEach(Array(lineas.enumerated()), id: \.offset) { _, l in
                        VStack(alignment: .leading, spacing: 2) {
                            if !l.texto.isEmpty { Text(l.texto).textSelection(.enabled) }
                            if let a = l.adjunto {
                                Label(Lengua.t("arc-adjunto", ["nombre": a]), systemImage: "paperclip")
                                    .font(.caption)
                            }
                            Text(Date(timeIntervalSince1970: Double(l.cuandoMs) / 1000)
                                .formatted(date: .abbreviated, time: .shortened))
                                .font(.caption2).foregroundStyle(.secondary)
                        }
                        .padding(8)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(Color.primary.opacity(0.05), in: RoundedRectangle(cornerRadius: 8))
                    }
                }
                .padding(14)
            }
        }
        .task {
            let nucleo = almacen.nucleo
            let id = chat.chat
            lineas = await Task.detached { nucleo.mensajesArchivados(chat: id) }.value
        }
    }
}
