import type { ViewDescriptor } from "../../../lib/review/comment-matching.js";
import { NO_SNAPSHOTS } from "../../../lib/review/review-store-read.js";

export function commitView(commitOid: string): ViewDescriptor {
	return { kind: "commit", commitOid, snapshots: NO_SNAPSHOTS };
}

export function currentFileView(): ViewDescriptor {
	return {
		kind: "current_file",
		commitOid: null,
		snapshots: NO_SNAPSHOTS,
	};
}
