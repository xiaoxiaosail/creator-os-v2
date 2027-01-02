/**
 * 基础控件可访问性渲染用例（docs/20 §1.3、§5、§6；docs/03 §14）。
 *
 * 覆盖 P0 基础控件的可访问名称、角色、选中 / 校验状态语义：
 * - Button / IconButton：文本名称与图标按钮 aria-label；
 * - Checkbox / Radio：label 文本与原生控件关联；
 * - Input / Textarea：aria-label 转发与 error 态 aria-invalid；
 * - Select：触发器名称、listbox 弹出与选项角色；
 * - Tabs：tablist / tab 角色与 aria-selected；
 * - Switch：role=switch 与 aria-checked。
 *
 * 焦点圈选样式（focus-visible ring）由组件类名保证，本文件同时断言其存在；
 * Dialog / Drawer / Popover 的焦点陷阱与 Esc 关闭由各组件既有测试覆盖。
 */
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import {
  Button,
  IconButton,
  Input,
  Textarea,
  Select,
  Tabs,
  Checkbox,
  Radio,
  Switch,
} from "../../src/shared/ui";
import { Search } from "lucide-react";

describe("基础控件可访问性", () => {
  it("按钮以文案作为可访问名称，焦点圈选样式存在", () => {
    render(<Button>保存项目</Button>);
    const button = screen.getByRole("button", { name: "保存项目" });
    expect(button.className).toContain("focus-visible:ring-2");
  });

  it("图标按钮以 aria-label 作为可访问名称", () => {
    render(
      <IconButton aria-label="全局搜索" tooltip="全局搜索">
        <Search aria-hidden="true" />
      </IconButton>,
    );
    expect(screen.getByRole("button", { name: "全局搜索" })).toBeTruthy();
  });

  it("复选框 / 单选框通过 label 文本关联到原生控件", () => {
    render(
      <>
        <Checkbox label="同意服务条款" checked={false} onChange={() => undefined} />
        <Radio label="空白项目" checked={false} onChange={() => undefined} />
      </>,
    );
    expect(screen.getByRole("checkbox", { name: "同意服务条款" })).toBeTruthy();
    expect(screen.getByRole("radio", { name: "空白项目" })).toBeTruthy();
  });

  it("输入框 / 多行框转发 aria-label，错误态置 aria-invalid", () => {
    render(
      <>
        <Input aria-label="项目名称" error={false} readOnly />
        <Textarea aria-label="项目说明" error readOnly />
      </>
    );
    const input = screen.getByLabelText("项目名称");
    const textarea = screen.getByLabelText("项目说明");
    expect(input.getAttribute("aria-invalid")).toBeNull();
    expect(textarea.getAttribute("aria-invalid")).toBe("true");
  });

  it("下拉选择触发器展示占位名称，弹出 listbox 选项带 option 角色", () => {
    render(
      <Select
        aria-label="发布平台"
        options={[
          { value: "pl-1", label: "抖音" },
          { value: "pl-2", label: "视频号" },
        ]}
        value={null}
        onChange={() => undefined}
        placeholder="请选择平台"
      />,
    );
    const trigger = screen.getByRole("button", { name: /发布平台|请选择平台/ });
    expect(trigger.getAttribute("aria-haspopup")).toBe("listbox");
    fireEvent.click(trigger);
    expect(screen.getByRole("listbox")).toBeTruthy();
    expect(screen.getAllByRole("option").map((opt) => opt.textContent)).toEqual([
      "抖音",
      "视频号",
    ]);
  });

  it("页签具备 tablist / tab 角色并标注当前选中项", () => {
    render(
      <Tabs
        aria-label="AI 工作台页签"
        items={[
          { id: "clients", label: "外部客户端" },
          { id: "tasks", label: "任务记录" },
        ]}
        value="clients"
        onChange={() => undefined}
      />,
    );
    expect(screen.getByRole("tablist")).toBeTruthy();
    const tabs = screen.getAllByRole("tab");
    expect(tabs).toHaveLength(2);
    expect(tabs[0].getAttribute("aria-selected")).toBe("true");
    expect(tabs[1].getAttribute("aria-selected")).toBe("false");
  });

  it("开关具备 switch 角色并反映 aria-checked 状态", () => {
    render(<Switch label="自动保存" checked onCheckedChange={() => undefined} />);
    const sw = screen.getByRole("switch", { name: "自动保存" });
    expect(sw.getAttribute("aria-checked")).toBe("true");
  });
});
