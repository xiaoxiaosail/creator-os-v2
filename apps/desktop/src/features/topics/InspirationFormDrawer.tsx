import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import {
  commands,
  type CreateInspirationPayload_Deserialize,
} from "../../ipc/bindings";
import { describeError } from "../../shared/api";
import { useIpcMutation } from "../../shared/hooks";
import { Banner, Button, Drawer, HelpText, Input, Textarea } from "../../shared/ui";
import { INVALIDATION_PREFIXES } from "./topic-data";

interface InspirationFormDrawerProps {
  open: boolean;
  onClose: () => void;
}

const TITLE_MAX = 100;
const TEXT_MAX = 500;

/**
 * 记录灵感抽屉（docs/05 §350、docs/02 CREA-001）。
 * 灵感编辑 / 归档因后端 DTO 未返回版本号而受限，仅创建在本抽屉内完成。
 */
export function InspirationFormDrawer({ open, onClose }: InspirationFormDrawerProps) {
  const queryClient = useQueryClient();
  const [title, setTitle] = useState("");
  const [content, setContent] = useState("");
  const [sourceType, setSourceType] = useState("");
  const [sourceUrl, setSourceUrl] = useState("");
  const [titleError, setTitleError] = useState<string | undefined>(undefined);

  const mutation = useIpcMutation(
    (payload: CreateInspirationPayload_Deserialize) => commands.inspirationCreate(payload),
    {
      invalidate: { queryClient, prefixes: INVALIDATION_PREFIXES },
      onSuccess: () => onClose(),
    },
  );

  const onSubmit = () => {
    const trimmedTitle = title.trim();
    if (!trimmedTitle) {
      setTitleError("灵感标题必填");
      return;
    }
    if (trimmedTitle.length > TITLE_MAX) {
      setTitleError(`标题不超过 ${TITLE_MAX} 字`);
      return;
    }
    const optional = (value: string): string | null => {
      const trimmed = value.trim();
      return trimmed.length > 0 ? trimmed : null;
    };
    mutation.mutate({
      title: trimmedTitle,
      content: optional(content),
      source_type: optional(sourceType),
      source_url: optional(sourceUrl),
      captured_at: null,
    });
  };

  return (
    <Drawer
      open={open}
      onClose={onClose}
      title="记录灵感"
      description="临时记录选题线索，后续可转为选题；不覆盖原始灵感"
      width={420}
      footer={
        <>
          <Button type="button" variant="secondary" onClick={onClose} disabled={mutation.isPending}>
            取消
          </Button>
          <Button type="button" onClick={onSubmit} loading={mutation.isPending}>
            保存灵感
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        {mutation.error ? (
          <Banner type="danger" title="保存失败" description={describeError(mutation.error)} />
        ) : null}

        <div className="flex flex-col gap-1.5">
          <label className="text-sm text-foreground">
            灵感标题<span className="ml-0.5 text-danger">*</span>
          </label>
          <Input
            value={title}
            onChange={(event) => {
              setTitle(event.target.value);
              setTitleError(undefined);
            }}
            maxLength={TITLE_MAX}
            error={Boolean(titleError)}
            placeholder="一句话记录灵感线索"
            aria-label="灵感标题"
          />
          <HelpText text={titleError} error={Boolean(titleError)} />
        </div>

        <div className="flex flex-col gap-1.5">
          <label className="text-sm text-foreground">备注 / 内容</label>
          <Textarea
            value={content}
            onChange={(event) => setContent(event.target.value)}
            rows={3}
            maxLength={TEXT_MAX}
            placeholder="补充上下文、原始想法或链接说明"
            aria-label="备注内容"
          />
        </div>

        <div className="grid grid-cols-2 gap-3">
          <div className="flex flex-col gap-1.5">
            <label className="text-sm text-foreground">来源类型</label>
            <Input
              value={sourceType}
              onChange={(event) => setSourceType(event.target.value)}
              maxLength={TEXT_MAX}
              placeholder="如：公众号 / 社群 / 评论"
              aria-label="来源类型"
            />
          </div>
          <div className="flex flex-col gap-1.5">
            <label className="text-sm text-foreground">来源链接</label>
            <Input
              value={sourceUrl}
              onChange={(event) => setSourceUrl(event.target.value)}
              maxLength={TEXT_MAX}
              placeholder="https://"
              aria-label="来源链接"
            />
          </div>
        </div>
      </div>
    </Drawer>
  );
}
