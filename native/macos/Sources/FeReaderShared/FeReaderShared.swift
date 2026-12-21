import Foundation
import Security
import SwiftData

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

/// SwiftData local-only recent document model (`cloudKitDatabase: .none`).
@available(macOS 14.0, *)
@Model
public final class SavedRecentRecord {
    @Attribute(.unique) public var path: String
    public var fileName: String
    public var pageCount: Int
    public var lastOpened: Date
    public var bookmarkData: Data?

    public init(
        path: String,
        fileName: String,
        pageCount: Int,
        lastOpened: Date = .now,
        bookmarkData: Data? = nil
    ) {
        self.path = path
        self.fileName = fileName
        self.pageCount = pageCount
        self.lastOpened = lastOpened
        self.bookmarkData = bookmarkData
    }

    public func resolveSecurityScopedURL() -> URL? {
        guard let bookmarkData else { return URL(fileURLWithPath: path) }
        var isStale = false
        #if os(macOS)
        let options: URL.BookmarkResolutionOptions = [.withSecurityScope]
        #else
        let options: URL.BookmarkResolutionOptions = []
        #endif
        return try? URL(
            resolvingBookmarkData: bookmarkData,
            options: options,
            relativeTo: nil,
            bookmarkDataIsStale: &isStale
        )
    }
}

/// Local-only SwiftData store for recent documents (zero cloud sync).
@available(macOS 14.0, iOS 17.0, *)
@MainActor
public enum SwiftDataRecentsStore {
    public static func makeContainer(inMemory: Bool = false) throws -> ModelContainer {
        let schema = Schema([SavedRecentRecord.self])
        let config = ModelConfiguration(
            schema: schema,
            isStoredInMemoryOnly: inMemory,
            cloudKitDatabase: .none
        )
        return try ModelContainer(for: schema, configurations: [config])
    }

    public static func record(
        in container: ModelContainer,
        path: String,
        fileName: String,
        pageCount: Int,
        securityScopedBookmark: Data? = nil
    ) throws {
        let context = container.mainContext
        let descriptor = FetchDescriptor<SavedRecentRecord>(
            predicate: #Predicate { $0.path == path }
        )
        #if os(macOS)
        let bookmarkOptions: URL.BookmarkCreationOptions = [.withSecurityScope]
        #else
        let bookmarkOptions: URL.BookmarkCreationOptions = [.minimalBookmark]
        #endif
        let bookmark = securityScopedBookmark ?? (try? URL(fileURLWithPath: path).bookmarkData(
            options: bookmarkOptions,
            includingResourceValuesForKeys: nil,
            relativeTo: nil
        ))
        if let existing = try context.fetch(descriptor).first {
            existing.fileName = fileName
            existing.pageCount = pageCount
            existing.lastOpened = .now
            if let bookmark { existing.bookmarkData = bookmark }
        } else {
            context.insert(
                SavedRecentRecord(
                    path: path,
                    fileName: fileName,
                    pageCount: pageCount,
                    bookmarkData: bookmark
                )
            )
        }
        try context.save()
    }

    public static func load(from container: ModelContainer) throws -> [SharedRecentRecord] {
        let context = container.mainContext
        let descriptor = FetchDescriptor<SavedRecentRecord>(
            sortBy: [SortDescriptor(\.lastOpened, order: .reverse)]
        )
        return try context.fetch(descriptor).map {
            SharedRecentRecord(
                path: $0.path,
                fileName: $0.fileName,
                pageCount: $0.pageCount,
                lastOpened: $0.lastOpened
            )
        }
    }
}
