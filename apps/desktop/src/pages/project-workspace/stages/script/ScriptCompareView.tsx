import { DiffViewer } from "../../../../shared/ui";
import { docToPlainText, parseDoc } from "../../../../features/scripts/doc-json";
import type { ScriptVersionDto } from "../../../../features/scripts/script-data";

const COMPARE_FIELDS: Array<{ key: "opening" | "body" | "ending" | "callToAction" | "publishCaption"; label: string }> = [
  { key: "opening", label: "开场" },
  { key: "body", label: "正文" },
  { key: "ending", label: "结尾" },
  { key: "callToAction", label: "引导行动" },
  { key: "publishCaption", label: "发布配文" },
];

function plainFields(version: ScriptVersionDto): Record<typeof COMPARE_FIELDS[number]["key"], string> {
  return {
    opening: docToPlainText(parseDoc(version.opening)),
    body: docToPlainText(parseDoc(version.body)),
    ending: docToPlainText(parseDoc(version.ending)),
    callToAction: docToPlainText(parseDoc(version.call_to_action)),
    publishCaption: docToPlainText(parseDoc(version.publish_caption)),
  };
}

interface ScriptCompareViewProps {
  source: ScriptVersionDto;
  target: ScriptVersionDto;
}

/**
 * 版本对比视图（docs/05 §7.6、docs/20 §3.1 DiffViewer）：对比内容只读，
 * 按字段展示新增 / 删除 / 修改；不提供一键覆盖全部。
 */
export function ScriptCompareView({ source, target }: ScriptCompareViewProps) {
  const sourceFields = plainFields(source);
  const targetFields = plainFields(target);

  return (
    <div className="flex h-full flex-col gap-4 overflow-y-auto p-4">
      <div className="text-sm text-muted-foreground">
        对比 v{source.version_number}（源）与 v{target.version_number}（目标）；对比内容只读。
      </div>
      {COMPARE_FIELDS.map((field) => (
        <section key={field.key} className="flex flex-col gap-2">
          <h3 className="text-xs font-medium text-secondary">{field.label}</h3>
          <DiffViewer oldText={sourceFields[field.key]} newText={targetFields[field.key]} />
        </section>
      ))}
    </div>
  );
}
