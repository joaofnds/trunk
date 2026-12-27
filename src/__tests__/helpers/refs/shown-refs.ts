import type {
	LocalBranchRef,
	RemoteBranchRef,
} from "../../../lib/refs/shown-ref.js";
import { aBranchName } from "../git-names.js";

export function aBranchRef(name: string): LocalBranchRef {
	return {
		refType: "LocalBranch",
		refName: `refs/heads/${name}`,
		shown: aBranchName(name),
		isHead: false,
	};
}

export function aRemoteBranchRef(name: string): RemoteBranchRef {
	return {
		refType: "RemoteBranch",
		refName: `refs/remotes/${name}`,
		shown: name,
		isHead: false,
	};
}
