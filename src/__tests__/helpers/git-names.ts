import type { TagName } from "../../lib/command-arguments.js";
import type {
	BranchName,
	PushTarget,
	RemoteName,
} from "../../lib/command-replies.js";

// The window takes these names from the backend, which reads them from git, so a test
// that stands in for the backend makes them here.

export function aBranchName(written: string): BranchName {
	return written as BranchName;
}

export function aTagName(written: string): TagName {
	return written as TagName;
}

export function aRemoteName(written: string): RemoteName {
	return written as RemoteName;
}

/** Where git pushes `branch`, a branch of the same name on `remote`. */
export function aPushTarget(remote: string, branch: string): PushTarget {
	return { remote: aRemoteName(remote), branch: aBranchName(branch) };
}
