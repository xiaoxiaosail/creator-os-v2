import { useEffect, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import {
  commands,
  type ConvertInspirationPayload_Deserialize,
  type InspirationDto,
} from "../../ipc/bindings";
import { describeError } from "../../shared/api";
import { useIpcMutation } from "../../shared/hooks";
import { Banner, Button, Dialog, Input, Textarea } from "../../shared/ui";
import { INVALIDATION_PREFIXES } from "./topic-data";

interface ConvertInspirationDialogProps {
  inspiration: InspirationDto | null;
  onClose: () => void;
}

/**
 * 灵感转选题对话框（docs/05 §352、docs/02 CREA-002）：标题 / 核心观点可在转题时调整，
 * 缺省沿用灵感标题与内容；转换后生成新选题，原始灵感不被覆盖。
 */
export function ConvertInspirationDialog({ inspiration, onClose }: ConvertInspirationDialogProps) {
  const queryClient = useQueryClient();
  const [title, setTitle] = useState("");
  const [coreAngle, setCoreAngle] = useState("");

  const mutation = useIpcMutation(
    (payload: ConvertInspirationPayload_Deserialize) => commands.inspirationConvertToTopic(payload),
    {
      invalidate: { queryClient, prefixes: INVALIDATION_PREFIXES },
      onSuccess: () => onClose(),
    },
  );

  useEffect(() => {
    setTitle(inspiration?.title ?? "");
    setCoreAngle(inspiration?.content ?? "");
  }, [inspiration]);

  if (!inspiration) return null;

  const onSubmit = () => {
    const trimmedTitle = title.trim();
    const trimmedAngle = coreAngle.trim();
    mutation.mutate({
      inspiration_id: inspiration.id,
      title: trimmedTitle.length > 0 ? trimmedTitle : null,
      core_angle: trimmedAngle.length > 0 ? trimmedAngle : null,
    });
  };

  return (
    <Dialog
      open
      onClose={onClose}
      title="灵感转为选题"
      description="由灵感生成新选题；原始灵感保留，不覆盖"
      size="md"
      footer={
        <>
          <Button type="button" variant="secondary" onClick={onClose} disabled={mutation.isPending}>
            取消
          </Button>
          <Button type="button" onClick={onSubmit} loading={mutation.isPending}>
            生成选题
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        {mutation.error ? (
          <Banner type="danger" title="转换失败" description={describeError(mutation.error)} />
        ) : null}

        <div className="flex flex-col gap-1.5">
          <label className="text-sm text-foreground">选题名称</label>
          <Input
            value={title}
            onChange={(event) => setTitle(event.target.value)}
            maxLength={100}
            placeholder="缺省使用灵感标题"
            aria-label="选题名称"
          />
        </div>

        <div className="flex flex-col gap-1.5">
          <label className="text-sm text-foreground">核心观点</label>
          <Textarea
            value={coreAngle}
            onChange={(event) => setCoreAngle(event.target.value)}
            rows={3}
            maxLength={500}
            placeholder="缺省沿用灵感内容"
            aria-label="核心观点"
          />
        </div>
      </div>
    </Dialog>
  );
}
