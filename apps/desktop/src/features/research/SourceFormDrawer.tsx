import { useState, type ReactNode } from "react";
import { useQueryClient } from "@tanstack/react-query";
import {
  commands,
  type CreateResearchSourcePayload_Deserialize,
  type ResearchSourceDto,
  type UpdateResearchSourcePayload_Deserialize,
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
} from "../../shared/ui";
import {
  EMPTY_TASK_FILTERS,
  INVALIDATION_PREFIXES,
  NAME_MAX,
  optionalTextError,
  RESEARCH_KEYS,
  SOURCE_TYPE_OPTIONS,
} from "./research-data";

export type SourceFormState =
  | { mode: "create"; taskId?: string }
  | { mode: "edit"; source: ResearchSourceDto };

interface SourceFormDrawerProps {
  form: SourceFormState | null;
  onClose: () => void;
}

interface SourceFormValues {
  taskId: string;
  sourceType: string;
  title: string;
  author: string;
  publisher: string;
  publicationDate: string;
  sourceUrl: string;
  doi: string;
  isbn: string;
}

function emptyValues(taskId?: string): SourceFormValues {
  return {
    taskId: taskId ?? "",
    sourceType: "",
    title: "",
    author: "",
    publisher: "",
    publicationDate: "",
    sourceUrl: "",
    doi: "",
    isbn: "",
  };
}

function valuesFromSource(source: ResearchSourceDto): SourceFormValues {
  return {
    taskId: source.research_task_id,
    sourceType: source.source_type ?? "",
    title: source.title,
    author: source.author ?? "",
    publisher: source.publisher ?? "",
    publicationDate: source.publication_date ?? "",
    sourceUrl: source.source_url ?? "",
    doi: source.doi ?? "",
    isbn: source.isbn ?? "",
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
 * 研究资料创建 / 编辑抽屉（docs/02 §8.2 RES-002、docs/19 §5.1 资料库）。
 * 资料必须关联研究任务；资料类型为自由文本，前端只做选项建议。
 */
export function SourceFormDrawer({ form, onClose }: SourceFormDrawerProps) {
  const source = form?.mode === "edit" ? form.source : null;
  const queryClient = useQueryClient();
  const [values, setValues] = useState<SourceFormValues>(() =>
    source ? valuesFromSource(source) : emptyValues(form?.mode === "create" ? form.taskId : undefined),
  );
  const [errors, setErrors] = useState<Record<string, string>>({});

  const tasksQuery = useIpcQuery(RESEARCH_KEYS.tasks(EMPTY_TASK_FILTERS), () =>
    fetchTaskOptions(),
  );
  const taskOptions = tasksQuery.data?.items ?? [];

  const mutation = useIpcMutation(
    (payload: CreateResearchSourcePayload_Deserialize | UpdateResearchSourcePayload_Deserialize) =>
      source
        ? commands.researchSourceUpdate(payload as UpdateResearchSourcePayload_Deserialize)
        : commands.researchSourceCreate(payload as CreateResearchSourcePayload_Deserialize),
    {
      invalidate: { queryClient, prefixes: INVALIDATION_PREFIXES },
      onSuccess: () => onClose(),
    },
  );

  if (!form) return null;

  const set = (field: keyof SourceFormValues) => (value: string) => {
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
    if (!values.title.trim()) next.title = "资料标题必填";
    else if ([...values.title.trim()].length > NAME_MAX) next.title = `标题不超过 ${NAME_MAX} 字`;
    const authorError = optionalTextError(values.author, "作者");
    const publisherError = optionalTextError(values.publisher, "发表机构");
    const urlError = optionalTextError(values.sourceUrl, "来源链接");
    const doiError = optionalTextError(values.doi, "DOI");
    const isbnError = optionalTextError(values.isbn, "ISBN");
    if (authorError) next.author = authorError;
    if (publisherError) next.publisher = publisherError;
    if (urlError) next.sourceUrl = urlError;
    if (doiError) next.doi = doiError;
    if (isbnError) next.isbn = isbnError;
    return next;
  };

  const onSubmit = () => {
    const validationErrors = validate();
    setErrors(validationErrors);
    if (Object.keys(validationErrors).length > 0) return;

    const base = {
      source_type: orNull(values.sourceType),
      title: values.title.trim(),
      author: orNull(values.author),
      publisher: orNull(values.publisher),
      publication_date: orNull(values.publicationDate),
      source_url: orNull(values.sourceUrl),
      doi: orNull(values.doi),
      isbn: orNull(values.isbn),
    };
    const payload: CreateResearchSourcePayload_Deserialize | UpdateResearchSourcePayload_Deserialize = source
      ? { id: source.id, ...base }
      : { research_task_id: values.taskId, ...base };
    mutation.mutate(payload);
  };

  const taskSelectOptions = taskOptions.map((task) => ({ value: task.id, label: task.title }));

  return (
    <Drawer
      open
      onClose={onClose}
      title={source ? "编辑研究资料" : "新增研究资料"}
      description={source ? source.title : "登记资料出处、作者与主要结论来源"}
      width={480}
      footer={
        <>
          <Button type="button" variant="secondary" onClick={onClose} disabled={mutation.isPending}>
            取消
          </Button>
          <Button type="button" onClick={onSubmit} loading={mutation.isPending}>
            {source ? "保存修改" : "保存资料"}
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
            options={taskSelectOptions}
            value={values.taskId || null}
            onChange={(next) => set("taskId")(next ?? "")}
            placeholder="选择所属研究任务"
            aria-label="关联研究任务"
            loading={tasksQuery.isPending}
            error={Boolean(errors.taskId)}
            disabled={Boolean(source)}
          />
        </Field>

        <Field label="资料标题" required error={errors.title}>
          <Input
            value={values.title}
            onChange={(event) => set("title")(event.target.value)}
            maxLength={NAME_MAX}
            error={Boolean(errors.title)}
            placeholder="资料 / 文献标题"
            aria-label="资料标题"
          />
        </Field>

        <Field label="资料类型" error={errors.sourceType}>
          <Select
            options={SOURCE_TYPE_OPTIONS}
            value={values.sourceType || null}
            onChange={(next) => set("sourceType")(next ?? "")}
            clearable
            placeholder="选择资料类型"
            aria-label="资料类型"
          />
        </Field>

        <div className="grid grid-cols-2 gap-3">
          <Field label="作者" error={errors.author}>
            <Input
              value={values.author}
              onChange={(event) => set("author")(event.target.value)}
              error={Boolean(errors.author)}
              aria-label="作者"
            />
          </Field>
          <Field label="发表机构" error={errors.publisher}>
            <Input
              value={values.publisher}
              onChange={(event) => set("publisher")(event.target.value)}
              error={Boolean(errors.publisher)}
              aria-label="发表机构"
            />
          </Field>
        </div>

        <Field label="发表时间" error={errors.publicationDate} hint="YYYY-MM-DD，可留空">
          <Input
            value={values.publicationDate}
            onChange={(event) => set("publicationDate")(event.target.value)}
            placeholder="YYYY-MM-DD"
            aria-label="发表时间"
          />
        </Field>

        <Field label="来源链接" error={errors.sourceUrl}>
          <Input
            value={values.sourceUrl}
            onChange={(event) => set("sourceUrl")(event.target.value)}
            error={Boolean(errors.sourceUrl)}
            placeholder="https://…"
            aria-label="来源链接"
          />
        </Field>

        <div className="grid grid-cols-2 gap-3">
          <Field label="DOI" error={errors.doi}>
            <Input
              value={values.doi}
              onChange={(event) => set("doi")(event.target.value)}
              error={Boolean(errors.doi)}
              aria-label="DOI"
            />
          </Field>
          <Field label="ISBN" error={errors.isbn}>
            <Input
              value={values.isbn}
              onChange={(event) => set("isbn")(event.target.value)}
              error={Boolean(errors.isbn)}
              aria-label="ISBN"
            />
          </Field>
        </div>
      </div>
    </Drawer>
  );
}

/** 任务选项列表（任务下拉只取标题，分页上限 100）。 */
function fetchTaskOptions() {
  return commands.researchTaskList({ page: 1, page_size: 100 });
}
