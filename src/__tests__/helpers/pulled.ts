import type { Pulled } from "../../lib/command-replies.js";
import { LANDED } from "./outcomes.js";

export function aPull(changes: Partial<Pulled> = {}): Pulled {
	return { outcome: LANDED, safety_copy: null, fetched: null, ...changes };
}
