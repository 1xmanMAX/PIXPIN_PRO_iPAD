// **Las acciones de un boton** (Windows 045e1991, Mac dec57f40): copia del
// Mac, que es SwiftUI sin AppKit. Va dentro de `HojaDePropiedad`.

import PixPinCore
import SwiftUI

/// **Las acciones de un botón** en «Editar propiedad» (Windows 045e1991,
/// `mesa/boton.rs`): el texto, «Pedir confirmación» y lo que hace al
/// pulsarlo. El borrador vive en el núcleo (`mesa_boton.rs`) y se guarda con
/// la propiedad.
struct EditorDeBoton: View {
    @ObservedObject var m: ModeloMesa
    let base: String
    let prop: String?
    @State private var ed: EditorDeBotonMac?
    @State private var texto = ""

    private func releer() { ed = m.mesa.botonEditor(locale: Lengua.catalogo.etiqueta()) }
    private func hacer(_ f: () -> Void) { f(); releer() }

    var body: some View {
        Group {
            Section(Lengua.t("col-boton-texto")) {
                TextField(Lengua.t("col-boton-texto"), text: $texto)
                    .onChange(of: texto) { _, t in m.mesa.botonTexto(texto: t) }
                Toggle(Lengua.t("col-boton-confirmar"), isOn: Binding(
                    get: { ed?.confirmar ?? false },
                    set: { v in hacer { m.mesa.botonConfirmar(si: v) } }))
            }
            Section(Lengua.t("col-boton-al-pulsar")) {
                ForEach(Array((ed?.acciones ?? []).enumerated()), id: \.offset) { i, a in
                    accion(UInt32(i), a, total: ed?.acciones.count ?? 0)
                }
                Menu(Lengua.t("col-boton-anadir")) {
                    Button(Lengua.t("col-boton-poner")) { hacer { _ = m.mesa.botonAnadir(clase: "poner") } }
                    Button(Lengua.t("col-boton-crear")) { hacer { _ = m.mesa.botonAnadir(clase: "crear") } }
                    if ed?.urls.isEmpty == false {
                        Button(Lengua.t("col-boton-abrir")) { hacer { _ = m.mesa.botonAnadir(clase: "abrir") } }
                    } else {
                        Button(Lengua.t("col-boton-sin-url")) {}.disabled(true)
                    }
                }
            }
        }
        .onAppear {
            // Una vez: volver de «Selecciona el tipo» o deslizar no tira lo editado.
            guard ed == nil else { return }
            m.mesa.botonEmpezar(id: base, prop: prop)
            releer()
            texto = ed?.texto ?? ""
        }
    }

    @ViewBuilder private func accion(_ i: UInt32, _ a: AccionDeBotonMac, total: Int) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Image(systemName: a.clase == "poner" ? "pencil" : a.clase == "crear" ? "plus.rectangle.on.rectangle" : a.clase == "abrir" ? "globe" : "info.circle")
                Text(Lengua.t(a.clase == "poner" ? "col-boton-poner" : a.clase == "crear" ? "col-boton-crear" : a.clase == "abrir" ? "col-boton-abrir" : "col-boton-m-desconocida"))
                    .font(.subheadline.weight(.semibold))
                Spacer()
                Button { hacer { m.mesa.botonMover(accion: i, delta: -1) } } label: { Image(systemName: "chevron.up") }
                    .buttonStyle(.borderless).disabled(i == 0)
                Button { hacer { m.mesa.botonMover(accion: i, delta: 1) } } label: { Image(systemName: "chevron.down") }
                    .buttonStyle(.borderless).disabled(Int(i) + 1 >= total)
                Button { hacer { m.mesa.botonQuitar(accion: i) } } label: { Image(systemName: "xmark") }
                    .buttonStyle(.borderless)
            }
            if a.clase == "crear" {
                Picker(Lengua.t("col-boton-en"), selection: Binding(
                    get: { a.base ?? base },
                    set: { b in hacer { m.mesa.botonBase(accion: i, base: b) } })) {
                    Text(m.colecciones.first { $0.id == base }?.nombre ?? Lengua.t("col-sin-nombre")).tag(base)
                    ForEach(ed?.otrasBases ?? [], id: \.id) { b in Text(b.nombre).tag(b.id) }
                }
            }
            if a.clase == "abrir" {
                Picker(Lengua.t("col-rollup-propiedad"), selection: Binding(
                    get: { a.enlace ?? "" },
                    set: { p in hacer { m.mesa.botonEnlace(accion: i, prop: p) } })) {
                    ForEach(ed?.urls ?? [], id: \.id) { u in Text(u.nombre).tag(u.id) }
                }
            }
            ForEach(a.valores, id: \.prop) { v in valor(i, a, v) }
            if a.clase == "crear" {
                Button(Lengua.t("col-boton-anadir-valor")) { hacer { m.mesa.botonAnadirValor(accion: i) } }
                    .buttonStyle(.borderless)
                    .disabled(a.valores.count >= a.ponibles.count)
            }
        }
        .padding(.vertical, 4)
    }

    @ViewBuilder private func valor(_ i: UInt32, _ a: AccionDeBotonMac, _ v: ValorDeBotonMac) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Picker(Lengua.t("col-rollup-propiedad"), selection: Binding(
                    get: { v.prop },
                    set: { n in hacer { m.mesa.botonPropiedad(accion: i, rutaProp: v.rutaProp, nueva: n) } })) {
                    if !a.ponibles.contains(where: { $0.id == v.prop }) { Text(v.nombre).tag(v.prop) }
                    ForEach(a.ponibles, id: \.id) { p in Text(p.nombre).tag(p.id) }
                }
                if let r = v.rutaProp {
                    Button { hacer { m.mesa.botonQuitarValor(accion: i, prop: r) } } label: { Image(systemName: "minus.circle") }
                        .buttonStyle(.borderless)
                }
            }
            HStack {
                Text(Lengua.t("col-boton-valor")).foregroundStyle(.secondary)
                Spacer()
                Menu(v.puesto) {
                    ForEach(v.elecciones, id: \.clave) { e in
                        if e.clave == "filas", let de = v.filasDe {
                            Menu(e.texto) {
                                ForEach(m.mesa.filasParaAnadir(base: de), id: \.id) { f in
                                    Button {
                                        hacer { m.mesa.botonFila(accion: i, rutaProp: v.rutaProp, fila: f.id) }
                                    } label: {
                                        if v.filas.contains(f.id) { Label(f.titulo, systemImage: "checkmark") } else { Text(f.titulo) }
                                    }
                                }
                            }
                        } else {
                            Button {
                                hacer { m.mesa.botonElegir(accion: i, rutaProp: v.rutaProp, claveElegida: e.clave) }
                            } label: {
                                if e.puesta { Label(e.texto, systemImage: "checkmark") } else { Text(e.texto) }
                            }
                        }
                    }
                }
                .fixedSize()
            }
            if let escrito = v.escrito {
                CampoDeBoton(inicial: escrito) { t in
                    hacer { m.mesa.botonEscribir(accion: i, rutaProp: v.rutaProp, texto: t) }
                }
                .id("\(i)-\(v.prop)")
            }
        }
        .padding(.leading, 8)
    }
}

/// Lo que se escribe en un valor del botón; se manda al pulsar Intro o al
/// salir del campo.
private struct CampoDeBoton: View {
    let inicial: String
    let listo: (String) -> Void
    @State private var t = ""
    @FocusState private var foco: Bool

    var body: some View {
        TextField(Lengua.t("col-boton-valor"), text: $t)
            .focused($foco)
            .onAppear { t = inicial }
            .onSubmit { listo(t) }
            .onChange(of: foco) { _, f in if !f, t != inicial { listo(t) } }
    }
}
