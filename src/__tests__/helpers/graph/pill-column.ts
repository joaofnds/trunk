import { ROW_HEIGHT } from "../../../lib/chrome-heights.js";
import type { GraphCommit } from "../../../lib/command-replies.js";
import type { PillColumn } from "../../../lib/graph/ref-pill-data.js";
import { makeCommit } from "../factories.js";
import { sevenPerCharacter } from "../text-canvas.js";

export function pillColumnOf(width: number): PillColumn {
	return { width, measure: sevenPerCharacter, rowHeight: ROW_HEIGHT };
}

export const aCommit = (overrides: Partial<GraphCommit> = {}) =>
	makeCommit({ oid: "abc123", ...overrides });
