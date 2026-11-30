import FeReaderShared
import Foundation

final class FeReaderXPCInspector: NSObject, FeReaderInspectorXPCProtocol {
    func inspectPDF(
        atPath path: String,
        cliPath: String,
        withReply reply: @escaping @Sendable (Int32, String, String) -> Void
    ) {
        runCli(arguments: ["inspect", path, "--json"], cliPath: cliPath, reply: reply)
    }

    func securityScanPDF(
        atPath path: String,
        cliPath: String,
        withReply reply: @escaping @Sendable (Int32, String, String) -> Void
    ) {
        runCli(arguments: ["security-scan", path, "--json"], cliPath: cliPath, reply: reply)
    }

    private func runCli(
        arguments: [String],
        cliPath: String,
        reply: @escaping @Sendable (Int32, String, String) -> Void
    ) {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: cliPath)
        process.arguments = arguments

        let stdoutPipe = Pipe()
        let stderrPipe = Pipe()
        process.standardOutput = stdoutPipe
        process.standardError = stderrPipe

        do {
            try process.run()
            process.waitUntilExit()
            let stdout = String(data: stdoutPipe.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8) ?? ""
            let stderr = String(data: stderrPipe.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8) ?? ""
            reply(process.terminationStatus, stdout, stderr)
        } catch {
            reply(1, "", error.localizedDescription)
        }
    }
}

final class ServiceDelegate: NSObject, NSXPCListenerDelegate {
    func listener(_ listener: NSXPCListener, shouldAcceptNewConnection newConnection: NSXPCConnection) -> Bool {
        newConnection.exportedInterface = NSXPCInterface(with: FeReaderInspectorXPCProtocol.self)
        newConnection.exportedObject = FeReaderXPCInspector()
        newConnection.resume()
        return true
    }
}

let delegate = ServiceDelegate()
let listener = NSXPCListener.service()
listener.delegate = delegate
listener.resume()
