import { useState, type ReactNode } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { commands, type CreateResearchEvidencePayload_Deserialize } from "../../ipc/bindings";
import { describeError } from "../../shared/api";
import { useIpcMutation, useIpcQuery } from "../../shared/hooks";
import { Banner, Button, Drawer, HelpText, Input, Select, Textarea } from "../../shared/ui";
import {
  EMPTY_SOURCE_FILTERS,
  GRADE_OPTIONS,
  INVALIDATION_PREFIXES,
  optionalTextError,
  RESEARCH_KEYS,
  VERIFICATION_OPTIONS,
} from "./research-data";

interface EvidenceFormDrawerProps {
  open: boolean;
  onClose: () => void;
  /** 预填来源（从资料详情进入时带入）。 */
  sourceId?: string | null;
}

interface EvidenceFormValues {
  sourceId: string;
  grade: string;
  verificationStatus: string;
  methodology: string;
  sampleDescription: string;
  applicableScope: string;
  limitations: string;
}

function emptyValues(sourceId?: string | null): EvidenceFormValues {
  return {
    sourceId: sourceId ?? "",
    grade: "",
    verificationStatus: "",
    methodology: "",
    sampleDescription: "",
    applicableScope: "",
    limitations: "",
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
 * 研究证据登记抽屉（docs/02 §8.3 RES-003、docs/04 §6.3）。
 * 每项证据必须关联具体来源；A/B/C 分级与核查状态以后端枚举为准。
 * 后端未暴露证据编辑命令，本抽屉仅支持新增。
 */
export function EvidenceFormDrawer({ open, onClose, sourceId }: EvidenceFormDrawerProps) {
  const queryClient = useQueryClient();
  const [values, setValues] = useState<EvidenceFormValues>(() => emptyValues(sourceId));
  const [errors, setErrors] = useState<Record<string, string>>({});

  const sourcesQuery = useIpcQuery(RESEARCH_KEYS.sources(EMPTY_SOURCE_FILTERS), () => fetchSourceOptions());
  const sourceOptions = sourcesQuery.data?.items ?? [];

  const mutation = useIpcMutation(
    (payload: CreateResearchEvidencePayload_Deserialize) => commands.researchEvidenceCreate(payload),
    {
      invalidate: { queryClient, prefixes: INVALIDATION_PREFIXES },
      onSuccess: () => onClose(),
    },
  );

  if (!open) return null;

  const set = (field: keyof EvidenceFormValues) => (value: string) => {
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
    if (!values.sourceId) next.sourceId = "请选择关联研究资料";
    if (!values.grade) next.grade = "请选择证据分级";
    const methodologyError = optionalTextError(values.methodology, "研究方法");
    const sampleError = optionalTextError(values.sampleDescription, "样本规模");
    const scopeError = optionalTextError(values.applicableScope, "适用范围");
    const limitationsError = optionalTextError(values.limitations, "局限性");
    if (methodologyError) next.methodology = methodologyError;
    if (sampleError) next.sampleDescription = sampleError;
    if (scopeError) next.applicableScope = scopeError;
    if (limitationsError) next.limitations = limitationsError;
    return next;
  };

  const onSubmit = () => {
    const validationErrors = validate();
    setErrors(validationErrors);
    if (Object.keys(validationErrors).length > 0) return;

    const payload: CreateResearchEvidencePayload_Deserialize = {
      research_source_id: values.sourceId,
      evidence_grade: values.grade,
      methodology: orNull(values.methodology),
      sample_description: orNull(values.sampleDescription),
      applicable_scope: orNull(values.applicableScope),
      limitations: orNull(values.limitations),
      verification_status: orNull(values.verificationStatus),
    };
    mutation.mutate(payload);
  };

  const selectOptions = sourceOptions.map((source) => ({ value: source.id, label: source.title }));

  return (
    <Drawer
      open
      onClose={onClose}
      title="登记研究证据"
      description="证据必须关联具体来源；不得将 AI 推断直接标记为学术证据"
      width={480}
      footer={
        <>
          <Button type="button" variant="secondary" onClick={onClose} disabled={mutation.isPending}>
            取消
          </Button>
          <Button type="button" onClick={onSubmit} loading={mutation.isPending}>
            保存证据
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        {mutation.error ? (
          <Banner type="danger" title="保存失败" description={describeError(mutation.error)} />
        ) : null}

        <Field label="关联研究资料" required error={errors.sourceId}>
          <Select
            options={selectOptions}
            value={values.sourceId || null}
            onChange={(next) => set("sourceId")(next ?? "")}
            placeholder="选择来源资料"
            aria-label="关联研究资料"
            loading={sourcesQuery.isPending}
            error={Boolean(errors.sourceId)}
          />
        </Field>

        <div className="grid grid-cols-2 gap-3">
          <Field label="证据分级" required error={errors.grade}>
            <Select
              options={GRADE_OPTIONS}
              value={values.grade || null}
              onChange={(next) => set("grade")(next ?? "")}
              placeholder="A / B / C"
              aria-label="证据分级"
              error={Boolean(errors.grade)}
            />
          </Field>
          <Field label="核查状态" error={errors.verificationStatus}>
            <Select
              options={VERIFICATION_OPTIONS}
              value={values.verificationStatus || null}
              onChange={(next) => set("verificationStatus")(next ?? "")}
              clearable
              placeholder="待核查"
              aria-label="核查状态"
            />
          </Field>
        </div>

        <Field label="研究方法" error={errors.methodology}>
          <Textarea
            value={values.methodology}
            onChange={(event) => set("methodology")(event.target.value)}
            rows={2}
            error={Boolean(errors.methodology)}
            placeholder="数据来源 / 研究方法"
            aria-label="研究方法"
          />
        </Field>

        <Field label="样本规模" error={errors.sampleDescription}>
          <Input
            value={values.sampleDescription}
            onChange={(event) => set("sampleDescription")(event.target.value)}
            error={Boolean(errors.sampleDescription)}
            placeholder="样本量 / 调查范围"
            aria-label="样本规模"
          />
        </Field>

        <Field label="适用范围" error={errors.applicableScope}>
          <Textarea
            value={values.applicableScope}
            onChange={(event) => set("applicableScope")(event.target.value)}
            rows={2}
            error={Boolean(errors.applicableScope)}
            placeholder="结论适用的场景 / 人群"
            aria-label="适用范围"
          />
        </Field>

        <Field label="局限性" error={errors.limitations}>
          <Textarea
            value={values.limitations}
            onChange={(event) => set("limitations")(event.target.value)}
            rows={2}
            error={Boolean(errors.limitations)}
            placeholder="证据局限 / 争议点"
            aria-label="局限性"
          />
        </Field>
      </div>
    </Drawer>
  );
}

/** 资料选项列表（下拉只取标题，分页上限 100）。 */
function fetchSourceOptions() {
  return commands.researchSourceList({ page: 1, page_size: 100 });
}
