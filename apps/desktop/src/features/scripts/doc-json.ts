/**
 * 规范化文档 JSON 的前端派生工具（W5-07、W0 冻结 F2/F3/F4 口径）。
 *
 * - 入库口径：五个富文本段均为规范化文档 JSON 字符串（`schema_version` + `type: "doc"` + 白名单节点）；
 *   HTML 不作入库格式；纯文本由后端派生并入库存准，本模块只做编辑中的临时字数 / 对比展示。
 * - 本模块不引用任何编辑器框架类型；后续更换编辑内核时，页面与 IPC 层只依赖这里的序列化 / 派生口径。
 */

export const DOC_SCHEMA_VERSION = 1;

/** 白名单行内标记（F3；超白名单格式走 W0 变更，不在此静默放开）。 */
export interface DocMark {
  type: "bold" | "italic" | "underline" | "strike" | "link";
  attrs?: Record<string, string>;
}

export interface DocNode {
  type: string;
  text?: string;
  attrs?: Record<string, unknown>;
  marks?: DocMark[];
  content?: DocNode[];
}

export interface ScriptDoc {
  schema_version: number;
  type: "doc";
  content: DocNode[];
}

/** 空文档（后端约定空串视为空文档）。 */
export function emptyDoc(): ScriptDoc {
  return { schema_version: DOC_SCHEMA_VERSION, type: "doc", content: [] };
}

/** 解析后端回传的文档 JSON；空串 / 非法 JSON 回退空文档（编辑态容错，不抛错打断页面）。 */
export function parseDoc(raw: string | null | undefined): ScriptDoc {
  const trimmed = raw?.trim();
  if (!trimmed) return emptyDoc();
  try {
    const value = JSON.parse(trimmed) as Partial<ScriptDoc>;
    if (value && value.type === "doc" && Array.isArray(value.content)) {
      return {
        schema_version: DOC_SCHEMA_VERSION,
        type: "doc",
        content: value.content as DocNode[],
      };
    }
    return emptyDoc();
  } catch {
    return emptyDoc();
  }
}

/** 由文档 JSON 派生纯文本（与后端 `derive_plain_text` 口径对齐：块级兄弟之间换行）。 */
export function docToPlainText(doc: ScriptDoc): string {
  const out: string[] = [];
  collectText(doc.content, out, true);
  return out.join("\n");
}

function collectText(nodes: DocNode[], out: string[], isRoot: boolean): void {
  nodes.forEach((node, index) => {
    if (node.type === "text" && typeof node.text === "string") {
      out.push(node.text);
    }
    if (node.content) {
      if (!isRoot && index > 0 && isBlock(node)) out.push("\n");
      collectText(node.content, out, false);
    }
  });
}

function isBlock(node: DocNode): boolean {
  return ["paragraph", "heading", "bulletList", "orderedList", "listItem"].includes(node.type);
}

/** 纯文本 → 规范化文档 JSON 字符串：每行一段落，段落内单个文本节点（P0 分段编辑口径）。 */
export function plainTextToDocJson(text: string): string {
  const content: DocNode[] = text
    .split("\n")
    .filter((line) => line.length > 0)
    .map((line) => ({
      type: "paragraph",
      content: [{ type: "text", text: line }],
    }));
  return JSON.stringify({ schema_version: DOC_SCHEMA_VERSION, type: "doc", content });
}

/** 临时本地字数（按 Unicode 码点；正式字数以后端回传 `plain_text` 为准）。 */
export function localPlainCount(text: string): number {
  const trimmed = text.trim();
  return trimmed ? [...trimmed].length : 0;
}
