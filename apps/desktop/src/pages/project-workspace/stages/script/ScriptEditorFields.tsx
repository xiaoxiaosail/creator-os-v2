import { Button, Input, Textarea, useToast } from "../../../../shared/ui";
import { localPlainCount } from "../../../../features/scripts/doc-json";

/** 文案分段字段（docs/03 §4.7、docs/05 §7.7：标题 / 开场 / 正文 / 结尾 / 引导行动 / 话题标签 / 发布配文）。 */
export interface ScriptDraftFields {
  title: string;
  opening: string;
  body: string;
  ending: string;
  callToAction: string;
  publishCaption: string;
}

export const EMPTY_DRAFT_FIELDS: ScriptDraftFields = {
  title: "",
  opening: "",
  body: "",
  ending: "",
  callToAction: "",
  publishCaption: "",
};

/** 保存状态机（docs/05 §7.4、§12.1：idle / saving / saved_local / save_failed / conflict；dirty 由调用方派生）。 */
export type SaveStatus = "idle" | "saving" | "conflict" | "save_failed";

const FIELD_LABELS: Array<{ key: keyof ScriptDraftFields; label: string }> = [
  { key: "opening", label: "开场" },
  { key: "body", label: "正文" },
  { key: "ending", label: "结尾" },
  { key: "callToAction", label: "引导行动" },
  { key: "publishCaption", label: "发布配文" },
];

function formatTime(date: Date | null): string {
  if (!date) return "";
  return date.toLocaleTimeString("zh-CN", { hour: "2-digit", minute: "2-digit" });
}

interface ScriptEditorFieldsProps {
  fields: ScriptDraftFields;
  hashtags: string[];
  readOnly: boolean;
  status: SaveStatus;
  lastSavedAt: Date | null;
  dirty: boolean;
  onChange: (field: keyof ScriptDraftFields, value: string) => void;
  onHashtagsChange: (tags: string[]) => void;
  onBlurField: () => void;
  onSubmit: () => void;
}

/**
 * 文案分段编辑区（docs/20 §3.2 ScriptEditor、docs/19 §3.2.3）：
 * 字段失焦即同步；顶部常驻保存状态；字数为本地临时展示，正式字数以后端回传为准。
 */
export function ScriptEditorFields({
  fields,
  hashtags,
  readOnly,
  status,
  lastSavedAt,
  dirty,
  onChange,
  onHashtagsChange,
  onBlurField,
  onSubmit,
}: ScriptEditorFieldsProps) {
  const toast = useToast();

  const statusText = (): string => {
    switch (status) {
      case "saving":
        return "正在保存…";
      case "conflict":
        return "存在冲突 · 查看差异";
      case "save_failed":
        return "保存失败，已保留恢复副本 · 重试";
      case "idle":
        if (dirty) return "有未保存修改";
        return lastSavedAt ? `已保存到本地 ${formatTime(lastSavedAt)}` : "已保存";
      default:
        return "";
    }
  };

  const totalLocalCount = localPlainCount(
    [fields.opening, fields.body, fields.ending, fields.callToAction, fields.publishCaption].join("\n"),
  );

  const commitHashtags = (raw: string) => {
    onHashtagsChange(
      raw
        .split(/[,，、]/)
        .map((tag) => tag.trim())
        .filter((tag) => tag.length > 0),
    );
  };

  return (
    <div className="flex h-full flex-col gap-4 overflow-y-auto p-4">
      <div className="flex items-center justify-between gap-3">
        <div className="text-sm text-muted-foreground" role="status" aria-live="polite">
          {statusText()}
        </div>
        <div className="flex items-center gap-2">
          <span className="text-xs text-muted-foreground">本地字数 {totalLocalCount}</span>
          <Button
            type="button"
            size="sm"
            disabled={readOnly || status === "saving"}
            onClick={() => {
              if (!fields.title.trim()) {
                toast.warning("请先填写标题");
                return;
              }
              onSubmit();
            }}
          >
            提交为新版本
          </Button>
        </div>
      </div>

      <div className="flex flex-col gap-3">
        <label className="flex flex-col gap-1">
          <span className="text-xs font-medium text-secondary">标题</span>
          <Input
            value={fields.title}
            readOnly={readOnly}
            placeholder="填写文案标题"
            onChange={(event) => onChange("title", event.target.value)}
            onBlur={onBlurField}
          />
        </label>

        {FIELD_LABELS.map((field) => (
          <label key={field.key} className="flex flex-col gap-1">
            <span className="text-xs font-medium text-secondary">{field.label}</span>
            <Textarea
              value={fields[field.key]}
              readOnly={readOnly}
              rows={field.key === "body" ? 8 : 3}
              placeholder={`填写${field.label}`}
              onChange={(event) => onChange(field.key, event.target.value)}
              onBlur={onBlurField}
            />
          </label>
        ))}

        <label className="flex flex-col gap-1">
          <span className="text-xs font-medium text-secondary">话题标签</span>
          <Input
            value={hashtags.join(", ")}
            readOnly={readOnly}
            placeholder="多个标签用逗号分隔"
            onChange={(event) => commitHashtags(event.target.value)}
            onBlur={onBlurField}
          />
        </label>
      </div>
    </div>
  );
}
