import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { describeError } from "../../shared/api";
import { useIpcMutation } from "../../shared/hooks";
import {
  Banner,
  Button,
  Checkbox,
  Dialog,
  HelpText,
  Input,
  Select,
  Textarea,
} from "../../shared/ui";
import { useToast } from "../../shared/ui";
import {
  AI_INVALIDATION_PREFIXES,
  CONNECTION_OPTIONS,
  TASK_TYPE_OPTIONS,
  createAiTask,
  fallbackText,
  submitAiTask,
  taskTypeLabel,
  type AiTaskDto,
  type ContextResourcePayload_Deserialize,
  type CreateAiTaskPayload_Deserialize,
} from "./ai-data";
import { AiTaskStatusBadge } from "./ai-badges";

/** 任务创建时可预填的来源对象（docs/05 §8.2：预填当前对象 / 版本 / 类型 / 上下文）。 */
export interface AiTaskCreateDefaults {
  sourceModule: string;
  sourceObjectType?: string | null;
  sourceObjectId?: string | null;
  relatedProjectId?: string | null;
}

interface AiTaskCreateDialogProps {
  open: boolean;
  onClose: () => void;
  /** 预填来源对象；未传时按工作台通用入口提交。 */
  defaults?: AiTaskCreateDefaults;
  /** 可选上下文资源清单（勾选后随任务发送；未勾选 / 非法引用由服务层裁剪，docs/05 §8.2）。 */
  resources?: ContextResourcePayload_Deserialize[];
  /** 创建并提交成功回调（调用方用于刷新列表 / 跳转详情）。 */
  onCreated?: (task: AiTaskDto) => void;
}

function resourceKey(resource: ContextResourcePayload_Deserialize): string {
  return `${resource.object_type}:${resource.object_id}:${resource.uri}`;
}

/**
 * AI 任务创建对话框（W5-12、docs/05 §8.2 创建任务、§8.3 双通道、docs/12 §4 任务类型）：
 * 选择任务类型（技能）、来源目标、上下文勾选清单与格式要求；提交后先 `ai_task_create`
 * 落 `pending_submit`，再 `ai_task_submit` 进入 `submitted`，对话框内回显任务状态。
 *
 * 富文本口径（W0-2027-01-02-02 §一）：表单为受控纯文本输入，不渲染未清洗 HTML / 模型输出；
 * 服务商 / 模型 / 产物正文未由创建命令暴露时不补假值。
 */
export function AiTaskCreateDialog({
  open,
  onClose,
  defaults,
  resources = [],
  onCreated,
}: AiTaskCreateDialogProps) {
  const queryClient = useQueryClient();
  const toast = useToast();

  const [taskName, setTaskName] = useState("");
  const [taskType, setTaskType] = useState<string>(TASK_TYPE_OPTIONS[0]?.value ?? "deep_research");
  const [connectionType, setConnectionType] = useState<string>(
    CONNECTION_OPTIONS[0]?.value ?? "external_mcp",
  );
  const [inputSummary, setInputSummary] = useState("");
  const [included, setIncluded] = useState<Record<string, boolean>>(() =>
    Object.fromEntries(resources.map((resource) => [resourceKey(resource), resource.included])),
  );
  const [nameError, setNameError] = useState<string | null>(null);
  const [createdTask, setCreatedTask] = useState<AiTaskDto | null>(null);

  const mutation = useIpcMutation(async (payload: CreateAiTaskPayload_Deserialize) => {
    const created = await createAiTask(payload);
    return submitAiTask(created.id);
  }, {
    invalidate: { queryClient, prefixes: AI_INVALIDATION_PREFIXES },
    onSuccess: (task) => {
      setCreatedTask(task);
      toast.success("AI 任务已提交");
      onCreated?.(task);
    },
  });

  const busy = mutation.isPending;
  const trimmedName = taskName.trim();

  const toggleResource = (resource: ContextResourcePayload_Deserialize) => {
    const key = resourceKey(resource);
    setIncluded((prev) => ({ ...prev, [key]: !prev[key] }));
  };

  function submit() {
    if (!trimmedName) {
      setNameError("请填写任务名称");
      return;
    }
    setNameError(null);
    mutation.mutate({
      task_name: trimmedName,
      task_type: taskType,
      connection_type: connectionType,
      source_module: defaults?.sourceModule ?? "workbench",
      source_object_type: defaults?.sourceObjectType ?? null,
      source_object_id: defaults?.sourceObjectId ?? null,
      related_project_id: defaults?.relatedProjectId ?? null,
      priority: null,
      input_summary: inputSummary.trim() || null,
      resources: resources.map((resource) => ({
        ...resource,
        included: included[resourceKey(resource)] ?? resource.included,
      })),
      created_by: null,
    });
  }

  function handleClose() {
    if (busy) return;
    setCreatedTask(null);
    setTaskName("");
    setInputSummary("");
    setNameError(null);
    onClose();
  }

  return (
    <Dialog
      open={open}
      onClose={handleClose}
      title="新建 AI 任务"
      description="选择任务类型、目标与上下文；未勾选的资料不会随任务发送。"
      size="lg"
      footer={
        createdTask ? (
          <Button variant="secondary" onClick={handleClose}>
            关闭
          </Button>
        ) : (
          <>
            <Button variant="secondary" disabled={busy} onClick={handleClose}>
              取消
            </Button>
            <Button variant="primary" loading={busy} disabled={!trimmedName} onClick={submit}>
              提交任务
            </Button>
          </>
        )
      }
    >
      {createdTask ? (
        <div className="flex flex-col gap-3">
          <Banner type="success" title="任务已提交" description="任务已进入待执行队列，可在任务列表查看最新状态。" />
          <div className="flex items-center gap-3">
            <AiTaskStatusBadge status={createdTask.task_status} />
            <span className="text-sm text-secondary">任务编号：{fallbackText(createdTask.id)}</span>
          </div>
        </div>
      ) : (
        <div className="flex flex-col gap-4">
          {mutation.error ? (
            <Banner type="danger" title="任务提交失败" description={describeError(mutation.error)} />
          ) : null}

          <div className="flex flex-col gap-1.5">
            <span className="text-xs text-muted-foreground">任务名称</span>
            <Input
              value={taskName}
              error={nameError != null}
              placeholder="填写任务名称（例如：分析选题甲）"
              maxLength={120}
              onChange={(event) => {
                setTaskName(event.target.value);
                if (nameError) setNameError(null);
              }}
            />
            {nameError ? <HelpText error text={nameError} /> : null}
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-1.5">
              <span className="text-xs text-muted-foreground">任务类型（技能）</span>
              <Select
                aria-label="任务类型"
                options={TASK_TYPE_OPTIONS}
                value={taskType}
                onChange={(value) => setTaskType(value ?? TASK_TYPE_OPTIONS[0].value)}
              />
            </div>
            <div className="flex flex-col gap-1.5">
              <span className="text-xs text-muted-foreground">接入通道</span>
              <Select
                aria-label="接入通道"
                options={CONNECTION_OPTIONS}
                value={connectionType}
                onChange={(value) => setConnectionType(value ?? CONNECTION_OPTIONS[0].value)}
              />
            </div>
          </div>

          {(defaults?.sourceObjectType || defaults?.sourceObjectId) ? (
            <div className="flex flex-col gap-1">
              <span className="text-xs text-muted-foreground">关联目标</span>
              <span className="text-sm text-foreground">
                {fallbackText(defaults.sourceObjectType)}
                {defaults.sourceObjectId ? ` · ${defaults.sourceObjectId}` : null}
              </span>
            </div>
          ) : null}

          <div className="flex flex-col gap-1.5">
            <span className="text-xs text-muted-foreground">上下文资料（勾选后随任务发送）</span>
            {resources.length === 0 ? (
              <p className="text-sm text-muted-foreground">当前无可选上下文对象；未展示的资料不会被发送。</p>
            ) : (
              <div className="flex flex-col gap-2">
                {resources.map((resource) => (
                  <Checkbox
                    key={resourceKey(resource)}
                    checked={included[resourceKey(resource)] ?? resource.included}
                    label={fallbackText(resource.title ?? resource.uri)}
                    description={`${fallbackText(resource.object_type)} · ${fallbackText(resource.object_id)}`}
                    onChange={() => toggleResource(resource)}
                  />
                ))}
              </div>
            )}
          </div>

          <div className="flex flex-col gap-1.5">
            <span className="text-xs text-muted-foreground">格式要求 / 补充说明</span>
            <Textarea
              rows={3}
              value={inputSummary}
              maxLength={1000}
              showCount
              placeholder="填写对产出格式、侧重点或约束的要求；不发送未在此看到的上下文。"
              onChange={(event) => setInputSummary(event.target.value)}
            />
          </div>

          <p className="text-xs text-muted-foreground">
            当前任务类型：{taskTypeLabel(taskType)}；服务商 / 模型由服务端按通道配置选择，未配置时不展示假值。
          </p>
        </div>
      )}
    </Dialog>
  );
}
