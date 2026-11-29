import Foundation
import SwiftUI

/// iOS SwiftUI / UIDocumentBrowser wrapper scaffold for Fe Reader (Track BT).
/// Delegates all intents and plans to `fe_reader_uniffi`; mutations remain plan-only.
public struct MobilePlanResult: Equatable {
    public let planId: String
    public let writeMode: String
    public let approvedForApply: Bool
}

public protocol UniFfiMobileBridge {
    func planMobileWorkflowAction(source: String, documentId: String, action: String) -> MobilePlanResult
}

public enum MobileWorkflowAction: String, CaseIterable {
    case open, search, inspect, validate, accessibility
    case annotate, formFill = "form_fill", pageOrg = "page_org", redact, convert
}

@MainActor
public final class FeReaderIosShellModel: ObservableObject {
    @Published public private(set) var documentURL: URL?
    @Published public private(set) var currentPage: Int = 0
    @Published public var searchQuery: String = ""
    @Published public private(set) var lastPlanSummary: String?

    private let bridge: UniFfiMobileBridge

    public init(bridge: UniFfiMobileBridge) {
        self.bridge = bridge
    }

    public func openDocument(url: URL) -> MobilePlanResult {
        documentURL = url
        currentPage = 0
        return bridge.planMobileWorkflowAction(source: "ui", documentId: url.absoluteString, action: MobileWorkflowAction.open.rawValue)
    }

    public func triggerPlanOnly(_ action: MobileWorkflowAction) -> MobilePlanResult {
        let docId = documentURL?.absoluteString ?? "unopened"
        let plan = bridge.planMobileWorkflowAction(source: "ui", documentId: docId, action: action.rawValue)
        precondition(!plan.approvedForApply, "iOS shell wrapper must remain plan-only")
        lastPlanSummary = "\(action.rawValue):\(plan.writeMode)"
        return plan
    }
}
