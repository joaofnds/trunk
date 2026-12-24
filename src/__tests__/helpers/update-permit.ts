import type { UpdatePermit } from "../../lib/command-replies.js";

/** A permit as the backend hands one out for a preparation of an update. */
export function anUpdatePermit(written: string): UpdatePermit {
	return written as UpdatePermit;
}
