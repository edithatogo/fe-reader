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

    func testDocumentConversionKindClassification() {
        XCTAssertEqual(DocumentConversionKind.classify(fileExtension: "md"), .markdown)
        XCTAssertEqual(DocumentConversionKind.classify(fileExtension: "DOCX"), .officeWord)
        XCTAssertEqual(DocumentConversionKind.classify(fileExtension: "rtfd"), .richText)
        XCTAssertEqual(DocumentConversionKind.classify(fileExtension: "odt"), .openDocument)
        XCTAssertEqual(DocumentConversionKind.classify(fileExtension: "webarchive"), .webArchive)
        XCTAssertEqual(DocumentConversionKind.classify(fileExtension: "heic"), .image)
        XCTAssertEqual(DocumentConversionKind.classify(fileExtension: "svg"), .svg)
    }

    func testMarkdownHtmlRendererEscapesScriptAndRendersBlocks() {
        let md = """
        # Title <script>alert(1)</script>

        - Item **bold** and `code`
        - [Docs](https://example.com)

        ```
        let x = 1 < 2
        ```
        """
        let html = MarkdownHtmlRenderer.renderDocument(markdown: md, title: "Spec")
        XCTAssertFalse(html.contains("<script>"))
        XCTAssertTrue(html.contains("<h1>Title &lt;script&gt;alert(1)&lt;/script&gt;</h1>"))
        XCTAssertTrue(html.contains("<ul>"))
        XCTAssertTrue(html.contains("<strong>bold</strong>"))
        XCTAssertTrue(html.contains("<code>code</code>"))
        XCTAssertTrue(html.contains("<a href=\"https://example.com\">Docs</a>"))
        XCTAssertTrue(html.contains("<pre><code>\nlet x = 1 &lt; 2\n</code></pre>"))
    }

    func testLinkSafetyInspectorFlagsSuspiciousLinks() {
        XCTAssertEqual(LinkSafetyInspector.evaluate(urlString: "https://example.com/docs"), .safeHttps)
        XCTAssertEqual(LinkSafetyInspector.evaluate(urlString: "http://example.com/docs"), .cautionHttp)
        XCTAssertEqual(LinkSafetyInspector.evaluate(urlString: "https://192.168.1.10/login"), .suspiciousHost)
        XCTAssertEqual(LinkSafetyInspector.evaluate(urlString: "https://xn--pple-43d.com"), .suspiciousHost)
        XCTAssertEqual(LinkSafetyInspector.evaluate(urlString: "javascript:alert(1)"), .suspiciousScheme)
        XCTAssertEqual(LinkSafetyInspector.evaluate(urlString: "file:///etc/passwd"), .suspiciousScheme)
        XCTAssertEqual(LinkSafetyInspector.evaluate(urlString: "HTTPS://EXAMPLE.COM"), .safeHttps)
        XCTAssertEqual(LinkSafetyInspector.evaluate(urlString: "https:///nohost"), .suspiciousHost)
    }

    func testMarkdownHtmlRendererHandlesOrderedListsBlockquotesAndRules() {
        let md = """
        > Quoted *emphasis*

        ---

        1. First
        2. Second
        """
        let html = MarkdownHtmlRenderer.renderDocument(markdown: md, title: "Edge")
        XCTAssertTrue(html.contains("<blockquote><p>Quoted <em>emphasis</em></p></blockquote>"))
        XCTAssertTrue(html.contains("<hr>"))
        XCTAssertTrue(html.contains("<ol>"))
        XCTAssertTrue(html.contains("<li>First</li>"))
        XCTAssertTrue(html.contains("<li>Second</li>"))
    }

    func testLocalReviewPacketRoundTrip() throws {
        let packet = LocalReviewPacket(
            documentName: "spec.pdf",
            sha256Prefix: "abcdef012345",
            pageCount: 4,
            annotationCount: 2,
            timestampIso: "2026-11-30T19:40:00Z"
        )
        let data = try JSONEncoder().encode(packet)
        let decoded = try JSONDecoder().decode(LocalReviewPacket.self, from: data)
        XCTAssertEqual(decoded, packet)
    }
}
