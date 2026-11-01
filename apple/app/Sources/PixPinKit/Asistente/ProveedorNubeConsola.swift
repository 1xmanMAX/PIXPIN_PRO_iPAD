import Foundation

// Lo que el Mac llama `ProveedorNube.claude`/`.deepseek` y su `consola`
// (donde se saca la clave), sobre el `ProveedorNube` del iPad (`HojaClaves`).
extension ProveedorNube {
    static var claude: ProveedorNube { todos.first { $0.id == "claude" }! }
    static var deepseek: ProveedorNube { todos.first { $0.id == "deepseek" }! }

    /// Donde se saca la clave («console.anthropic.com»).
    var consola: String { dondeSacarla.host ?? dondeSacarla.absoluteString }
}
