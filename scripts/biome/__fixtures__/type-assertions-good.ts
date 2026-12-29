import type { FileKey } from "../../../src/lib/files/file-status.js";

const SIDES = ["old", "new"] as const;

export function nameOf(value: unknown): string {
	return typeof value === "string" ? value : SIDES[0];
}

export function keyOf(path: unknown): FileKey {
	return path as FileKey;
}

export const SIZES = { small: 12 } satisfies Record<string, number>;
