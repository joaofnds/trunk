import type { TagName } from "../../lib/command-arguments.js";
import type {
	BranchName,
	PushTarget,
	RemoteName,
} from "../../lib/command-replies.js";

export function aBranchName(written: string): BranchName {
	return written as BranchName;
}

export function aTagName(written: string): TagName {
	return written as TagName;
}

export function aRemoteName(written: string): RemoteName {
	return written as RemoteName;
}

export function aPushTarget(remote: string, branch: string): PushTarget {
	return { remote: aRemoteName(remote), branch: aBranchName(branch) };
}
