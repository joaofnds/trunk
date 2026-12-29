export type LaneColor = 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7;

export const LANE_COLORS: readonly LaneColor[] = [0, 1, 2, 3, 4, 5, 6, 7];

export function isLaneColor(color: unknown): color is LaneColor {
	return LANE_COLORS.some((lane) => lane === color);
}

export function laneIndex(colorIndex: number): number {
	return colorIndex % LANE_COLORS.length;
}

export function laneColor(colorIndex: number): string {
	return `var(--lane-${laneIndex(colorIndex)})`;
}
