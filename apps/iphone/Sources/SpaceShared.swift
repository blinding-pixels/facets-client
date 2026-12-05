import SwiftUI

struct SpaceScope: Hashable {
    var spaceId: String
    var projectId: String?
    var name: String

    static let everySpace = SpaceScope(spaceId: "", name: "your Spaces")
    var isEverySpace: Bool { spaceId.isEmpty }
}

struct UnreadSpacesLine: View {
    let count: Int

    var body: some View {
        if count > 0 {
            Text(count == 1 ? "1 Space couldn't be read yet." : "\(count) Spaces couldn't be read yet.").foregroundStyle(Tokens.Tint.secondary)
        }
    }
}

func roleWord(_ role: SpaceMembershipRoleDto) -> String {
    switch role {
    case .owner: "Owner"
    case .admin: "Admin"
    case .member: "Member"
    case .viewer: "Viewer"
    }
}

func roleWord(_ role: SpaceInviteRoleDto) -> String {
    switch role {
    case .admin: "Admin"
    case .member: "Member"
    case .viewer: "Viewer"
    }
}

extension SpacesReadModelSpaceDto {
    var isActive: Bool { membershipStatus == .active }
    var editable: Bool { canPublish }
    var cleaningUp: Bool { standing == .cleaningUp }

    var tag: String? {
        switch standing {
        case .cleaningUp: "Cleaning up"
        case .closed: "Closed"
        case .joining: "Joining"
        case .removed, .deviceRevoked: "Access denied"
        case .frozen: "Frozen"
        case .viewOnly: "View only"
        case .active: nil
        }
    }

    var rowLabel: String {
        switch standing {
        case .cleaningUp: "\(name). Cleaning up; read-only local copy while its cloud files are removed."
        case .closed: "\(name). Closed; read-only local copy because its owner closed the Space."
        case .removed: "\(name). Access denied; read-only local copy because you are no longer a member."
        case .deviceRevoked: "\(name). Access denied; read-only local copy because this device was revoked."
        case .joining: "\(name). Joining; opens as soon as it arrives."
        case .active, .frozen, .viewOnly: [name, tag].compactMap { $0 }.joined(separator: ". ")
        }
    }
}
