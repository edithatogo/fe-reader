import BackgroundTasks
import CryptoTokenKit
import Foundation
import LocalAuthentication
import Network
import PDFKit
import PencilKit
import QuickLook
import SwiftUI
import UniformTypeIdentifiers
import Vision
#if canImport(VisionKit)
import VisionKit
#endif
import WebKit
#if canImport(UIKit)
import UIKit
#endif

/// iOS SwiftUI / UIDocumentBrowser wrapper scaffold for Fe Reader (Track BT / Track CF).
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

public struct PlanOnlyUniFfiMobileBridge: UniFfiMobileBridge {
    public init() {}

    public func planMobileWorkflowAction(source: String, documentId: String, action: String) -> MobilePlanResult {
        let writeMode = (action == "redact" || action == "annotate" || action == "form_fill" || action == "page_org")
            ? "plan_only"
            : "no_write"
        return MobilePlanResult(
            planId: "uniffi-plan-\(action)-\(abs(documentId.hashValue))",
            writeMode: writeMode,
            approvedForApply: false
        )
    }
}

@MainActor
public final class FeReaderIosShellModel: ObservableObject {
    @Published public private(set) var documentURL: URL?
    @Published public private(set) var pdfDocument: PDFDocument?
    @Published public private(set) var currentPage: Int = 0
    @Published public var searchQuery: String = ""
    @Published public private(set) var lastPlanSummary: String?
    @Published public private(set) var ocrText: String = ""
    @Published public private(set) var detectedBarcodes: [String] = []
    @Published public private(set) var hardwareTokenSummary: String = "Not probed"
    @Published public private(set) var statusText: String = "Ready"
    @Published public var showDocumentPicker: Bool = false
    @Published public var showQuickLook: Bool = false
    @Published public var showDocumentCamera: Bool = false
    @Published public var showPencilKitMarkup: Bool = false
    @Published public var showMarkdownPreview: Bool = false
    @Published public var markdownHTML: String = ""
    @Published public var enableLocalPeerReview: Bool = false

    private let bridge: UniFfiMobileBridge
    private var peerListener: NWListener?

    public init(bridge: UniFfiMobileBridge) {
        self.bridge = bridge
    }

    @discardableResult
    public func openDocument(url: URL) -> MobilePlanResult {
        documentURL = url
        pdfDocument = PDFDocument(url: url)
        currentPage = 0
        ocrText = ""
        detectedBarcodes = []
        statusText = "Opened \(url.lastPathComponent)"
        return bridge.planMobileWorkflowAction(source: "ui", documentId: url.absoluteString, action: MobileWorkflowAction.open.rawValue)
    }

    @discardableResult
    public func triggerPlanOnly(_ action: MobileWorkflowAction) -> MobilePlanResult {
        let docId = documentURL?.absoluteString ?? "unopened"
        let plan = bridge.planMobileWorkflowAction(source: "ui", documentId: docId, action: action.rawValue)
        precondition(!plan.approvedForApply, "iOS shell wrapper must remain plan-only")
        lastPlanSummary = "\(action.rawValue):\(plan.writeMode)"
        return plan
    }

    public func probeHardwareTokens() {
        let tokens = TKTokenWatcher().tokenIDs
        hardwareTokenSummary = tokens.isEmpty
            ? "0 hardware tokens connected"
            : "\(tokens.count) token(s): \(tokens.joined(separator: ", "))"
        statusText = "CryptoTokenKit: \(hardwareTokenSummary)"
    }

    public func authenticateBiometricForHighRisk(reason: String, onApproved: @escaping @MainActor () -> Void) {
        let context = LAContext()
        var error: NSError?
        guard context.canEvaluatePolicy(.deviceOwnerAuthentication, error: &error) else {
            statusText = "Biometric/passcode auth unavailable"
            return
        }
        context.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: reason) { success, evalError in
            Task { @MainActor in
                if success {
                    onApproved()
                } else {
                    self.statusText = evalError?.localizedDescription ?? "Authentication cancelled"
                }
            }
        }
    }

    public func toggleLocalPeerReview(enabled: Bool) {
        peerListener?.cancel()
        peerListener = nil
        if enabled {
            do {
                let listener = try NWListener(using: .tcp)
                listener.service = NWListener.Service(name: "Fe Reader Mobile", type: "_fe-reader-rev._tcp")
                listener.newConnectionHandler = { connection in
                    connection.cancel()
                }
                listener.start(queue: .main)
                peerListener = listener
                statusText = "Network Bonjour: advertising local review session"
            } catch {
                enableLocalPeerReview = false
                statusText = "Network peer review failed: \(error.localizedDescription)"
            }
        } else {
            statusText = "Network Bonjour: local peer review stopped"
        }
    }

    public static func scheduleOfflineMaintenanceTask() {
        let request = BGAppRefreshTaskRequest(identifier: "com.edithatogo.fe-reader.offline-maintenance")
        request.earliestBeginDate = Date(timeIntervalSinceNow: 15 * 60)
        try? BGTaskScheduler.shared.submit(request)
    }

    #if canImport(UIKit)
    public func recognizeTextAndBarcodesOnCurrentPage() {
        guard let page = pdfDocument?.page(at: currentPage) else {
            statusText = "Open a PDF to run Vision scan"
            return
        }
        let thumb = page.thumbnail(of: CGSize(width: 1400, height: 1800), for: .mediaBox)
        guard let cgImage = thumb.cgImage else { return }
        statusText = "Running Vision OCR & barcode scan…"
        Task.detached(priority: .userInitiated) {
            let textReq = VNRecognizeTextRequest()
            textReq.recognitionLevel = .accurate
            let barcodeReq = VNDetectBarcodesRequest()
            let handler = VNImageRequestHandler(cgImage: cgImage, options: [:])
            do {
                try handler.perform([textReq, barcodeReq])
                let lines = (textReq.results ?? []).compactMap { $0.topCandidates(1).first?.string }
                let codes = (barcodeReq.results ?? []).compactMap { obs -> String? in
                    guard let val = obs.payloadStringValue, !val.isEmpty else { return nil }
                    return "[\(obs.symbology.rawValue)] \(val)"
                }
                await MainActor.run { [weak self] in
                    self?.ocrText = lines.joined(separator: "\n")
                    self?.detectedBarcodes = codes
                    self?.statusText = "Vision extracted \(lines.count) line(s), \(codes.count) barcode(s)"
                }
            } catch {
                await MainActor.run { [weak self] in
                    self?.statusText = "Vision scan failed: \(error.localizedDescription)"
                }
            }
        }
    }

    public func saveScannedImagesAsPDF(_ images: [UIImage]) {
        guard !images.isEmpty else { return }
        let pdf = PDFDocument()
        for (idx, image) in images.enumerated() {
            if let page = PDFPage(image: image) {
                pdf.insert(page, at: idx)
            }
        }
        let dest = FileManager.default.temporaryDirectory
            .appendingPathComponent("fe-reader-ios-scan-\(Int(Date().timeIntervalSince1970)).pdf")
        if pdf.write(to: dest) {
            _ = openDocument(url: dest)
            statusText = "Saved \(images.count)-page camera scan to PDF"
        }
    }
    #endif
}

#if canImport(UIKit)
public struct IosPdfViewerRepresentable: UIViewRepresentable {
    public let document: PDFDocument?

    public init(document: PDFDocument?) {
        self.document = document
    }

    public func makeUIView(context: Context) -> PDFView {
        let view = PDFView()
        view.autoScales = true
        view.displayMode = .singlePageContinuous
        view.document = document
        return view
    }

    public func updateUIView(_ uiView: PDFView, context: Context) {
        if uiView.document !== document {
            uiView.document = document
        }
    }
}

public struct IosDocumentPickerRepresentable: UIViewControllerRepresentable {
    public let onPick: (URL) -> Void

    public init(onPick: @escaping (URL) -> Void) {
        self.onPick = onPick
    }

    public func makeCoordinator() -> Coordinator {
        Coordinator(onPick: onPick)
    }

    public func makeUIViewController(context: Context) -> UIDocumentPickerViewController {
        var types: [UTType] = [.pdf, .html, .plainText, .rtf, .png, .jpeg, .heic]
        if let md = UTType(filenameExtension: "md") { types.append(md) }
        if let docx = UTType(filenameExtension: "docx") { types.append(docx) }
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: types, asCopy: true)
        picker.delegate = context.coordinator
        return picker
    }

    public func updateUIViewController(_ uiViewController: UIDocumentPickerViewController, context: Context) {}

    public final class Coordinator: NSObject, UIDocumentPickerDelegate {
        let onPick: (URL) -> Void
        init(onPick: @escaping (URL) -> Void) { self.onPick = onPick }
        public func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
            if let url = urls.first { onPick(url) }
        }
    }
}

public struct IosQuickLookPreviewRepresentable: UIViewControllerRepresentable {
    public let url: URL

    public init(url: URL) {
        self.url = url
    }

    public func makeCoordinator() -> Coordinator {
        Coordinator(url: url)
    }

    public func makeUIViewController(context: Context) -> QLPreviewController {
        let controller = QLPreviewController()
        controller.dataSource = context.coordinator
        return controller
    }

    public func updateUIViewController(_ uiViewController: QLPreviewController, context: Context) {}

    public final class Coordinator: NSObject, QLPreviewControllerDataSource {
        let url: URL
        init(url: URL) { self.url = url }
        public func numberOfPreviewItems(in controller: QLPreviewController) -> Int { 1 }
        public func previewController(_ controller: QLPreviewController, previewItemAt index: Int) -> any QLPreviewItem {
            url as NSURL
        }
    }
}

public struct IosPencilKitCanvasRepresentable: UIViewRepresentable {
    @Binding public var drawing: PKDrawing

    public init(drawing: Binding<PKDrawing>) {
        self._drawing = drawing
    }

    public func makeUIView(context: Context) -> PKCanvasView {
        let canvas = PKCanvasView()
        canvas.drawingPolicy = .anyInput
        canvas.drawing = drawing
        return canvas
    }

    public func updateUIView(_ uiView: PKCanvasView, context: Context) {
        if uiView.drawing != drawing {
            uiView.drawing = drawing
        }
    }
}

#if canImport(VisionKit)
public struct IosDocumentCameraRepresentable: UIViewControllerRepresentable {
    public let onScan: ([UIImage]) -> Void

    public init(onScan: @escaping ([UIImage]) -> Void) {
        self.onScan = onScan
    }

    public func makeCoordinator() -> Coordinator {
        Coordinator(onScan: onScan)
    }

    public func makeUIViewController(context: Context) -> VNDocumentCameraViewController {
        let vc = VNDocumentCameraViewController()
        vc.delegate = context.coordinator
        return vc
    }

    public func updateUIViewController(_ uiViewController: VNDocumentCameraViewController, context: Context) {}

    public final class Coordinator: NSObject, VNDocumentCameraViewControllerDelegate {
        let onScan: ([UIImage]) -> Void
        init(onScan: @escaping ([UIImage]) -> Void) { self.onScan = onScan }

        public func documentCameraViewController(_ controller: VNDocumentCameraViewController, didFinishWith scan: VNDocumentCameraScan) {
            var pages: [UIImage] = []
            for idx in 0..<scan.pageCount {
                pages.append(scan.imageOfPage(at: idx))
            }
            controller.dismiss(animated: true) {
                self.onScan(pages)
            }
        }

        public func documentCameraViewControllerDidCancel(_ controller: VNDocumentCameraViewController) {
            controller.dismiss(animated: true)
        }
    }
}
#endif

public struct IosMarkdownWebViewRepresentable: UIViewRepresentable {
    public let html: String

    public init(html: String) {
        self.html = html
    }

    public func makeUIView(context: Context) -> WKWebView {
        let webView = WKWebView()
        webView.loadHTMLString(html, baseURL: nil)
        return webView
    }

    public func updateUIView(_ uiView: WKWebView, context: Context) {
        uiView.loadHTMLString(html, baseURL: nil)
    }
}

public struct FeReaderIosRootView: View {
    @ObservedObject public var model: FeReaderIosShellModel
    @State private var drawing = PKDrawing()

    public init(model: FeReaderIosShellModel) {
        self.model = model
    }

    public var body: some View {
        NavigationSplitView {
            List {
                Button("Open File…") { model.showDocumentPicker = true }
                #if canImport(VisionKit)
                if VNDocumentCameraViewController.isSupported {
                    Button("Scan Document…") { model.showDocumentCamera = true }
                }
                #endif
                Button("OCR & Barcodes") { model.recognizeTextAndBarcodesOnCurrentPage() }
                    .disabled(model.pdfDocument == nil)
                Button("Quick Look") { model.showQuickLook = true }
                    .disabled(model.documentURL == nil)
                Button("Apple Pencil / Ink") { model.showPencilKitMarkup = true }
                    .disabled(model.pdfDocument == nil)
                Button("Inspect (Plan-Only)") { _ = model.triggerPlanOnly(.inspect) }
                    .disabled(model.documentURL == nil)
                Button("Tokens (CryptoTokenKit)") { model.probeHardwareTokens() }
                Toggle("Local Peer Review (Network)", isOn: $model.enableLocalPeerReview)
                    .onChange(of: model.enableLocalPeerReview) { _, enabled in
                        model.toggleLocalPeerReview(enabled: enabled)
                    }
            }
            .navigationTitle("Fe Reader")
        } detail: {
            VStack {
                if let doc = model.pdfDocument {
                    IosPdfViewerRepresentable(document: doc)
                } else {
                    ContentUnavailableView("Open or Scan a PDF", systemImage: "doc.text.viewfinder")
                }
                Text(model.statusText)
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                    .padding(.bottom, 6)
            }
        }
        .sheet(isPresented: $model.showDocumentPicker) {
            IosDocumentPickerRepresentable { url in
                model.showDocumentPicker = false
                _ = model.openDocument(url: url)
            }
        }
        .sheet(isPresented: $model.showQuickLook) {
            if let url = model.documentURL {
                IosQuickLookPreviewRepresentable(url: url)
            }
        }
        .sheet(isPresented: $model.showPencilKitMarkup) {
            IosPencilKitCanvasRepresentable(drawing: $drawing)
        }
        #if canImport(VisionKit)
        .sheet(isPresented: $model.showDocumentCamera) {
            IosDocumentCameraRepresentable { images in
                model.saveScannedImagesAsPDF(images)
            }
        }
        #endif
        .onDrop(of: [UTType.fileURL], isTargeted: nil) { providers in
            guard let provider = providers.first(where: { $0.canLoadObject(ofClass: URL.self) }) else {
                return false
            }
            _ = provider.loadObject(ofClass: URL.self) { url, _ in
                guard let url else { return }
                Task { @MainActor in
                    _ = model.openDocument(url: url)
                }
            }
            return true
        }
    }
}

@available(iOS 17.0, *)
public struct FeReaderIosScene: Scene {
    @StateObject private var model = FeReaderIosShellModel(bridge: PlanOnlyUniFfiMobileBridge())

    public init() {}

    public var body: some Scene {
        WindowGroup("Fe Reader") {
            FeReaderIosRootView(model: model)
        }
        WindowGroup("Fe Reader Document", for: URL.self) { $url in
            FeReaderIosRootView(model: model)
                .onAppear {
                    if let url {
                        _ = model.openDocument(url: url)
                    }
                }
        }
        WindowGroup("Markdown Preview", for: String.self) { $html in
            IosMarkdownWebViewRepresentable(html: html ?? "<p>No Markdown loaded</p>")
        }
    }
}
#endif
