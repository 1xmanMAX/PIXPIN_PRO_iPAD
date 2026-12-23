// **El editor de propiedad** (Windows e2cdd250, Mac 1d4d3092): el nombre, el
// tipo y, si las lleva, sus opciones; duplicarla y borrarla. Cambiar de tipo
// convierte los valores y deja lo de antes en otra, «… (antes)».
//
// Se abre desde «Ver» > «Propiedades»: una de las que hay o una nueva.

import PixPinCore
import SwiftUI

/// Lo que abre la hoja: una propiedad que ya esta o (nada) una nueva.
struct PropiedadEnEdicion: Identifiable {
    let id = UUID()
    let p: PropiedadMac?
}

struct HojaDePropiedad: View {
    let p: PropiedadMac?
    let m: ModeloMesa
    @State private var nombre: String
    @State private var tipo: String
    @State private var nuevas: [String] = []
    @State private var quitar = Set<String>()
    @State private var opcion = ""
    @State private var borrando = false
    @Environment(\.dismiss) private var cerrar

    init(p: PropiedadMac?, m: ModeloMesa) {
        self.p = p
        self.m = m
        _nombre = State(initialValue: p?.nombre ?? "")
        _tipo = State(initialValue: p?.tipo ?? "texto")
    }

    private var esTitulo: Bool { p?.tipo == "titulo" }
    private var conOpciones: Bool { ["seleccion", "multi", "estado"].contains(tipo) }
    private var sinNombre: Bool { nombre.trimmingCharacters(in: .whitespaces).isEmpty }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(Lengua.t("col-prop-nombre"), text: $nombre)
                    // El titulo es siempre el titulo.
                    if !esTitulo { tipos }
                }
                if conOpciones { opciones }
                if let p, !esTitulo { acciones(p) }
            }
            .navigationTitle(Lengua.t(p == nil ? "col-propiedad-nueva" : "col-editar-propiedad"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(Lengua.t("col-win-cancelar")) { cerrar() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(Lengua.t("col-win-guardar"), action: guardar).disabled(sinNombre)
                }
            }
        }
    }

    private var tipos: some View {
        Picker(Lengua.t("col-tipo"), selection: $tipo) {
            // «Botón» se pulsa, pero aun no tiene aqui (ni en el Mac) su
            // editor de acciones: no se ofrece; el que ya lo sea, con su nombre.
            ForEach(m.mesa.tiposDePropiedad().filter { $0 != "boton" || p?.tipo == "boton" }, id: \.self) { t in
                Text(Lengua.t("col-tipo-" + t.replacingOccurrences(of: "_", with: "-"))).tag(t)
            }
        }
    }

    private var opciones: some View {
        Section(Lengua.t("col-opciones")) {
            // Las de antes, solo si no cambia de tipo (si no, las crea la conversion).
            if let p, p.tipo == tipo {
                ForEach(p.opciones, id: \.id) { o in
                    let fuera = quitar.contains(o.id)
                    fila(o.nombre, tachada: fuera, icono: fuera ? "arrow.uturn.backward" : "minus.circle") {
                        if fuera { quitar.remove(o.id) } else { quitar.insert(o.id) }
                    }
                }
            }
            ForEach(Array(nuevas.enumerated()), id: \.offset) { i, n in
                fila(n, tachada: false, icono: "minus.circle") {
                    if nuevas.indices.contains(i) { nuevas.remove(at: i) }
                }
            }
            HStack {
                TextField(Lengua.t("col-opcion-nueva"), text: $opcion)
                    .submitLabel(.done)
                    .onSubmit(anadir)
                Button(action: anadir) { Image(systemName: "plus.circle.fill") }
                    .buttonStyle(.borderless)
                    .disabled(opcion.trimmingCharacters(in: .whitespaces).isEmpty)
                    .accessibilityLabel(Lengua.t("col-anadir-opcion"))
            }
        }
    }

    private func fila(_ nombre: String, tachada: Bool, icono: String, _ hacer: @escaping () -> Void) -> some View {
        HStack {
            Text(nombre).strikethrough(tachada).foregroundStyle(tachada ? .secondary : .primary)
            Spacer()
            Button(action: hacer) { Image(systemName: icono) }
                .buttonStyle(.borderless)
                .accessibilityLabel(Lengua.t(tachada ? "bandeja2-deshacer" : "col-quitar"))
        }
    }

    private func acciones(_ p: PropiedadMac) -> some View {
        Section {
            Button(Lengua.t("col-win-duplicar")) {
                m.duplicarPropiedad(p)
                cerrar()
            }
            Button(Lengua.t("col-win-borrar"), role: .destructive) { borrando = true }
                .confirmationDialog(Lengua.t("col-borrar-nombre", ["d1": p.nombre]), isPresented: $borrando,
                                    titleVisibility: .visible) {
                    Button(Lengua.t("col-win-borrar"), role: .destructive) {
                        m.borrarPropiedad(p)
                        cerrar()
                    }
                }
        }
    }

    private func anadir() {
        let n = opcion.trimmingCharacters(in: .whitespaces)
        guard !n.isEmpty else { return }
        nuevas.append(n)
        opcion = ""
    }

    private func guardar() {
        // Lo escrito sin tocar «+» tambien cuenta.
        if conOpciones { anadir() }
        let puestas = conOpciones ? nuevas : []
        if m.guardarPropiedad(p, nombre: nombre, tipo: tipo, nuevas: puestas, quitar: Array(quitar)) { cerrar() }
    }
}
