import { InputRule, inputRules, textblockTypeInputRule, wrappingInputRule } from "prosemirror-inputrules";
import type { Attrs, MarkType } from "prosemirror-model";
import { documentSchema } from "./schema";
import { normalizeSafeLinkHref } from "./links";

const markInputRule = (
  pattern: RegExp,
  mark: MarkType,
  attrs?: (match: RegExpMatchArray) => Attrs | null
): InputRule => new InputRule(pattern, (state, match, start, end) => {
  const text = match[2];
  const markAttrs = attrs?.(match);
  if (!text.trim() || markAttrs === null) return null;
  const from = start + match[1].length;
  return state.tr.replaceWith(from, end, state.schema.text(text, [mark.create(markAttrs)]))
    .removeStoredMark(mark);
});

export const createDocumentInputRules = () => {
  const { nodes, marks } = documentSchema;
  return inputRules({ rules: [
    textblockTypeInputRule(/^(#{1,6})\s$/, nodes.heading, (match) => ({ level: match[1].length })),
    wrappingInputRule(/^\s*([-+*])\s$/, nodes.bullet_list),
    wrappingInputRule(/^(\d+)\.\s$/, nodes.ordered_list, (match) => ({ order: Number(match[1]) }),
      (match, node) => node.childCount + node.attrs.order === Number(match[1])),
    wrappingInputRule(/^\s*>\s$/, nodes.blockquote),
    textblockTypeInputRule(/^```([\w-]*)\s$/, nodes.code_block, (match) => ({ params: match[1] })),
    markInputRule(/(^|\s)\*\*([^*\n]+)\*\*$/, marks.strong),
    markInputRule(/(^|\s)`([^`\n]+)`$/, marks.code),
    markInputRule(/(^|\s)\[([^\]\n]+)\]\((https:\/\/[^)\s]+|mailto:[^)\s]+)\)$/, marks.link, (match) => {
      const href = normalizeSafeLinkHref(match[3]);
      return href ? { href, title: null } : null;
    }),
    markInputRule(/(^|\s)\*([^*\n]+)\*$/, marks.em)
  ] });
};
