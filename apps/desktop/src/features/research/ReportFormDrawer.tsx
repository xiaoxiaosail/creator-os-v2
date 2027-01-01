import { useState, type ReactNode } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { commands, type CreateResearchReportPayload } from "../../ipc/bindings";
import { describeError } from "../../shared/api";
import { useIpcMutation, useIpcQuery } from "../../shared/hooks";
import { Banner, Button, Drawer, HelpText, Input, Select, Textarea } from "../../shared/ui";
import {
  EMPTY_TASK_FILTERS,
  INVALIDATION_PREFIXES,
  NAME_MAX,
  optionalTextError,
  REPORT_CONTENT_MAX,
  RESEARCH_KEYS,
} from "./research-data";

interface ReportFormDrawerProps {
  open: boolean;
  onClose: () => void;
  /** 预填任务（从任务详情进入时带入）。 */
  taskId?: string | null;
}

interface ReportFormValues {
  taskId: string;
  title: string;
  content: string;
}

function emptyValues(taskId?: string | null): ReportFormValues {
  return { taskId: taskId ?? "", title: "", content: "" };
}

function Field({
  label,
  required,
  error,
  hint,
  children,
}: {
  label: string;
  required?: boolean;
  error?: string;
  hint?: string;
  children: ReactNode;
}) {
  return (
    <div className="flex flex-col gap-1.5">
      <label className="text-sm text-foreground">
        {label}
        {required ? <span className="ml-0.5 text-danger">*</span> : null}
      </label>
      {children}
      <HelpText text={error ?? hint} error={Boolean(error)} />
    </div>
  );
}

/**
 * 研究报告创建抽屉（docs/02 §8.4 RES-004、docs/19 §5.1 报告页签）。
 * 报告必须关联研究任务；后端创建即写入首个版本，历史版本切换 / 恢复命令未暴露（见偏离申报）。
 */
export function ReportFormDrawer({ open, onClose, taskId }: ReportFormDrawerProps) {
  const queryClient = useQueryClient();
  const [values, setValues] = useState<ReportFormValues>(() => emptyValues(taskId));
  const [errors, setErrors] = useState<Record<string, string>>({});

  const tasksQuery = useIpcQuery(RESEARCH_KEYS.tasks(EMPTY_TASK_FILTERS), () => fetchTaskOptions());
  const taskOptions = tasksQuery.data?.items ?? [];

  const mutation = useIpcMutation(
    (payload: CreateResearchReportPayload) => commands.researchReportCreate(payload),
    {
      invalidate: { queryClient, prefixes: INVALIDATION_PREFIXES },
      onSuccess: () => onClose(),
    },
  );

  if (!open) return null;

  const set = (field: keyof ReportFormValues) => (value: string) => {
    setValues((prev) => ({ ...prev, [field]: value }));
    setErrors((prev) => {
      if (!prev[field]) return prev;
      const next = { ...prev };
      delete next[field];
      return next;
    });
  };

  const validate = (): Record<string, string> => {
    const next: Record<string, string> = {};
    if (!values.taskId) next.taskId = "请选择关联研究任务";
    if (!values.title.trim()) next.title = "报告标题必填";
    else if ([...values.title.trim()].length > NAME_MAX) next.title = `标题不超过 ${NAME_MAX} 字`;
    const contentError = optionalTextError(values.content, "报告正文", REPORT_CONTENT_MAX);
    if (contentError) next.content = contentError;
    return next;
  };

  const onSubmit = () => {
    const validationErrors = validate();
    setErrors(validationErrors);
    if (Object.keys(validationErrors).length > 0) return;

    const payload: CreateResearchReportPayload = {
      research_task_id: values.taskId,
      title: values.title.trim(),
      content: values.content.trim(),
    };
    mutation.mutate(payload);
  };

  const selectOptions = taskOptions.map((task) => ({ value: task.id, label: task.title }));

  return (
    <Drawer
      open
      onClose={onClose}
      title="生成研究报告"
      description="基于研究任务整理摘要、发现、支持 / 反对证据与适用范围"
      width={480}
      footer={
        <>
          <Button type="button" variant="secondary" onClick={onClose} disabled={mutation.isPending}>
            取消
          </Button>
          <Button type="button" onClick={onSubmit} loading={mutation.isPending}>
            生成报告
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        {mutation.error ? (
          <Banner type="danger" title="保存失败" description={describeError(mutation.error)} />
        ) : null}

        <Field label="关联研究任务" required error={errors.taskId}>
          <Select
            options={selectOptions}
            value={values.taskId || null}
            onChange={(next) => set("taskId")(next ?? "")}
            placeholder="选择所属研究任务"
            aria-label="关联研究任务"
            loading={tasksQuery.isPending}
            error={Boolean(errors.taskId)}
          />
        </Field>

        <Field label="报告标题" required error={errors.title}>
          <Input
            value={values.title}
            onChange={(event) => set("title")(event.target.value)}
            maxLength={NAME_MAX}
            error={Boolean(errors.title)}
            placeholder="报告标题"
            aria-label="报告标题"
          />
        </Field>

        <Field label="报告正文" error={errors.content}>
          <Textarea
            value={values.content}
            onChange={(event) => set("content")(event.target.value)}
            rows={10}
            error={Boolean(errors.content)}
            placeholder="研究摘要、背景、方法、发现、支持 / 反对证据、争议分析、适用范围、局限性、实践建议、待验证问题与来源清单"
            aria-label="报告正文"
          />
        </Field>
      </div>
    </Drawer>
  );
}

/** 任务选项列表（下拉只取标题，分页上限 100）。 */
function fetchTaskOptions() {
  return commands.researchTaskList({ page: 1, page_size: 100 });
}
