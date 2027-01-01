import { useEffect, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import {
  commands,
  type ConvertTopicToProjectPayload_Deserialize,
  type TopicDto,
} from "../../ipc/bindings";
import { describeError } from "../../shared/api";
import { useIpcMutation, useIpcQuery } from "../../shared/hooks";
import {
  Banner,
  Button,
  Dialog,
  HelpText,
  Input,
  Select,
} from "../../shared/ui";
import {
  fetchAccounts,
  fetchPlatforms,
  INVALIDATION_PREFIXES,
  TOPIC_KEYS,
} from "./topic-data";

interface ConvertTopicDialogProps {
  topic: TopicDto | null;
  onClose: () => void;
}

/**
 * 选题转项目对话框（docs/02 CREA-002、docs/05 §354）：必须选择创作者账号与平台，
 * 项目名缺省取选题标题；转换后原选题保留并保留关联，不删除。
 */
export function ConvertTopicDialog({ topic, onClose }: ConvertTopicDialogProps) {
  const queryClient = useQueryClient();
  const [accountId, setAccountId] = useState<string | null>(null);
  const [platformId, setPlatformId] = useState<string | null>(null);
  const [projectName, setProjectName] = useState("");
  const [accountError, setAccountError] = useState<string | undefined>(undefined);

  const accountsQuery = useIpcQuery(TOPIC_KEYS.accounts(), () =>
    fetchAccounts({
      platform_id: null,
      status: "active",
      page: 1,
      page_size: 100,
      sort_by: null,
      sort_order: null,
    }),
  );
  const platformsQuery = useIpcQuery(TOPIC_KEYS.platforms(), () => fetchPlatforms());

  const mutation = useIpcMutation(
    (payload: ConvertTopicToProjectPayload_Deserialize) => commands.topicConvertToProject(payload),
    {
      invalidate: { queryClient, prefixes: INVALIDATION_PREFIXES },
      onSuccess: () => onClose(),
    },
  );

  useEffect(() => {
    setAccountId(null);
    setPlatformId(null);
    setProjectName(topic?.title ?? "");
    setAccountError(undefined);
  }, [topic]);

  if (!topic) return null;

  const accounts = accountsQuery.data?.items ?? [];
  const platforms = platformsQuery.data ?? [];
  const accountOptions = accounts.map((account) => ({ value: account.id, label: account.name }));
  const platformOptions = platforms.map((platform) => ({
    value: platform.id,
    label: platform.platform_name,
  }));

  const onAccountChange = (next: string | null) => {
    setAccountId(next);
    setAccountError(undefined);
    const matched = accounts.find((account) => account.id === next);
    setPlatformId(matched?.platform_id ?? null);
  };

  const onSubmit = () => {
    if (!accountId) {
      setAccountError("请选择创作者账号");
      return;
    }
    if (!platformId) {
      setAccountError("请选择平台");
      return;
    }
    const trimmedName = projectName.trim();
    mutation.mutate({
      topic_id: topic.id,
      project_name: trimmedName.length > 0 ? trimmedName : null,
      creator_account_id: accountId,
      platform_id: platformId,
    });
  };

  return (
    <Dialog
      open
      onClose={onClose}
      title="选题转为内容项目"
      description={`由选题「${topic.title}」生成内容项目；原选题保留并保留关联`}
      size="md"
      footer={
        <>
          <Button type="button" variant="secondary" onClick={onClose} disabled={mutation.isPending}>
            取消
          </Button>
          <Button type="button" onClick={onSubmit} loading={mutation.isPending}>
            转为项目
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        {mutation.error ? (
          <Banner type="danger" title="转换失败" description={describeError(mutation.error)} />
        ) : null}

        <div className="flex flex-col gap-1.5">
          <label className="text-sm text-foreground">
            创作者账号<span className="ml-0.5 text-danger">*</span>
          </label>
          <Select
            options={accountOptions}
            value={accountId}
            onChange={onAccountChange}
            loading={accountsQuery.isPending}
            error={Boolean(accountError)}
            placeholder="选择账号"
            aria-label="创作者账号"
          />
          <HelpText text={accountError} error={Boolean(accountError)} />
        </div>

        <div className="flex flex-col gap-1.5">
          <label className="text-sm text-foreground">
            平台<span className="ml-0.5 text-danger">*</span>
          </label>
          <Select
            options={platformOptions}
            value={platformId}
            onChange={setPlatformId}
            loading={platformsQuery.isPending}
            placeholder="选择平台"
            aria-label="平台"
          />
        </div>

        <div className="flex flex-col gap-1.5">
          <label className="text-sm text-foreground">项目名称</label>
          <Input
            value={projectName}
            onChange={(event) => setProjectName(event.target.value)}
            maxLength={100}
            placeholder="缺省使用选题标题"
            aria-label="项目名称"
          />
        </div>
      </div>
    </Dialog>
  );
}
