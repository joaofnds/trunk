import { FIXED_ROW_HEIGHTS } from "../../../lib/diff/diff-row-heights.js";
import type { DiffReader } from "./diff-reader.js";

const HEADER = FIXED_ROW_HEIGHTS.hunkHeader;

export const LINE = 18;

export function headerAt(hunk: number, lineHeight: number): number {
	return hunk * (HEADER + 5 * lineHeight);
}

export function lineAt(hunk: number, row: number, lineHeight: number): number {
	return headerAt(hunk, lineHeight) + HEADER + row * lineHeight;
}

export function wrappedLine(
	{ contentHeight }: DiffReader,
	unwrapped: number,
): number {
	return LINE + (contentHeight - unwrapped) / 200;
}
