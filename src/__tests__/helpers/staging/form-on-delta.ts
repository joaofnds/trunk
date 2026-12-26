import {
	MACHINE_CONNECTIONS,
	type MachineConnections,
} from "../../../lib/machines/machine-connections.svelte.js";
import { CommitFormSession } from "../../../lib/staging/commit-form-session.svelte.js";
import { showCommitForm } from "./commit-form.js";

export const ON_DELTA = "tailnet://delta/home/me/atlas";

export function showOnDelta(
	connections: MachineConnections,
	session = new CommitFormSession(),
) {
	return showCommitForm(
		{ repoPath: ON_DELTA, session },
		new Map([[MACHINE_CONNECTIONS, connections]]),
	);
}
