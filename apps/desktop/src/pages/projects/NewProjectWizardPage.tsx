/**
 * 新建内容项目向导（W4-05、docs/05 §7.2、docs/03 §6.1、docs/18 §3.1）。
 *
 * 三步向导：基础信息 → 内容目标 → 创建方式；第一步必填，第二步可选字段按长度 / 格式校验；
 * 创建成功后失效项目列表缓存并跳转项目概览页。创建经统一 IPC 变更约定，不直连 invoke。
 */

import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { useQueryClient } from "@tanstack/react-query";
import { commands, type ProjectDto } from "../../ipc/bindings";
import {
  PROJECT_KEYS,
  buildCreatePayload,
  EMPTY_WIZARD_FORM,
  fetchActiveAccounts,
  fetchPlatforms,
  validateStep1,
  validateStep2,
  type ProjectWizardForm,
  type Step1Errors,
  type Step2Errors,
  type WizardStep,
} from "../../features/projects/project-data";
import { describeError } from "../../shared/api";
import { useIpcMutation, useIpcQuery } from "../../shared/hooks";
import {
  Button,
  HelpText,
  Input,
  Radio,
  Select,
  Stepper,
  Textarea,
  type SelectOption,
  type Step,
} from "../../shared/ui";
import { useToast } from "../../shared/ui/toast/ToastProvider";

const STEP_TITLES: Record<WizardStep, string> = {
  1: "基础信息",
  2: "内容目标",
  3: "创建方式",
};

export function NewProjectWizardPage() {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const toast = useToast();

  const [step, setStep] = useState<WizardStep>(1);
  const [form, setForm] = useState<ProjectWizardForm>(EMPTY_WIZARD_FORM);
  const [step1Errors, setStep1Errors] = useState<Step1Errors>({});
  const [step2Errors, setStep2Errors] = useState<Step2Errors>({});
  const [method, setMethod] = useState<"blank">("blank");

  const accountsQuery = useIpcQuery(PROJECT_KEYS.accounts, fetchActiveAccounts);
  const platformsQuery = useIpcQuery(PROJECT_KEYS.platforms, fetchPlatforms);

  const createMutation = useIpcMutation<ProjectDto, ReturnType<typeof buildCreatePayload>>(
    (payload) => commands.projectCreate(payload),
    {
      invalidate: { queryClient, prefixes: [["projects", "list"]] },
      onSuccess: (project) => {
        navigate(`/projects/${project.id}/overview`, { replace: true });
      },
    },
  );

  const accountOptions: SelectOption[] = (accountsQuery.data?.items ?? []).map((account) => ({
    value: account.id,
    label: account.name,
  }));
  const platformOptions: SelectOption[] = (platformsQuery.data ?? []).map((platform) => ({
    value: platform.id,
    label: platform.platform_name,
  }));

  const setField = <K extends keyof ProjectWizardForm>(key: K, value: ProjectWizardForm[K]) => {
    setForm((prev) => ({ ...prev, [key]: value }));
  };

  const goNext = () => {
    if (step === 1) {
      const errors = validateStep1(form);
      setStep1Errors(errors);
      if (Object.keys(errors).length > 0) return;
      setStep(2);
      return;
    }
    if (step === 2) {
      const errors = validateStep2(form);
      setStep2Errors(errors);
      if (Object.keys(errors).length > 0) return;
      setStep(3);
    }
  };

  const goBack = () => {
    setStep(step === 3 ? 2 : 1);
  };

  const submit = () => {
    const errors1 = validateStep1(form);
    const errors2 = validateStep2(form);
    setStep1Errors(errors1);
    setStep2Errors(errors2);
    if (Object.keys(errors1).length > 0) {
      setStep(1);
      return;
    }
    if (Object.keys(errors2).length > 0) {
      setStep(2);
      return;
    }
    createMutation.mutate(buildCreatePayload(form), {
      onError: (error) => toast.error(describeError(error), { description: error.trace_id || undefined }),
    });
  };

  const steps: Step[] = ([1, 2, 3] as WizardStep[]).map((value) => ({
    title: STEP_TITLES[value],
    status: value === step ? "active" : value < step ? "done" : "upcoming",
  }));

  const accountEmpty = accountsQuery.isSuccess && accountOptions.length === 0;

  return (
    <div className="mx-auto flex max-w-2xl flex-col gap-5 p-4">
      <div>
        <h1 className="text-lg font-medium text-foreground">新建内容项目</h1>
        <p className="text-xs text-muted-foreground">分步填写项目信息，带 * 为必填项；可选字段可稍后补充。</p>
      </div>

      <Stepper steps={steps} />

      <form
        className="flex flex-col gap-4 rounded-lg border border-border bg-surface p-4"
        onSubmit={(event) => {
          event.preventDefault();
          if (step === 3) submit();
          else goNext();
        }}
        noValidate
      >
        {step === 1 ? (
          <fieldset className="flex flex-col gap-4" aria-label="基础信息">
            <div className="flex flex-col gap-1.5">
              <label htmlFor="project-name" className="text-sm text-foreground">
                项目名称 <span aria-hidden="true" className="text-danger">*</span>
              </label>
              <Input
                id="project-name"
                value={form.projectName}
                error={Boolean(step1Errors.projectName)}
                maxLength={100}
                placeholder="例如：秋季新品短视频系列"
                onChange={(event) => setField("projectName", event.target.value)}
              />
              <HelpText text={step1Errors.projectName} error />
            </div>

            <div className="flex flex-col gap-1.5">
              <label htmlFor="project-account" className="text-sm text-foreground">
                所属账号 <span aria-hidden="true" className="text-danger">*</span>
              </label>
              <Select
                aria-label="所属账号"
                options={accountOptions}
                value={form.accountId || null}
                loading={accountsQuery.isPending}
                placeholder="请选择账号"
                error={Boolean(step1Errors.accountId)}
                onChange={(value) => setField("accountId", value ?? "")}
              />
              <HelpText text={step1Errors.accountId} error />
              {accountEmpty ? <HelpText text="暂无可用账号，请先创建账号后再新建项目。" /> : null}
            </div>

            <div className="flex flex-col gap-1.5">
              <label htmlFor="project-platform" className="text-sm text-foreground">
                发布平台 <span aria-hidden="true" className="text-danger">*</span>
              </label>
              <Select
                aria-label="发布平台"
                options={platformOptions}
                value={form.platformId || null}
                loading={platformsQuery.isPending}
                placeholder="请选择平台"
                error={Boolean(step1Errors.platformId)}
                onChange={(value) => setField("platformId", value ?? "")}
              />
              <HelpText text={step1Errors.platformId} error />
            </div>

            <div className="flex flex-col gap-1.5">
              <label htmlFor="project-content-type" className="text-sm text-foreground">内容类型</label>
              <Input
                id="project-content-type"
                value={form.contentType}
                error={Boolean(step2Errors.contentType)}
                maxLength={100}
                placeholder="例如：短视频、图文、直播（可选）"
                onChange={(event) => setField("contentType", event.target.value)}
              />
              <HelpText text={step2Errors.contentType} error />
            </div>
          </fieldset>
        ) : null}

        {step === 2 ? (
          <fieldset className="flex flex-col gap-4" aria-label="内容目标">
            <div className="flex flex-col gap-1.5">
              <label htmlFor="project-audience" className="text-sm text-foreground">目标受众</label>
              <Input
                id="project-audience"
                value={form.targetAudience}
                error={Boolean(step2Errors.targetAudience)}
                maxLength={500}
                placeholder="目标受众画像（可选）"
                onChange={(event) => setField("targetAudience", event.target.value)}
              />
              <HelpText text={step2Errors.targetAudience} error />
            </div>

            <div className="flex flex-col gap-1.5">
              <label htmlFor="project-goal" className="text-sm text-foreground">内容目标</label>
              <Input
                id="project-goal"
                value={form.primaryGoal}
                error={Boolean(step2Errors.primaryGoal)}
                maxLength={500}
                placeholder="核心传播 / 创作目标（可选）"
                onChange={(event) => setField("primaryGoal", event.target.value)}
              />
              <HelpText text={step2Errors.primaryGoal} error />
            </div>

            <div className="flex flex-col gap-1.5">
              <label htmlFor="project-publish-at" className="text-sm text-foreground">预期发布时间</label>
              <Input
                id="project-publish-at"
                type="date"
                value={form.plannedPublishAt}
                error={Boolean(step2Errors.plannedPublishAt)}
                onChange={(event) => setField("plannedPublishAt", event.target.value)}
              />
              <HelpText text={step2Errors.plannedPublishAt} error />
            </div>

            <div className="flex flex-col gap-1.5">
              <label htmlFor="project-description" className="text-sm text-foreground">项目说明</label>
              <Textarea
                id="project-description"
                value={form.description}
                error={Boolean(step2Errors.description)}
                maxLength={500}
                rows={4}
                placeholder="补充背景、要点与注意事项（可选）"
                onChange={(event) => setField("description", event.target.value)}
              />
              <HelpText text={step2Errors.description} error />
            </div>
          </fieldset>
        ) : null}

        {step === 3 ? (
          <fieldset className="flex flex-col gap-3" aria-label="创建方式">
            <Radio
              name="create-method"
              checked={method === "blank"}
              onChange={() => setMethod("blank")}
              label="空白项目"
              description="从零开始创建项目，进入工作台后再补充选题、素材与阶段内容。"
            />
            <Radio
              name="create-method"
              disabled
              checked={false}
              label="从选题创建"
              description="P1 阶段提供：关联已有选题并带入受众与要点。"
            />
            <Radio
              name="create-method"
              disabled
              checked={false}
              label="从模板创建"
              description="P1 阶段提供：按内容类型模板预置阶段与任务。"
            />
          </fieldset>
        ) : null}

        {createMutation.error ? (
          <div className="rounded-md border border-danger/20 bg-danger/5 px-3 py-2 text-sm text-danger" role="alert">
            {describeError(createMutation.error)}
            {createMutation.error.code ? <span className="ml-2 text-xs text-muted-foreground">错误码：{createMutation.error.code}</span> : null}
          </div>
        ) : null}

        <div className="flex items-center justify-between gap-2">
          <Button type="button" variant="ghost" onClick={() => navigate("/projects")}>
            取消
          </Button>
          <div className="flex items-center gap-2">
            {step > 1 ? (
              <Button type="button" variant="secondary" onClick={goBack}>
                上一步
              </Button>
            ) : null}
            {step < 3 ? (
              <Button type="submit">下一步</Button>
            ) : (
              <Button type="submit" loading={createMutation.isPending}>
                创建项目
              </Button>
            )}
          </div>
        </div>
      </form>
    </div>
  );
}

