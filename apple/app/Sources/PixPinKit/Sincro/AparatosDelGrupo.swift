// «Aparatos del grupo» (Windows 0.25.18 y 0.25.20, `aparatos_ui.rs`;
// Android 0.284): cuando se vio cada uno desde este Mac, «Quitar del grupo»
// con confirmacion, «Quitar los que no se usan» (los de 30 dias o mas,
// marcados para revisar) y «Quitar duplicados» (las conexiones viejas de una
// app que se volvio a emparejar). La logica es de
// `pindesk_sincro::quitar_aparatos`.

import Foundation
import PixPinCore
import SwiftUI

struct HojaAparatosDelGrupo: View {
    let nucleo: Nucleo
    @Environment(\.dismiss) private var cerrar
    @State private var aparatos: [AparatoDelGrupo] = []
    /// Lo marcado en «Quitar los que no se usan»; `nil` fuera de ese modo.
    @State private var marcados: Set<String>?
    @State private var preguntando: AparatoDelGrupo?
    @State private var preguntandoDuplicados = false
    @State private var aviso: String?

    private var duplicados: [String] { aparatos.filter(\.duplicado).map(\.id) }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(Lengua.t(marcados == nil ? "qa-gestionar" : "qa-sin-uso")).font(.headline)
                Spacer()
                Button(Lengua.t("pin-cerrar")) { cerrar() }.keyboardShortcut(.cancelAction)
            }
            .padding(14)
            Divider()
            if aparatos.isEmpty {
                Spacer()
                Text(Lengua.t("qa-sin-otros")).foregroundStyle(.secondary).frame(maxWidth: .infinity)
                Spacer()
            } else {
                if marcados != nil {
                    let n = aparatos.filter(\.sinUso).count
                    Text(n == 0 ? Lengua.t("qa-sin-uso-ninguno", ["dias": Int(nucleo.diasSinUso())])
                         : Lengua.t("qa-sin-uso-texto", ["dias": Int(nucleo.diasSinUso())]))
                        .font(.caption).foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(.horizontal, 14).padding(.top, 8)
                } else if !duplicados.isEmpty {
                    Text(Lengua.t("qa-duplicados-texto", ["n": duplicados.count]))
                        .font(.caption).foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(.horizontal, 14).padding(.top, 8)
                }
                List(aparatos, id: \.id) { a in fila(a) }
            }
            Divider()
            // En el iPhone los botones no caben en una fila: se apilan.
            ViewThatFits(in: .horizontal) {
                HStack {
                    if let aviso { Text(aviso).font(.caption).foregroundStyle(.secondary) }
                    Spacer()
                    botonesDelPie
                }
                VStack(alignment: .trailing, spacing: 8) {
                    if let aviso { Text(aviso).font(.caption).foregroundStyle(.secondary) }
                    botonesDelPie
                }
            }
            .padding(12)
        }
        // En el iPhone ocupa la pantalla; en el iPad, la hoja de siempre.
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .presentationDetents([.large])
        .onAppear(perform: releer)
        .confirmationDialog(Lengua.t("qa-quitar-titulo", ["nombre": preguntando?.nombre ?? ""]),
                            isPresented: Binding(get: { preguntando != nil }, set: { if !$0 { preguntando = nil } })) {
            Button(Lengua.t("qa-quitar-si"), role: .destructive) {
                if let a = preguntando { quitar([a.id]) }
                preguntando = nil
            }
        } message: {
            Text(Lengua.t("qa-quitar-texto"))
        }
        .confirmationDialog(Lengua.t("qa-duplicados-titulo", ["n": duplicados.count]),
                            isPresented: $preguntandoDuplicados) {
            Button(Lengua.t("qa-quitar-si"), role: .destructive) { quitar(duplicados) }
        } message: {
            Text(Lengua.t("qa-duplicados-confirmar"))
        }
    }

    @ViewBuilder private var botonesDelPie: some View {
        if let m = marcados {
            Button(Lengua.t("confirmar-cancelar")) { marcados = nil }
            Button(Lengua.t("qa-quitar-marcados", ["n": m.count])) {
                quitar(Array(m))
                marcados = nil
            }
            .disabled(m.isEmpty)
        } else {
            if !duplicados.isEmpty {
                Button(Lengua.t("qa-quitar-duplicados", ["n": duplicados.count])) { preguntandoDuplicados = true }
            }
            Button(Lengua.t("qa-sin-uso")) {
                marcados = Set(aparatos.filter(\.sinUso).map(\.id))
            }
            .disabled(aparatos.isEmpty)
        }
    }

    private func fila(_ a: AparatoDelGrupo) -> some View {
        HStack(spacing: 10) {
            if let m = marcados {
                // La casilla (`.checkbox` es solo del Mac).
                Button {
                    var n = m
                    if n.contains(a.id) { n.remove(a.id) } else { n.insert(a.id) }
                    marcados = n
                } label: {
                    Image(systemName: m.contains(a.id) ? "checkmark.square.fill" : "square")
                        .font(.title3)
                        .foregroundStyle(m.contains(a.id) ? Color.accentColor : Color.secondary)
                        .frame(minWidth: 32, minHeight: 32)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
            Image(systemName: HojaAparatosDelGrupo.icono(a.tipo)).frame(width: 20)
            VStack(alignment: .leading, spacing: 2) {
                Text(a.nombre.isEmpty ? Lengua.t("qa-tipo-desconocido") : a.nombre).lineLimit(1)
                Text(a.duplicado ? Lengua.t("qa-duplicado", ["visto": HojaAparatosDelGrupo.visto(a)])
                     : Lengua.t("qa-tipo-y-visto", ["tipo": HojaAparatosDelGrupo.tipo(a.tipo),
                                                    "visto": HojaAparatosDelGrupo.visto(a)]))
                    .font(.caption)
                    .foregroundStyle(a.duplicado || a.sinUso ? Color.orange : Color.secondary)
            }
            Spacer(minLength: 0)
            if marcados == nil {
                Button(Lengua.t("qa-quitar-si")) { preguntando = a }
                    .buttonStyle(.borderless)
            }
        }
    }

    private func releer() {
        aparatos = (try? nucleo.aparatosDelGrupo()) ?? []
    }

    private func quitar(_ ids: [String]) {
        do {
            let n = try nucleo.quitarDelGrupo(ids: ids)
            aviso = Lengua.t("qa-quitados", ["n": Int(n)])
        } catch {
            aviso = textoDeError(error)
        }
        releer()
    }

    static func icono(_ tipo: String) -> String {
        switch tipo {
        case "movil": "iphone"
        case "tableta": "ipad"
        case "pc": "desktopcomputer"
        default: "questionmark.circle"
        }
    }

    static func tipo(_ tipo: String) -> String {
        switch tipo {
        case "movil": Lengua.t("qa-tipo-movil")
        case "tableta": Lengua.t("qa-tipo-tableta")
        case "pc": Lengua.t("qa-tipo-pc")
        default: Lengua.t("qa-tipo-desconocido")
        }
    }

    static func visto(_ a: AparatoDelGrupo) -> String {
        switch a.dias {
        case ..<0: Lengua.t("qa-visto-nunca")
        case 0: Lengua.t("qa-visto-hoy")
        case 1: Lengua.t("qa-visto-ayer")
        default: Lengua.t("qa-visto-hace-dias", ["n": Int(a.dias)])
        }
    }
}
