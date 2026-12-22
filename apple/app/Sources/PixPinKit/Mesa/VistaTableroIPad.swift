// **La vista Tablero de la Mesa** (Windows 169182ed, Mac 260ff3ff): una
// columna por grupo (con «Sin valor» siempre como destino) y sus tarjetas,
// en carriles si hay subgrupos. Arrastrar una tarjeta a otra columna, o
// entre dos, cambia su valor y su orden en un solo paso de deshacer
// (`MesaMac.mover_tarjeta`); en el iPhone, donde se ve poco mas de una
// columna, tambien se mueve desde el menu de mantener pulsada la tarjeta.

import PixPinCore
import SwiftUI

struct VistaTableroIPad: View {
    let b: ListaMac
    let t: TablaMac
    @ObservedObject var m: ModeloMesa
    let corregir: (_ fila: String) -> Void
    /// La columna o la tarjeta sobre la que se esta soltando.
    @State private var encima: String?

    var body: some View {
        if b.agrupada {
            ScrollView(.horizontal) {
                HStack(alignment: .top, spacing: 10) {
                    ForEach(b.grupos, id: \.clave) { g in columna(g) }
                }
                .scrollTargetLayout()
                .padding(.vertical, 6)
            }
            .contentMargins(.horizontal, 16, for: .scrollContent)
            .scrollTargetBehavior(.viewAligned)
            .scrollIndicators(.hidden)
            .frame(maxHeight: .infinity)
        } else {
            VStack(spacing: 12) {
                Text(Lengua.t("col-tb-sin-agrupar"))
                    .foregroundStyle(Paleta.v2.gris)
                    .multilineTextAlignment(.center)
                if !t.soloLectura {
                    Menu(Lengua.t("col-ver-agrupar")) {
                        ForEach(t.propiedades.filter(\.agrupable), id: \.id) { p in
                            Button(p.nombre) { m.agrupar(p.id) }
                        }
                    }
                }
            }
            .padding(32)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    private func columna(_ g: GrupoListaMac) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            CabeceraDeGrupo(etiqueta: g.etiqueta, total: Int(g.total), color: g.color, plegado: g.plegado,
                            anadir: t.soloLectura ? nil : {
                                m.nuevaFilaEn(grupo: g.clave, subgrupo: g.subgrupos.first?.clave ?? "", titulo: $0)
                            }) {
                m.plegarGrupo(nivel: 0, clave: g.clave)
            }
            if !g.plegado {
                ScrollView(.vertical) {
                    LazyVStack(alignment: .leading, spacing: 8) {
                        ForEach(g.subgrupos, id: \.clave) { l in
                            if b.subagrupada {
                                Text(l.etiqueta).font(.system(size: 12, weight: .semibold)).foregroundStyle(Paleta.v2.gris)
                                    .padding(.top, 4)
                            }
                            ForEach(Array(l.filas.enumerated()), id: \.element.id) { i, f in
                                tarjeta(f, de: g, carril: l.clave)
                                    .dropDestination(for: String.self) { filas, _ in
                                        soltar(filas, en: g.clave, carril: l.clave, indice: i)
                                    } isTargeted: { senalar(f.id, $0) }
                            }
                            if l.filas.isEmpty, b.subagrupada {
                                Color.clear.frame(height: 30)
                                    .contentShape(Rectangle())
                                    .dropDestination(for: String.self) { filas, _ in
                                        soltar(filas, en: g.clave, carril: l.clave, indice: 0)
                                    }
                            }
                        }
                    }
                    .padding(.bottom, 8)
                }
                .scrollIndicators(.hidden)
            }
        }
        .padding(.horizontal, 8)
        .frame(width: 256, alignment: .top)
        .frame(maxHeight: .infinity, alignment: .top)
        .background(encima == "col " + g.clave ? Paleta.v2.acento.opacity(0.15) : Paleta.v2.caja,
                    in: RoundedRectangle(cornerRadius: 14))
        .contentShape(Rectangle())
        // Fuera de una tarjeta: al final del primer carril.
        .dropDestination(for: String.self) { filas, _ in
            soltar(filas, en: g.clave, carril: g.subgrupos.first?.clave ?? "", indice: g.subgrupos.first?.filas.count ?? 0)
        } isTargeted: { senalar("col " + g.clave, $0) }
    }

    private func senalar(_ sitio: String, _ dentro: Bool) {
        if dentro { encima = sitio } else if encima == sitio { encima = nil }
    }

    private func soltar(_ filas: [String], en columna: String, carril: String, indice: Int) -> Bool {
        encima = nil
        guard !t.soloLectura, let f = filas.first else { return false }
        m.moverTarjeta(f, columna: columna, carril: carril, indice: indice)
        return true
    }

    @ViewBuilder
    private func tarjeta(_ f: FilaListaMac, de g: GrupoListaMac, carril: String) -> some View {
        if t.soloLectura {
            cara(f)
        } else {
            Button { corregir(f.id) } label: { cara(f) }
                .buttonStyle(.plain)
                .draggable(f.id)
                .contextMenu {
                    ForEach(b.grupos.filter { $0.clave != g.clave }, id: \.clave) { a in
                        Button(Lengua.t("col-mover-a-grupo", ["d1": a.etiqueta])) {
                            let l = a.subgrupos.first { $0.clave == carril } ?? a.subgrupos.first
                            m.moverTarjeta(f.id, columna: a.clave, carril: l?.clave ?? carril, indice: l?.filas.count ?? 0)
                        }
                    }
                    Divider()
                    BotonHistorial(fila: f.id, titulo: f.titulo, m: m)
                    Button(role: .destructive) { m.borrar(f.id) } label: { Label(Lengua.t("col-win-borrar"), systemImage: "trash") }
                }
        }
    }

    private func cara(_ f: FilaListaMac) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            if let c = f.codigo {
                Text(c).font(.system(size: 11, design: .monospaced)).foregroundStyle(Paleta.v2.gris).lineLimit(1)
            }
            Text(f.titulo.isEmpty ? Lengua.t("col-fmt-sin-titulo") : f.titulo)
                .font(.system(size: 15))
                .foregroundStyle(f.titulo.isEmpty ? Paleta.v2.gris : Paleta.v2.texto)
                .lineLimit(3)
            ForEach(Array(zip(b.mostrar, f.valores).enumerated()), id: \.offset) { _, par in
                if !par.1.isEmpty {
                    Text(par.1)
                        .font(.system(size: 12.5))
                        .foregroundStyle(Paleta.v2.gris)
                        .lineLimit(1)
                        .accessibilityLabel("\(par.0): \(par.1)")
                }
            }
        }
        .multilineTextAlignment(.leading)
        .padding(10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Paleta.v2.tarjeta, in: RoundedRectangle(cornerRadius: 10))
        .overlay(alignment: .top) {
            if encima == f.id { Paleta.v2.acento.frame(height: 3).clipShape(Capsule()).offset(y: -5) }
        }
        .contentShape(Rectangle())
    }
}

extension ModeloMesa {
    /// El Tablero de la coleccion abierta (con lo buscado).
    var tablero: ListaMac? { elegida.flatMap { mesa.tablero(id: $0, locale: Lengua.catalogo.etiqueta()) } }

    func moverTarjeta(_ fila: String, columna: String, carril: String, indice: Int) {
        cambiar { mesa.moverTarjeta(id: $0, fila: fila, columna: columna, carril: carril, indice: UInt32(indice)) }
    }
}
