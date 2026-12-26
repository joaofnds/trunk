import type { ConflictStop, Outcome } from "../../lib/command-replies.js";
import { anObjectId } from "./object-ids.js";

export const LANDED: Outcome = { kind: "landed" };

export function aStopOf(
	operation: ConflictStop["operation"],
): Extract<Outcome, { kind: "stopped" }> {
	return { kind: "stopped", operation, commit: anObjectId("theirs") };
}
