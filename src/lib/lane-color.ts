export type LaneColor = 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7;

export const LANE_COLORS: readonly LaneColor[] = [0, 1, 2, 3, 4, 5, 6, 7];

export function isLaneColor(color: unknown): color is LaneColor {
	return LANE_COLORS.some((lane) => lane === color);
}
