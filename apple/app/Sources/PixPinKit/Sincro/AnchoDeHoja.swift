// **El ancho de una hoja** en el iPad y en el movil: las hojas copiadas del
// Mac traen un ancho fijo (460, 520, 620…) que en el iPad es el de su
// `formSheet`, pero en un iPhone (375 de ancho) se saldria de la pantalla.
// Con la clase compacta (iPhone, o el iPad muy estrecho) la hoja va a todo
// lo ancho que haya; en el iPad, igual que antes.

import SwiftUI

private struct ModificadorAnchoDeHoja: ViewModifier {
    let ancho: CGFloat?
    let minimo: CGFloat?
    let ideal: CGFloat?
    let altoMinimo: CGFloat?
    let alto: CGFloat?
    @Environment(\.horizontalSizeClass) private var clase

    func body(content: Content) -> some View {
        let compacta = clase == .compact
        if compacta {
            content.frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if let ancho {
            content.frame(width: ancho, height: alto)
        } else {
            content.frame(minWidth: minimo, idealWidth: ideal, minHeight: altoMinimo)
        }
    }
}

extension View {
    /// Una hoja de `ancho` (y `alto`) fijos en el iPad; a lo que haya en el
    /// movil.
    func anchoDeHoja(_ ancho: CGFloat, alto: CGFloat? = nil) -> some View {
        modifier(ModificadorAnchoDeHoja(ancho: ancho, minimo: nil, ideal: nil, altoMinimo: nil, alto: alto))
    }

    /// Una hoja con ancho (y alto) minimos en el iPad; a lo que haya en el
    /// movil.
    func anchoDeHoja(minimo: CGFloat, ideal: CGFloat? = nil, altoMinimo: CGFloat? = nil) -> some View {
        modifier(ModificadorAnchoDeHoja(ancho: nil, minimo: minimo, ideal: ideal, altoMinimo: altoMinimo, alto: nil))
    }
}
