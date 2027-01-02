/**
 * 分析线图表组件测试（W7-07、docs/03 §9.5、§10.1–10.5、docs/20 §2）：
 * 四态渲染、缺失值不填 0、各图型标签 / 图例 / 散点断言。纯组件，无 IPC 假数据。
 */

import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import {
  BarChart,
  ChartCard,
  LineChart,
  PieChart,
  ScatterChart,
  type ChartDatum,
  type ScatterPoint,
} from "./index";

const barData: ChartDatum[] = [
  { label: "甲", value: 30 },
  { label: "乙", value: null },
  { label: "丙", value: 50 },
];

describe("ChartCard 状态外壳", () => {
  it("展示指标名称、时间范围与数据来源脚注", () => {
    render(
      <ChartCard title="通过率" subtitle="2027-01 全项目" source="评分中心 · 最近一次运行">
        <div>图表内容</div>
      </ChartCard>,
    );
    expect(screen.getByText("通过率")).toBeTruthy();
    expect(screen.getByText("2027-01 全项目")).toBeTruthy();
    expect(screen.getByText(/评分中心 · 最近一次运行/)).toBeTruthy();
    expect(screen.getByText("图表内容")).toBeTruthy();
  });

  it("加载中渲染骨架屏，不渲染图表本体", () => {
    render(
      <ChartCard title="通过率" loading>
        <div>图表内容</div>
      </ChartCard>,
    );
    expect(screen.queryByText("图表内容")).toBeNull();
    expect(screen.getByLabelText("图表加载中")).toBeTruthy();
  });

  it("错误态展示消息与错误码", () => {
    render(
      <ChartCard title="通过率" error={{ code: "E_SCORING", message: "评分数据加载失败" }}>
        <div>图表内容</div>
      </ChartCard>,
    );
    expect(screen.getByText("评分数据加载失败")).toBeTruthy();
    expect(screen.getByText(/E_SCORING/)).toBeTruthy();
  });

  it("空状态渲染 EmptyState，不渲染空图表", () => {
    render(
      <ChartCard title="通过率" empty emptyTitle="暂无评分数据">
        <div>图表内容</div>
      </ChartCard>,
    );
    expect(screen.getByText("暂无评分数据")).toBeTruthy();
    expect(screen.queryByText("图表内容")).toBeNull();
  });

  it("数据不足时标注可信度受限说明", () => {
    render(
      <ChartCard title="通过率" insufficient insufficientNote="样本不足 30 条，仅供参考">
        <div>图表内容</div>
      </ChartCard>,
    );
    expect(screen.getByText("样本不足 30 条，仅供参考")).toBeTruthy();
    expect(screen.getByText("图表内容")).toBeTruthy();
  });
});

describe("BarChart 柱状图", () => {
  it("渲染分类标签与数值，缺失值标注 — 而不是 0", () => {
    render(<BarChart data={barData} ariaLabel="通过率柱状图" unit="%" />);
    expect(screen.getByText("甲")).toBeTruthy();
    expect(screen.getByText("丙")).toBeTruthy();
    expect(screen.getByText("30%")).toBeTruthy();
    expect(screen.getByText("50%")).toBeTruthy();
    expect(screen.getByText("—")).toBeTruthy();
    expect(screen.queryByText("0%")).toBeNull();
  });
});

describe("LineChart 折线图", () => {
  it("渲染时间标签与有限值，缺失点不补 0", () => {
    const data: ChartDatum[] = [
      { label: "周一", value: 12 },
      { label: "周二", value: null },
      { label: "周三", value: 18 },
    ];
    render(<LineChart data={data} ariaLabel="通过率趋势" />);
    expect(screen.getByText("周一")).toBeTruthy();
    expect(screen.getByText("周二")).toBeTruthy();
    expect(screen.getByText("周三")).toBeTruthy();
    expect(screen.getByText("12")).toBeTruthy();
    // 18 同时出现在 y 轴刻度与数据点标签上，按多匹配取值。
    expect(screen.getAllByText("18").length).toBeGreaterThanOrEqual(1);
    expect(screen.getByText("—")).toBeTruthy();
  });
});

describe("PieChart 饼/环形图", () => {
  it("图例展示分类、数值与占比", () => {
    const data: ChartDatum[] = [
      { label: "视频", value: 60 },
      { label: "图文", value: 40 },
    ];
    render(<PieChart data={data} ariaLabel="素材构成" />);
    expect(screen.getByText("视频")).toBeTruthy();
    expect(screen.getByText("图文")).toBeTruthy();
    expect(screen.getByText(/60（60%）/)).toBeTruthy();
    expect(screen.getByText(/40（40%）/)).toBeTruthy();
  });
});

describe("ScatterChart 散点图", () => {
  it("绘制坐标有限的点，缺失坐标的点不补 0", () => {
    const data: ScatterPoint[] = [
      { x: 1, y: 2, label: "A" },
      { x: null, y: 5, label: "B" },
      { x: 3, y: null, label: "C" },
    ];
    render(<ScatterChart data={data} ariaLabel="误差分布" xLabel="预测" yLabel="实际" />);
    expect(screen.getByText("A")).toBeTruthy();
    expect(screen.queryByText("B")).toBeNull();
    expect(screen.queryByText("C")).toBeNull();
  });
});
