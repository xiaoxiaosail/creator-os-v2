/**
 * 分析线图表组件测试（W7-07、docs/03 §9.5、§10.1–10.5、docs/20 §2）：
 * 四态渲染、缺失值不填 0、各图型标签 / 图例 / 散点绘制。纯组件，无 IPC 假数据。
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
    expect(screen.getByText("通过率")).toBeInTheDocument();
    expect(screen.getByText("2027-01 全项目")).toBeInTheDocument();
    expect(screen.getByText(/评分中心 · 最近一次运行/)).toBeInTheDocument();
    expect(screen.getByText("图表内容")).toBeInTheDocument();
  });

  it("加载中渲染骨架屏，不渲染图表本体", () => {
    render(
      <ChartCard title="通过率" loading>
        <div>图表内容</div>
      </ChartCard>,
    );
    expect(screen.queryByText("图表内容")).not.toBeInTheDocument();
    expect(screen.getByLabelText("图表加载中")).toBeInTheDocument();
  });

  it("错误态展示消息与错误码", () => {
    render(
      <ChartCard title="通过率" error={{ code: "E_SCORING", message: "评分数据加载失败" }}>
        <div>图表内容</div>
      </ChartCard>,
    );
    expect(screen.getByText("评分数据加载失败")).toBeInTheDocument();
    expect(screen.getByText(/E_SCORING/)).toBeInTheDocument();
  });

  it("空状态渲染 EmptyState，不渲染空图表", () => {
    render(
      <ChartCard title="通过率" empty emptyTitle="暂无评分数据">
        <div>图表内容</div>
      </ChartCard>,
    );
    expect(screen.getByText("暂无评分数据")).toBeInTheDocument();
    expect(screen.queryByText("图表内容")).not.toBeInTheDocument();
  });

  it("数据不足时标注可信度受限说明", () => {
    render(
      <ChartCard title="通过率" insufficient insufficientNote="样本不足 30 条，仅供参考">
        <div>图表内容</div>
      </ChartCard>,
    );
    expect(screen.getByText("样本不足 30 条，仅供参考")).toBeInTheDocument();
    expect(screen.getByText("图表内容")).toBeInTheDocument();
  });
});

describe("BarChart 柱状图", () => {
  it("渲染分类标签与数值，缺失值标注 — 而不是 0", () => {
    render(<BarChart data={barData} ariaLabel="通过率柱状图" unit="%" />);
    expect(screen.getByText("甲")).toBeInTheDocument();
    expect(screen.getByText("丙")).toBeInTheDocument();
    expect(screen.getByText("30%")).toBeInTheDocument();
    expect(screen.getByText("50%")).toBeInTheDocument();
    expect(screen.getByText("—")).toBeInTheDocument();
    expect(screen.queryByText("0%")).not.toBeInTheDocument();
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
    expect(screen.getByText("周一")).toBeInTheDocument();
    expect(screen.getByText("周二")).toBeInTheDocument();
    expect(screen.getByText("周三")).toBeInTheDocument();
    expect(screen.getByText("12")).toBeInTheDocument();
    expect(screen.getByText("18")).toBeInTheDocument();
    expect(screen.getByText("—")).toBeInTheDocument();
  });
});

describe("PieChart 饼/环形图", () => {
  it("图例展示分类、数值与占比", () => {
    const data: ChartDatum[] = [
      { label: "视频", value: 60 },
      { label: "图文", value: 40 },
    ];
    render(<PieChart data={data} ariaLabel="素材构成" />);
    expect(screen.getByText("视频")).toBeInTheDocument();
    expect(screen.getByText("图文")).toBeInTheDocument();
    expect(screen.getByText(/60（60%）/)).toBeInTheDocument();
    expect(screen.getByText(/40（40%）/)).toBeInTheDocument();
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
    expect(screen.getByText("A")).toBeInTheDocument();
    expect(screen.queryByText("B")).not.toBeInTheDocument();
    expect(screen.queryByText("C")).not.toBeInTheDocument();
  });
});
