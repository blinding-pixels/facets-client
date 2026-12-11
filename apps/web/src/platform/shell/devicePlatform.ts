export const createDevicePlatform = (onWindows: boolean) => ({
  isWindows: onWindows,
  deviceNoun: onWindows ? "PC" : "Mac",
  thisDevice: onWindows ? "this PC" : "this Mac",
  ThisDevice: onWindows ? "This PC" : "This Mac",
  yourDevice: onWindows ? "your PC" : "your Mac",
  YourDevice: onWindows ? "Your PC" : "Your Mac",
  newDevice: onWindows ? "a new PC" : "a new Mac",
  anotherDevice: onWindows ? "another PC" : "another Mac",
  otherDevice: onWindows ? "your other PC" : "your other Mac",
  deviceOrPhone: onWindows ? "a phone or computer" : "a phone or Mac",
  systemSettings: onWindows ? "Settings" : "System Settings",
  secureStorage: onWindows ? "this PC's secure storage" : "this Mac's keychain",
  keychainSecret: onWindows ? "secure storage key" : "keychain secret",
  unlockMethod: onWindows ? "Windows Hello" : "Touch ID or your password",
  unlockMethodShort: onWindows ? "Windows Hello" : "Touch ID",
  unlockMethodDetail: onWindows
    ? "Windows Hello (your face, fingerprint or PIN)"
    : "Touch ID or your Mac password",
  hardwareRequirement: onWindows
    ? "Facets needs a PC with TPM 2.0 and Windows Hello set up. This PC can't protect the key that opens your data, so Facets won't open here."
    : "Facets needs a Mac with Apple silicon or Touch ID. This Mac can't protect the key that opens your data, so Facets won't open here.",
  osVersionRequirement: onWindows
    ? "Facets needs Windows 11 or later."
    : "Facets needs macOS 15 or later.",
  shortcut: (key: string) => (onWindows ? `Ctrl+${key}` : `⌘${key}`),
  shiftShortcut: (key: string) => (onWindows ? `Ctrl+Shift+${key}` : `⇧⌘${key}`),
  altShortcut: (key: string) => (onWindows ? `Ctrl+Alt+${key}` : `⌥⌘${key}`),
  sidebarShortcut: onWindows ? "Ctrl+Alt+S" : "⌃⌘S",
  sidebarAriaShortcut: onWindows ? "Control+Alt+S" : "Control+Meta+S",
  ariaShortcut: (key: string) => (onWindows ? `Control+${key}` : `Meta+${key}`),
});

const onWindows = typeof navigator !== "undefined" && /Windows/.test(navigator.userAgent);

export const devicePlatform = createDevicePlatform(onWindows);
