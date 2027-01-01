// **El chat, preparado por delante** (el usuario, 23-dic: «en Android carga
// super rapido»). Lo de Android, que lo tomo de Telegram:
//
// - la ultima pagina al momento y el resto detras, en memoria
//   (`Almacen.cargarAnteriores`);
// - las fotos medidas antes de verse (`Almacen.prepararFotos`): nada salta;
// - las miniaturas y las notas con formato de las filas de alrededor, hechas
//   en otro hilo antes de que entren (aqui);
// - y lo que sale de la lista entera, contado una vez (`FilasHechas`), no en
//   cada repintado.

import Foundation
import PixPinCore

@MainActor
enum PrecargaDelChat {
    /// Con tantas filas por encima se pide ya la tanda anterior.
    static let margen = 300
    /// Tras un salto, solo al acercarse.
    static let margenEnSalto = 15
    /// Las filas de cada lado que se preparan (las quince de Android).
    static let vecinas = 15

    /// Prepara lo de las vecinas de la fila `i`: sus miniaturas y sus notas.
    static func alrededor(de i: Int, en lista: [MensajeChat], chat: String, almacen: Almacen, lado: Int) {
        // Las de los bordes: las de en medio ya se prepararon.
        let bordes = [i - vecinas, i + vecinas].filter(lista.indices.contains)
        for j in bordes {
            let m = lista[j]
            switch m.clase {
            case "IMAGEN":
                guard let ruta = m.ruta, let url = almacen.urlResuelta(deRuta: ruta, en: chat),
                      Miniaturas.compartidas.enCache(url, lado: lado) == nil else { continue }
                Task { _ = await Miniaturas.compartidas.cargar(url, lado: lado) }
            case "NOTA":
                let texto = m.texto
                Task.detached(priority: .utility) { _ = NotasRicas.compartidas.pura(texto) }
            default:
                continue
            }
        }
    }
}

/// **Lo que sale de la lista entera**, guardado mientras sea la misma (dos
/// listas iguales sin cambiar se comparan al momento: comparten memoria).
@MainActor
final class FilasHechas {
    /// El sitio de un mensaje en la lista.
    struct Sitio: Identifiable, Equatable {
        let id: String
        let indice: Int
    }

    private var deFilas: ([MensajeChat], String?, [MensajeChat])?
    private var deSitios: ([MensajeChat], [Sitio])?
    private var deIndice: ([MensajeChat], [String: Int], MensajeChat?)?

    /// Las filas del chat, sin lo que va dentro de una carpeta.
    func filas(_ lista: [MensajeChat], salvo: String?) -> [MensajeChat] {
        if let (l, s, hechas) = deFilas, s == salvo, l == lista { return hechas }
        let hechas = CarpetasDelChat.sinLoDeDentro(lista, salvo: salvo)
        deFilas = (lista, salvo, hechas)
        return hechas
    }

    private var deLado: ([MensajeChat], String, [MensajeChat])?

    /// Las de este lado (`clave`: cual), contadas una vez: otra lista cada vez
    /// obligaria a comparar todos los mensajes en cada redibujo.
    func lado(_ clave: String, _ lista: [MensajeChat], cabe: (MensajeChat) -> Bool) -> [MensajeChat] {
        if let (l, c, hechas) = deLado, c == clave, l == lista { return hechas }
        let hechas = lista.filter(cabe)
        deLado = (lista, clave, hechas)
        return hechas
    }

    func sitios(_ lista: [MensajeChat]) -> [Sitio] {
        if let (l, hechos) = deSitios, l == lista { return hechos }
        let hechos = lista.enumerated().map { Sitio(id: $1.id, indice: $0) }
        deSitios = (lista, hechos)
        return hechos
    }

    private func indice(_ lista: [MensajeChat]) -> ([String: Int], MensajeChat?) {
        if let (l, i, f) = deIndice, l == lista { return (i, f) }
        let i = Dictionary(lista.enumerated().map { ($1.id, $0) }, uniquingKeysWith: { a, _ in a })
        let f = lista.last(where: \.fijado)
        deIndice = (lista, i, f)
        return (i, f)
    }

    func mensaje(_ id: String, en lista: [MensajeChat]) -> MensajeChat? { indice(lista).0[id].map { lista[$0] } }
    func fijado(_ lista: [MensajeChat]) -> MensajeChat? { indice(lista).1 }

    /// Si la lista es otra, sin comparar todos sus ids.
    static func firma(_ lista: [MensajeChat]) -> String {
        "\(lista.count)|\(lista.first?.id ?? "")|\(lista.last?.id ?? "")"
    }
}
