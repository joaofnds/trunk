import type { ObjectId } from "../../lib/command-replies.js";

export function anObjectId(written: string): ObjectId {
	return written as ObjectId;
}
