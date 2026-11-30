import CryptoKit
import Foundation

/// Normalized page rectangle in PDF points used by markup commit plans.
public struct MarkupRect: Codable, Sendable, Equatable {
    public let x1: Double
    public let y1: Double
    public let x2: Double
    public let y2: Double

    public init(x1: Double, y1: Double, x2: Double, y2: Double) {
        self.x1 = min(x1, x2)
        self.y1 = min(y1, y2)
        self.x2 = max(x1, x2)
        self.y2 = max(y1, y2)
    }

    /// Width in PDF points.
    public var width: Double { x2 - x1 }

    /// Height in PDF points.
    public var height: Double { y2 - y1 }

    /// Comma-separated CLI representation.
    public var cliArgument: String {
        "\(x1),\(y1),\(x2),\(y2)"
    }

    /// True when the rectangle has a non-zero area.
    public var isUsable: Bool {
        width > 0.5 && height > 0.5
    }
}

/// Plan-stage record for a PaperKit markup commit.
///
/// The plan is always `approvedForApply == false`; apply requires an explicit approval token at
/// commit time so the `OperationIntent -> PatchPlan -> Review/Policy -> Apply -> Verify ->
/// AuditReceipt` pipeline cannot be skipped.
public struct MarkupPatchPlan: Codable, Sendable, Equatable, Identifiable {
    public var id: String { planId }
    public let planId: String
    public let intentId: String
    public let documentPath: String
    public let documentSha256: String
    public let markupDigest: String
    public let pageIndex: Int
    public let rect: MarkupRect
    public let contents: String
    public let subtype: String
    public let requiresReview: Bool
    public let approvedForApply: Bool
    public let createdAtIso: String

    /// Drafts a review-required plan for a PaperKit markup overlay.
    ///
    /// - Parameters:
    ///   - documentPath: Local PDF path the markup targets.
    ///   - pageIndex: Zero-based page index.
    ///   - rect: Markup bounds in PDF points.
    ///   - contents: User-visible callout text committed as a `FreeText` annotation.
    ///   - markupData: PaperKit `PaperMarkup.dataRepresentation()` payload used for the plan digest.
    public static func draft(
        documentPath: String,
        pageIndex: Int,
        rect: MarkupRect,
        contents: String,
        markupData: Data,
        now: Date = .now
    ) throws -> MarkupPatchPlan {
        let trimmed = contents.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            throw MarkupCommitError.emptyContents
        }
        guard pageIndex >= 0 else {
            throw MarkupCommitError.invalidPage
        }
        guard rect.isUsable else {
            throw MarkupCommitError.invalidBounds
        }
        let document = try Data(contentsOf: URL(fileURLWithPath: documentPath))
        let planId = "paperkit-markup-\(UUID().uuidString.lowercased())"
        return MarkupPatchPlan(
            planId: planId,
            intentId: UUID().uuidString.lowercased(),
            documentPath: documentPath,
            documentSha256: sha256Hex(document),
            markupDigest: sha256Hex(markupData),
            pageIndex: pageIndex,
            rect: rect,
            contents: trimmed,
            subtype: "FreeText",
            requiresReview: true,
            approvedForApply: false,
            createdAtIso: ISO8601DateFormatter().string(from: now)
        )
    }

    private static func sha256Hex(_ data: Data) -> String {
        SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
    }
}

/// Result returned by a command runner used by the markup commit coordinator.
public struct MarkupCommandResult: Sendable, Equatable {
    public let exitCode: Int32
    public let stdout: String
    public let stderr: String

    public init(exitCode: Int32, stdout: String, stderr: String) {
        self.exitCode = exitCode
        self.stdout = stdout
        self.stderr = stderr
    }
}

/// Audit receipt captured from the verified annotation apply response.
public struct MarkupAuditReceipt: Codable, Sendable, Equatable {
    public let receiptId: String
    public let planId: String
    public let verificationStatus: String
    public let summary: String
    public let fingerprintAfter: String

    enum CodingKeys: String, CodingKey {
        case receiptId = "receipt_id"
        case planId = "plan_id"
        case verificationStatus = "verification_status"
        case summary
        case fingerprintAfter
    }
}

/// Verified commit result surfaced by the PaperKit overlay.
public struct MarkupCommitResult: Sendable, Equatable {
    public let receipt: MarkupAuditReceipt
    public let outputPath: String
    public let stdout: String
}

/// Markup commit errors.
public enum MarkupCommitError: Error, Sendable, Equatable {
    case emptyContents
    case invalidPage
    case invalidBounds
    case missingApprovalToken
    case staleDocument
    case commandFailed(String)
    case invalidResponse(String)
    case verificationFailed(String)
}

/// Commits a review-approved markup plan through the annotation apply path.
public enum MarkupCommitCoordinator {
    /// Builds the CLI arguments for an approved markup plan.
    public static func arguments(
        plan: MarkupPatchPlan,
        outputPath: String,
        approvalToken: String,
        markupFilePath: String? = nil,
        signKeyHex: String? = nil
    ) -> [String] {
        var args = [
            "annotate", plan.documentPath,
            "--output", outputPath,
            "--page", String(plan.pageIndex),
            "--subtype", plan.subtype,
            "--contents", plan.contents,
            "--rect", plan.rect.cliArgument,
            "--approval-token", approvalToken,
            "--plan-id", plan.planId,
            "--json",
        ]
        if let markupFilePath, !markupFilePath.isEmpty {
            args.append(contentsOf: ["--markup-file", markupFilePath])
        }
        if let signKeyHex, !signKeyHex.isEmpty {
            args.append(contentsOf: ["--sign-key-hex", signKeyHex])
        }
        return args
    }

    /// Applies the plan only when the approval token is present and the document hash still matches.
    public static func commit(
        plan: MarkupPatchPlan,
        outputPath: String,
        approvalToken: String,
        markupData: Data? = nil,
        runner: ([String]) -> MarkupCommandResult,
        signKeyHex: String? = nil
    ) throws -> MarkupCommitResult {
        guard !approvalToken.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            throw MarkupCommitError.missingApprovalToken
        }
        let current = try Data(contentsOf: URL(fileURLWithPath: plan.documentPath))
        let currentHash = SHA256.hash(data: current).map { String(format: "%02x", $0) }.joined()
        guard currentHash == plan.documentSha256 else {
            throw MarkupCommitError.staleDocument
        }

        var markupFile: URL?
        defer {
            if let markupFile {
                try? FileManager.default.removeItem(at: markupFile)
            }
        }
        if let markupData {
            guard SHA256.hash(data: markupData).map({ String(format: "%02x", $0) }).joined()
                == plan.markupDigest else {
                throw MarkupCommitError.verificationFailed("markup digest does not match the approved plan")
            }
            let file = FileManager.default.temporaryDirectory
                .appendingPathComponent("\(plan.planId).papermarkup")
            try markupData.write(to: file, options: .atomic)
            markupFile = file
        }

        let result = runner(
            arguments(
                plan: plan,
                outputPath: outputPath,
                approvalToken: approvalToken,
                markupFilePath: markupFile?.path,
                signKeyHex: signKeyHex
            )
        )
        guard result.exitCode == 0 else {
            throw MarkupCommitError.commandFailed(
                result.stderr.isEmpty ? "apply exited \(result.exitCode)" : result.stderr
            )
        }
        guard let data = result.stdout.data(using: .utf8),
              let envelope = try? JSONDecoder().decode(MarkupMutationEnvelope.self, from: data) else {
            throw MarkupCommitError.invalidResponse("apply did not return a mutation receipt")
        }
        guard envelope.receipt.planId == plan.planId else {
            throw MarkupCommitError.verificationFailed("receipt plan id does not match the approved plan")
        }
        guard envelope.receipt.verificationStatus == "passed" else {
            throw MarkupCommitError.verificationFailed(
                "receipt verification status is \(envelope.receipt.verificationStatus)"
            )
        }
        guard envelope.fingerprintAfter.sha256Hex == envelope.receipt.documentFingerprintAfter?.sha256Hex else {
            throw MarkupCommitError.verificationFailed("receipt fingerprint does not match the applied document")
        }
        let receipt = MarkupAuditReceipt(
            receiptId: envelope.receipt.receiptId,
            planId: envelope.receipt.planId,
            verificationStatus: envelope.receipt.verificationStatus,
            summary: envelope.receipt.summary,
            fingerprintAfter: envelope.fingerprintAfter.sha256Hex
        )
        return MarkupCommitResult(receipt: receipt, outputPath: outputPath, stdout: result.stdout)
    }
}

struct MarkupMutationEnvelope: Decodable, Sendable {
    let summary: String
    let receipt: Receipt
    let fingerprintAfter: Fingerprint

    struct Receipt: Decodable, Sendable {
        let receiptId: String
        let planId: String
        let verificationStatus: String
        let summary: String
        let documentFingerprintAfter: Fingerprint?

        enum CodingKeys: String, CodingKey {
            case receiptId = "receipt_id"
            case planId = "plan_id"
            case verificationStatus = "verification_status"
            case summary
            case documentFingerprintAfter = "document_fingerprint_after"
        }
    }

    struct Fingerprint: Decodable, Sendable {
        let sha256Hex: String

        enum CodingKeys: String, CodingKey {
            case sha256Hex = "sha256_hex"
        }
    }

    enum CodingKeys: String, CodingKey {
        case summary
        case receipt
        case fingerprintAfter = "fingerprint_after"
    }
}
