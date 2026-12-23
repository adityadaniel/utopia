import Foundation
import Security

protocol SecretItems {
    func copy(_ query: [String: Any]) -> (OSStatus, Data?)
    func add(_ attributes: [String: Any]) -> OSStatus
    func update(_ query: [String: Any], _ changes: [String: Any]) -> OSStatus
    func delete(_ query: [String: Any]) -> OSStatus
}

struct SystemKeychain: SecretItems {
    func copy(_ query: [String: Any]) -> (OSStatus, Data?) {
        var out: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &out)
        return (status, out as? Data)
    }

    func add(_ attributes: [String: Any]) -> OSStatus {
        SecItemAdd(attributes as CFDictionary, nil)
    }

    func update(_ query: [String: Any], _ changes: [String: Any]) -> OSStatus {
        SecItemUpdate(query as CFDictionary, changes as CFDictionary)
    }

    func delete(_ query: [String: Any]) -> OSStatus {
        SecItemDelete(query as CFDictionary)
    }
}

struct KeychainError: LocalizedError, Equatable {
    let status: OSStatus

    var errorDescription: String? {
        let reason = SecCopyErrorMessageString(status, nil) as String? ?? "status \(status)"
        return "The Keychain did not save the secret: \(reason)"
    }
}

enum Keychain {
    static let relayToken = "utopia-sync"
    static let e2ePassphrase = "utopia-sync-passphrase"
    static let databasePassphrase = "utopia-db"

    static func get(_ service: String, in items: some SecretItems = SystemKeychain()) -> String? {
        var query = item(service)
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        let (status, data) = items.copy(query)
        guard status == errSecSuccess, let data else { return nil }
        return String(data: data, encoding: .utf8)
    }

    static func set(_ service: String, _ value: String?, in items: some SecretItems = SystemKeychain()) throws {
        let query = item(service)
        guard let value, !value.isEmpty else {
            let status = items.delete(query)
            guard status == errSecSuccess || status == errSecItemNotFound else {
                throw KeychainError(status: status)
            }
            return
        }
        let changes: [String: Any] = [
            kSecValueData as String: Data(value.utf8),
            kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        ]
        var status = items.update(query, changes)
        if status == errSecItemNotFound {
            status = items.add(query.merging(changes) { _, new in new })
        }
        guard status == errSecSuccess else { throw KeychainError(status: status) }
    }

    private static func item(_ service: String) -> [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
        ]
    }
}

struct ConnectFields: Equatable, Sendable {
    var relayURL = ""
    var graphID = ""
    var token = ""
    var passphrase = ""

    var canConnect: Bool {
        !relayURL.trimmingCharacters(in: .whitespaces).isEmpty
            && !graphID.trimmingCharacters(in: .whitespaces).isEmpty
    }

    var needsPlaintextConfirmation: Bool { canConnect && passphrase.isEmpty }
}
