import Foundation
import Security

/// XPC service identifier for isolated read-only PDF inspection.
public let feReaderXPCServiceName = "com.edithatogo.fe-reader.xpc-inspector"

/// XPC protocol exposed by `FeReaderXPCWorker` for out-of-process PDF inspection.
@objc public protocol FeReaderInspectorXPCProtocol {
    func inspectPDF(
        atPath path: String,
        cliPath: String,
        withReply reply: @escaping @Sendable (Int32, String, String) -> Void
    )
    func securityScanPDF(
        atPath path: String,
        cliPath: String,
        withReply reply: @escaping @Sendable (Int32, String, String) -> Void
    )
}

/// Persistent local-only recent document record (shared with WidgetKit via App Group / Application Support).
public struct SharedRecentRecord: Codable, Sendable, Identifiable, Equatable {
    public var id: String { path }
    public let path: String
    public let fileName: String
    public let pageCount: Int
    public let lastOpened: Date

    public init(path: String, fileName: String, pageCount: Int, lastOpened: Date = .now) {
        self.path = path
        self.fileName = fileName
        self.pageCount = pageCount
        self.lastOpened = lastOpened
    }
}

/// Local-only JSON store for recent documents (zero cloud sync).
public enum LocalRecentsStore {
    private static var storeURL: URL {
        let appSupport = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? FileManager.default.temporaryDirectory
        let dir = appSupport.appendingPathComponent("FeReader", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir.appendingPathComponent("recents.json")
    }

    public static func load() -> [SharedRecentRecord] {
        guard let data = try? Data(contentsOf: storeURL),
              let records = try? JSONDecoder().decode([SharedRecentRecord].self, from: data) else {
            return []
        }
        return records
    }

    public static func record(_ entry: SharedRecentRecord, maxItems: Int = 10) {
        var items = load().filter { $0.path != entry.path }
        items.insert(entry, at: 0)
        if items.count > maxItems {
            items.removeLast(items.count - maxItems)
        }
        if let data = try? JSONEncoder().encode(items) {
            try? data.write(to: storeURL, options: .atomic)
        }
    }
}
