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
    /// Donde esta, a la derecha: «pág. 3».
    var detalle = ""
    /// Como lo llamo quien lo puso (vacio, sin nombre).
    var nombre = ""
    /// No se le puede cambiar el nombre (el verde de la voz).
    var fijo = false

    /// **La fila de un marcador**: lo que guarda (`emoji`, con su nombre si
    /// lo tiene) y donde esta. Con nombre, el sitio va a la derecha.
    static func marcador(_ id: String, _ emoji: String, sitio: String) -> FilaDeVisor {
        var (e, n) = NombreDeMarca.partes(emoji)
        // Los de los planos del PC llevaban el nombre en vez del emoticono.
        if n.isEmpty, e.contains(where: \.isLetter) { (e, n) = ("📍", e) }
        return FilaDeVisor(id: id, insignia: Self.emoji(de: e), titulo: n.isEmpty ? sitio : n,
                           detalle: n.isEmpty ? "" : sitio, nombre: n, fijo: e == VozAlta.emojiDeVoz)
    }

    /// La insignia de un marcador: el emoticono con que se puso (su nombre en
    /// los planos y el 3D, como Android) o, si no lo tiene, el 📍.
    static func emoji(de nombre: String) -> String {
        let n = nombre.trimmingCharacters(in: .whitespaces)
        let vale = !n.isEmpty && n.count <= 4 && !n.contains { $0.isLetter || $0.isNumber }
        return vale ? n : "📍"
    }
}

/// **El nombre de un marcador**: va con su emoticono, en lo mismo que se
/// guarda y viaja (`marcas::SEPARA_EL_NOMBRE`, Rust).
enum NombreDeMarca {
    static func partes(_ emoji: String) -> (emoji: String, nombre: String) {
        let p = partesDeMarca(emoji: emoji)
        return (p.first ?? emoji, p.count > 1 ? p[1] : "")
    }

    static func poner(_ nombre: String, a emoji: String) -> String {
        marcaConNombre(emoji: FilaDeVisor.emoji(de: partes(emoji).emoji), nombre: nombre)
    }

    /// En que orden salen las filas: como vienen (por donde estan) o por su
    /// nombre, con los que no tienen detras. «Tema 2» va antes que «Tema 10».
    static func orden(_ filas: [FilaDeVisor], porNombre: Bool) -> [Int] {
        guard porNombre else { return Array(filas.indices) }
        return filas.indices.sorted { a, b in
            let (x, y) = (filas[a].nombre, filas[b].nombre)
            if x.isEmpty != y.isEmpty { return y.isEmpty }
            let c = x.localizedStandardCompare(y)
            return c == .orderedSame ? a < b : c == .orderedAscending
        }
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
    /// Les pone nombre (los marcadores): cada fila lleva «⋯» en vez de la
    /// papelera, con cambiarlo, ordenar y quitar.
    var nombrar: ((Int, String) -> Void)?

    @AppStorage("pindesk-marcadores-por-nombre") private var porNombre = false
    /// A cual se le esta cambiando el nombre.
    @State private var nombrando: Int?
    @State private var escrito = ""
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
                            let orden = NombreDeMarca.orden(filas, porNombre: porNombre && nombrar != nil)
                            ForEach(Array(orden.enumerated()), id: \.element) { n, i in
                                fila(filas[i], i)
                                if n + 1 < filas.count { Divider().padding(.leading, 52) }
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
            .alert("Nombre del marcador", isPresented: Binding(get: { nombrando != nil }, set: { if !$0 { nombrando = nil } })) {
                TextField("Nombre", text: $escrito)
                Button("Guardar") { if let i = nombrando { nombrar?(i, escrito) } }
                Button("Cancelar", role: .cancel) {}
            }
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
                    if !f.detalle.isEmpty {
                        Text(f.detalle).font(.footnote).foregroundStyle(.secondary).lineLimit(1).fixedSize()
                    }
                }
                .padding(.leading, 14)
                .frame(maxHeight: .infinity)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityHint("Ir ahí")
            if nombrar != nil {
                Menu {
                    if !f.fijo {
                        Button("Cambiar el nombre", systemImage: "pencil") {
                            escrito = f.nombre
                            nombrando = i
                        }
                    }
                    if filas.count > 1 {
                        Picker("Ordenar", selection: $porNombre) {
                            Text("Por su sitio").tag(false)
                            Text("Por nombre").tag(true)
                        }
                    }
                    Button("Quitar", systemImage: "trash", role: .destructive) { borrar(i) }
                } label: {
                    Image(systemName: "ellipsis").font(.system(size: 15, weight: .semibold)).foregroundStyle(.secondary)
                        .frame(width: 44)
                        .frame(maxHeight: .infinity)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Opciones de \(f.titulo)")
            } else {
            Button { borrar(i) } label: {
                Image(systemName: "trash").font(.system(size: 15)).foregroundStyle(Paleta.v2.rojo)
                    .frame(width: 48)
                    .frame(maxHeight: .infinity)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Quitar \(f.titulo)")
            }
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
    var nombrar: ((Int, String) -> Void)?
    let poner: (String) -> Void
    /// Con el verde delante: «leer desde aquí» (los que se escuchan).
    var conVerde = false

    var body: some View {
        VStack(spacing: 8) {
            ListaDelVisor(filas: filas, quitado: "Marcador quitado", ir: ir, quitar: quitar, nombrar: nombrar)
            TiraEmojisMarca(elegir: poner, conVerde: conVerde)
        }
        .padding(.horizontal, 12)
    }
}
