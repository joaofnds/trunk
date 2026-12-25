import type { UpdatePermit } from "../../lib/command-replies.js";

export function anUpdatePermit(written: string): UpdatePermit {
	return written as UpdatePermit;
}
