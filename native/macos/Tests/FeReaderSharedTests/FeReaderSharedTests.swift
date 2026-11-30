import SwiftData
import XCTest
@testable import FeReaderShared

final class FeReaderSharedTests: XCTestCase {
    @MainActor
    func testSwiftDataRecentsStoreRoundTrip() throws {
        let container = try SwiftDataRecentsStore.makeContainer(inMemory: true)
        try SwiftDataRecentsStore.record(
            in: container,
            path: "/tmp/sample.pdf",
            fileName: "sample.pdf",
            pageCount: 3
        )
        let loaded = try SwiftDataRecentsStore.load(from: container)
        XCTAssertEqual(loaded.count, 1)
        XCTAssertEqual(loaded.first?.fileName, "sample.pdf")
        XCTAssertEqual(loaded.first?.pageCount, 3)

        let raw = try container.mainContext.fetch(FetchDescriptor<SavedRecentRecord>())
        XCTAssertNotNil(raw.first?.resolveSecurityScopedURL())
    }
}
