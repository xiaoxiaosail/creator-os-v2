/**
 * 项目工作台 · 文案阶段页面测试（W5-07、W4-12、docs/03 §4.7、docs/05 §7.4/§7.6/§7.7/§8.8、docs/18 §3.1、docs/20 §3.1/§3.2）：
 * 防抖本地恢复副本 / 乐观锁冲突 / 恢复生成新版本 / 未保存离开保护（beforeunload + useBlocker 应用内跳转阻断）/ 版本只读对比。
 * 命令与存储均为 mock；不访问 SQLite、文件系统或真实 IPC。
 */

import { fireEvent, render, screen, within, waitFor } from "@testing-library/react";
import { createMemoryRouter, Link, Outlet, RouterProvider } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type {
  ScriptDto_Deserialize,
  ScriptVersionDto_Deserialize,
} from "../../../../ipc/bindings";
import { plainTextToDocJson } from "../../../../features/scripts/doc-json";
import { ToastProvider } from "../../../../shared/ui";
import { ScriptStagePage } from "./ScriptStagePage";

const mocks = vi.hoisted(() => ({
  scriptList: vi.fn(),
  scriptVersionList: vi.fn(),
  scriptVersionCompare: vi.fn(),
  scriptVersionRestore: vi.fn(),
  scriptVersionCreate: vi.fn(),
  scriptCreate: vi.fn(),
}));

const storage = vi.hoisted(() => ({
  readStorage: vi.fn(() => "1"),
  writeStorage: vi.fn(),
}));

vi.mock("../../../../ipc/bindings", () => ({ commands: mocks }));
vi.mock("../../../../shared/lib/storage", () => storage);

const NOW = "2027-01-02T08:00:00Z";

function makeScript(overrides: Partial<ScriptDto_Deserialize> = {}): ScriptDto_Deserialize {
  return {
    id: "sc1",
    project_id: "p1",
    title: "文案甲",
    current_version_id: "sv1",
    script_status: "draft",
    revision: 1,
    version_number: 1,
    plain_text: "开场一正文一",
    created_at: NOW,
    updated_at: NOW,
    ...overrides,
  };
}

function makeVersion(
  overrides: Partial<ScriptVersionDto_Deserialize> = {},
): ScriptVersionDto_Deserialize {
  return {
    id: "sv1",
    script_id: "sc1",
    version_number: 1,
    title: "文案甲",
    opening: plainTextToDocJson("开场一"),
    body: plainTextToDocJson("正文一"),
    ending: plainTextToDocJson("结尾一"),
    call_to_action: plainTextToDocJson("关注账号"),
    publish_caption: plainTextToDocJson("配文一"),
    plain_text: "开场一正文一",
    hashtags: ["#甲"],
    version_source: "manual",
    change_summary: "初稿",
    restored_from_version_id: null,
    created_by: null,
    created_at: NOW,
    ...overrides,
  };
}

function makeCompare(
  source: ScriptVersionDto_Deserialize,
  target: ScriptVersionDto_Deserialize,
) {
  return { script_id: "sc1", source, target };
}

function renderPage(initialEntry = "/projects/p1/script") {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: 0 } },
  });
  const router = createMemoryRouter(
    [
      {
        element: (
          <>
            <Link to="/projects">返回项目列表</Link>
            <Outlet />
          </>
        ),
        children: [
          { path: "/projects/:projectId/script", element: <ScriptStagePage /> },
          { path: "/projects", element: <div>项目列表页</div> },
        ],
      },
    ],
    { initialEntries: [initialEntry] },
  );
  return render(
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        <RouterProvider router={router} />
      </ToastProvider>
    </QueryClientProvider>,
  );
}

async function waitEditorLoaded() {
  await screen.findByText("版本历史");
  await waitFor(() => {
    expect((screen.getByPlaceholderText("填写正文") as HTMLTextAreaElement).value).toBe("正文一");
  });
  await waitFor(() => {
    expect((screen.getByPlaceholderText("填写文案标题") as HTMLInputElement).value).toBe("文案甲");
  });
}

beforeEach(() => {
  vi.clearAllMocks();
  storage.readStorage.mockReturnValue("1");
  mocks.scriptList.mockResolvedValue({ items: [makeScript()], total: 1, page: 1, page_size: 1 });
  mocks.scriptVersionList.mockResolvedValue([
    makeVersion(),
    makeVersion({
      id: "sv2",
      version_number: 2,
      opening: plainTextToDocJson("开场二"),
      body: plainTextToDocJson("正文二"),
      ending: plainTextToDocJson("结尾二"),
      plain_text: "开场二正文二",
      hashtags: ["#乙"],
      change_summary: "二稿",
    }),
  ]);
  mocks.scriptVersionCompare.mockResolvedValue(
    makeCompare(makeVersion(), makeVersion({ id: "sv2", version_number: 2, body: plainTextToDocJson("正文二") })),
  );
  mocks.scriptVersionRestore.mockResolvedValue({ id: "sv3", script_id: "sc1" });
  mocks.scriptVersionCreate.mockResolvedValue({ id: "sv3", script_id: "sc1" });
  mocks.scriptCreate.mockResolvedValue({ id: "sc1", project_id: "p1" });
});

describe("文案阶段页面", () => {
  it("加载后渲染版本历史、分段编辑区与当前版本内容，不填充假字数", async () => {
    renderPage();
    await waitEditorLoaded();
    expect((screen.getByPlaceholderText("填写开场") as HTMLTextAreaElement).value).toBe("开场一");
    expect(await screen.findByText("v2")).toBeTruthy();
  });

  it("失焦立即写入本地恢复副本；停止输入 800ms 防抖后再次落本地副本", async () => {
    renderPage();
    await waitEditorLoaded();

    const body = screen.getByPlaceholderText("填写正文") as HTMLTextAreaElement;
    fireEvent.change(body, { target: { value: "正文改一" } });
    fireEvent.blur(body);

    await waitFor(() => {
      expect(storage.writeStorage).toHaveBeenCalled();
    });
    const [firstKey, firstPayload] = storage.writeStorage.mock.calls[0] as [string, string];
    expect(firstKey).toContain("script.draft");
    expect(JSON.parse(firstPayload).fields.body).toBe("正文改一");

    vi.useFakeTimers();
    fireEvent.change(body, { target: { value: "正文改二" } });
    vi.advanceTimersByTime(800);
    vi.useRealTimers();

    await waitFor(() => {
      const calls = storage.writeStorage.mock.calls;
      const last = calls[calls.length - 1] as [string, string];
      expect(JSON.parse(last[1]).fields.body).toBe("正文改二");
    });
  });

  it("乐观锁冲突时进入冲突态并展示未合并修改 Banner，不覆盖双方内容", async () => {
    mocks.scriptVersionCreate.mockRejectedValue({
      code: "OPTIMISTIC_LOCK_FAILED",
      message: "当前版本已被他人修改",
      trace_id: "t-1",
    });
    renderPage();
    await waitEditorLoaded();

    fireEvent.click(screen.getByRole("button", { name: "提交为新版本" }));

    expect(await screen.findByText("存在冲突 · 查看差异")).toBeTruthy();
    expect(await screen.findByText("存在未合并的修改")).toBeTruthy();
    expect(mocks.scriptVersionCreate).toHaveBeenCalledTimes(1);
  });

  it("从历史版本恢复时调用恢复命令生成新版本，不覆盖历史版本", async () => {
    renderPage();
    await waitEditorLoaded();

    const secondVersionRow = (await screen.findByText("v2")).closest("li") as HTMLLIElement;
    const restoreButtons = secondVersionRow.querySelectorAll("button");
    fireEvent.click(restoreButtons[restoreButtons.length - 1] as HTMLElement);

    await waitFor(() => {
      expect(mocks.scriptVersionRestore).toHaveBeenCalledWith({
        id: "sc1",
        source_version_id: "sv2",
      });
    });
  });

  it("有未保存修改时标记脏并登记关闭 / 刷新前的 beforeunload 保护", async () => {
    renderPage();
    await waitEditorLoaded();

    fireEvent.change(screen.getByPlaceholderText("填写正文"), { target: { value: "未保存的改动" } });
    expect(await screen.findByText("有未保存修改")).toBeTruthy();

    const event = new Event("beforeunload", { cancelable: true });
    window.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(true);
  });

  it("点击历史版本对比：按当前版本对历史版本发起只读对比并展示差异视图", async () => {
    renderPage();
    await waitEditorLoaded();

    const secondVersionRow = (await screen.findByText("v2")).closest("li") as HTMLLIElement;
    const compareButton = secondVersionRow.querySelectorAll("button")[1] as HTMLElement;
    fireEvent.click(compareButton);

    expect(await screen.findByText(/对比 v1（源）与 v2（目标）/)).toBeTruthy();
    expect(mocks.scriptVersionCompare).toHaveBeenCalledWith({
      script_id: "sc1",
      source_version_id: "sv1",
      target_version_id: "sv2",
    });
  });
});

describe("应用内跳转离开阻断（W4-12 · useBlocker）", () => {
  it("dirty 时点击导航弹出确认框，留在文案页不跳转", async () => {
    renderPage();
    await waitEditorLoaded();

    fireEvent.change(screen.getByPlaceholderText("填写正文"), { target: { value: "未保存的改动" } });
    await screen.findByText("有未保存修改");

    fireEvent.click(screen.getByRole("link", { name: "返回项目列表" }));

    const dialog = await screen.findByRole("dialog", { name: "放弃未保存的修改？" });
    expect(within(dialog).getByRole("button", { name: "继续编辑" })).toBeTruthy();
    expect(within(dialog).getByRole("button", { name: "放弃并离开" })).toBeTruthy();
    // 阻断未放行：编辑器仍在当前页
    expect(screen.getByPlaceholderText("填写正文")).toBeTruthy();
    expect(screen.queryByText("项目列表页")).toBeNull();
  });

  it("继续编辑：关闭阻断弹窗并留在当前页", async () => {
    renderPage();
    await waitEditorLoaded();

    fireEvent.change(screen.getByPlaceholderText("填写正文"), { target: { value: "未保存的改动" } });
    await screen.findByText("有未保存修改");

    fireEvent.click(screen.getByRole("link", { name: "返回项目列表" }));
    const dialog = await screen.findByRole("dialog", { name: "放弃未保存的修改？" });
    fireEvent.click(within(dialog).getByRole("button", { name: "继续编辑" }));

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(screen.getByPlaceholderText("填写正文")).toBeTruthy();
    expect(screen.queryByText("项目列表页")).toBeNull();
  });

  it("放弃并离开：确认后放行跳转到目标路由", async () => {
    renderPage();
    await waitEditorLoaded();

    fireEvent.change(screen.getByPlaceholderText("填写正文"), { target: { value: "未保存的改动" } });
    await screen.findByText("有未保存修改");

    fireEvent.click(screen.getByRole("link", { name: "返回项目列表" }));
    const dialog = await screen.findByRole("dialog", { name: "放弃未保存的修改？" });
    fireEvent.click(within(dialog).getByRole("button", { name: "放弃并离开" }));

    expect(await screen.findByText("项目列表页")).toBeTruthy();
  });

  it("保存进行中阻断离开，弹窗只提供继续编辑，不提供放弃入口", async () => {
    mocks.scriptVersionCreate.mockReturnValue(new Promise(() => {}));
    renderPage();
    await waitEditorLoaded();

    fireEvent.click(screen.getByRole("button", { name: "提交为新版本" }));
    await screen.findByText("正在保存…");

    fireEvent.click(screen.getByRole("link", { name: "返回项目列表" }));
    const dialog = await screen.findByRole("dialog", { name: "正在保存" });
    expect(within(dialog).getByRole("button", { name: "继续编辑" })).toBeTruthy();
    expect(within(dialog).queryByRole("button", { name: "放弃并离开" })).toBeNull();
  });

  it("保存失败阻断弹窗提供重试保存 / 继续编辑 / 放弃并离开", async () => {
    mocks.scriptVersionCreate.mockRejectedValue({
      code: "INTERNAL_ERROR",
      message: "内部错误，请稍后重试",
      trace_id: "t-2",
    });
    renderPage();
    await waitEditorLoaded();

    fireEvent.click(screen.getByRole("button", { name: "提交为新版本" }));
    await screen.findByText(/保存失败/);

    fireEvent.click(screen.getByRole("link", { name: "返回项目列表" }));
    const dialog = await screen.findByRole("dialog", { name: "放弃未保存的修改？" });
    expect(within(dialog).getByRole("button", { name: "重试保存" })).toBeTruthy();
    expect(within(dialog).getByRole("button", { name: "继续编辑" })).toBeTruthy();
    expect(within(dialog).getByRole("button", { name: "放弃并离开" })).toBeTruthy();
  });
});
