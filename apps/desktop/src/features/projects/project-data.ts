/**
 * 内容项目列表 / 新建向导数据约定（W4-05、docs/03 §5.1、docs/05 §6/§7.2、docs/18 §3.1）。
 *
 * 本模块只做命令封装、展示层映射与表单校验：
 * - 查询 / 变更经统一 IPC 客户端（useIpcQuery / useIpcMutation），不直连 invoke、
 *   不访问 SQLite / 文件系统 / 密钥；DTO 只引用 bindings 生成物，不自造字段；
 * - 状态 / 阶段文案仅用于展示，业务规则以后端命令返回为准；
 * - 校验规则与后端 `project_service` 长度 / 必填口径对齐，前端校验用于即时反馈，
 *   最终合法性以后端 AppError 信封为准。
 */

import type { QueryKey } from "@tanstack/react-query";
import {
  commands,
  type AccountDto,
  type PlatformDto,
  type ProjectDto,
  type SortOrder,
} from "../../ipc/bindings";
import { PROJECT_STAGES } from "../../app/projectStages";
import { queryListKey } from "../../shared/hooks";

/** 分页大小（与列表页 Pagination 对齐；大列表翻页加载，避免一次性拉取）。 */
export const LIST_PAGE_SIZE = 20;
/** 向导下拉选项一次拉取上限。 */
const OPTION_PAGE_SIZE = 100;

/** 项目名最大长度（对齐后端 NAME_MAX=100）。 */
export const PROJECT_NAME_MAX = 100;
/** 可选文本字段最大长度（对齐后端 TEXT_MAX=500）。 */
export const PROJECT_TEXT_MAX = 500;

/** 列表筛选条件（docs/03 §5.1、docs/19 §3.1）。 */
export interface ProjectFilters {
  accountId: string | null;
  platformId: string | null;
  status: string | null;
  stage: string | null;
  sortBy: "created_at" | "updated_at";
  sortOrder: SortOrder;
}

export const EMPTY_FILTERS: ProjectFilters = {
  accountId: null,
  platformId: null,
  status: null,
  stage: null,
  sortBy: "created_at",
  sortOrder: "desc",
};

/** 排序选项（展示层口径；最终排序以后端返回为准）。 */
export const SORT_OPTIONS: ReadonlyArray<{ value: ProjectFilters["sortBy"]; label: string }> = [
  { value: "created_at", label: "按创建时间" },
  { value: "updated_at", label: "按更新时间" },
];

/** Query key 前缀（约定 `[模块, 资源, …]`，docs/06 §4.4、M0-F-07）。 */
export const PROJECT_KEYS = {
  list: (filters: ProjectFilters) =>
    queryListKey("projects", "list", {
      accountId: filters.accountId,
      platformId: filters.platformId,
      status: filters.status,
      stage: filters.stage,
      sortBy: filters.sortBy,
      sortOrder: filters.sortOrder,
    }),
  accounts: queryListKey("projects", "accounts"),
  platforms: queryListKey("projects", "platforms"),
} satisfies Record<string, QueryKey | ((filters: ProjectFilters) => QueryKey)>;

/** 命令 runner：只传绑定生成的命令函数，封装层不拼接命令名字符串（docs/17 §8.2）。 */
export function fetchProjects(filters: ProjectFilters, page: number) {
  return commands.projectList({
    page,
    page_size: LIST_PAGE_SIZE,
    creator_account_id: filters.accountId,
    platform_id: filters.platformId,
    project_status: filters.status,
    stage: filters.stage,
    sort_by: filters.sortBy,
    sort_order: filters.sortOrder,
  });
}

export function fetchActiveAccounts() {
  return commands.accountList({ page: 1, page_size: OPTION_PAGE_SIZE, status: "active" });
}

export function fetchPlatforms() {
  return commands.platformList();
}

/** 项目工作流状态展示元数据（对齐迁移 `project_status` 15 个枚举；展示层映射）。 */
export const PROJECT_STATUS_META: Readonly<Record<string, { label: string; badge: "neutral" | "primary" | "success" | "warning" | "danger" | "info" }>> = {
  inspiration: { label: "灵感待筛选", badge: "info" },
  pending_planning: { label: "选题待研究", badge: "primary" },
  researching: { label: "研究中", badge: "primary" },
  scripting: { label: "文案待完成", badge: "primary" },
  storyboarding: { label: "分镜待完成", badge: "primary" },
  pending_review: { label: "待审核", badge: "warning" },
  pending_shoot: { label: "待拍摄", badge: "warning" },
  shooting: { label: "拍摄中", badge: "primary" },
  editing: { label: "待剪辑", badge: "primary" },
  pending_publish: { label: "待发布", badge: "warning" },
  published: { label: "已发布", badge: "success" },
  reviewing: { label: "待复盘", badge: "primary" },
  archived: { label: "已归档", badge: "neutral" },
  paused: { label: "已暂停", badge: "warning" },
  abandoned: { label: "已放弃", badge: "danger" },
};

/** 状态筛选选项（未登记状态不进选项；展示层回退见 projectStatusLabel）。 */
export const STATUS_OPTIONS: ReadonlyArray<{ value: string; label: string }> = Object.entries(
  PROJECT_STATUS_META,
).map(([value, meta]) => ({ value, label: meta.label }));

/** 阶段筛选选项（docs/18 §3.2 14 个阶段）。 */
export const STAGE_OPTIONS: ReadonlyArray<{ value: string; label: string }> = PROJECT_STAGES.map(
  (stage) => ({ value: stage.slug, label: stage.title }),
);

export function projectStatusLabel(status: string): string {
  return PROJECT_STATUS_META[status]?.label ?? status;
}

export function projectStatusBadge(
  status: string,
): "neutral" | "primary" | "success" | "warning" | "danger" | "info" {
  return PROJECT_STATUS_META[status]?.badge ?? "neutral";
}

export function stageTitle(stage: string): string {
  return PROJECT_STAGES.find((item) => item.slug === stage)?.title ?? stage;
}

/** 账号 id → 名称映射；未解析到的账号在展示层回退空值，不渲染原始 id。 */
export function accountNameMap(accounts: AccountDto[]): ReadonlyMap<string, string> {
  return new Map(accounts.map((account) => [account.id, account.name]));
}

/** 平台 id → 名称映射；未解析到的平台回退空值，不渲染原始 id。 */
export function platformNameMap(platforms: PlatformDto[]): ReadonlyMap<string, string> {
  return new Map(platforms.map((platform) => [platform.id, platform.platform_name]));
}

/** 向导表单（字段口径与 `CreateProjectPayload` 对齐；空值在提交时归一为 null）。 */
export interface ProjectWizardForm {
  projectName: string;
  accountId: string;
  platformId: string;
  contentType: string;
  targetAudience: string;
  primaryGoal: string;
  plannedPublishAt: string;
  description: string;
}

export const EMPTY_WIZARD_FORM: ProjectWizardForm = {
  projectName: "",
  accountId: "",
  platformId: "",
  contentType: "",
  targetAudience: "",
  primaryGoal: "",
  plannedPublishAt: "",
  description: "",
};

export type WizardStep = 1 | 2 | 3;

/** 第一步校验错误（基础信息：名称 / 账号 / 平台必填）。 */
export interface Step1Errors {
  projectName?: string;
  accountId?: string;
  platformId?: string;
}

/** 第二步校验错误（内容目标：可选字段长度与日期格式）。 */
export interface Step2Errors {
  targetAudience?: string;
  primaryGoal?: string;
  plannedPublishAt?: string;
  description?: string;
  contentType?: string;
}

function charCount(value: string): number {
  return [...value.trim()].length;
}

function isBlank(value: string): boolean {
  return value.trim().length === 0;
}

/** 第一步（基础信息）校验；空对象表示通过。 */
export function validateStep1(form: ProjectWizardForm): Step1Errors {
  const errors: Step1Errors = {};
  if (isBlank(form.projectName)) {
    errors.projectName = "请输入项目名称";
  } else if (charCount(form.projectName) > PROJECT_NAME_MAX) {
    errors.projectName = `项目名称不能超过 ${PROJECT_NAME_MAX} 字`;
  }
  if (!form.accountId) errors.accountId = "请选择所属账号";
  if (!form.platformId) errors.platformId = "请选择发布平台";
  return errors;
}

/** 第二步（内容目标）校验；可选字段为空不报错，填写后按长度 / 格式校验。 */
export function validateStep2(form: ProjectWizardForm): Step2Errors {
  const errors: Step2Errors = {};
  if (!isBlank(form.targetAudience) && charCount(form.targetAudience) > PROJECT_TEXT_MAX) {
    errors.targetAudience = `目标受众不能超过 ${PROJECT_TEXT_MAX} 字`;
  }
  if (!isBlank(form.primaryGoal) && charCount(form.primaryGoal) > PROJECT_TEXT_MAX) {
    errors.primaryGoal = `内容目标不能超过 ${PROJECT_TEXT_MAX} 字`;
  }
  if (!isBlank(form.description) && charCount(form.description) > PROJECT_TEXT_MAX) {
    errors.description = `项目说明不能超过 ${PROJECT_TEXT_MAX} 字`;
  }
  if (!isBlank(form.contentType) && charCount(form.contentType) > PROJECT_NAME_MAX) {
    errors.contentType = `内容类型不能超过 ${PROJECT_NAME_MAX} 字`;
  }
  if (!isBlank(form.plannedPublishAt) && !/^\d{4}-\d{2}-\d{2}$/.test(form.plannedPublishAt)) {
    errors.plannedPublishAt = "预期发布时间格式应为 YYYY-MM-DD";
  }
  return errors;
}

/** 提交载荷：可选字段裁剪后为空归一为 null（后端 DTO 不接收空串占位）。 */
export function buildCreatePayload(form: ProjectWizardForm) {
  const optional = (value: string): string | null => {
    const trimmed = value.trim();
    return trimmed.length === 0 ? null : trimmed;
  };
  return {
    project_name: form.projectName.trim(),
    creator_account_id: form.accountId,
    platform_id: form.platformId,
    description: optional(form.description),
    content_type: optional(form.contentType),
    primary_goal: optional(form.primaryGoal),
    target_audience: optional(form.targetAudience),
    planned_publish_at: optional(form.plannedPublishAt),
  };
}

export type { ProjectDto };
