// **La fila como documento** (Windows 72ef7c31, Mac e75fb87e): su titulo, las
// propiedades con su valor y el cuerpo de bloques, que se escribe ahi mismo.
//
// Es lo que abre tocar una fila en cualquier vista; antes salia un cuadro que
// solo dejaba cambiar el titulo. Lo que el Mac hace con el tabulador y el
// clic derecho aqui va en una fila sobre el teclado: convertir, sangrar y las
// acciones del bloque. Intro sigue en un bloque nuevo; cada gesto es un paso
// de deshacer (`MesaMac.escribir_bloque`, `accion_de_bloque`).

import PixPinCore
import SwiftUI

struct VistaDocumentoIPad: View {
    let id: String
    @State var fila: String
    @ObservedObject var m: ModeloMesa
    @State private var doc: DocumentoMac?
    /// Lo escrito y aun sin guardar, por bloque (`Self.deTitulo`: el titulo).
    @State private var borradores: [String: String] = [:]
    @State private var plegados = Set<String>()
    @State private var historial: FilaElegida?
    /// El bloque cuyos comentarios se ven.
    @State private var comentando: BloqueComentado?
    @FocusState private var foco: String?
    @Environment(\.dismiss) private var cerrar

    private static let deTitulo = "titulo"

    var body: some View {
        NavigationStack {
            ScrollView {
                if let d = doc { hoja(d) }
            }
            .scrollDismissesKeyboard(.interactively)
            .background(Paleta.v2.fondo)
            .navigationTitle(m.tabla?.nombre ?? "")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { barra }
        }
        .onAppear(perform: leer)
        .onDisappear(perform: guardar)
        .onChange(of: foco) { viejo, _ in if let viejo { guardar(viejo) } }
        .sheet(item: $historial, onDismiss: leer) { f in HojaDeHistorial(fila: f, m: m) }
        .sheet(item: $comentando, onDismiss: { doc = m.mesa.documento(id: id, fila: fila) }) { b in
            HojaDeComentariosDeBloque(coleccion: id, fila: fila, bloque: b, mesa: m.mesa)
        }
    }

    @ToolbarContentBuilder
    private var barra: some ToolbarContent {
        ToolbarItem(placement: .cancellationAction) {
            Button(Lengua.t("col-win-listo")) { guardar(); cerrar() }
        }
        ToolbarItemGroup(placement: .primaryAction) {
            Button { ir(doc?.anterior) } label: { Image(systemName: "chevron.up") }
                .disabled(doc?.anterior == nil)
                .accessibilityLabel(Lengua.t("editor-anterior"))
            Button { ir(doc?.siguiente) } label: { Image(systemName: "chevron.down") }
                .disabled(doc?.siguiente == nil)
                .accessibilityLabel(Lengua.t("editor-siguiente"))
            Menu {
                Button {
                    guardar()
                    UIPasteboard.general.string = m.mesa.filaComoTexto(id: id, fila: fila)
                } label: { Label(Lengua.t("col-fila-copiar-texto"), systemImage: "doc.on.doc") }
                Button {
                    guardar()
                    historial = FilaElegida(id: fila, titulo: doc?.titulo ?? "")
                } label: { Label(Lengua.t("col-fila-historial"), systemImage: "clock.arrow.circlepath") }
            } label: { Image(systemName: "ellipsis") }
                .accessibilityLabel(Lengua.t("col-ver"))
        }
        ToolbarItemGroup(placement: .keyboard) {
            if let b = doc?.bloques.first(where: { $0.id == foco }) {
                Menu { convertir(b) } label: { Image(systemName: "textformat") }
                    .accessibilityLabel(Lengua.t("col-bloque-convertir"))
                Button { accion(b.id, "quitar-sangria") } label: { Image(systemName: "decrease.indent") }
                    .disabled(b.sangria == 0)
                    .accessibilityLabel(Lengua.t("col-bloque-quitar-sangria"))
                Button { accion(b.id, "sangrar") } label: { Image(systemName: "increase.indent") }
                    .accessibilityLabel(Lengua.t("col-bloque-sangrar"))
                Spacer()
                Menu { acciones(b) } label: { Image(systemName: "ellipsis") }
            }
        }
    }

    // ── La hoja ──

    private func hoja(_ d: DocumentoMac) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            campo(Self.deTitulo, d.titulo, pista: Lengua.t("col-fmt-sin-titulo"), multilinea: false)
                .font(.title.bold())
                .foregroundStyle(Paleta.v2.texto)
                .disabled(d.soloLectura)
            ForEach(Array(d.propiedades.enumerated()), id: \.offset) { _, p in
                HStack(alignment: .firstTextBaseline, spacing: 12) {
                    Text(p.nombre)
                        .foregroundStyle(Paleta.v2.gris)
                        .frame(width: 110, alignment: .leading)
                    Text(p.texto.isEmpty ? Lengua.t("col-fmt-vacio") : p.texto)
                        .foregroundStyle(p.texto.isEmpty ? Paleta.v2.gris : Paleta.v2.cuerpo)
                        .textSelection(.enabled)
                }
                .font(.subheadline)
            }
            Divider().padding(.vertical, 8)
            ForEach(aLaVista(d.bloques), id: \.id) { b in bloque(b, d) }
            if !d.soloLectura {
                // El hueco de debajo: tocarlo sigue escribiendo al final.
                Button { alFinal(d) } label: {
                    Text(d.bloques.isEmpty ? Lengua.t("col-fila-vacio-toca") : " ")
                        .foregroundStyle(Paleta.v2.gris)
                        .frame(maxWidth: .infinity, minHeight: 120, alignment: .topLeading)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(Lengua.t("col-fila-insertar"))
            }
        }
        .frame(maxWidth: 720, alignment: .leading)
        .padding(20)
        .frame(maxWidth: .infinity)
    }

    /// Los hijos de un plegable cerrado no salen.
    private func aLaVista(_ bloques: [BloqueMac]) -> [BloqueMac] {
        var salen: [BloqueMac] = []
        var cerrado: Int32?
        for b in bloques {
            if let c = cerrado, b.sangria > c { continue }
            cerrado = b.estilo == "desplegable" && plegados.contains(b.id) ? b.sangria : nil
            salen.append(b)
        }
        return salen
    }

    private func bloque(_ b: BloqueMac, _ d: DocumentoMac) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            marca(b, d)
            contenido(b, d)
            // Solo si los hay; el primero se pone desde el menu del bloque.
            if b.comentarios > 0 {
                Button { comentar(b) } label: { Label("\(b.comentarios)", systemImage: "text.bubble") }
                    .font(.caption)
                    .labelStyle(.titleAndIcon)
                    .buttonStyle(.plain)
                    .foregroundStyle(Paleta.v2.acento)
                    .accessibilityLabel("\(Lengua.t("col-com-del-bloque")): \(b.comentarios)")
            }
        }
        .padding(.vertical, b.estilo.hasPrefix("titulo") ? 6 : 3)
        .padding(.horizontal, ["cita", "destacado", "codigo"].contains(b.estilo) ? 10 : 0)
        .background { fondo(b) }
        // En el telefono, muchas sangrias no pueden comerse la linea.
        .padding(.leading, CGFloat(min(b.sangria, 6)) * 20)
    }

    @ViewBuilder
    private func marca(_ b: BloqueMac, _ d: DocumentoMac) -> some View {
        switch b.estilo {
        case "lista": Text("•").foregroundStyle(Paleta.v2.gris)
        case "numerada": Text("\(b.numero ?? 1).").monospacedDigit().foregroundStyle(Paleta.v2.gris)
        case "casilla":
            Button { accion(b.id, b.hecha == true ? "desmarcar" : "marcar") } label: {
                Image(systemName: b.hecha == true ? "checkmark.circle.fill" : "circle")
                    .foregroundStyle(b.hecha == true ? Paleta.v2.acento : Paleta.v2.gris)
                    .frame(minWidth: 28, minHeight: 28)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(d.soloLectura)
            .accessibilityLabel(Lengua.t(b.hecha == true ? "col-bloque-desmarcar" : "col-bloque-marcar"))
        case "desplegable":
            Button {
                if plegados.contains(b.id) { plegados.remove(b.id) } else { plegados.insert(b.id) }
            } label: {
                Image(systemName: "chevron.right")
                    .font(.caption)
                    .rotationEffect(.degrees(plegados.contains(b.id) ? 0 : 90))
                    .frame(minWidth: 28, minHeight: 28)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(Lengua.t("col-bloque-desplegable"))
        case "destacado": Image(systemName: "lightbulb").foregroundStyle(.orange)
        default: EmptyView()
        }
    }

    @ViewBuilder
    private func contenido(_ b: BloqueMac, _ d: DocumentoMac) -> some View {
        switch b.estilo {
        case "separador":
            // Sin texto que escribir: su menu, al mantenerlo.
            Divider()
                .frame(maxWidth: .infinity, minHeight: 24)
                .contentShape(Rectangle())
                .contextMenu { if !d.soloLectura { acciones(b) } }
        case "medio", "enlace", "subpagina", "vista", "otro":
            Label(b.texto.isEmpty ? Lengua.t(Self.clave(b.estilo)) : b.texto, systemImage: Self.icono(b.estilo))
                .foregroundStyle(Paleta.v2.gris)
                .contextMenu { if !d.soloLectura { acciones(b) } }
        default:
            let hecha = b.estilo == "casilla" && b.hecha == true
            campo(b.id, b.texto, pista: "", multilinea: b.estilo == "codigo")
                .font(Self.letra(b.estilo))
                .strikethrough(hecha)
                .foregroundStyle(hecha ? Paleta.v2.gris : Paleta.v2.texto)
                .disabled(d.soloLectura)
        }
    }

    /// Un texto que ocupa las lineas que haga falta. Un campo asi mete el
    /// salto en vez de avisar de Intro, y por eso se mira lo escrito.
    private func campo(_ clave: String, _ texto: String, pista: String, multilinea: Bool) -> some View {
        TextField("", text: Binding(
            get: { borradores[clave] ?? texto },
            set: { nuevo in
                if !multilinea, nuevo.contains("\n") { partir(clave, nuevo) } else { borradores[clave] = nuevo }
            }), prompt: Text(pista).foregroundStyle(Paleta.v2.gris), axis: .vertical)
            .textFieldStyle(.plain)
            .focused($foco, equals: clave)
    }

    // ── Los menus de un bloque ──

    @ViewBuilder
    private func convertir(_ b: BloqueMac) -> some View {
        ForEach(estilosDeBloque(), id: \.self) { e in
            Button { accion(b.id, "convertir:" + e) } label: {
                if e == b.estilo {
                    Label(Lengua.t(Self.clave(e)), systemImage: "checkmark")
                } else {
                    Text(Lengua.t(Self.clave(e)))
                }
            }
        }
    }

    @ViewBuilder
    private func acciones(_ b: BloqueMac) -> some View {
        if doc?.seComenta == true {
            Button { comentar(b) } label: { Label(Lengua.t("col-bloque-comentar"), systemImage: "text.bubble") }
        }
        Button { nuevo(tras: b.id) } label: { Label(Lengua.t("col-fila-insertar-debajo"), systemImage: "plus") }
        Button { accion(b.id, "subir") } label: { Label(Lengua.t("col-subir"), systemImage: "arrow.up") }
        Button { accion(b.id, "bajar") } label: { Label(Lengua.t("col-bajar"), systemImage: "arrow.down") }
        Button { accion(b.id, "duplicar") } label: {
            Label(Lengua.t("col-pla-duplicar"), systemImage: "plus.square.on.square")
        }
        Button(role: .destructive) { accion(b.id, "borrar") } label: {
            Label(Lengua.t("col-bloque-borrar"), systemImage: "trash")
        }
    }

    // ── Como se ve cada estilo ──

    private static func clave(_ estilo: String) -> String {
        switch estilo {
        case "medio", "enlace": "col-bloque-archivo"
        case "otro": "col-bloque-no-compatible"
        default: "col-bloque-" + estilo
        }
    }

    private static func icono(_ estilo: String) -> String {
        switch estilo {
        case "medio": "paperclip"
        case "enlace": "link"
        case "subpagina": "doc"
        case "vista": "tablecells"
        default: "questionmark.square.dashed"
        }
    }

    private static func letra(_ estilo: String) -> Font {
        switch estilo {
        case "titulo1": .title2.bold()
        case "titulo2": .title3.bold()
        case "titulo3": .headline
        case "codigo": .system(.callout, design: .monospaced)
        default: .body
        }
    }

    @ViewBuilder
    private func fondo(_ b: BloqueMac) -> some View {
        switch b.estilo {
        case "cita":
            Paleta.v2.caja.overlay(alignment: .leading) { Paleta.v2.gris.frame(width: 3) }
        case "destacado": RoundedRectangle(cornerRadius: 8).fill(Color.orange.opacity(0.12))
        case "codigo": RoundedRectangle(cornerRadius: 8).fill(Paleta.v2.caja)
        default: Color.clear
        }
    }

    // ── Hacer ──

    private func leer() {
        doc = m.mesa.documento(id: id, fila: fila)
        borradores = [:]
    }

    private func releer() {
        m.releer()
        doc = m.mesa.documento(id: id, fila: fila)
    }

    private func ir(_ otra: String?) {
        guard let otra else { return }
        guardar()
        foco = nil
        fila = otra
        doc = m.mesa.documento(id: id, fila: otra)
        borradores = [:]
    }

    private func guardar() {
        for clave in Array(borradores.keys) { guardar(clave) }
    }

    private func guardar(_ clave: String) {
        guard let texto = borradores.removeValue(forKey: clave) else { return }
        if clave == Self.deTitulo {
            if texto != doc?.titulo { m.ponerTitulo(fila, texto) }
        } else if texto != doc?.bloques.first(where: { $0.id == clave })?.texto {
            _ = m.mesa.escribirBloque(id: id, fila: fila, bloque: clave, texto: texto, seguir: false)
        }
        releer()
    }

    /// Intro, o un pegado de varias lineas: cada una sigue en su bloque.
    private func partir(_ clave: String, _ texto: String) {
        var lineas = texto.components(separatedBy: "\n")
        borradores[clave] = lineas.removeFirst()
        if clave == Self.deTitulo {
            guardar(clave)
            guard let ultima = lineas.last else { return }
            if lineas.count == 1, ultima.isEmpty { foco = nil; return }
            guard let b = m.mesa.bloqueNuevo(id: id, fila: fila, tras: nil, estilo: "parrafo") else { return }
            escribir(lineas, en: b)
        } else {
            let primera = borradores.removeValue(forKey: clave) ?? ""
            escribir([primera] + lineas, en: clave)
        }
    }

    private func escribir(_ lineas: [String], en primero: String) {
        var b = primero
        for (i, linea) in lineas.enumerated() {
            let sigue = i < lineas.count - 1
            // La ultima, vacia, es el bloque que queda para escribir.
            if !sigue, linea.isEmpty { break }
            guard let otro = m.mesa.escribirBloque(id: id, fila: fila, bloque: b, texto: linea, seguir: sigue) else { break }
            b = otro
        }
        releer()
        enfocar(b)
    }

    private func alFinal(_ d: DocumentoMac) {
        if let u = d.bloques.last, u.estilo == "parrafo", u.texto.isEmpty, borradores[u.id, default: ""].isEmpty {
            enfocar(u.id)
        } else {
            nuevo(tras: d.bloques.last?.id)
        }
    }

    private func nuevo(tras b: String?) {
        guardar()
        guard let n = m.mesa.bloqueNuevo(id: id, fila: fila, tras: b, estilo: "parrafo") else { return }
        releer()
        enfocar(n)
    }

    private func accion(_ b: String, _ a: String) {
        guardar(b)
        m.cambiar { m.mesa.accionDeBloque(id: $0, fila: fila, bloque: b, accion: a) }
        doc = m.mesa.documento(id: id, fila: fila)
    }

    private func comentar(_ b: BloqueMac) {
        // Con lo recien escrito: el hilo se ancla a ese texto.
        guardar()
        let texto = doc?.bloques.first { $0.id == b.id }?.texto ?? b.texto
        comentando = BloqueComentado(id: b.id, texto: texto)
    }

    /// Cuando su campo ya esta en la hoja.
    private func enfocar(_ b: String) {
        DispatchQueue.main.async { foco = b }
    }
}
