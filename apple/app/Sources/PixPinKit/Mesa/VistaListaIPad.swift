// **La vista Lista de la Mesa** (Windows efa14bd2, Mac 0f8c2a80): una fila
// por elemento con su codigo y su titulo, y hasta tres propiedades (a la
// derecha en el iPad, debajo en el iPhone); grupos y subgrupos plegables con
// su recuento y un «+» que anade la fila con lo que fija el grupo. El modelo
// es `MesaMac.lista`, del nucleo.

import PixPinCore
import SwiftUI

struct VistaListaIPad: View {
    let lista: ListaMac
    let t: TablaMac
    @ObservedObject var m: ModeloMesa
    /// Corregir el titulo de una fila (el mismo cuadro que en la tabla).
    let corregir: (_ fila: String) -> Void
    @Environment(\.horizontalSizeClass) private var clase

    var body: some View {
        List {
            ForEach(lista.grupos, id: \.clave) { g in
                Section {
                    if !g.plegado { cuerpo(g) }
                } header: {
                    if lista.agrupada {
                        cabecera(g.etiqueta, total: g.total, color: g.color, plegado: g.plegado,
                                 // Con subgrupos, el «+» va en cada uno.
                                 anadir: lista.subagrupada ? nil : (grupo: g.clave, subgrupo: g.subgrupos.first?.clave ?? "")) {
                            m.plegarGrupo(nivel: 0, clave: g.clave)
                        }
                    }
                }
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .scrollDismissesKeyboard(.interactively)
        .frame(maxHeight: .infinity)
    }

    private func cuerpo(_ g: GrupoListaMac) -> some View {
        ForEach(g.subgrupos, id: \.clave) { s in
            if lista.subagrupada {
                cabecera(s.etiqueta, total: UInt32(s.filas.count), color: nil, plegado: s.plegado,
                         anadir: (grupo: g.clave, subgrupo: s.clave)) {
                    m.plegarGrupo(nivel: 1, clave: s.clave)
                }
                .padding(.leading, 12)
                .listRowBackground(Color.clear)
            }
            if !s.plegado {
                ForEach(s.filas, id: \.id) { f in fila(f) }
            }
        }
    }

    private func cabecera(_ etiqueta: String, total: UInt32, color: String?, plegado: Bool,
                          anadir: (grupo: String, subgrupo: String)?, plegar: @escaping () -> Void) -> some View {
        HStack(spacing: 0) {
            Button(action: plegar) {
                HStack(spacing: 8) {
                    Image(systemName: "chevron.right")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(Paleta.v2.gris)
                        .rotationEffect(.degrees(plegado ? 0 : 90))
                    if let color { Circle().fill(ModeloMesa.color(color)).frame(width: 9, height: 9) }
                    Text(etiqueta).font(.system(size: 15, weight: .semibold)).foregroundStyle(Paleta.v2.texto).lineLimit(1)
                    Text("\(total)").font(.system(size: 13)).foregroundStyle(Paleta.v2.gris).monospacedDigit()
                    Spacer(minLength: 0)
                }
                .frame(minHeight: 40)
                .contentShape(Rectangle())
            }
            .accessibilityValue("\(total)")
            if let anadir, !t.soloLectura {
                Button {
                    CuadrosIPad.pedirTexto(etiqueta, pista: Lengua.t("col-nueva-fila")) { titulo in
                        guard let titulo else { return }
                        m.nuevaFilaEn(grupo: anadir.grupo, subgrupo: anadir.subgrupo, titulo: titulo)
                    }
                } label: {
                    Image(systemName: "plus").foregroundStyle(Paleta.v2.gris)
                        .frame(width: 40, height: 40)
                        .contentShape(Rectangle())
                }
                .accessibilityLabel(Lengua.t("col-nueva-fila"))
            }
        }
        .buttonStyle(.plain)
        .textCase(nil)
    }

    private func fila(_ f: FilaListaMac) -> some View {
        let valores = Array(zip(lista.mostrar, f.valores)).filter { !$0.1.isEmpty }
        return Button { corregir(f.id) } label: {
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 8) {
                    if let c = f.codigo {
                        Text(c)
                            .font(.system(size: 12, design: .monospaced))
                            .foregroundStyle(Paleta.v2.cuerpo)
                            .padding(.horizontal, 6).padding(.vertical, 2)
                            .background(Paleta.v2.caja, in: RoundedRectangle(cornerRadius: 5))
                    }
                    Text(f.titulo.isEmpty ? Lengua.t("col-fmt-sin-titulo") : f.titulo)
                        .font(.system(size: 16))
                        .foregroundStyle(f.titulo.isEmpty ? Paleta.v2.gris : Paleta.v2.texto)
                        .lineLimit(clase == .compact ? 2 : 1)
                    Spacer(minLength: 0)
                    if clase != .compact {
                        ForEach(Array(zip(lista.mostrar, f.valores).enumerated()), id: \.offset) { _, par in
                            Text(par.1)
                                .font(.system(size: 13.5))
                                .foregroundStyle(Paleta.v2.gris)
                                .lineLimit(1)
                                .frame(width: 110, alignment: .trailing)
                                .accessibilityLabel("\(par.0): \(par.1)")
                        }
                    }
                }
                if clase == .compact, !valores.isEmpty {
                    Text(valores.map(\.1).joined(separator: " · "))
                        .font(.system(size: 13))
                        .foregroundStyle(Paleta.v2.gris)
                        .lineLimit(1)
                        .accessibilityLabel(valores.map { "\($0.0): \($0.1)" }.joined(separator: ", "))
                }
            }
            .frame(maxWidth: .infinity, minHeight: 34, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(t.soloLectura)
        .listRowBackground(Color.clear)
        .swipeActions(edge: .trailing) {
            if !t.soloLectura {
                Button(role: .destructive) { m.borrar(f.id) } label: { Label(Lengua.t("col-win-borrar"), systemImage: "trash") }
            }
        }
    }
}

extension ModeloMesa {
    /// La vista Lista de la coleccion abierta (con lo buscado).
    var lista: ListaMac? { elegida.flatMap { mesa.lista(id: $0, locale: Lengua.catalogo.etiqueta()) } }

    func plegarGrupo(nivel: UInt8, clave: String) {
        cambiar { mesa.plegarGrupo(id: $0, nivel: nivel, clave: clave) }
    }

    func nuevaFilaEn(grupo: String, subgrupo: String, titulo: String) {
        cambiar { mesa.nuevaFilaEn(id: $0, grupo: grupo, subgrupo: subgrupo, titulo: titulo) }
    }
}
