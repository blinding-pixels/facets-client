import { ArrowClockwise, ArrowCounterClockwise, ArrowSquareIn, ArrowSquareOut, ChatCenteredText, Code, CodeBlock, Link, ListBullets, ListNumbers, Quotes, TextB, TextHOne, TextHThree, TextHTwo, TextItalic, X } from "@phosphor-icons/react";
import { useEffect, useRef, useState, type KeyboardEvent, type MouseEvent, type ReactNode } from "react";
import type {
  DocumentFileFormat,
  DocumentFormattingCommandId,
  DocumentFormattingState,
  DocumentLinkEditorState
} from "../../types";
import { findFocusableIndex, firstEnabledButtonIndex, normalizeToolbarIndex } from "./toolbarFocus";
import { devicePlatform } from "../../../../platform/shell";

interface DocumentToolbarProps {
  canAddComment: boolean;
  compact?: boolean;
  editable: boolean;
  formattingState: DocumentFormattingState;
  formattingStatus: string | null;
  linkEditor: DocumentLinkEditorState;
  fileBusy: boolean;
  onAddComment: () => void;
  onApplyLink: () => void;
  onCancelLinkEditing: () => void;
  onDismiss: () => void;
  onExport: (format: DocumentFileFormat) => void;
  onFormattingCommand: (commandId: DocumentFormattingCommandId) => void;
  onImportMarkdown: () => void;
  onLinkHrefChange: (value: string) => void;
  selectionAnchorLabel: string;
  updatedAtLabel: string | null;
}

interface ToolbarButtonConfig {
  active?: boolean;
  controls?: string;
  expanded?: boolean;
  ariaLabel: string;
  describedBy?: string;
  disabled?: boolean;
  icon?: ReactNode;
  label: string;
  onClick: () => void;
  preserveEditorSelection?: boolean;
  title: string;
  visibleLabel?: ReactNode;
}

const iconSize = 17;

const exportFormats: ReadonlyArray<readonly [DocumentFileFormat, string]> = [
  ["markdown", "Markdown"],
  ["pdf", "PDF"],
  ["word", "Word document"]
];

export const DocumentToolbar = ({
  canAddComment,
  compact = false,
  editable,
  formattingState,
  formattingStatus,
  linkEditor,
  fileBusy,
  onAddComment,
  onApplyLink,
  onCancelLinkEditing,
  onDismiss,
  onExport,
  onFormattingCommand,
  onImportMarkdown,
  onLinkHrefChange,
  selectionAnchorLabel,
  updatedAtLabel
}: DocumentToolbarProps) => {
  const [focusIndex, setFocusIndex] = useState(0);
  const [exportMenuOpen, setExportMenuOpen] = useState(false);
  const exportButtonRef = useRef<HTMLButtonElement | null>(null);
  const exportMenuRef = useRef<HTMLDivElement | null>(null);
  const buttonRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const linkButtonRef = useRef<HTMLButtonElement | null>(null);
  const linkInputRef = useRef<HTMLInputElement | null>(null);
  const linkWasOpenRef = useRef(false);
  const linkFormRef = useRef<HTMLFormElement | null>(null);
  const onCancelLinkEditingRef = useRef(onCancelLinkEditing);
  onCancelLinkEditingRef.current = onCancelLinkEditing;

  useEffect(() => {
    const form = linkFormRef.current;
    if (!linkEditor.open || !form) {
      return undefined;
    }
    const cancelOnEscape = (event: globalThis.KeyboardEvent) => {
      if (event.key !== "Escape") {
        return;
      }
      event.preventDefault();
      event.stopPropagation();
      onCancelLinkEditingRef.current();
    };
    form.addEventListener("keydown", cancelOnEscape);
    return () => form.removeEventListener("keydown", cancelOnEscape);
  }, [linkEditor.open]);

  useEffect(() => {
    if (linkEditor.open) {
      linkWasOpenRef.current = true;
      linkInputRef.current?.focus();
      linkInputRef.current?.select();
      return;
    }

    if (linkWasOpenRef.current) {
      linkWasOpenRef.current = false;
      linkButtonRef.current?.focus();
    }
  }, [linkEditor.open]);

  useEffect(() => {
    if (exportMenuOpen) {
      exportMenuRef.current?.querySelector<HTMLButtonElement>("[role='menuitem']")?.focus();
    }
  }, [exportMenuOpen]);

  useEffect(() => {
    if (fileBusy) setExportMenuOpen(false);
  }, [fileBusy]);

  const closeExportMenu = () => {
    setExportMenuOpen(false);
    exportButtonRef.current?.focus();
  };

  const exportAs = (format: DocumentFileFormat) => {
    setExportMenuOpen(false);
    exportButtonRef.current?.focus();
    onExport(format);
  };

  const handleExportMenuKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const items = [...(exportMenuRef.current?.querySelectorAll<HTMLButtonElement>("[role='menuitem']") ?? [])];
    const current = items.indexOf(document.activeElement as HTMLButtonElement);
    const focusItem = (index: number) => items[(index + items.length) % items.length]?.focus();
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      closeExportMenu();
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      focusItem(current + 1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      focusItem(current - 1);
    } else if (event.key === "Home") {
      event.preventDefault();
      focusItem(0);
    } else if (event.key === "End") {
      event.preventDefault();
      focusItem(items.length - 1);
    } else if (event.key === "Tab") {
      setExportMenuOpen(false);
    }
  };

  const exportButton: ToolbarButtonConfig = {
    ariaLabel: "Export",
    controls: "document-export-menu",
    describedBy: "document-file-status",
    disabled: fileBusy,
    expanded: exportMenuOpen,
    icon: <ArrowSquareOut aria-hidden="true" size={iconSize} />,
    label: "Export",
    onClick: () => setExportMenuOpen((open) => !open),
    title: "Export as Markdown, PDF or Word",
    visibleLabel: "Export"
  };
  const editingGroups: ToolbarButtonConfig[][] = [
    [
      formattingButton(
        "paragraph",
        "Paragraph",
        "Paragraph",
        devicePlatform.altShortcut("0"),
        formattingState,
        onFormattingCommand,
        undefined,
        true,
        "P"
      ),
      formattingButton(
        "heading1",
        "Heading 1",
        "Heading 1",
        devicePlatform.altShortcut("1"),
        formattingState,
        onFormattingCommand,
        <TextHOne aria-hidden="true" size={iconSize} />
      ),
      formattingButton(
        "heading2",
        "Heading 2",
        "Heading 2",
        devicePlatform.altShortcut("2"),
        formattingState,
        onFormattingCommand,
        <TextHTwo aria-hidden="true" size={iconSize} />
      ),
      formattingButton(
        "heading3",
        "Heading 3",
        "Heading 3",
        devicePlatform.altShortcut("3"),
        formattingState,
        onFormattingCommand,
        <TextHThree aria-hidden="true" size={iconSize} />
      )
    ],
    [
      formattingButton(
        "bold",
        "Bold",
        "Bold",
        devicePlatform.shortcut("B"),
        formattingState,
        onFormattingCommand,
        <TextB aria-hidden="true" size={iconSize} />
      ),
      formattingButton(
        "italic",
        "Italic",
        "Italic",
        devicePlatform.shortcut("I"),
        formattingState,
        onFormattingCommand,
        <TextItalic aria-hidden="true" size={iconSize} />
      ),
      formattingButton(
        "inlineCode",
        "Code",
        "Inline code",
        devicePlatform.shortcut("`"),
        formattingState,
        onFormattingCommand,
        <Code aria-hidden="true" size={iconSize} />
      ),
      formattingButton(
        "link",
        "Link",
        formattingState.linkHref ? "Edit link" : "Add link",
        devicePlatform.shortcut("K"),
        formattingState,
        onFormattingCommand,
        <Link aria-hidden="true" size={iconSize} />
      )
    ],
    [
      formattingButton(
        "bulletList",
        "Bullets",
        "Bulleted list",
        devicePlatform.shiftShortcut("8"),
        formattingState,
        onFormattingCommand,
        <ListBullets aria-hidden="true" size={iconSize} />
      ),
      formattingButton(
        "orderedList",
        "Numbers",
        "Numbered list",
        devicePlatform.shiftShortcut("7"),
        formattingState,
        onFormattingCommand,
        <ListNumbers aria-hidden="true" size={iconSize} />
      ),
      formattingButton(
        "blockquote",
        "Quote",
        "Blockquote",
        "",
        formattingState,
        onFormattingCommand,
        <Quotes aria-hidden="true" size={iconSize} />
      ),
      formattingButton(
        "codeBlock",
        "Block code",
        "Code block",
        "",
        formattingState,
        onFormattingCommand,
        <CodeBlock aria-hidden="true" size={iconSize} />
      )
    ],
    [
      formattingButton(
        "undo",
        "Undo",
        "Undo",
        devicePlatform.shortcut("Z"),
        formattingState,
        onFormattingCommand,
        <ArrowCounterClockwise aria-hidden="true" size={iconSize} />,
        false
      ),
      formattingButton(
        "redo",
        "Redo",
        "Redo",
        devicePlatform.shiftShortcut("Z"),
        formattingState,
        onFormattingCommand,
        <ArrowClockwise aria-hidden="true" size={iconSize} />,
        false
      )
    ],
    [
      {
        ariaLabel: canAddComment
          ? "Add comment to selected paragraph"
          : "Add comment unavailable: select a paragraph in the editor",
        disabled: !canAddComment,
        icon: <ChatCenteredText aria-hidden="true" size={iconSize} />,
        label: "Comment",
        onClick: onAddComment,
        title: canAddComment ? "Add comment" : "Select a paragraph in the editor to add a comment.",
        visibleLabel: "Comment"
      },
      {
        ariaLabel: "Import Markdown",
        describedBy: "document-file-status",
        disabled: fileBusy,
        icon: <ArrowSquareIn aria-hidden="true" size={iconSize} />,
        label: "Import",
        onClick: onImportMarkdown,
        title: "Import Markdown",
        visibleLabel: "Import"
      },
      exportButton
    ]
  ];
  const controlGroups = editable ? editingGroups : [[exportButton]];
  const groupLabel = (index: number) => toolbarGroupLabel(editable ? index : editingGroups.length - 1);
  const buttonCount = controlGroups.reduce((total, group) => total + group.length, 0);
  const rovingFocusIndex = firstEnabledButtonIndex(controlGroups, focusIndex);

  const moveFocus = (nextIndex: number, searchDirection?: 1 | -1) => {
    const normalized = normalizeToolbarIndex(nextIndex, buttonCount);
    const direction = searchDirection ?? (nextIndex >= focusIndex ? 1 : -1);
    const focusableIndex = findFocusableIndex(buttonRefs.current, normalized, direction);
    setFocusIndex(focusableIndex);
    buttonRefs.current[focusableIndex]?.focus();
  };

  const handleToolbarKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "ArrowRight") {
      event.preventDefault();
      moveFocus(focusIndex + 1);
    } else if (event.key === "ArrowLeft") {
      event.preventDefault();
      moveFocus(focusIndex - 1);
    } else if (event.key === "Home") {
      event.preventDefault();
      moveFocus(0, 1);
    } else if (event.key === "End") {
      event.preventDefault();
      moveFocus(buttonCount - 1, -1);
    }
  };

  let buttonIndex = 0;

  return (
    <div className="paper-card grid gap-sm p-sm">
      {linkEditor.open ? (
        <form
          aria-labelledby="document-link-editor-heading"
          className="paper-well grid gap-xs p-sm"
          ref={linkFormRef}
          onSubmit={(event) => {
            event.preventDefault();
            onApplyLink();
          }}
          role="dialog"
        >
          <div className="flex flex-wrap items-center justify-between gap-xs">
            <div>
              <h4 id="document-link-editor-heading" className="m-0 text-body-sm font-bold text-text">
                Link selected text
              </h4>
              <p className="m-0 text-label-sm text-text-secondary">Selected: {linkEditor.selectedText}</p>
            </div>
            <button
              className="ghost-button interactive-fold inline-flex min-h-[2rem] items-center bg-surface px-sm py-2xs text-body-sm text-text focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--facet-indigo)]"
              onClick={onCancelLinkEditing}
              type="button"
            >
              Cancel
            </button>
          </div>
          <label className="grid gap-2xs text-label-sm font-bold text-text-secondary" htmlFor="document-link-url">
            Link URL
            <input
              aria-describedby="document-link-help"
              aria-invalid={linkEditor.error ? true : undefined}
              className="min-h-[2.25rem] rounded-control border border-border-muted bg-surface px-sm py-xs text-body-sm text-text focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--facet-indigo)]"
              id="document-link-url"
              onChange={(event) => onLinkHrefChange(event.target.value)}
              ref={linkInputRef}
              inputMode="url"
              type="text"
              value={linkEditor.href}
            />
          </label>
          <p id="document-link-help" className="m-0 text-body-sm text-text-secondary">Supported schemes: https:// and mailto:</p>
          <div>
            <button
              className="interactive-fold inline-flex min-h-[2.25rem] items-center rounded-control bg-(--facet-indigo) px-sm py-xs text-body-sm font-bold text-on-primary focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--facet-indigo)]"
              type="submit"
            >
              Apply link
            </button>
          </div>
        </form>
      ) : null}

      <div className="flex min-w-0 items-start gap-xs">
        <div aria-label={editable ? `Document formatting controls${formattingState.blockStyle === "mixed" ? ", mixed block style" : ""}` : "Document controls"} className={`widget-toolbar flex flex-1 ${compact ? "min-w-0 flex-nowrap overflow-x-auto" : "flex-wrap"} items-center gap-2xs p-2xs`} onKeyDown={handleToolbarKeyDown} role="toolbar">
          {controlGroups.map((group, groupIndex) => (
            <div aria-label={groupLabel(groupIndex)} className={`flex ${compact ? "shrink-0" : "flex-wrap"} items-center gap-2xs border-r border-border-ghost pr-2xs last:border-r-0 last:pr-0`} key={groupLabel(groupIndex)} role="group">
              {group.map((button) => {
                const currentIndex = buttonIndex;
                buttonIndex += 1;
                return (
                  <button
                    aria-controls={button.expanded ? button.controls : undefined}
                    aria-describedby={button.describedBy}
                    aria-expanded={button.expanded}
                    aria-haspopup={button.expanded === undefined ? undefined : "menu"}
                    aria-label={button.ariaLabel}
                    aria-pressed={button.active === undefined ? undefined : button.active}
                    className={toolbarButtonClassName(Boolean(button.active))}
                    disabled={button.disabled}
                    key={`${groupLabel(groupIndex)}-${button.label}`}
                    onClick={button.onClick}
                    onFocus={() => setFocusIndex(currentIndex)}
                    onMouseDown={button.preserveEditorSelection ? preventDefaultMouseDown : undefined}
                    ref={(element) => {
                      buttonRefs.current[currentIndex] = element;
                      if (button.label === "Link") {
                        linkButtonRef.current = element;
                      }
                      if (button === exportButton) {
                        exportButtonRef.current = element;
                      }
                    }}
                    tabIndex={currentIndex === rovingFocusIndex && !button.disabled ? 0 : -1}
                    title={button.title}
                    type="button"
                  >
                    {button.icon}
                    {button.visibleLabel === undefined ? (
                      <span className="sr-only">{button.label}</span>
                    ) : (
                      <span>{button.visibleLabel}</span>
                    )}
                  </button>
                );
              })}
            </div>
          ))}
        </div>
        {compact ? null : <div className="flex items-center gap-xs">
          {updatedAtLabel ? <p className="m-0 text-label-sm text-text-secondary">Updated {updatedAtLabel}</p> : null}
          <button
            aria-label="Hide document toolbar"
            className="ghost-button interactive-fold inline-flex min-h-[2rem] min-w-[2rem] items-center justify-center bg-surface px-xs py-2xs text-text focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--facet-indigo)]"
            onClick={onDismiss}
            title="Hide document toolbar"
            type="button"
          >
            <X aria-hidden="true" size={iconSize} />
          </button>
        </div>}
      </div>

      {exportMenuOpen ? (
        <div
          aria-label="Export as"
          className="paper-well flex flex-wrap items-center gap-2xs justify-self-end p-2xs"
          id="document-export-menu"
          onBlur={(event) => {
            if (!event.currentTarget.contains(event.relatedTarget as Node | null) && event.relatedTarget !== exportButtonRef.current) {
              setExportMenuOpen(false);
            }
          }}
          onKeyDown={handleExportMenuKeyDown}
          ref={exportMenuRef}
          role="menu"
          tabIndex={-1}
        >
          {exportFormats.map(([format, label]) => (
            <button
              className={toolbarButtonClassName(false)}
              key={format}
              onClick={() => exportAs(format)}
              role="menuitem"
              tabIndex={-1}
              type="button"
            >
              {label}
            </button>
          ))}
        </div>
      ) : null}

      <div className="grid gap-2xs">
        <p className="sr-only" aria-live="polite">
          {selectionAnchorLabel}
        </p>
        <p id="document-formatting-status" role="status" className={formattingStatus ? "m-0 text-body-sm text-text-secondary" : "sr-only"}>
          {formattingStatus ?? ""}
        </p>
      </div>
    </div>
  );
};

const formattingButton = (
  commandId: DocumentFormattingCommandId,
  label: string,
  labelBase: string,
  shortcut: string,
  state: DocumentFormattingState,
  onFormattingCommand: (commandId: DocumentFormattingCommandId) => void,
  icon?: ReactNode,
  pressable = true,
  visibleLabel?: ReactNode
): ToolbarButtonConfig => {
  const control = state.controls[commandId];
  const shortcutText = shortcut ? ` (${shortcut})` : "";
  const unavailable = control.enabled ? "" : ` unavailable: ${control.unavailableReason ?? "command unavailable"}`;
  return {
    active: pressable ? control.active : undefined,
    ariaLabel: `${labelBase}${shortcutText}${unavailable}`,
    describedBy: "document-formatting-status",
    disabled: !control.enabled,
    icon,
    label,
    onClick: () => onFormattingCommand(commandId),
    preserveEditorSelection: true,
    title: `${labelBase}${shortcutText}${unavailable}`,
    visibleLabel
  };
};

const toolbarButtonClassName = (active: boolean): string =>
  [
    "ghost-button interactive-fold inline-flex min-h-[2rem] min-w-[2rem] items-center justify-center gap-2xs px-xs py-2xs text-body-sm font-medium focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--facet-indigo)] disabled:cursor-not-allowed disabled:opacity-60",
    active
      ? "bg-(--facet-indigo-bg) text-text"
      : "bg-surface-highest text-text"
  ].join(" ");

const toolbarGroupLabel = (index: number): string => {
  switch (index) {
    case 0:
      return "Block style";
    case 1:
      return "Inline formatting";
    case 2:
      return "Block formatting";
    case 3:
      return "History";
    default:
      return "Document actions";
  }
};

const preventDefaultMouseDown = (event: MouseEvent<HTMLButtonElement>) => {
  event.preventDefault();
};
