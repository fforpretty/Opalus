import { describe, expect, it } from "vitest";
import {
  buildAreaPath,
  buildDonutArcs,
  buildLinePath,
  buildSparklinePath,
  clamp01,
  describeDonutArc,
  maxChartValue,
  visibleChartLabelIndexes,
} from "./chartMath";

describe("chartMath", () => {
  it("clamps and maxes values", () => {
    expect(clamp01(-1)).toBe(0);
    expect(clamp01(0.5)).toBe(0.5);
    expect(clamp01(2)).toBe(1);
    expect(
      maxChartValue([
        { day: "a", value: 3, recorded: true },
        { day: "b", value: 9, recorded: true },
      ]),
    ).toBe(9);
  });

  it("keeps 7-day axis labels dense", () => {
    const points = Array.from({ length: 7 }, (_, i) => ({
      day: `2026-03-0${i + 1}`,
    }));
    expect(visibleChartLabelIndexes(points, "7").size).toBe(7);
  });

  it("builds area and line paths", () => {
    const points = [
      { day: "d1", value: 0, recorded: true },
      { day: "d2", value: 10, recorded: true },
      { day: "d3", value: 5, recorded: true },
    ];
    const area = buildAreaPath(points, 100, 40, 10);
    const line = buildLinePath(points, 100, 40, 10);
    expect(area.startsWith("M ")).toBe(true);
    expect(area.endsWith("Z")).toBe(true);
    expect(line.startsWith("M ")).toBe(true);
    expect(line.includes("Z")).toBe(false);
    expect(buildSparklinePath([1, 2, 3], 40, 16).startsWith("M ")).toBe(true);
  });

  it("builds donut arcs that sum to ~360", () => {
    const arcs = buildDonutArcs([
      { id: "a", label: "A", value: 1, tone: "a" },
      { id: "b", label: "B", value: 1, tone: "b" },
      { id: "c", label: "C", value: 2, tone: "c" },
    ]);
    expect(arcs).toHaveLength(3);
    expect(arcs[2]!.endAngle).toBeCloseTo(360, 5);
    expect(arcs[0]!.percent).toBe(25);
    const path = describeDonutArc(50, 50, 40, 24, 0, 90);
    expect(path.startsWith("M ")).toBe(true);
    expect(path.endsWith("Z")).toBe(true);
  });

  it("skips zero slices in donut", () => {
    expect(
      buildDonutArcs([{ id: "a", label: "A", value: 0, tone: "a" }]),
    ).toEqual([]);
  });
});
