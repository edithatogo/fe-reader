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

    func testMarkupPlanRequiresReviewAndHashesInputs() throws {
        let pdf = FileManager.default.temporaryDirectory
            .appendingPathComponent("fe-markup-plan-\(UUID().uuidString).pdf")
        try Data("%PDF-1.7\nmarkup fixture\n".utf8).write(to: pdf)
        defer { try? FileManager.default.removeItem(at: pdf) }

        let plan = try MarkupPatchPlan.draft(
            documentPath: pdf.path,
            pageIndex: 2,
            rect: MarkupRect(x1: 300, y1: 700, x2: 72, y2: 500),
            contents: "  Review this callout  ",
            markupData: Data("paperkit-vector".utf8)
        )

        XCTAssertTrue(plan.requiresReview)
        XCTAssertFalse(plan.approvedForApply)
        XCTAssertEqual(plan.pageIndex, 2)
        XCTAssertEqual(plan.contents, "Review this callout")
        XCTAssertEqual(plan.rect.x1, 72)
        XCTAssertEqual(plan.rect.y2, 700)
        XCTAssertEqual(plan.documentSha256.count, 64)
        XCTAssertEqual(plan.markupDigest.count, 64)
        XCTAssertTrue(plan.planId.hasPrefix("paperkit-markup-"))
    }

    func testMarkupPlanRejectsEmptyContentsAndBounds() throws {
        let pdf = FileManager.default.temporaryDirectory
            .appendingPathComponent("fe-markup-invalid-\(UUID().uuidString).pdf")
        try Data("%PDF-1.7\n".utf8).write(to: pdf)
        defer { try? FileManager.default.removeItem(at: pdf) }

        XCTAssertThrowsError(
            try MarkupPatchPlan.draft(
                documentPath: pdf.path,
                pageIndex: 0,
                rect: MarkupRect(x1: 10, y1: 10, x2: 20, y2: 20),
                contents: "   ",
                markupData: Data()
            )
        )
        XCTAssertThrowsError(
            try MarkupPatchPlan.draft(
                documentPath: pdf.path,
                pageIndex: 0,
                rect: MarkupRect(x1: 10, y1: 10, x2: 10, y2: 10),
                contents: "Callout",
                markupData: Data()
            )
        )
    }

    func testMarkupCommitVerifiesPlanIdAndReceiptStatus() throws {
        let pdf = FileManager.default.temporaryDirectory
            .appendingPathComponent("fe-markup-commit-\(UUID().uuidString).pdf")
        try Data("%PDF-1.7\nmarkup fixture\n".utf8).write(to: pdf)
        defer { try? FileManager.default.removeItem(at: pdf) }

        let plan = try MarkupPatchPlan.draft(
            documentPath: pdf.path,
            pageIndex: 0,
            rect: MarkupRect(x1: 72, y1: 500, x2: 300, y2: 560),
            contents: "Callout",
            markupData: Data("markup".utf8)
        )
        let envelope = """
        {
          "summary": "Added FreeText annotation on page 0",
          "receipt": {
            "receipt_id": "receipt-1",
            "plan_id": "\(plan.planId)",
            "verification_status": "passed",
            "summary": "Added FreeText annotation on page 0",
            "document_fingerprint_after": { "sha256_hex": "abc123", "byte_len": 42 }
          },
          "fingerprint_after": { "sha256_hex": "abc123", "byte_len": 42 }
        }
        """
        let result = try MarkupCommitCoordinator.commit(
            plan: plan,
            outputPath: "/tmp/out.pdf",
            approvalToken: "approved-plan",
            runner: { args in
                XCTAssertTrue(args.contains(plan.planId))
                XCTAssertTrue(args.contains("--approval-token"))
                return MarkupCommandResult(exitCode: 0, stdout: envelope, stderr: "")
            }
        )
        XCTAssertEqual(result.receipt.planId, plan.planId)
        XCTAssertEqual(result.receipt.verificationStatus, "passed")
    }

    func testMarkupCommitRejectsMissingApprovalAndStaleDocument() throws {
        let pdf = FileManager.default.temporaryDirectory
            .appendingPathComponent("fe-markup-stale-\(UUID().uuidString).pdf")
        try Data("%PDF-1.7\noriginal\n".utf8).write(to: pdf)
        defer { try? FileManager.default.removeItem(at: pdf) }
        let plan = try MarkupPatchPlan.draft(
            documentPath: pdf.path,
            pageIndex: 0,
            rect: MarkupRect(x1: 10, y1: 10, x2: 50, y2: 50),
            contents: "Callout",
            markupData: Data("markup".utf8)
        )
        XCTAssertThrowsError(
            try MarkupCommitCoordinator.commit(
                plan: plan,
                outputPath: "/tmp/out.pdf",
                approvalToken: "",
                runner: { _ in MarkupCommandResult(exitCode: 0, stdout: "", stderr: "") }
            )
        ) { error in
            XCTAssertEqual(error as? MarkupCommitError, .missingApprovalToken)
        }

        try Data("%PDF-1.7\nchanged\n".utf8).write(to: pdf)
        XCTAssertThrowsError(
            try MarkupCommitCoordinator.commit(
                plan: plan,
                outputPath: "/tmp/out.pdf",
                approvalToken: "approved-plan",
                runner: { _ in MarkupCommandResult(exitCode: 0, stdout: "", stderr: "") }
            )
        ) { error in
            XCTAssertEqual(error as? MarkupCommitError, .staleDocument)
        }
    }
}
