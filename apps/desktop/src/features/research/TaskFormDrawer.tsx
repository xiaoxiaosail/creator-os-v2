import { useState, type ReactNode } from "react";
import { useQueryClient } from "@tanstack/react-query";
import {
  commands,
  type CreateResearchTaskPayload_Deserialize,
  type ResearchTaskDto,
  type UpdateResearchTaskPayload_Deserialize,
} from "../../ipc/bindings";
import { describeError } from "../../shared/api";
import { useIpcMutation, useIpcQuery } from "../../shared/hooks";
import {
  Banner,
  Button,
  Drawer,
  HelpText,
  Input,
  Select,
  Textarea,
} from "../../shared/ui";
import {
  fallbackText,
  fetchProjectOptions,
  INVALIDATION_PREFIXES,
  NAME_MAX,
  optionalTextError,
  projectNameMap,
  RESEARCH_KEYS,
} from "./research-data";

export type TaskFormState = { mode: "create" } | { mode: "edit"; task: ResearchTaskDto };

interface TaskFormDrawerProps {
  form: TaskFormState | null;
  onClose: () => void;
}

interface TaskFormValues {
  projectId: string;
  title: string;
  researchQuestion: string;
  objective: string;
  scope: string;
}

function emptyValues(): TaskFormValues {
  return { projectId: "", title: "", researchQuestion: "", objective: "", scope: "" };
}

function valuesFromTask(task: ResearchTaskDto): TaskFormValues {
  return {
    projectId: task.project_id,
    title: task.title,
    researchQuestion: task.research_question ?? "",
    objective: task.objective ?? "",
    scope: task.scope ?? "",
  };
}

function orNull(value: string): string | null {
  const trimmed = value.trim();
  return trimmed.length > 0 ? trimmed : null;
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
 * 研究任务创建 / 编辑抽屉（docs/02 §8.1 RES-001、docs/19 §5.1）。
 * 编辑携带任务 revision 走乐观锁；终态任务由详情抽屉禁止进入编辑。
 * 项目关联为创建时必填，后端编辑入参不接受变更项目。
 */
export function TaskFormDrawer({ form, onClose }: TaskFormDrawerProps) {
  const task = form?.mode === "edit" ? form.task : null;
  const queryClient = useQueryClient();
  const [values, setValues] = useState<TaskFormValues>(() => (task ? valuesFromTask(task) : emptyValues()));
  const [errors, setErrors] = useState<Record<string, string>>({});

  const projectQuery = useIpcQuery(RESEARCH_KEYS.projectOptions, fetchProjectOptions);
  const projectOptions = projectQuery.data?.items ?? [];
  const projects = projectNameMap(projectOptions);

  const mutation = useIpcMutation(
    (payload: CreateResearchTaskPayload_Deserialize | UpdateResearchTaskPayload_Deserialize) =>
      task
        ? commands.researchTaskUpdate(payload as UpdateResearchTaskPayload_Deserialize)
        : commands.researchTaskCreate(payload as CreateResearchTaskPayload_Deserialize),
    {
      invalidate: { queryClient, prefixes: INVALIDATION_PREFIXES },
      onSuccess: () => onClose(),
    },
  );

  if (!form) return null;

  const set = (field: keyof TaskFormValues) => (value: string) => {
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
    if (!values.projectId) next.projectId = "请选择关联内容项目";
    if (!values.title.trim()) next.title = "研究名称必填";
    else if ([...values.title.trim()].length > NAME_MAX) next.title = `名称不超过 ${NAME_MAX} 字`;
    const questionError = optionalTextError(values.researchQuestion, "研究问题");
    const objectiveError = optionalTextError(values.objective, "研究目标");
    const scopeError = optionalTextError(values.scope, "研究范围");
    if (questionError) next.researchQuestion = questionError;
    if (objectiveError) next.objective = objectiveError;
    if (scopeError) next.scope = scopeError;
    return next;
  };

  const onSubmit = () => {
    const validationErrors = validate();
    setErrors(validationErrors);
    if (Object.keys(validationErrors).length > 0) return;

    const base = {
      title: values.title.trim(),
      research_question: orNull(values.researchQuestion),
      objective: orNull(values.objective),
      scope: orNull(values.scope),
    };
    const payload: CreateResearchTaskPayload_Deserialize | UpdateResearchTaskPayload_Deserialize = task
      ? { id: task.id, expected_revision: task.revision, ...base }
      : { project_id: values.projectId, ...base };
    mutation.mutate(payload);
  };

  const selectOptions = projectOptions.map((project) => ({
    value: project.id,
    label: project.project_name,
  }));

  return (
    <Drawer
      open
      onClose={onClose}
      title={task ? "编辑研究任务" : "新建研究任务"}
      description={task ? `任务 ${task.title}` : "记录研究问题、目标与范围，保存后进入研究流程"}
      width={480}
      footer={
        <>
          <Button type="button" variant="secondary" onClick={onClose} disabled={mutation.isPending}>
            取消
          </Button>
          <Button type="button" onClick={onSubmit} loading={mutation.isPending}>
            {task ? "保存修改" : "创建任务"}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        {mutation.error ? (
          <Banner type="danger" title="保存失败" description={describeError(mutation.error)} />
        ) : null}

        <Field label="关联内容项目" required error={errors.projectId}>
          {task ? (
            <span className="text-sm text-foreground">{fallbackText(projects.get(task.project_id))}</span>
          ) : (
            <Select
              options={selectOptions}
              value={values.projectId || null}
              onChange={(next) => set("projectId")(next ?? "")}
              placeholder="选择所属项目"
              aria-label="关联内容项目"
              loading={projectQuery.isPending}
              error={Boolean(errors.projectId)}
            />
          )}
        </Field>

        <Field label="研究名称" required error={errors.title}>
          <Input
            value={values.title}
            onChange={(event) => set("title")(event.target.value)}
            maxLength={NAME_MAX}
            error={Boolean(errors.title)}
            placeholder="一句话概括研究主题"
            aria-label="研究名称"
          />
        </Field>

        <Field label="研究问题" error={errors.researchQuestion}>
          <Textarea
            value={values.researchQuestion}
            onChange={(event) => set("researchQuestion")(event.target.value)}
            rows={2}
            error={Boolean(errors.researchQuestion)}
            placeholder="要回答的核心问题"
            aria-label="研究问题"
          />
        </Field>

        <Field label="研究目标" error={errors.objective}>
          <Textarea
            value={values.objective}
            onChange={(event) => set("objective")(event.target.value)}
            rows={2}
            error={Boolean(errors.objective)}
            placeholder="期望通过研究达成的目标"
            aria-label="研究目标"
          />
        </Field>

        <Field label="研究范围" error={errors.scope}>
          <Textarea
            value={values.scope}
            onChange={(event) => set("scope")(event.target.value)}
            rows={2}
            error={Boolean(errors.scope)}
            placeholder="纳入 / 排除的研究边界"
            aria-label="研究范围"
          />
        </Field>
      </div>
    </Drawer>
  );
}
