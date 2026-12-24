// **Las listas de los visores**: los marcadores y los marcos puestos, cada
// uno en su fila, para ir a el (un toque) o quitarlo (la papelera, con
// «Deshacer» unos segundos). Salen abajo con el boton del riel pulsado y se
// van con el mismo boton: ni ✕ ni otra forma de cerrarlas.
//
// Una sola pieza para el plano, el 3D, el lienzo y los lectores
// (`ListaDelVisor`), y la tira de emoticonos para poner un marcador
// (`PanelDeMarcadores`).

import PixPinCore
import SwiftUI
import UIKit

/// Una fila: su numero (o su emoticono) y como se llama.
struct FilaDeVisor: Identifiable, Equatable {
    let id: String
    let insignia: String
    let titulo: String

    /// La insignia de un marcador: el emoticono con que se puso (su nombre en
    /// los planos y el 3D, como Android) o, si no lo tiene, el 📍.
    static func emoji(de nombre: String) -> String {
        let n = nombre.trimmingCharacters(in: .whitespaces)
        let vale = !n.isEmpty && n.count <= 4 && !n.contains { $0.isLetter || $0.isNumber }
        return vale ? n : "📍"
    }
}

/// **La lista**, en su cristal: con mas de cuatro filas se desliza.
struct ListaDelVisor: View {
    let filas: [FilaDeVisor]
    /// Los marcos llevan su numero en un cuadro azul; los marcadores, su
    /// emoticono tal cual.
    var numeros = false
    /// «Marco quitado», «Marcador quitado».
    let quitado: String
    let ir: (Int) -> Void
    /// Quita la fila y da con que devolverla (nil: no hay vuelta).
    let quitar: (Int) -> (() -> Void)?

    @State private var pendiente: (devolver: () -> Void, turno: Int)?
    @State private var turno = 0
    @Environment(\.horizontalSizeClass) private var clase
    @Environment(\.colorScheme) private var esquema
    @ObservedObject private var noche = ModoNoche.compartido
    static let altoFila: CGFloat = 46

    var body: some View {
        if !filas.isEmpty || pendiente != nil {
            VStack(spacing: 0) {
                if !filas.isEmpty {
                    ScrollView(.vertical) {
                        VStack(spacing: 0) {
                            ForEach(Array(filas.enumerated()), id: \.element.id) { i, f in
                                fila(f, i)
                                if i + 1 < filas.count { Divider().padding(.leading, 52) }
                            }
                        }
                    }
                    .scrollBounceBehavior(.basedOnSize)
                    .frame(height: min(CGFloat(filas.count), 4.5) * Self.altoFila)
                }
                if let p = pendiente {
                    if !filas.isEmpty { Divider() }
                    HStack {
                        Text(quitado).font(.footnote).foregroundStyle(.secondary)
                        Spacer(minLength: 8)
                        Button("Deshacer") {
                            p.devolver()
                            pendiente = nil
                        }
                        .font(.footnote.weight(.semibold))
                        .buttonStyle(.borderless)
                    }
                    .padding(.horizontal, 14)
                    .frame(height: 38)
                }
            }
            // En el iPhone, a la izquierda: a la derecha va el riel.
            .frame(maxWidth: clase == .compact ? 280 : 360)
            .cristal(RoundedRectangle(cornerRadius: 20))
            // Con el visor de noche, oscura como el: un cristal de este
            // tamano no se adapta solo a lo que tiene detras.
            .environment(\.colorScheme, noche.activo ? .dark : esquema)
            .frame(maxWidth: clase == .compact ? .infinity : nil, alignment: .leading)
        }
    }

    private func fila(_ f: FilaDeVisor, _ i: Int) -> some View {
        HStack(spacing: 0) {
            Button { ir(i) } label: {
                HStack(spacing: 12) {
                    if numeros {
                        Text(f.insignia).font(.system(size: 13, weight: .semibold)).foregroundStyle(.white)
                            .minimumScaleFactor(0.6)
                            .frame(width: 26, height: 26)
                            .background(RoundedRectangle(cornerRadius: 7).fill(Color(uiColor: PintarMarcos.azul)))
                    } else {
                        Text(f.insignia).font(.system(size: 20)).frame(width: 26)
                    }
                    Text(f.titulo).font(.callout).foregroundStyle(Color.primary).lineLimit(1)
                    Spacer(minLength: 0)
                }
                .padding(.leading, 14)
                .frame(maxHeight: .infinity)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityHint("Ir ahí")
            Button { borrar(i) } label: {
                Image(systemName: "trash").font(.system(size: 15)).foregroundStyle(Paleta.v2.rojo)
                    .frame(width: 48)
                    .frame(maxHeight: .infinity)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Quitar \(f.titulo)")
        }
        .frame(height: Self.altoFila)
    }

    private func borrar(_ i: Int) {
        let devolver = quitar(i)
        turno += 1
        let t = turno
        pendiente = devolver.map { ($0, t) }
        guard devolver != nil else { return }
        Task { @MainActor in
            try? await Task.sleep(nanoseconds: 5_000_000_000)
            if pendiente?.turno == t { pendiente = nil }
        }
    }
}

/// **El panel de los marcadores**: los que hay y, debajo, la tira de
/// emoticonos: tocar uno pone un marcador donde se esta.
struct PanelDeMarcadores: View {
    let filas: [FilaDeVisor]
    let ir: (Int) -> Void
    let quitar: (Int) -> (() -> Void)?
    let poner: (String) -> Void
    /// Con el verde delante: «leer desde aquí» (los que se escuchan).
    var conVerde = false

    var body: some View {
        VStack(spacing: 8) {
            ListaDelVisor(filas: filas, quitado: "Marcador quitado", ir: ir, quitar: quitar)
            TiraEmojisMarca(elegir: poner, conVerde: conVerde)
        }
        .padding(.horizontal, 12)
    }
}
