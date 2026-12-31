import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Table, type TableColumn } from "./Table";

interface Row {
  id: string;
  name: string;
}

const columns: Array<TableColumn<Row>> = [{ key: "name", title: "名称" }];

describe("Table（docs/20 §2 Table / DataTable）", () => {
  it("空数据渲染通用空状态", () => {
    render(<Table columns={columns} data={[]} rowKey={(row) => row.id} />);
    expect(screen.getByText("暂无数据")).toBeTruthy();
  });

  it("加载态渲染骨架，不展示空状态", () => {
    render(<Table columns={columns} data={[]} loading rowKey={(row) => row.id} />);
    expect(screen.queryByText("暂无数据")).toBeNull();
  });

  it("渲染行数据", () => {
    render(<Table columns={columns} data={[{ id: "r1", name: "洱海小院" }]} rowKey={(row) => row.id} />);
    expect(screen.getByText("洱海小院")).toBeTruthy();
  });
});
