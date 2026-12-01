import SwiftUI
import WebKit

struct DocumentEditorScreen: View {
    @ObservedObject var session: PhoneSession
    let space: SpacesReadModelSpaceDto
    let project: SpacesReadModelProjectDto
    let document: ProjectDocumentSummaryDto
    let isNew: Bool

    var body: some View {
        DocumentEditorView(session: session, boot: [
            "spaceId": space.spaceId, "sourceProjectId": project.sourceProjectId, "documentId": document.documentId,
            "heading": "\(project.name) document", "projectName": project.name, "parentSpaceName": space.name,
            "newDocument": isNew,
        ], authority: DocumentAuthority(acceptedEpoch: document.acceptedEpoch, grantEpoch: document.grantEpoch,
                                         closed: !space.isActive, readOnly: !space.editable))
        .ignoresSafeArea(edges: .bottom)
        .navigationTitle(project.name)
        .navigationBarTitleDisplayMode(.inline)
    }
}

struct DocumentAuthority: Equatable {
    let acceptedEpoch: UInt64
    let grantEpoch: UInt64
    let closed: Bool
    let readOnly: Bool

    var fields: [String: Any] {
        ["acceptedEpoch": acceptedEpoch, "grantEpoch": grantEpoch, "closed": closed, "readOnly": readOnly]
    }
}

struct DocumentEditorView: UIViewRepresentable {
    @ObservedObject var session: PhoneSession
    let boot: [String: Any]
    let authority: DocumentAuthority

    func makeCoordinator() -> DocumentEditorHost { DocumentEditorHost(session: session) }

    func makeUIView(context: Context) -> WKWebView {
        context.coordinator.open(boot: boot, authority: authority)
    }

    func updateUIView(_ view: WKWebView, context: Context) {
        context.coordinator.follow(authority)
    }

    static func dismantleUIView(_ view: WKWebView, coordinator: DocumentEditorHost) {
        coordinator.close()
    }
}

@MainActor
final class DocumentEditorHost: NSObject, WKScriptMessageHandlerWithReply, WKURLSchemeHandler, WKNavigationDelegate {
    private static let open = NSHashTable<DocumentEditorHost>.weakObjects()
    private let session: PhoneSession
    private var webView: WKWebView?
    private var stopped: Set<ObjectIdentifier> = []
    private var authority: DocumentAuthority?
    private var documentId = ""
    private var askedForDocument = false
    private var flushWaiters: [CheckedContinuation<Void, Never>] = []

    init(session: PhoneSession) { self.session = session }

    func open(boot: [String: Any], authority: DocumentAuthority) -> WKWebView {
        self.authority = authority
        documentId = boot["documentId"] as? String ?? ""
        let boot = boot.merging(authority.fields) { $1 }
        let configuration = WKWebViewConfiguration()
        configuration.setURLSchemeHandler(self, forURLScheme: "facets-editor")
        configuration.setURLSchemeHandler(self, forURLScheme: "facets-file")
        let json = (try? JSONSerialization.data(withJSONObject: boot)).flatMap { String(data: $0, encoding: .utf8) } ?? "{}"
        configuration.userContentController.addUserScript(WKUserScript(
            source: "window.__facetsDocument = \(json);", injectionTime: .atDocumentStart, forMainFrameOnly: true))
        configuration.userContentController.addScriptMessageHandler(self, contentWorld: .page, name: "facets")
        let view = WKWebView(frame: .zero, configuration: configuration)
        view.isInspectable = false
        view.navigationDelegate = self
        view.load(URLRequest(url: URL(string: "facets-editor://app/index.html")!))
        webView = view
        Self.open.add(self)
        return view
    }

    nonisolated static func runtimeUpdated(_ json: String) {
        DispatchQueue.main.async {
            for editor in open.allObjects { editor.emit("facets://app-runtime-updated", json) }
        }
    }

    func follow(_ next: DocumentAuthority) {
        guard next != authority else { return }
        authority = next
        call("window.__facetsDocumentAuthority && window.__facetsDocumentAuthority(authority)", ["authority": next.fields])
    }

    func close() {
        guard askedForDocument else { return finishClosing() }
        session.closingEditors.insert(self)
        emit("facets://flush-pending-saves", "1")
    }

    private func emit(_ event: String, _ payloadJson: String) {
        call("window.__facetsNative && window.__facetsNative.emit(event, payload)", ["event": event, "payload": payloadJson])
    }

    private func call(_ script: String, _ arguments: [String: Any]) {
        webView?.callAsyncJavaScript(script, arguments: arguments, in: nil, in: .page)
    }

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) async -> (Any?, String?) {
        guard message.frameInfo.isMainFrame, message.frameInfo.securityOrigin.protocol == "facets-editor",
              let body = message.body as? [String: Any], let command = body["command"] as? String else {
            return (nil, "The document editor is unavailable.")
        }
        switch command {
        case "facets_window_pending_saves_flushed":
            finishClosing()
            return ("null", nil)
        default:
            if command == "facets_documents_get_project_document" {
                askedForDocument = true
                while let earlier = session.closingEditors.first(where: { $0 !== self && $0.documentId == documentId }) {
                    await withCheckedContinuation { earlier.flushWaiters.append($0) }
                }
            }
            let sent = await session.documentEditorSend(command, body["request"] as? String ?? "null")
            return (sent.value, sent.words)
        }
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        askedForDocument = false
        if session.closingEditors.contains(self) { finishClosing() } else { webView.reload() }
    }

    private func finishClosing() {
        webView?.configuration.userContentController.removeAllScriptMessageHandlers()
        webView = nil
        session.closingEditors.remove(self)
        flushWaiters.forEach { $0.resume() }
        flushWaiters = []
    }

    func webView(_ webView: WKWebView, start task: any WKURLSchemeTask) {
        guard let url = task.request.url else { return }
        Task {
            if url.scheme == "facets-editor" {
                let file = Bundle.main.url(forResource: "editor", withExtension: nil)?.appendingPathComponent(url.path)
                guard let file, let data = try? Data(contentsOf: file) else { return fail(task) }
                respond(task, url: url, type: FileHandoff.mimeType(ofExtension: file.pathExtension), data: data)
            } else {
                let parts = url.path.split(separator: "/").map(String.init)
                guard let spaceId = url.host, parts.count == 2,
                      let embed = await session.fileEmbed(spaceId: spaceId, fileId: parts[0], original: parts[1] == "original") else {
                    return fail(task)
                }
                respond(task, url: url, type: embed.contentType, data: embed.bytes)
            }
        }
    }

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction) async -> WKNavigationActionPolicy {
        guard let url = action.request.url else { return .cancel }
        if url.scheme == "facets-editor", action.targetFrame?.isMainFrame == true { return .allow }
        if ["https", "mailto"].contains(url.scheme) { await PhoneApp.open(url) }
        return .cancel
    }

    func webView(_ webView: WKWebView, stop task: any WKURLSchemeTask) {
        stopped.insert(ObjectIdentifier(task))
    }

    private func respond(_ task: any WKURLSchemeTask, url: URL, type: String, data: Data) {
        guard stopped.remove(ObjectIdentifier(task)) == nil else { return }
        let response = HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: [
            "Content-Type": type, "X-Content-Type-Options": "nosniff", "Cache-Control": "no-store",
        ])!
        task.didReceive(response)
        task.didReceive(data)
        task.didFinish()
    }

    private func fail(_ task: any WKURLSchemeTask) {
        guard stopped.remove(ObjectIdentifier(task)) == nil else { return }
        task.didReceive(HTTPURLResponse(url: task.request.url!, statusCode: 404, httpVersion: nil, headerFields: nil)!)
        task.didFinish()
    }
}
