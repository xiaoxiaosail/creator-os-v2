import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { MetricValue } from "../metric-value/MetricValue";
import { ScoreDisplay } from "../score-display/ScoreDisplay";
import { MoneyDisplay } from "../money-display/MoneyDisplay";
import { TokenCostDisplay } from "../token-cost-display/TokenCostDisplay";
import { TimeText } from "../time-text/TimeText";

describe("缺失值统一展示 —（docs/20 §3.1：null 不显示 0）", () => {
  it("MetricValue 为 null 时显示 —", () => {
    render(<MetricValue value={null} unit="k" />);
    expect(screen.getByText("—")).toBeTruthy();
  });

  it("ScoreDisplay 为 null 时显示 —", () => {
    render(<ScoreDisplay score={null} />);
    expect(screen.getByText("—")).toBeTruthy();
  });

  it("ScoreDisplay 分维度缺失不画成 0", () => {
    render(<ScoreDisplay score={86} dimensions={[{ label: "结构", value: null }]} />);
    expect(screen.getByText("—")).toBeTruthy();
  });

  it("MoneyDisplay 为 null 时显示 —", () => {
    render(<MoneyDisplay amount={undefined} />);
    expect(screen.getByText("—")).toBeTruthy();
  });

  it("TokenCostDisplay 不可得时显示“未知”，空值显示 —", () => {
    render(<TokenCostDisplay unavailable />);
    expect(screen.getByText("未知")).toBeTruthy();
    render(<TokenCostDisplay tokens={null} cost={null} />);
    expect(screen.getAllByText("—").length).toBeGreaterThan(0);
  });

  it("TimeText 为 null 时显示 —", () => {
    render(<TimeText date={null} />);
    expect(screen.getByText("—")).toBeTruthy();
  });
});
