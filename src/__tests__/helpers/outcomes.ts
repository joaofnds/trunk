import type {
	ConflictStop,
	Integration,
	Outcome,
} from "../../lib/command-replies.js";
import { anObjectId } from "./object-ids.js";

export const LANDED = { kind: "landed" } as const satisfies Outcome;

export const UP_TO_DATE = {
	kind: "up_to_date",
} as const satisfies Integration;

export function aStopOf(
	operation: ConflictStop["operation"],
): Extract<Outcome, { kind: "stopped" }> {
	return { kind: "stopped", operation, commit: anObjectId("theirs") };
}
