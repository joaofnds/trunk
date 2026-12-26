import { runTagAction } from "../../../lib/refs/ref-actions.js";
import { aRemoteName, aTagName } from "../git-names.js";
import { idleRemote } from "../remote-state.js";

export function pushTag(remoteState = idleRemote()) {
	return runTagAction(
		"/repo",
		aTagName("v1.0"),
		{ kind: "push", remote: aRemoteName("origin") },
		remoteState,
	);
}

export function deleteRemoteTag() {
	return runTagAction(
		"/repo",
		aTagName("v1.0"),
		{ kind: "delete_remote", remote: aRemoteName("origin") },
		idleRemote(),
	);
}
