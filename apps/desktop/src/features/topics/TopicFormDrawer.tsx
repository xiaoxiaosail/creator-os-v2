import { useEffect, useState, type ReactNode } from "react";
import { useQueryClient } from "@tanstack/react-query";
import {
  commands,
  type CreateTopicPayload_Deserialize,
  type TopicDto,
  type UpdateTopicPayload_Deserialize,
} from "../../ipc/bindings";
import { describeError } from "../../shared/api";
import { useIpcMutation } from "../../shared/hooks";
import { Banner, Button, Drawer, HelpText, Input, Select, Textarea } from "../../shared/ui";
import { INVALIDATION_PREFIXES } from "./topic-data";

export type TopicFormState = { mode: "create" } | { mode: "edit"; topic: TopicDto };

interface TopicFormDrawerProps {
  form: TopicFormState | null;
  onClose: () => void;
}

interface TopicFormValues {
  title: string;
  coreAngle: string;
  targetAudience: string;
  audienceNeed: string;
  contentValue: string;
  differentiation: string;
  contentType: string;
  marketingGoal: string;
  priority: string;
}

const PRIORITY_OPTIONS = [
  { value: "high", label: "高" },
  { value: "medium", label: "中" },
  { value: "low", label: "低" },
];

const TITLE_MAX = 100;
const TEXT_MAX = 500;

function emptyValues(): TopicFormValues {
  return {
    title: "",
    coreAngle: "",
    targetAudience: "",
    audienceNeed: "",
    contentValue: "",
    differentiation: "",
    contentType: "",
    marketingGoal: "",
    priority: "",
  };
}

function valuesFromTopic(topic: TopicDto): TopicFormValues {
  return {
    title: topic.title,
    coreAngle: topic.core_angle ?? "",
    targetAudience: topic.target_audience ?? "",
    audienceNeed: topic.audience_need ?? "",
    contentValue: topic.content_value ?? "",
    differentiation: topic.differentiation ?? "",
    contentType: topic.content_type ?? "",
    marketingGoal: topic.marketing_goal ?? "",
    priority: topic.priority ?? "",
  };
}

function orNull(value: string): string | null {
  const trimmed = value.trim();
  return trimmed.length > 0 ? trimmed : null;
}

function validate(values: TopicFormValues): Record<string, string> {
  const errors: Record<string, string> = {};
  if (!values.title.trim()) {
    errors.title = "选题名称必填";
  } else if (values.title.trim().length > TITLE_MAX) {
    errors.title = `名称不超过 ${TITLE_MAX} 字`;
  }
  const textFields: Array<keyof Omit<TopicFormValues, "title" | "priority">> = [
    "coreAngle",
    "targetAudience",
    "audienceNeed",
    "contentValue",
    "differentiation",
    "contentType",
    "marketingGoal",
  ];
  for (const field of textFields) {
    if (values[field].trim().length > TEXT_MAX) {
      errors[field] = `不超过 ${TEXT_MAX} 字`;
    }
  }
  return errors;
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
 * 选题创建 / 编辑抽屉（docs/05 §351 右侧抽屉、docs/02 CREA-002 字段）。
 * 编辑携带选题 revision 走乐观锁；终态选题由详情抽屉禁止进入编辑。
 */
export function TopicFormDrawer({ form, onClose }: TopicFormDrawerProps) {
  const topic = form?.mode === "edit" ? form.topic : null;
  const queryClient = useQueryClient();
  const [values, setValues] = useState<TopicFormValues>(emptyValues);
  const [errors, setErrors] = useState<Record<string, string>>({});

  useEffect(() => {
    if (!form) return;
    setValues(topic ? valuesFromTopic(topic) : emptyValues());
    setErrors({});
  }, [form, topic]);

  const mutation = useIpcMutation(
    (payload: CreateTopicPayload_Deserialize | UpdateTopicPayload_Deserialize) =>
      topic
        ? commands.topicUpdate(payload as UpdateTopicPayload_Deserialize)
        : commands.topicCreate(payload as CreateTopicPayload_Deserialize),
    {
      invalidate: { queryClient, prefixes: INVALIDATION_PREFIXES },
      onSuccess: () => onClose(),
    },
  );

  if (!form) return null;

  const set = (field: keyof TopicFormValues) => (value: string) => {
    setValues((prev) => ({ ...prev, [field]: value }));
    setErrors((prev) => {
      if (!prev[field]) return prev;
      const next = { ...prev };
      delete next[field];
      return next;
    });
  };

  const onSubmit = () => {
    const validationErrors = validate(values);
    setErrors(validationErrors);
    if (Object.keys(validationErrors).length > 0) return;

    const base = {
      title: values.title.trim(),
      core_angle: orNull(values.coreAngle),
      target_audience: orNull(values.targetAudience),
      audience_need: orNull(values.audienceNeed),
      content_value: orNull(values.contentValue),
      differentiation: orNull(values.differentiation),
      content_type: orNull(values.contentType),
      marketing_goal: orNull(values.marketingGoal),
      priority: orNull(values.priority),
    };
    const payload: CreateTopicPayload_Deserialize | UpdateTopicPayload_Deserialize = topic
      ? { id: topic.id, expected_revision: topic.revision, ...base }
      : base;
    mutation.mutate(payload);
  };

  return (
    <Drawer
      open
      onClose={onClose}
      title={topic ? "编辑选题" : "新建选题"}
      description={topic ? `选题 ${topic.title}` : "记录选题名称与核心信息，保存后进入选题流程"}
      width={480}
      footer={
        <>
          <Button type="button" variant="secondary" onClick={onClose} disabled={mutation.isPending}>
            取消
          </Button>
          <Button type="button" onClick={onSubmit} loading={mutation.isPending}>
            {topic ? "保存修改" : "创建选题"}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        {mutation.error ? (
          <Banner type="danger" title="保存失败" description={describeError(mutation.error)} />
        ) : null}

        <Field label="选题名称" required error={errors.title}>
          <Input
            value={values.title}
            onChange={(event) => set("title")(event.target.value)}
            maxLength={TITLE_MAX}
            error={Boolean(errors.title)}
            placeholder="一句话概括选题"
            aria-label="选题名称"
          />
        </Field>

        <Field label="核心观点" error={errors.coreAngle}>
          <Textarea
            value={values.coreAngle}
            onChange={(event) => set("coreAngle")(event.target.value)}
            rows={3}
            maxLength={TEXT_MAX}
            error={Boolean(errors.coreAngle)}
            placeholder="这个选题要表达的核心观点"
            aria-label="核心观点"
          />
        </Field>

        <div className="grid grid-cols-2 gap-3">
          <Field label="目标受众" error={errors.targetAudience}>
            <Input
              value={values.targetAudience}
              onChange={(event) => set("targetAudience")(event.target.value)}
              maxLength={TEXT_MAX}
              error={Boolean(errors.targetAudience)}
              aria-label="目标受众"
            />
          </Field>
          <Field label="受众需求" error={errors.audienceNeed}>
            <Input
              value={values.audienceNeed}
              onChange={(event) => set("audienceNeed")(event.target.value)}
              maxLength={TEXT_MAX}
              error={Boolean(errors.audienceNeed)}
              aria-label="受众需求"
            />
          </Field>
        </div>

        <Field label="内容价值" error={errors.contentValue}>
          <Textarea
            value={values.contentValue}
            onChange={(event) => set("contentValue")(event.target.value)}
            rows={2}
            maxLength={TEXT_MAX}
            error={Boolean(errors.contentValue)}
            placeholder="预期为受众 / 账号带来的价值"
            aria-label="内容价值"
          />
        </Field>

        <Field label="差异化" error={errors.differentiation}>
          <Input
            value={values.differentiation}
            onChange={(event) => set("differentiation")(event.target.value)}
            maxLength={TEXT_MAX}
            error={Boolean(errors.differentiation)}
            placeholder="与同类内容的差异点"
            aria-label="差异化"
          />
        </Field>

        <div className="grid grid-cols-2 gap-3">
          <Field label="内容类型" error={errors.contentType}>
            <Input
              value={values.contentType}
              onChange={(event) => set("contentType")(event.target.value)}
              maxLength={TEXT_MAX}
              error={Boolean(errors.contentType)}
              placeholder="如：短视频 / 图文 / 直播"
              aria-label="内容类型"
            />
          </Field>
          <Field label="营销目标" error={errors.marketingGoal}>
            <Input
              value={values.marketingGoal}
              onChange={(event) => set("marketingGoal")(event.target.value)}
              maxLength={TEXT_MAX}
              error={Boolean(errors.marketingGoal)}
              aria-label="营销目标"
            />
          </Field>
        </div>

        <Field label="优先级">
          <Select
            options={PRIORITY_OPTIONS}
            value={values.priority || null}
            onChange={(next) => set("priority")(next ?? "")}
            clearable
            placeholder="未设置优先级"
            aria-label="优先级"
          />
        </Field>
      </div>
    </Drawer>
  );
}
