// **La fila como documento** (Windows 72ef7c31, Mac e75fb87e): su titulo, las
// propiedades con su valor y el cuerpo de bloques, que se escribe ahi mismo.
//
// Es lo que abre tocar una fila en cualquier vista; antes salia un cuadro que
// solo dejaba cambiar el titulo. Lo que el Mac hace con el tabulador y el
// clic derecho aqui va en una fila sobre el teclado: convertir, sangrar y las
// acciones del bloque. Intro sigue en un bloque nuevo; cada gesto es un paso
// de deshacer (`MesaMac.escribir_bloque`, `accion_de_bloque`).
//
// Una **plantilla de fila** se edita con la misma hoja (Windows 1f83ea5e, Mac
// a74eccaf): el titulo es su nombre y arriba salen los valores que se
// rellenan solos al crear la fila (Hoy, Yo…).

import PixPinCore
import SwiftUI

/// La plantilla abierta: el id del modo plantilla y su fila virtual, y la
/// coleccion y la plantilla de verdad.
struct PlantillaAbierta: Identifiable {
    let id: String
    let fila: String
    let coleccion: String
    let plantilla: String
    let nombre: String
}

struct VistaDocumentoIPad: View {
    let id: String
    @State var fila: String
    @ObservedObject var m: ModeloMesa
    /// Nada: una fila.
    var plantilla: PlantillaAbierta?
    @State private var nombreDePlantilla: String?
    @State private var relativos: [RelativoMac] = []
    @State private var doc: DocumentoMac?
    /// Lo escrito y aun sin guardar, por bloque (`Self.deTitulo`: el titulo).
    @State private var borradores: [String: String] = [:]
    @State private var plegados = Set<String>()
    @State private var historial: FilaElegida?
    /// El bloque cuyos comentarios se ven.
    @State private var comentando: BloqueComentado?
    @State private var fecha: FechaElegida?
    /// La propiedad de archivos a la que se anade algo del Inbox.
    @State private var delInbox: CeldaDeArchivos?
    @State private var relacion: CeldaDeRelacion?
    @State private var deArchivos: CeldaDeArchivos?
    @FocusState private var foco: String?
    @Environment(\.dismiss) private var cerrar

    private static let deTitulo = "titulo"
    /// Delante del id de una propiedad.
    private static let dePropiedad = "~p"

    var body: some View {
        NavigationStack {
            ScrollView {
                if let d = doc { hoja(d) }
            }
            .scrollDismissesKeyboard(.interactively)
            .background(Paleta.v2.fondo)
            .navigationTitle(plantilla == nil ? m.tabla?.nombre ?? "" : Lengua.t("col-pla-editar"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { barra }
        }
        .onAppear(perform: leer)
        .onDisappear {
            guardar()
            if plantilla != nil { m.releer() }
        }
        .onChange(of: foco) { viejo, _ in if let viejo { guardar(viejo) } }
        .sheet(item: $historial, onDismiss: leer) { f in HojaDeHistorial(fila: f, m: m) }
        .sheet(item: $comentando, onDismiss: { doc = m.mesa.documento(id: id, fila: fila) }) { b in
            HojaDeComentariosDeBloque(coleccion: id, fila: fila, bloque: b, mesa: m.mesa)
        }
        .sheet(item: $delInbox) { c in HojaElegirDelInbox(m: m, celda: c, hecho: releer) }
        .modifier(AdjuntarDeArchivos(celda: $deArchivos, m: m, hecho: releer))
        .sheet(item: $relacion) { c in HojaElegirFilas(m: m, celda: c, hecho: releer) }
        .sheet(item: $fecha) { f in
            HojaFechaDePropiedad(elegida: f) { texto in
                hacer { m.mesa.ponerValorDeFila(id: id, fila: fila, prop: f.id, texto: texto) }
            }
        }
    }

    @ToolbarContentBuilder
    private var barra: some ToolbarContent {
        ToolbarItem(placement: .cancellationAction) {
            Button(Lengua.t("col-win-listo")) { guardar(); cerrar() }
        }
        if plantilla == nil { deLaFila }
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

    /// Las vecinas, copiar y el historial: una plantilla no los tiene.
    @ToolbarContentBuilder
    private var deLaFila: some ToolbarContent {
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
    }

    // ── La hoja ──

    private func hoja(_ d: DocumentoMac) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            campo(Self.deTitulo, nombreDePlantilla ?? d.titulo, pista: Lengua.t("col-fmt-sin-titulo"), multilinea: false)
                .font(.title.bold())
                .foregroundStyle(Paleta.v2.texto)
                .disabled(d.soloLectura)
            if plantilla != nil {
                Text(Lengua.t("col-pla-editando-desc")).font(.footnote).foregroundStyle(Paleta.v2.gris)
            }
            ForEach(d.propiedades, id: \.prop) { p in
                let r = relativos.first { $0.prop == p.prop }
                propiedad(p.nombre) {
                    // En una plantilla, o un valor fijo o el que se pone solo.
                    if r?.puesto == nil {
                        editor(p, d)
                        Spacer(minLength: 0)
                    }
                    if let r { relativo(r) }
                }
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

    private func propiedad(_ nombre: String, @ViewBuilder _ valor: () -> some View) -> some View {
        // Arriba y con el mismo alto: un interruptor o una caja de texto no
        // tienen linea base, y el nombre se iba por encima de su valor.
        HStack(alignment: .top, spacing: 12) {
            Text(nombre)
                .foregroundStyle(Paleta.v2.gris)
                .frame(width: 110, alignment: .leading)
                .frame(minHeight: 34)
            valor()
                .frame(minHeight: 34)
        }
        .font(.subheadline)
    }

    private func editor(_ p: PropiedadDeFilaMac, _ d: DocumentoMac) -> some View {
        EditorDePropiedad(
            p: p, soloLectura: d.soloLectura,
            ponerCasilla: { v in
                hacer { m.mesa.ponerCasillaDeFila(id: id, fila: fila, prop: p.prop, valor: v) }
            },
            ponerOpciones: { o in
                hacer { m.mesa.ponerOpcionesDeFila(id: id, fila: fila, prop: p.prop, opciones: o) }
            },
            elegirFecha: { fecha = $0 },
            elegirDelInbox: {
                guardar()
                delInbox = CeldaDeArchivos(base: id, fila: fila, prop: p.prop)
            },
            elegirDeArchivos: {
                guardar()
                deArchivos = CeldaDeArchivos(base: id, fila: fila, prop: p.prop)
            },
            pegarEnlace: { pegarEnlace(p.prop) },
            pulsar: {
                guardar()
                m.pulsarBoton(id: id, fila: fila, prop: p.prop, hecho: releer)
            },
            elegirRelacion: {
                guardar()
                relacion = CeldaDeRelacion(base: id, fila: fila, prop: p.prop)
            },
            ponerLugar: { [fila] texto in
                hacer { m.mesa.ponerValorDeFila(id: id, fila: fila, prop: p.prop, texto: texto) }
            },
            texto: { campo(Self.dePropiedad + p.prop, p.paraEditar, pista: Lengua.t("col-fmt-vacio"), multilinea: true) })
    }

    /// El enlace copiado, a los archivos de la propiedad.
    private func pegarEnlace(_ prop: String) {
        guardar()
        m.pegarEnlace(id: id, fila: fila, prop: prop, hecho: releer)
        releer()
    }

    /// Lo que la plantilla rellena sola al crear la fila (Hoy, Yo…).
    private func relativo(_ r: RelativoMac) -> some View {
        Menu {
            opcion(Lengua.t("col-pla-rel-ninguno"), r.puesto == nil) { ponerRelativo(r.prop, nil) }
            ForEach(r.opciones, id: \.id) { o in
                opcion(o.nombre, o.id == r.puesto) { ponerRelativo(r.prop, o.id) }
            }
        } label: {
            HStack(spacing: 4) {
                if let puesto = r.opciones.first(where: { $0.id == r.puesto }) { Text(puesto.nombre) }
                Image(systemName: "wand.and.stars")
            }
            .foregroundStyle(Paleta.v2.acento)
            .frame(minHeight: 28)
        }
        .accessibilityLabel("\(Lengua.t("col-pla-relativos")): \(r.nombre)")
    }

    @ViewBuilder
    private func opcion(_ rotulo: String, _ puesta: Bool, _ hacer: @escaping () -> Void) -> some View {
        Button(action: hacer) {
            if puesta { Label(rotulo, systemImage: "checkmark") } else { Text(rotulo) }
        }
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
        case "medio", "imagen":
            PreviaDeBloque(b: b, base: id, fila: fila, mesa: m.mesa,
                           nombre: b.texto.isEmpty ? Lengua.t(Self.clave(b.estilo)) : b.texto,
                           icono: Self.icono(b.estilo)) { url in
                // La hoja se quita antes: el visor va a pantalla completa.
                let nombre = b.texto.isEmpty ? nil : b.texto
                cerrar()
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
                    MainActor.assumeIsolated { Navegacion.compartida.abrirFichero(url, titulo: nombre) }
                }
            }
            .contextMenu { if !d.soloLectura { acciones(b) } }
        case "vista":
            BloqueEnlazado(b: b, base: id, fila: fila, m: m, version: d.bloques.count,
                           opcion: d.soloLectura ? nil : { o in
                               guardar()
                               avisarSiFalla(m.mesa.opcionDeEnlazada(id: id, fila: fila, bloque: b.id, opcion: o))
                               releer()
                           },
                           ponerFiltro: { f, todas, grupos, condiciones in
                               guardar()
                               let puesto = m.mesa.ponerFiltroConGrupos(id: f.id, todas: todas, grupos: grupos,
                                                                          condiciones: condiciones)
                               avisarSiFalla(puesto && m.mesa.guardarFiltroDeEnlazada())
                               releer()
                           }) {
                // La hoja se quita antes: es de la base de ahora. Al volver,
                // se abre otra vez este documento (una plantilla, no).
                let (mesa, base, deFila, bloque) = (m, id, fila, b.id)
                let vuelve = plantilla == nil
                guardar()
                cerrar()
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
                    MainActor.assumeIsolated { mesa.verTodas(base: base, fila: deFila, bloque: bloque, vuelve: vuelve) }
                }
            }
            .contextMenu { if !d.soloLectura { acciones(b) } }
        case "enlace", "subpagina", "otro":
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
                if clave.hasPrefix(Self.dePropiedad), nuevo == (borradores[clave] ?? texto) + "\n" {
                    // Intro en una propiedad: hecho.
                    foco = nil
                } else if !multilinea, nuevo.contains("\n") {
                    partir(clave, nuevo)
                } else {
                    borradores[clave] = nuevo
                }
            }), prompt: Text(pista).foregroundStyle(Paleta.v2.gris), axis: .vertical)
            .textFieldStyle(.plain)
            .focused($foco, equals: clave)
    }

    // ── Los menus de un bloque ──

    @ViewBuilder
    private func convertir(_ b: BloqueMac) -> some View {
        ForEach(estilosDeBloque(), id: \.self) { e in
            opcion(Lengua.t(Self.clave(e)), e == b.estilo) { accion(b.id, "convertir:" + e) }
        }
    }

    @ViewBuilder
    private func acciones(_ b: BloqueMac) -> some View {
        if doc?.seComenta == true {
            Button { comentar(b) } label: { Label(Lengua.t("col-bloque-comentar"), systemImage: "text.bubble") }
        }
        Button { nuevo(tras: b.id) } label: { Label(Lengua.t("col-fila-insertar-debajo"), systemImage: "plus") }
        let otras = m.colecciones.filter { $0.id != id }
        if !otras.isEmpty {
            Menu {
                ForEach(otras, id: \.id) { c in
                    Button(c.nombre) { enlazar(tras: b.id, con: c.id) }
                }
            } label: { Label(Lengua.t("col-enl-insertar"), systemImage: "tablecells") }
        }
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
        case "imagen": "photo"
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
        if let p = plantilla {
            nombreDePlantilla = nombreDePlantilla ?? p.nombre
            leerRelativos()
        }
        doc = m.mesa.documento(id: id, fila: fila)
        borradores = [:]
    }

    private func leerRelativos() {
        guard let p = plantilla else { return }
        relativos = m.mesa.relativosDePlantilla(id: p.coleccion, plantilla: p.plantilla, locale: Lengua.catalogo.etiqueta())
    }

    private func ponerRelativo(_ prop: String, _ relativo: String?) {
        guard let p = plantilla else { return }
        guardar()
        avisarSiFalla(m.mesa.ponerRelativo(id: p.coleccion, plantilla: p.plantilla, prop: prop, relativo: relativo))
        leerRelativos()
        releer()
    }

    /// Un cambio de una propiedad, con lo escrito ya guardado.
    private func hacer(_ cambio: () -> Bool) {
        guardar()
        avisarSiFalla(cambio())
        releer()
    }

    private func avisarSiFalla(_ va: Bool) {
        if !va { UINotificationFeedbackGenerator().notificationOccurred(.error) }
    }

    /// La tabla de detras no cambia mientras se edita una plantilla.
    private func releer() {
        if plantilla == nil { m.releer() }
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
            if let p = plantilla {
                // Una plantilla sin nombre no se podria elegir: sigue el que tenia.
                let nombre = texto.trimmingCharacters(in: .whitespacesAndNewlines)
                if !nombre.isEmpty, nombre != nombreDePlantilla {
                    avisarSiFalla(m.mesa.renombrarPlantillaDeFila(id: p.coleccion, plantilla: p.plantilla, nombre: nombre))
                    nombreDePlantilla = nombre
                }
            } else if texto != doc?.titulo {
                m.ponerTitulo(fila, texto)
            }
        } else if clave.hasPrefix(Self.dePropiedad) {
            let prop = String(clave.dropFirst(Self.dePropiedad.count))
            if texto != doc?.propiedades.first(where: { $0.prop == prop })?.paraEditar {
                avisarSiFalla(m.mesa.ponerValorDeFila(id: id, fila: fila, prop: prop, texto: texto))
            }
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

    /// Debajo de `b`, una vista viva de otra base de datos.
    private func enlazar(tras b: String, con destino: String) {
        guardar()
        if m.mesa.insertarVistaEnlazada(id: id, fila: fila, tras: b, destino: destino) == nil {
            m.avisar(Lengua.t("col-enl-limite"))
        }
        releer()
    }

    private func accion(_ b: String, _ a: String) {
        guardar(b)
        avisarSiFalla(m.mesa.accionDeBloque(id: id, fila: fila, bloque: b, accion: a))
        releer()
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

/// **Un bloque de archivo o de imagen** (Mac c16e8371): su vista previa (con
/// lo guardado del Inbox) y su nombre; tocarlo lo abre en su visor.
private struct PreviaDeBloque: View {
    let b: BloqueMac
    let base: String
    let fila: String
    let mesa: MesaMac
    let nombre: String
    let icono: String
    let abrir: (URL) -> Void
    @State private var ruta: String?
    @State private var imagen: UIImage?

    private var esImagen: Bool { b.estilo == "imagen" }

    var body: some View {
        Button {
            if let ruta { abrir(URL(fileURLWithPath: ruta)) }
        } label: {
            VStack(alignment: .leading, spacing: 6) {
                if let imagen {
                    Image(uiImage: imagen).resizable().scaledToFit()
                        .frame(maxWidth: esImagen ? 420 : 160, maxHeight: esImagen ? 320 : 120, alignment: .leading)
                        .clipShape(RoundedRectangle(cornerRadius: 8))
                }
                Label(nombre, systemImage: icono).foregroundStyle(Paleta.v2.gris)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(ruta == nil)
        .task(id: b.id) {
            let (base, fila, bloque, mesa) = (base, fila, b.id, mesa)
            let r = await Task.detached(priority: .utility) {
                mesa.rutaDeBloque(id: base, fila: fila, bloque: bloque)
            }.value
            guard let r, FileManager.default.fileExists(atPath: r) else { return }
            ruta = r
            let lado: CGFloat = esImagen ? 420 : 160
            imagen = await MiniaturasDelInbox.deRuta(r, clave: "\(r)@\(Int(lado))", lado: lado)
        }
    }
}

/// El filtro de una vista enlazada: la vista prestada y su tabla.
private struct FiltroDeEnlazada: Identifiable {
    let id: String
    let tabla: TablaMac
}

/// **Una vista enlazada, viva** (Mac 8bd0a206): la base · la vista, sus
/// primeras filas (por columnas en un tablero, por dias en la agenda) y
/// «Ver todas», que abre esa base con la vista de aqui (Mac bf2dcf2c).
private struct BloqueEnlazado: View {
    let b: BloqueMac
    let base: String
    let fila: String
    @ObservedObject var m: ModeloMesa
    /// Para releerla cuando cambia el documento.
    let version: Int
    /// `vista:<id>` o `alto:<n>` (quitarla, en el menu del bloque, como
    /// todos). Nada: solo se lee.
    let opcion: ((String) -> Void)?
    let ponerFiltro: (FiltroDeEnlazada, Bool, [Bool], [CondicionMac]) -> Void
    let verTodas: () -> Void
    /// El filtro propio de este bloque, editandose.
    @State private var filtrando: FiltroDeEnlazada?
    @State private var v: EnlazadaMac?
    /// Sube con cada opcion, para releerla.
    @State private var cambios = 0

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let v, v.disponible {
                HStack(spacing: 8) {
                    Label(v.nombre + " · " + v.vista, systemImage: "tablecells")
                        .font(.subheadline.bold()).lineLimit(1)
                    Spacer(minLength: 0)
                    if let opcion { opciones(v, opcion) }
                }
                if v.total == 0 {
                    gris("col-enl-vacia")
                } else if v.columnas.count == 1, v.columnas[0].etiqueta.isEmpty {
                    filas(v.columnas[0].filas)
                } else {
                    columnas(v.columnas)
                }
                Button(Lengua.t("col-enl-ver-todas", ["d1": "\(v.total)"])) { verTodas() }
                    .font(.subheadline)
                    .buttonStyle(.borderless)
            } else {
                gris(v == nil ? "col-enl-cargando" : "col-enl-no-disponible")
            }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(RoundedRectangle(cornerRadius: 10).stroke(Color(uiColor: .separator)))
        .sheet(item: $filtrando) { f in
            FiltroDeMesa(t: f.tabla) { todas, grupos, condiciones in
                ponerFiltro(f, todas, grupos, condiciones)
                cambios += 1
            }
            .presentationDetents([.medium, .large])
        }
        .task(id: "\(b.id)#\(version)#\(m.version)#\(cambios)") {
            let (mesa, base, fila, bloque) = (m.mesa, base, fila, b.id)
            let locale = Lengua.catalogo.etiqueta()
            v = await Task.detached(priority: .userInitiated) {
                mesa.vistaEnlazada(id: base, fila: fila, bloque: bloque, locale: locale)
            }.value
        }
    }

    /// «Editar el filtro» (Windows d1376211, Mac 25717c41), sin salir del
    /// documento: el de este bloque, que no toca la base.
    private func editarFiltro() {
        guard let destino = m.mesa.editarFiltroDeEnlazada(id: base, fila: fila, bloque: b.id),
              let tabla = m.mesa.tabla(id: destino, busqueda: "") else {
            UINotificationFeedbackGenerator().notificationOccurred(.error)
            return
        }
        filtrando = FiltroDeEnlazada(id: destino, tabla: tabla)
    }

    /// Cambiar la vista, cuantas filas se ven y su filtro.
    private func opciones(_ v: EnlazadaMac, _ opcion: @escaping (String) -> Void) -> some View {
        Menu {
            Picker(Lengua.t("col-enl-cambiar-vista"), selection: Binding(
                get: { v.vistaId }, set: { opcion("vista:" + $0); cambios += 1 })) {
                ForEach(v.vistas, id: \.id) { x in Text(x.titulo).tag(x.id) }
            }
            .pickerStyle(.menu)
            Picker(Lengua.t("col-enl-altura"), selection: Binding(
                get: { Int(v.alto) }, set: { opcion("alto:\($0)"); cambios += 1 })) {
                ForEach([3, 5, 10], id: \.self) { a in Text("\(a)").tag(a) }
            }
            .pickerStyle(.menu)
            // Dentro de otra vista prestada, no: solo hay una a la vez.
            if !base.hasPrefix("~prestada~") {
                Button { editarFiltro() } label: {
                    Label(Lengua.t("col-enl-editar-filtro"), systemImage: "line.3.horizontal.decrease.circle")
                }
            }
        } label: {
            Image(systemName: "ellipsis").frame(width: 32, height: 28).contentShape(Rectangle())
        }
        .accessibilityLabel(Lengua.t("col-enl-opciones"))
    }

    private func gris(_ clave: String) -> some View {
        Text(Lengua.t(clave)).font(.caption).foregroundStyle(Paleta.v2.gris)
    }

    private func columnas(_ l: [ColumnaEnlazadaMac]) -> some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(alignment: .top, spacing: 12) {
                ForEach(Array(l.enumerated()), id: \.offset) { _, c in
                    VStack(alignment: .leading, spacing: 6) {
                        Text("\(c.etiqueta) · \(c.cuantas)").font(.caption.bold()).foregroundStyle(Paleta.v2.gris)
                        filas(c.filas)
                    }
                    .frame(width: 170, alignment: .leading)
                }
            }
        }
    }

    private func filas(_ l: [FilaEnlazadaMac]) -> some View {
        ForEach(l, id: \.id) { f in
            Label(f.titulo.isEmpty ? Lengua.t("col-sin-nombre") : f.titulo, systemImage: "doc.text")
                .font(.subheadline)
                .lineLimit(1)
        }
    }
}
