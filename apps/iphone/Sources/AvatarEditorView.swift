import SwiftUI

struct AvatarEditorView: View {
    @ObservedObject var session: PhoneSession
    @State var avatar: ProfileAvatarStatusDto?
    @State private var edit: ProfileAvatarEditResultDto?
    @State private var crop = CropSquare(x: 0, y: 0, size: 1)
    @State private var status = ""
    @State private var busy = false

    var body: some View {
        FacetsForm {
            Section {
                HStack {
                    Spacer()
                    AvatarImage(dataUrl: avatar?.previewDataUrl, name: session.today.name, size: 96)
                    Spacer()
                }
            }
            if let edit, let image = AvatarEditorView.image(edit.previewDataUrl) {
                Section {
                    CropView(image: image, crop: $crop)
                    Button("Save picture") { save(edit) }
                    Button("Cancel", role: .cancel) { cancel(edit) }
                } header: {
                    Text("Crop profile picture")
                } footer: {
                    Text("Drag the square to move it and pinch to resize it. With VoiceOver, swipe up or down to resize and use the actions to move it.")
                }
            } else {
                Section {
                    Button(avatar?.state == .custom ? "Choose another picture" : "Choose picture") { begin(recrop: false) }
                    if avatar?.state == .custom {
                        Button("Re-crop original") { begin(recrop: true) }
                        Button("Remove picture", role: .destructive) { remove() }
                    }
                }
            }
            if !status.isEmpty {
                Section { Text(status) }
            }
        }
        .disabled(busy)
        .inlineTitle("Profile picture")
        .accessibilityAnnouncement(status)
        .onDisappear {
            if let sessionId = edit?.sessionId { Task { await session.cancelAvatarEdit(sessionId: sessionId, onScreen: false) } }
        }
    }

    private func begin(recrop: Bool) {
        work(recrop ? "Opening saved original." : "Opening image picker.") {
            switch await session.beginAvatarEdit(recrop: recrop) {
            case let .success(result?):
                edit = result
                let pixels = AvatarEditorView.pixels(result)
                crop = CropSquare(result.crop, width: pixels.width, height: pixels.height)
                return "Picture selected. Adjust the square crop, then save."
            case .success(nil): return "Picture selection cancelled."
            case let .failure(failure): return failure.words
            }
        }
    }

    private func save(_ edit: ProfileAvatarEditResultDto) {
        guard let sessionId = edit.sessionId else { return }
        work("Saving profile picture.") {
            let pixels = AvatarEditorView.pixels(edit)
            let crop = crop.dto(width: pixels.width, height: pixels.height)
            if let failure = await session.commitAvatar(sessionId: sessionId, crop: crop) { return failure }
            self.edit = nil
            await reload()
            return "Profile picture saved."
        }
    }

    private func cancel(_ edit: ProfileAvatarEditResultDto) {
        guard let sessionId = edit.sessionId else { return }
        work("Cancelling picture changes.") {
            if let failure = await session.cancelAvatarEdit(sessionId: sessionId) { return failure }
            self.edit = nil
            return "Picture changes cancelled."
        }
    }

    private func remove() {
        work("Removing profile picture.") {
            if let failure = await session.removeAvatar() { return failure }
            await reload()
            return "Profile picture removed. Your initials are now shown."
        }
    }

    private func reload() async {
        await session.reread()
        avatar = (session.held(.accountStatus) as AccountBootstrapStatusDto?)?.avatar
    }

    private func work(_ starting: String, _ body: @escaping () async -> String) {
        busy = true
        status = starting
        Task {
            status = await body()
            busy = false
        }
    }

    static func pixels(_ edit: ProfileAvatarEditResultDto) -> CGSize {
        guard let image = image(edit.previewDataUrl) else { return CGSize(width: 1, height: 1) }
        return CGSize(width: image.size.width * image.scale, height: image.size.height * image.scale)
    }

    static func image(_ dataUrl: String?) -> UIImage? {
        guard let dataUrl, let comma = dataUrl.firstIndex(of: ",") else { return nil }
        return Data(base64Encoded: String(dataUrl[dataUrl.index(after: comma)...])).flatMap(UIImage.init(data:))
    }
}

struct CropSquare: Equatable {
    var x: Double
    var y: Double
    var size: Double

    init(x: Double, y: Double, size: Double) {
        self.x = x
        self.y = y
        self.size = size
    }

    init(_ dto: ProfileAvatarCropDto, width: Double, height: Double) {
        let side = min(width, height) * Double(dto.sizeBps) / 10_000
        self.init(x: Double(dto.xBps) / 10_000 * width, y: Double(dto.yBps) / 10_000 * height, size: max(side, 1))
    }

    func dto(width: Double, height: Double) -> ProfileAvatarCropDto {
        let bps = { (value: Double) in UInt16(max(0, min(10_000, (value * 10_000).rounded()))) }
        return ProfileAvatarCropDto(xBps: bps(x / width), yBps: bps(y / height), sizeBps: bps(size / min(width, height)))
    }

    func clamped(width: Double, height: Double) -> CropSquare {
        let size = max(min(self.size, min(width, height)), min(width, height) / 10)
        return CropSquare(x: max(0, min(x, width - size)), y: max(0, min(y, height - size)), size: size)
    }
}

struct CropView: View {
    let image: UIImage
    @Binding var crop: CropSquare
    @State private var start: CropSquare?

    var body: some View {
        GeometryReader { proxy in
            let pixels = CGSize(width: image.size.width * image.scale, height: image.size.height * image.scale)
            let scale = proxy.size.width / pixels.width
            ZStack(alignment: .topLeading) {
                Image(uiImage: image).resizable().scaledToFit()
                Rectangle()
                    .strokeBorder(.white, lineWidth: 2)
                    .background(Color.white.opacity(0.15))
                    .frame(width: crop.size * scale, height: crop.size * scale)
                    .offset(x: crop.x * scale, y: crop.y * scale)
            }
            .gesture(DragGesture().onChanged { value in
                let from = start ?? crop
                start = from
                crop = CropSquare(x: from.x + value.translation.width / scale, y: from.y + value.translation.height / scale, size: from.size)
                    .clamped(width: pixels.width, height: pixels.height)
            }.onEnded { _ in start = nil })
            .simultaneousGesture(MagnificationGesture().onChanged { value in
                let from = start ?? crop
                start = from
                crop = CropSquare(x: from.x, y: from.y, size: from.size * value).clamped(width: pixels.width, height: pixels.height)
            }.onEnded { _ in start = nil })
            .accessibilityElement()
            .accessibilityLabel("Selected profile crop")
            .accessibilityValue("Square \(Int(crop.size / min(pixels.width, pixels.height) * 100)) percent of the picture")
            .accessibilityAdjustableAction { direction in
                let step = min(pixels.width, pixels.height) / 10
                crop = CropSquare(x: crop.x, y: crop.y, size: crop.size + (direction == .increment ? step : -step))
                    .clamped(width: pixels.width, height: pixels.height)
            }
            .accessibilityAction(named: "Move left") { move(-1, 0, pixels) }
            .accessibilityAction(named: "Move right") { move(1, 0, pixels) }
            .accessibilityAction(named: "Move up") { move(0, -1, pixels) }
            .accessibilityAction(named: "Move down") { move(0, 1, pixels) }
        }
        .aspectRatio(image.size.width / max(image.size.height, 1), contentMode: .fit)
    }

    private func move(_ dx: Double, _ dy: Double, _ pixels: CGSize) {
        let step = min(pixels.width, pixels.height) / 10
        crop = CropSquare(x: crop.x + dx * step, y: crop.y + dy * step, size: crop.size).clamped(width: pixels.width, height: pixels.height)
    }
}
