// **La tabla como rejilla** (Windows 169182ed, Mac 674a8af0), en el iPad: la
// vista Tabla sin agrupar, con sus columnas a la vista y cada celda editable
// en su sitio: texto y numeros con el teclado, casillas con su interruptor y
// opciones con su menu. Lo demas (fechas, personas, archivos, formulas) se ve
// aqui y se edita en el documento de la fila, que se abre tocandolo o
// tocando el titulo. Tocar el nombre de una columna la edita, la mueve o la
// oculta. En el iPhone no caben las columnas: sigue la lista.

import PixPinCore
import SwiftUI

struct VistaRejillaIPad: View {
    let id: String
    let t: TablaMac
    @ObservedObject var m: ModeloMesa
    let abrir: (_ fila: String) -> Void
    let editar: (PropiedadMac) -> Void
    /// La celda a la que se anade algo del Inbox.
    @State private var delInbox: CeldaDeArchivos?
    @State private var deArchivos: CeldaDeArchivos?
    @State private var relacion: CeldaDeRelacion?

    private struct Columna: Identifiable {
        let id: String
        let indice: Int
        let nombre: String
        let propiedad: PropiedadMac?
        var tipo: String { propiedad?.tipo ?? "" }
        var ancho: CGFloat { tipo == "casilla" ? 100 : 150 }
    }

    private static let anchoTitulo: CGFloat = 230

    private var columnas: [Columna] {
        t.columnasIds.enumerated().map { i, c in
            Columna(id: c, indice: i, nombre: i < t.columnas.count ? t.columnas[i] : "",
                    propiedad: t.propiedades.first { $0.id == c })
        }
    }

    var body: some View {
        let cols = columnas
        ScrollView(.horizontal) {
            VStack(alignment: .leading, spacing: 0) {
                cabecera(cols)
                raya
                ScrollView(.vertical) {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        ForEach(t.filas, id: \.id) { f in
                            fila(f, cols)
                                .dropDestination(for: String.self) { filas, _ in poner(filas.first, en: f.id) }
                            raya
                        }
                    }
                }
                .scrollDismissesKeyboard(.interactively)
            }
            .frame(width: cols.reduce(Self.anchoTitulo) { $0 + $1.ancho })
            .padding(.horizontal, 16)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .sheet(item: $delInbox) { c in HojaElegirDelInbox(m: m, celda: c, hecho: { m.releer() }) }
        .sheet(item: $relacion) { c in HojaElegirFilas(m: m, celda: c, hecho: { m.releer() }) }
        .modifier(AdjuntarDeArchivos(celda: $deArchivos, m: m, hecho: { m.releer() }))
    }

    private var raya: some View { Paleta.v2.linea.frame(height: 1) }

    // MARK: La cabecera

    private func cabecera(_ cols: [Columna]) -> some View {
        HStack(spacing: 0) {
            rotulo(Lengua.t("col-prop-nombre")).frame(width: Self.anchoTitulo, alignment: .leading)
            ForEach(cols) { c in
                Group {
                    if t.soloLectura { rotulo(c.nombre) } else { menuDe(c, ultima: c.indice == cols.count - 1) }
                }
                .frame(width: c.ancho, alignment: .leading)
            }
        }
        .frame(height: 36)
    }

    private func rotulo(_ s: String) -> some View {
        Text(s).font(.system(size: 13, weight: .semibold)).foregroundStyle(Paleta.v2.gris).lineLimit(1)
    }

    private func menuDe(_ c: Columna, ultima: Bool) -> some View {
        Menu {
            if let p = c.propiedad {
                Button { editar(p) } label: { Label(Lengua.t("col-editar-propiedad"), systemImage: "pencil") }
            }
            MoverColumna(columna: c.id, primera: c.indice == 0, ultima: ultima, m: m)
            Button { m.alternarVisible(c.id) } label: { Label(Lengua.t("col-ocultar"), systemImage: "eye.slash") }
        } label: {
            rotulo(c.nombre).frame(maxWidth: .infinity, minHeight: 36, alignment: .leading).contentShape(Rectangle())
        }
    }

    // MARK: Las filas

    private func fila(_ f: FilaMac, _ cols: [Columna]) -> some View {
        HStack(spacing: 0) {
            Button { abrir(f.id) } label: {
                Text(f.titulo.isEmpty ? Lengua.t("col-fmt-sin-titulo") : f.titulo)
                    .font(.system(size: 15, weight: .medium))
                    .foregroundStyle(f.titulo.isEmpty ? Paleta.v2.gris : Paleta.v2.texto)
                    .lineLimit(renglones)
                    .multilineTextAlignment(.leading)
                    .padding(.trailing, 10)
                    .frame(width: Self.anchoTitulo, alignment: .leading)
                    .frame(minHeight: 40)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(t.soloLectura)
            // Arrastrada, se ordena a mano (Mac 53ff75d0).
            .draggable(f.id)
            .contextMenu {
                if !t.soloLectura { AccionesDeFila(fila: f.id, titulo: f.titulo, m: m) }
            }
            ForEach(cols) { c in
                celda(f, c)
                    .font(.system(size: 14))
                    .foregroundStyle(Paleta.v2.cuerpo)
                    .padding(.trailing, 10)
                    .frame(width: c.ancho, alignment: .leading)
                    .frame(minHeight: 40)
                    .accessibilityLabel("\(c.nombre): \(valor(f, c))")
            }
        }
    }

    /// Deja la fila arrastrada en el sitio de `destino` (sin orden por una
    /// propiedad: si lo hay, manda el).
    private func poner(_ fila: String?, en destino: String) -> Bool {
        guard !t.soloLectura, t.ordenPor == nil, let fila, fila != destino,
              t.filas.contains(where: { $0.id == fila }),
              let a = t.filas.firstIndex(where: { $0.id == destino }),
              m.mesa.moverFilaA(id: id, fila: fila, indice: UInt32(a)) else { return false }
        m.releer()
        return true
    }

    private var renglones: Int? { t.ajustarTexto == true ? nil : 1 }

    private func valor(_ f: FilaMac, _ c: Columna) -> String {
        f.valores.indices.contains(c.indice) ? f.valores[c.indice] : ""
    }

    @ViewBuilder
    private func celda(_ f: FilaMac, _ c: Columna) -> some View {
        let v = valor(f, c)
        if t.soloLectura {
            Text(v).lineLimit(renglones)
        } else {
            switch c.tipo {
            case "boton":
                BotonDeFila(texto: v) { m.pulsarBoton(id: id, fila: f.id, prop: c.id) { m.releer() } }
            case "casilla":
                let puesta = f.marcadas.indices.contains(c.indice) && f.marcadas[c.indice]
                Toggle(c.nombre, isOn: Binding(get: { puesta }, set: { nuevo in
                    m.cambiar { m.mesa.ponerCasillaDeFila(id: $0, fila: f.id, prop: c.id, valor: nuevo) }
                }))
                .labelsHidden()
            case "seleccion", "estado", "multi":
                menuDeOpciones(f, c, v)
            case "texto", "numero", "url", "correo", "telefono":
                CeldaDeTexto(texto: v, tipo: c.tipo, ajustar: t.ajustarTexto == true) { nuevo in
                    m.cambiar { m.mesa.ponerValorDeFila(id: $0, fila: f.id, prop: c.id, texto: nuevo) }
                }
                .id("\(f.id)#\(c.id)")
            case "relacion":
                Button { relacion = CeldaDeRelacion(base: id, fila: f.id, prop: c.id) } label: {
                    Text(v.isEmpty ? "—" : v).lineLimit(renglones)
                        .foregroundStyle(v.isEmpty ? Paleta.v2.gris : Paleta.v2.cuerpo)
                        .frame(maxWidth: .infinity, minHeight: 40, alignment: .leading)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            case "lugar":
                CeldaDeTexto(texto: v, tipo: c.tipo, ajustar: t.ajustarTexto == true) { nuevo in
                    m.cambiar { m.mesa.ponerValorDeFila(id: $0, fila: f.id, prop: c.id, texto: nuevo) }
                }
                .id("\(f.id)#\(c.id)")
                .safeAreaInset(edge: .leading, spacing: 4) {
                    BotonDeMapa(guardado: v) { nuevo in
                        // Tarda: si mientras tanto se paso a otra base, no.
                        guard m.elegida == id else { return }
                        m.cambiar { m.mesa.ponerValorDeFila(id: $0, fila: f.id, prop: c.id, texto: nuevo) }
                    }
                }
            case "archivos":
                Button { abrir(f.id) } label: { fichas(f.archivos.indices.contains(c.indice) ? f.archivos[c.indice] : []) }
                    .buttonStyle(.plain)
                    .contextMenu {
                        AdjuntarEnLaCelda(elegir: { delInbox = CeldaDeArchivos(base: id, fila: f.id, prop: c.id) },
                                          deArchivos: { deArchivos = CeldaDeArchivos(base: id, fila: f.id, prop: c.id) }, pegar: {
                            m.pegarEnlace(id: id, fila: f.id, prop: c.id)
                            m.releer()
                        })
                    }
            default:
                Button { abrir(f.id) } label: {
                    Text(v.isEmpty ? " " : v).lineLimit(renglones)
                        .frame(maxWidth: .infinity, minHeight: 40, alignment: .leading)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
        }
    }

    /// Los archivos de una celda (Windows eb5e36ec, Mac 1b1660d0): el primero
    /// con su icono y cuantos mas.
    private func fichas(_ nombres: [String]) -> some View {
        HStack(spacing: 4) {
            if let n = nombres.first {
                Label(n, systemImage: "paperclip")
                    .font(.system(size: 12))
                    .lineLimit(1).truncationMode(.middle)
                    .padding(.horizontal, 8).padding(.vertical, 4)
                    .background(Paleta.v2.caja, in: Capsule())
            }
            if nombres.count > 1 {
                Text("+\(nombres.count - 1)").font(.system(size: 12)).foregroundStyle(Paleta.v2.gris).fixedSize()
            }
        }
        .frame(maxWidth: .infinity, minHeight: 40, alignment: .leading)
        .contentShape(Rectangle())
    }

    private func menuDeOpciones(_ f: FilaMac, _ c: Columna, _ v: String) -> some View {
        let todas = c.propiedad?.opciones ?? []
        let nombres = v.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }
        // Una con una coma dentro del nombre tambien es la puesta.
        let puestas = todas.filter { $0.nombre == v || nombres.contains($0.nombre) }.map(\.id)
        return Menu {
            ForEach(todas, id: \.id) { o in
                let puesta = puestas.contains(o.id)
                Button {
                    // Tocar la que esta puesta la quita.
                    let nuevas = puesta ? puestas.filter { $0 != o.id } : (c.tipo == "multi" ? puestas + [o.id] : [o.id])
                    m.cambiar { m.mesa.ponerOpcionesDeFila(id: $0, fila: f.id, prop: c.id, opciones: nuevas) }
                } label: {
                    if puesta { Label(o.nombre, systemImage: "checkmark") } else { Text(o.nombre) }
                }
            }
        } label: {
            Text(v.isEmpty ? " " : v).lineLimit(renglones).multilineTextAlignment(.leading)
                .foregroundStyle(Paleta.v2.cuerpo)
                .frame(maxWidth: .infinity, minHeight: 40, alignment: .leading)
                .contentShape(Rectangle())
        }
    }
}

extension ModeloMesa {
    /// **Pegar** en una celda de archivos: los archivos o la imagen copiados
    /// (Mac 878ddef9) o, si no, el enlace, a los archivos de la fila (Windows
    /// eb5e36ec, Mac 10412260); dice como fue.
    func pegarEnlace(id: String, fila: String, prop: String, hecho: (() -> Void)? = nil) {
        if ArchivosCopiados.hay {
            let (urls, tirar) = ArchivosCopiados.ficheros()
            guard !urls.isEmpty else {
                CuadrosIPad.avisar(Lengua.t("mesa-no-se-pudo-anadir"))
                return
            }
            return adjuntar(urls, a: CeldaDeArchivos(base: id, fila: fila, prop: prop), tirar: tirar) { [weak self] in
                if let hecho { hecho() } else { self?.releer() }
            }
        }
        let pb = UIPasteboard.general
        let copiado = pb.url?.absoluteString ?? pb.string ?? ""
        let aviso = mesa.pegarEnlaceEnFila(id: id, fila: fila, prop: prop, texto: copiado,
                                           locale: Lengua.catalogo.etiqueta())
        CuadrosIPad.avisar(aviso ?? Lengua.t("mesa-no-se-pudo-anadir"))
    }
}

extension ModeloMesa {
    /// **Pulsar un boton** (Windows 045e1991, Mac 317abc78): pregunta si se
    /// configuro asi, lo hace en un solo paso de deshacer y abre sus enlaces.
    func pulsarBoton(id: String, fila: String, prop: String, confirmado: Bool = false, hecho: @escaping () -> Void) {
        let r = mesa.pulsarBoton(id: id, fila: fila, prop: prop, confirmado: confirmado, locale: Lengua.catalogo.etiqueta())
        switch r.que {
        case "preguntar":
            CuadrosIPad.confirmar(r.texto ?? "", titulo: r.boton ?? Lengua.t("col-tipo-boton"), si: Lengua.t("col-boton-hacer")) { si in
                if si { self.pulsarBoton(id: id, fila: fila, prop: prop, confirmado: true, hecho: hecho) }
            }
        case "no":
            CuadrosIPad.avisar(r.texto ?? Lengua.t("mesa-no-se-pudo-anadir"))
        case "fallo":
            UINotificationFeedbackGenerator().notificationOccurred(.error)
            hecho()
        case "hecho":
            UINotificationFeedbackGenerator().notificationOccurred(.success)
            hecho()
            for u in r.enlaces {
                guard let url = URL(string: u) else {
                    CuadrosIPad.avisar(Lengua.t("col-boton-no-abre"))
                    continue
                }
                UIApplication.shared.open(url) { bien in
                    if !bien { CuadrosIPad.avisar(Lengua.t("col-boton-no-abre")) }
                }
            }
        default:
            break
        }
    }
}

/// **Abrir un lugar en Mapas** (Windows 045e1991, Mac f45104e3): su punto,
/// el enlace que lleve o la busqueda del nombre. Solo al tocarlo sale algo
/// del aparato. **Vacio, pone donde se esta** («Usar mi ubicación», Mac
/// e4f5fcda); con algo, eso va al mantenerlo pulsado.
struct BotonDeMapa: View {
    let guardado: String
    let poner: (String) -> Void
    @State private var buscando = false

    var body: some View {
        let lugar = lugarDeCelda(guardado: guardado)
        Button { if let lugar { abrir(lugar) } else { ubicar() } } label: {
            Group {
                if buscando {
                    ProgressView().controlSize(.small)
                } else {
                    Image(systemName: lugar == nil ? "location" : lugar?.latitud == nil ? "map" : "mappin.and.ellipse")
                }
            }
            .frame(width: 28, height: 28)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .foregroundStyle(Paleta.v2.acento)
        .disabled(buscando)
        .accessibilityLabel(Lengua.t(lugar == nil ? "col-lugar-usar" : "col-lugar-abrir"))
        .contextMenu {
            if let l = lugar {
                Button { ubicar() } label: { Label(Lengua.t("col-lugar-usar"), systemImage: "location") }
                if l.latitud != nil, !l.nombre.trimmingCharacters(in: .whitespaces).isEmpty {
                    Button { poner(l.nombre) } label: { Label(Lengua.t("col-lugar-quitar"), systemImage: "mappin.slash") }
                }
            }
        }
    }

    private func ubicar() {
        buscando = true
        MiUbicacion.compartida.pedir { c in
            buscando = false
            guard let c else {
                // El texto del catalogo habla de los ajustes de Windows.
                CuadrosIPad.avisar("No se pudo saber dónde estás. Míralo en Ajustes › Privacidad y seguridad › Localización › PinDesk.")
                return
            }
            poner(lugarConPunto(guardado: guardado, latitud: c.latitude, longitud: c.longitude))
        }
    }

    private func abrir(_ l: LugarMac) {
        guard let url = Self.url(l) else { return fallo() }
        UIApplication.shared.open(url) { bien in
            if !bien { fallo() }
        }
    }

    private func fallo() { CuadrosIPad.avisar(Lengua.t("col-boton-no-abre")) }

    static func url(_ l: LugarMac) -> URL? {
        if l.latitud == nil, let e = l.enlace { return URL(string: e) }
        var c = URLComponents(string: "https://maps.apple.com/")
        if let la = l.latitud, let lo = l.longitud {
            c?.queryItems = [URLQueryItem(name: "ll", value: "\(la),\(lo)")]
                + (l.nombre.isEmpty ? [] : [URLQueryItem(name: "q", value: l.nombre)])
        } else if let b = l.buscar {
            c?.queryItems = [URLQueryItem(name: "q", value: b)]
        } else {
            return nil
        }
        return c?.url
    }
}

/// El boton de una fila, en la tabla y en su documento.
struct BotonDeFila: View {
    let texto: String
    let pulsar: () -> Void

    var body: some View {
        Button(action: pulsar) { Text(texto.isEmpty ? Lengua.t("col-tipo-boton") : texto).lineLimit(1) }
            .buttonStyle(.bordered)
            .controlSize(.small)
    }
}

/// «Mover a la izquierda / a la derecha» una columna de la tabla.
struct MoverColumna: View {
    let columna: String
    let primera: Bool
    let ultima: Bool
    let m: ModeloMesa

    var body: some View {
        Button { m.moverColumna(columna, -1) } label: {
            Label(Lengua.t("col-tabla-mover-izq"), systemImage: "arrow.left")
        }
        .disabled(primera)
        Button { m.moverColumna(columna, 1) } label: {
            Label(Lengua.t("col-tabla-mover-der"), systemImage: "arrow.right")
        }
        .disabled(ultima)
    }
}

/// Un valor que se escribe en su celda: se guarda con Intro o al dejarlo.
private struct CeldaDeTexto: View {
    let texto: String
    let tipo: String
    let ajustar: Bool
    let guardar: (String) -> Void
    @State private var borrador: String?
    @FocusState private var foco: Bool

    var body: some View {
        TextField("", text: Binding(get: { borrador ?? texto }, set: { borrador = $0 }),
                  axis: ajustar ? .vertical : .horizontal)
            .textFieldStyle(.plain)
            .keyboardType(teclado)
            .submitLabel(.done)
            .focused($foco)
            .onSubmit(enviar)
            .onChange(of: foco) { _, ahora in if !ahora { enviar() } }
            .onDisappear(perform: enviar)
            .frame(minHeight: 40)
    }

    private var teclado: UIKeyboardType {
        switch tipo {
        case "numero": .numbersAndPunctuation
        case "url": .URL
        case "correo": .emailAddress
        case "telefono": .phonePad
        default: .default
        }
    }

    private func enviar() {
        guard let b = borrador else { return }
        borrador = nil
        if b != texto { guardar(b) }
    }
}
