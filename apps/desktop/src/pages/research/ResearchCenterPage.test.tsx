/**
 * 研究中心页面测试（W5-04、docs/18 §2.2 `/research`、docs/19 §5.1、docs/02 §8）：
 * 四页签列表 / 空态 / 错误态重试 / 任务详情 / 新建任务 / 资料详情 / 证据分级 / 报告详情与审核 / 路由详情。
 */

import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type {
  ProjectDto,
  ResearchEvidenceDto,
  ResearchReportDto,
  ResearchSourceDto,
  ResearchTaskDto,
} from "../../ipc/bindings";
import { ResearchCenterPage } from "./ResearchCenterPage";

const mocks = vi.hoisted(() => ({
  researchTaskList: vi.fn(),
  researchTaskGet: vi.fn(),
  researchTaskCreate: vi.fn(),
  researchTaskUpdate: vi.fn(),
  researchSourceList: vi.fn(),
  researchSourceGet: vi.fn(),
  researchSourceCreate: vi.fn(),
  researchSourceUpdate: vi.fn(),
  researchEvidenceList: vi.fn(),
  researchEvidenceCreate: vi.fn(),
  researchReportList: vi.fn(),
  researchReportGet: vi.fn(),
  researchReportCreate: vi.fn(),
  researchReportReview: vi.fn(),
  projectList: vi.fn(),
}));

vi.mock("../../ipc/bindings", () => ({ commands: mocks }));

function page<T>(items: T[]) {
  return { items, total: items.length, page: 1, page_size: 20 };
}

function makeTask(overrides: Partial<ResearchTaskDto> = {}): ResearchTaskDto {
  return {
    id: "t1",
    project_id: "p1",
    title: "研究任务甲",
    research_question: "研究问题甲",
    objective: "研究目标甲",
    scope: "研究范围甲",
    task_status: "researching",
    revision: 1,
    created_at: "2027-01-01T08:00:00Z",
    updated_at: "2027-01-01T09:00:00Z",
    ...overrides,
  };
}

function makeSource(overrides: Partial<ResearchSourceDto> = {}): ResearchSourceDto {
  return {
    id: "s1",
    research_task_id: "t1",
    source_type: "academic",
    title: "资料甲",
    author: "作者甲",
    publisher: "机构甲",
    publication_date: "2026-12-01",
    source_url: "https://example.com/s1",
    doi: null,
    isbn: null,
    document_asset_id: null,
    source_status: null,
    created_at: "2027-01-01T08:00:00Z",
    updated_at: "2027-01-01T09:00:00Z",
    ...overrides,
  };
}

function makeEvidence(overrides: Partial<ResearchEvidenceDto> = {}): ResearchEvidenceDto {
  return {
    id: "e1",
    research_source_id: "s1",
    evidence_grade: "A",
    methodology: "系统性文献综述",
    sample_description: "样本 200 条",
    applicable_scope: "短视频选题",
    limitations: "样本偏新",
    verification_status: "checked",
    created_at: "2027-01-01T08:00:00Z",
    ...overrides,
  };
}

function makeReport(overrides: Partial<ResearchReportDto> = {}): ResearchReportDto {
  return {
    id: "r1",
    research_task_id: "t1",
    title: "报告甲",
    current_version_id: "v1",
    report_status: "draft",
    revision: 1,
    version_number: 1,
    content: "研究摘要与发现",
    created_at: "2027-01-01T08:00:00Z",
    updated_at: "2027-01-01T09:00:00Z",
    ...overrides,
  };
}

function makeProject(overrides: Partial<ProjectDto> = {}): ProjectDto {
  return {
    id: "p1",
    project_code: "PJ-001",
    project_name: "项目甲",
    creator_account_id: "a1",
    platform_id: "pl1",
    description: null,
    content_type: "短视频",
    primary_goal: null,
    target_audience: null,
    project_status: "researching",
    current_stage: "research",
    planned_publish_at: null,
    actual_publish_at: null,
    revision: 1,
    created_at: "2027-01-01T07:00:00Z",
    updated_at: "2027-01-01T07:00:00Z",
    archived_at: null,
    ...overrides,
  };
}

function renderPage(initialEntry = "/research") {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: 0 } },
  });
  return render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={[initialEntry]}>
        <Routes>
          <Route path="/research/tasks/:taskId" element={<ResearchCenterPage />} />
          <Route path="/research/reports/:reportId" element={<ResearchCenterPage />} />
          <Route path="/research/*" element={<ResearchCenterPage />} />
        </Routes>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocks.researchTaskList.mockResolvedValue(page([]));
  mocks.researchSourceList.mockResolvedValue(page([]));
  mocks.researchEvidenceList.mockResolvedValue(page([]));
  mocks.researchReportList.mockResolvedValue(page([]));
  mocks.projectList.mockResolvedValue(page([makeProject()]));
});

describe("研究中心", () => {
  it("空库渲染四页签与各空态，不填充假数据", async () => {
    renderPage();
    expect(await screen.findByRole("heading", { name: "研究中心" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "研究任务" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "资料库" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "报告" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "证据" })).toBeTruthy();
    expect(await screen.findByText("暂无研究任务")).toBeTruthy();

    fireEvent.click(screen.getByRole("tab", { name: "资料库" }));
    expect(await screen.findByText("暂无研究资料")).toBeTruthy();

    fireEvent.click(screen.getByRole("tab", { name: "报告" }));
    expect(await screen.findByText("暂无研究报告")).toBeTruthy();

    fireEvent.click(screen.getByRole("tab", { name: "证据" }));
    expect(await screen.findByText("暂无研究证据")).toBeTruthy();
    expect(screen.getByText(/研究主张（结论）记录待后端命令接入后展示/)).toBeTruthy();
  });

  it("任务列表展示状态与项目，点击行打开详情抽屉", async () => {
    mocks.researchTaskList.mockResolvedValue(page([makeTask(), makeTask({ id: "t2", title: "研究任务乙" })]));
    mocks.researchTaskGet.mockResolvedValue(makeTask());

    renderPage();
    expect(await screen.findByText("研究任务甲")).toBeTruthy();
    expect(screen.getByText("研究任务乙")).toBeTruthy();
    expect(screen.getAllByText("研究中").length).toBe(2);
    expect(screen.getAllByText("项目甲").length).toBeGreaterThan(0);

    fireEvent.click(screen.getByText("研究任务甲"));
    await waitFor(() => expect(mocks.researchTaskGet).toHaveBeenCalledWith("t1"));
    const dialog = await screen.findByRole("dialog", { name: "研究任务甲" });
    expect(within(dialog).getByText("研究问题甲")).toBeTruthy();
  });

  it("新建任务：选择项目并填写名称后调用 research_task_create", async () => {
    mocks.researchTaskCreate.mockResolvedValue(makeTask({ id: "t-new", title: "新任务" }));

    renderPage();
    await screen.findByText("暂无研究任务");

    fireEvent.click(screen.getAllByRole("button", { name: /新建研究任务/ })[0]);
    await screen.findByLabelText("关联内容项目");

    fireEvent.click(screen.getByLabelText("关联内容项目"));
    fireEvent.click(screen.getByRole("option", { name: "项目甲" }));

    fireEvent.change(screen.getByLabelText("研究名称"), { target: { value: "新任务" } });
    fireEvent.click(screen.getByRole("button", { name: "创建任务" }));

    await waitFor(() =>
      expect(mocks.researchTaskCreate).toHaveBeenCalledWith(
        expect.objectContaining({ project_id: "p1", title: "新任务" }),
      ),
    );
  });

  it("资料库列表展示类型与作者，点击行打开资料详情", async () => {
    mocks.researchSourceList.mockResolvedValue(page([makeSource()]));
    mocks.researchSourceGet.mockResolvedValue(makeSource());

    renderPage();
    fireEvent.click(screen.getByRole("tab", { name: "资料库" }));
    expect(await screen.findByText("资料甲")).toBeTruthy();
    expect(screen.getByText("作者甲")).toBeTruthy();

    fireEvent.click(screen.getByText("资料甲"));
    await waitFor(() => expect(mocks.researchSourceGet).toHaveBeenCalledWith("s1"));
    const dialog = await screen.findByRole("dialog", { name: "资料甲" });
    expect(within(dialog).getByText("机构甲")).toBeTruthy();
  });

  it("证据页展示 A/B/C 分级与核查状态，分级筛选透传到命令", async () => {
    mocks.researchEvidenceList.mockResolvedValue(
      page([makeEvidence(), makeEvidence({ id: "e2", evidence_grade: "B" })]),
    );

    renderPage();
    fireEvent.click(screen.getByRole("tab", { name: "证据" }));
    expect(await screen.findByText(/A 级 · 学术研究证据/)).toBeTruthy();
    expect(screen.getByText(/B 级 · 行业研究证据/)).toBeTruthy();
    expect(screen.getAllByText("已核查").length).toBe(2);

    fireEvent.click(screen.getByLabelText("按证据分级筛选"));
    fireEvent.click(screen.getByRole("option", { name: "A 级 · 学术研究证据" }));
    await waitFor(() =>
      expect(mocks.researchEvidenceList).toHaveBeenCalledWith(
        expect.objectContaining({ evidence_grade: "A" }),
      ),
    );
  });

  it("报告列表展示版本号，点击打开详情并可审核通过", async () => {
    mocks.researchReportList.mockResolvedValue(page([makeReport()]));
    mocks.researchReportGet.mockResolvedValue(makeReport());
    mocks.researchReportReview.mockResolvedValue(makeReport({ report_status: "approved", version_number: 1 }));

    renderPage();
    fireEvent.click(screen.getByRole("tab", { name: "报告" }));
    expect(await screen.findByText("报告甲")).toBeTruthy();
    expect(screen.getByText("v1")).toBeTruthy();

    fireEvent.click(screen.getByText("报告甲"));
    await waitFor(() => expect(mocks.researchReportGet).toHaveBeenCalledWith("r1"));
    const dialog = await screen.findByRole("dialog", { name: "报告甲" });
    expect(within(dialog).getByText("研究摘要与发现")).toBeTruthy();
    // 历史版本列表 / 切换命令未暴露：版本切换器仅展示当前版本且禁用。
    const versionSwitch = within(dialog).getByRole("button", { name: /^v1/ });
    expect(versionSwitch.hasAttribute("disabled")).toBe(true);

    fireEvent.click(within(dialog).getByRole("button", { name: "审核通过" }));
    await waitFor(() =>
      expect(mocks.researchReportReview).toHaveBeenCalledWith({
        id: "r1",
        expected_revision: 1,
        approved: true,
      }),
    );
  });

  it("列表失败展示错误态并可重试", async () => {
    // 页面级任务标题映射查询与列表查询共用 researchTaskList；映射查询 page_size=100，
    // 列表查询 page_size=20。仅让列表查询首访失败、映射查询保持空库，重试后列表恢复。
    let listShouldFail = true;
    mocks.researchTaskList.mockImplementation((query: { page_size?: number }) => {
      if (query.page_size === 100) return Promise.resolve(page([]));
      if (listShouldFail) {
        return Promise.reject({ code: "DB_BUSY", message: "数据库繁忙，请稍后重试", trace_id: "trace-1" });
      }
      return Promise.resolve(page([makeTask()]));
    });

    renderPage();
    expect(await screen.findByText("数据库繁忙，请稍后重试")).toBeTruthy();
    listShouldFail = false;
    fireEvent.click(screen.getByRole("button", { name: "重试" }));
    expect(await screen.findByText("研究任务甲")).toBeTruthy();
  });

  it("路由 /research/tasks/:taskId 打开任务详情抽屉", async () => {
    mocks.researchTaskGet.mockResolvedValue(makeTask({ id: "t-9", title: "路由任务" }));

    renderPage("/research/tasks/t-9");
    await waitFor(() => expect(mocks.researchTaskGet).toHaveBeenCalledWith("t-9"));
    expect(await screen.findByText("路由任务")).toBeTruthy();
  });
});
