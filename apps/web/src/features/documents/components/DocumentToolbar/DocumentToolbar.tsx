import { ArrowClockwise, ArrowCounterClockwise, ArrowSquareIn, ArrowSquareOut, ChatCenteredText, Code, CodeBlock, Link, ListBullets, ListNumbers, Quotes, TextB, TextHOne, TextHThree, TextHTwo, TextItalic, X } from "@phosphor-icons/react";
import { useEffect, useRef, useState, type KeyboardEvent, type MouseEvent, type ReactNode } from "react";
import type {
  DocumentFormattingCommandId,
  DocumentFormattingState,
  DocumentLinkEditorState
} from "../../types";
import { findFocusableIndex, firstEnabledButtonIndex, normalizeToolbarIndex } from "./toolbarFocus";

interface DocumentToolbarProps {
  canAddComment: boolean;
  compact?: boolean;
  editable: boolean;
  formattingState: DocumentFormattingState;
  formattingStatus: string | null;
  linkEditor: DocumentLinkEditorState;
  markdownBusy: boolean;
  markdownStatus: string | null;
  onAddComment: () => void;
  onApplyLink: () => void;
  onCancelLinkEditing: () => void;
  onDismiss: () => void;
  onExportMarkdown: () => void;
  onFormattingCommand: (commandId: DocumentFormattingCommandId) => void;
  onImportMarkdown: () => void;
  onLinkHrefChange: (value: string) => void;
  selectionAnchorLabel: string;
  updatedAtLabel: string | null;
}

interface ToolbarButtonConfig {
  active?: boolean;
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

export const DocumentToolbar = ({
  canAddComment,
  compact = false,
  editable,
  formattingState,
  formattingStatus,
  linkEditor,
  markdownBusy,
  markdownStatus,
  onAddComment,
  onApplyLink,
  onCancelLinkEditing,
  onDismiss,
  onExportMarkdown,
  onFormattingCommand,
  onImportMarkdown,
  onLinkHrefChange,
  selectionAnchorLabel,
  updatedAtLabel
}: DocumentToolbarProps) => {
  const [focusIndex, setFocusIndex] = useState(0);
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

  const exportButton: ToolbarButtonConfig = {
    ariaLabel: "Export Markdown",
    describedBy: "document-markdown-status",
    disabled: markdownBusy,
    icon: <ArrowSquareOut aria-hidden="true" size={iconSize} />,
    label: "Export",
    onClick: onExportMarkdown,
    title: "Export Markdown",
    visibleLabel: "Export"
  };
  const editingGroups: ToolbarButtonConfig[][] = [
    [
      formattingButton(
        "paragraph",
        "Paragraph",
        "Paragraph",
        "⌥⌘0",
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
        "⌥⌘1",
        formattingState,
        onFormattingCommand,
        <TextHOne aria-hidden="true" size={iconSize} />
      ),
      formattingButton(
        "heading2",
        "Heading 2",
        "Heading 2",
        "⌥⌘2",
        formattingState,
        onFormattingCommand,
        <TextHTwo aria-hidden="true" size={iconSize} />
      ),
      formattingButton(
        "heading3",
        "Heading 3",
        "Heading 3",
        "⌥⌘3",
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
        "⌘B",
        formattingState,
        onFormattingCommand,
        <TextB aria-hidden="true" size={iconSize} />
      ),
      formattingButton(
        "italic",
        "Italic",
        "Italic",
        "⌘I",
        formattingState,
        onFormattingCommand,
        <TextItalic aria-hidden="true" size={iconSize} />
      ),
      formattingButton(
        "inlineCode",
        "Code",
        "Inline code",
        "⌘`",
        formattingState,
        onFormattingCommand,
        <Code aria-hidden="true" size={iconSize} />
      ),
      formattingButton(
        "link",
        "Link",
        formattingState.linkHref ? "Edit link" : "Add link",
        "⌘K",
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
        "⇧⌘8",
        formattingState,
        onFormattingCommand,
        <ListBullets aria-hidden="true" size={iconSize} />
      ),
      formattingButton(
        "orderedList",
        "Numbers",
        "Numbered list",
        "⇧⌘7",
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
        "⌘Z",
        formattingState,
        onFormattingCommand,
        <ArrowCounterClockwise aria-hidden="true" size={iconSize} />,
        false
      ),
      formattingButton(
        "redo",
        "Redo",
        "Redo",
        "⇧⌘Z",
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
        describedBy: "document-markdown-status",
        disabled: markdownBusy,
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
                    aria-describedby={button.describedBy}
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

      <div className="grid gap-2xs">
        <p className="sr-only" aria-live="polite">
          {selectionAnchorLabel}
        </p>
        <p id="document-formatting-status" role="status" className={formattingStatus ? "m-0 text-body-sm text-text-secondary" : "sr-only"}>
          {formattingStatus ?? ""}
        </p>
        <p id="document-markdown-status" role="status" className={markdownStatus ? "m-0 text-body-sm text-text-secondary" : "sr-only"}>
          {markdownStatus ?? ""}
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
