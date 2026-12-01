import { Schema, type MarkSpec, type NodeSpec } from "prosemirror-model";
import { normalizeSafeLinkHref } from "./links";

const paragraphNodeSpec: NodeSpec = {
  content: "inline*",
  group: "block",
  parseDOM: [{ tag: "p" }],
  toDOM() {
    return [
      "p",
      {
        class: "m-0 min-h-[1.5rem] whitespace-pre-wrap outline-none"
      },
      0
    ];
  }
};

const headingNodeSpec: NodeSpec = {
  attrs: {
    level: { default: 1 }
  },
  content: "inline*",
  defining: true,
  group: "block",
  parseDOM: [1, 2, 3, 4, 5, 6].map((level) => ({
    tag: `h${level}`,
    getAttrs: (node) =>
      node instanceof HTMLElement
        ? {
            level
          }
        : { level }
  })),
  toDOM(node) {
    const level = clampHeadingLevel(node.attrs.level);
    return [
      `h${level}`,
      {
        class: "m-0 font-serif text-heading-3 tracking-heading"
      },
      0
    ];
  }
};

const codeBlockNodeSpec: NodeSpec = {
  attrs: {
    params: { default: "" }
  },
  code: true,
  content: "text*",
  defining: true,
  group: "block",
  marks: "",
  parseDOM: [
    {
      tag: "pre",
      preserveWhitespace: "full",
      getAttrs: (node) =>
        node instanceof HTMLElement
          ? {
              params: node.getAttribute("data-params") ?? ""
            }
          : {}
    }
  ],
  toDOM(node) {
    const params = String(node.attrs.params ?? "");
    return [
      "pre",
      {
        ...(params ? { "data-params": params } : {}),
        class: "m-0 overflow-auto rounded-control bg-surface px-sm py-xs font-mono text-body-sm"
      },
      ["code", 0]
    ];
  }
};

export const documentSchema = new Schema({
  nodes: {
    doc: {
      content: "block+"
    },
    paragraph: paragraphNodeSpec,
    blockquote: {
      content: "block+",
      group: "block",
      parseDOM: [{ tag: "blockquote" }],
      toDOM() {
        return ["blockquote", { class: "m-0 border-l-2 border-accent pl-sm text-text-secondary" }, 0];
      }
    },
    heading: headingNodeSpec,
    code_block: codeBlockNodeSpec,
    ordered_list: {
      attrs: { order: { default: 1 }, tight: { default: false } },
      content: "list_item+",
      group: "block",
      parseDOM: [
        {
          tag: "ol",
          getAttrs: (node) =>
            node instanceof HTMLElement
              ? {
                  order: node.hasAttribute("start") ? Number(node.getAttribute("start")) || 1 : 1,
                  tight: node.hasAttribute("data-tight")
                }
              : {}
        }
      ],
      toDOM(node) {
        return [
          "ol",
          {
            class: "my-0 grid gap-2xs pl-md",
            start: node.attrs.order === 1 ? null : node.attrs.order,
            "data-tight": node.attrs.tight ? "true" : null
          },
          0
        ];
      }
    },
    bullet_list: {
      attrs: { tight: { default: false } },
      content: "list_item+",
      group: "block",
      parseDOM: [{ tag: "ul", getAttrs: (node) => ({ tight: node instanceof HTMLElement && node.hasAttribute("data-tight") }) }],
      toDOM(node) {
        return [
          "ul",
          {
            class: "my-0 grid gap-2xs pl-md",
            "data-tight": node.attrs.tight ? "true" : null
          },
          0
        ];
      }
    },
    list_item: {
      content: "paragraph block*",
      defining: true,
      parseDOM: [{ tag: "li" }],
      toDOM() {
        return ["li", { class: "pl-2xs" }, 0];
      }
    },
    text: {
      group: "inline"
    },
    hard_break: {
      group: "inline",
      inline: true,
      selectable: false,
      parseDOM: [{ tag: "br" }],
      toDOM() {
        return ["br"];
      }
    },
    file_embed: {
      attrs: { fileId: {}, alt: { default: "" } },
      group: "block",
      atom: true,
      selectable: true,
      draggable: true,
      parseDOM: [
        {
          tag: "div[data-file-embed]",
          getAttrs: (node) =>
            node instanceof HTMLElement && node.getAttribute("data-file-embed")
              ? {
                  fileId: node.getAttribute("data-file-embed"),
                  alt: node.getAttribute("data-alt") ?? ""
                }
              : false
        }
      ],
      toDOM(node) {
        return ["div", { "data-file-embed": node.attrs.fileId, "data-alt": node.attrs.alt }];
      }
    }
  },
  marks: {
    em: {
      parseDOM: [{ tag: "i" }, { tag: "em" }, { style: "font-style=italic" }],
      toDOM() {
        return ["em", 0];
      }
    },
    strong: {
      parseDOM: [
        { tag: "strong" },
        { tag: "b", getAttrs: (node) => node instanceof HTMLElement && node.style.fontWeight !== "normal" && null },
        { style: "font-weight", getAttrs: (value) => /^(bold(er)?|[5-9]\d{2,})$/.test(String(value)) && null }
      ],
      toDOM() {
        return ["strong", 0];
      }
    } as MarkSpec,
    link: {
      attrs: {
        href: {},
        title: { default: null }
      },
      inclusive: false,
      parseDOM: [
        {
          tag: "a[href]",
          getAttrs: (node) => {
            if (!(node instanceof HTMLElement)) {
              return false;
            }

            const href = normalizeSafeLinkHref(node.getAttribute("href") ?? "");
            if (!href) {
              return false;
            }

            return {
              href,
              title: node.getAttribute("title")
            };
          }
        }
      ],
      toDOM(node) {
        const href = normalizeSafeLinkHref(String(node.attrs.href ?? ""));
        return [
          "a",
          {
            ...(href ? { href } : {}),
            ...(typeof node.attrs.title === "string" ? { title: node.attrs.title } : {}),
            class: "text-accent underline underline-offset-2"
          },
          0
        ];
      }
    },
    code: {
      code: true,
      parseDOM: [{ tag: "code" }],
      toDOM() {
        return ["code", { class: "rounded-control bg-surface px-2xs py-[1px] font-mono text-body-sm" }, 0];
      }
    }
  }
});

export const clampHeadingLevel = (value: unknown): number => {
  const numeric = typeof value === "number" ? value : Number(value);
  return Number.isInteger(numeric) && numeric >= 1 && numeric <= 6 ? numeric : 1;
};
