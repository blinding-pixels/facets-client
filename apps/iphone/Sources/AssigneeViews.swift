import SwiftUI

struct AssigneeLine: View {
    let assignees: [SpaceOperationalAssigneeDto]

    var body: some View {
        Text(Self.words(assignees)).foregroundStyle(Tokens.Tint.secondary)
    }

    static func words(_ assignees: [SpaceOperationalAssigneeDto]) -> String {
        let names = assignees.map { $0.isMe ? "you" : $0.name }
        guard let last = names.last else { return "For anyone in the Space" }
        let rest = names.dropLast()
        return rest.isEmpty ? "For \(last)" : "For \(rest.joined(separator: ", ")) and \(last)"
    }
}

struct AssigneeMenu: View {
    @ObservedObject var session: PhoneSession
    let item: OperationalItem
    @Binding var status: String?

    private var members: [SpacesReadModelMemberDto] {
        guard case let .success(roster) = session.roster(item.spaceId) else { return [] }
        return roster.members
    }

    private var assigned: [String] { item.assignees.map(\.memberId) }

    var body: some View {
        Menu {
            ForEach(members, id: \.memberId) { member in
                Toggle(member.name, isOn: Binding(get: { assigned.contains(member.memberId) }, set: { _ in toggle(member.memberId) }))
            }
            Toggle("Nobody", isOn: Binding(get: { assigned.isEmpty }, set: { _ in assign([]) }))
        } label: {
            HStack(spacing: Tokens.Spacing.tight) {
                Text(AssigneeLine.words(item.assignees)).foregroundStyle(Tokens.Tint.secondary)
                Image(systemName: "chevron.up.chevron.down")
                    .font(Tokens.Typeface.status)
                    .foregroundStyle(Tokens.Tint.secondary)
                    .accessibilityHidden(true)
            }
        }
        .accessibilityHint("Chooses who this \(item.kind.word) is for.")
    }

    private func toggle(_ memberId: String) {
        assign(assigned.contains(memberId) ? assigned.filter { $0 != memberId } : assigned + [memberId])
    }

    private func assign(_ memberIds: [String]) {
        Task { status = await session.assign(item, to: memberIds) }
    }
}

enum AssigneeFilter: CaseIterable, Identifiable {
    case mine, everyone

    var id: Self { self }

    var title: String {
        switch self {
        case .mine: "Mine"
        case .everyone: "Everyone"
        }
    }

    func keeps(_ item: OperationalItem) -> Bool {
        self == .everyone || item.forMe
    }
}
